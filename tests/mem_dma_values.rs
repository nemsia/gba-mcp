//! Tests d'acceptation du **data-path des valeurs DMA** (ticket S2-19a).
//!
//! Périmètre `@qa-reviewer`. Spec exécutable (étape 2 du pipeline, branche
//! `test/mem-dma-values`) : trois contrats en **comportement observable** sur
//! les valeurs qui transiteraient par le latch DMA, tirés de l'oracle
//! `roms/mgba-suite/src/dma.c` (MIT) et du modèle mGBA (`src/gba/dma.c`) :
//!
//! - **C1 (R2) — latch 16 bits dupliqué en 32 bits** : un premier transfert
//!   16 bits mémorise le demi-mot ; une lecture DMA **32 bits** depuis une
//!   source `< 0x02000000` (BIOS/inutilisée) ne rafraîchit PAS le latch
//!   (mGBA `dma.c` : `if (source >= GBA_BASE_EWRAM)`) — la destination
//!   reçoit donc le latch **dupliqué** (`latch |= latch << 16`) :
//!   `0xBABEBABE` et non le demi-mot brut `0x0000BABE`.
//! - **C2 (R3) — source GamePak ROM : incrémentation forcée** : mGBA impose
//!   `sourceOffset = width` **quel que soit** le réglage d'ajustement source
//!   quand la source tombe dans `[08000000h, 0E000000h)` — quatre mots
//!   distincts même avec les bits 7-8 à « fixe ». Contrôle négatif : source
//!   IWRAM, même réglage → quatre fois le même mot (inchangé).
//! - **C3 (R4) — latch sur le double passage** : séquence `R+0x10` de la
//!   suite (`dma.c`) — passe 1 en 16 bits depuis la ROM (latch alimenté via
//!   R3), passe 2 en 32 bits depuis la BIOS `SAD=0x10` (latch **conservé**
//!   via R2) → les quatre mots de destination valent `0xDEADDEAD`.
//!
//! Hors périmètre (tickets séparés) : R1 (DMA = 0 cycle → S2-19b), l'artefact
//! ±3 journal/SRAM, les échecs R5 non ventilés — leur mesure vit dans la
//! sonde d'étape 0 de `ref_mgba_suite.rs`
//! (`sonde_suite_dma_9_ventile_les_echecs_par_famille`).
//!
//! **Alignment S2-19b (PR QA dédiée)** : les observations de valeurs sont
//! déplacées **après** les échéances dérivées d'oracle (setup `+3`, service
//! mot par mot, pénalité finale `+2` — `GBADMAWriteCNT_HI` / `GBADMAService`
//! / `_dmaEvent`, `src/gba/dma.c`). Aucune valeur attendue n'est assouplie.
//!
//! Exécution : `cargo test --test mem_dma_values` (verts sur la base
//! synchrone `68236b4` comme sur l'implémentation datée).

use gba_core::Bus;
use gba_mem::MemoryMap;

// DMA1 : SAD/DAD/CNT_L/CNT_H (carte identique à tests/mem_dma.rs).
const DMA1_SAD: u32 = 0x0400_00BC;
const DMA1_DAD: u32 = 0x0400_00C0;
const DMA1_CNT_L: u32 = 0x0400_00C4;
const DMA1_CNT_H: u32 = 0x0400_00C6;
// DMA3 : SAD/DAD/CNT_L/CNT_H.
const DMA3_SAD: u32 = 0x0400_00D4;
const DMA3_DAD: u32 = 0x0400_00D8;
const DMA3_CNT_L: u32 = 0x0400_00DC;
const DMA3_CNT_H: u32 = 0x0400_00DE;

// Carte CNT_H GBATEK (revue S2-10) : enable 15, IRQ 14, timing 12-13,
// type 32 bits 10, repeat 9, source 7-8, destination 5-6.
const ENABLE: u16 = 0x8000;
const WORD32: u16 = 0x0400;
/// Source **fixe** (bits 7-8 = 2) — le réglage que R3 doit écraser en ROM.
const SRC_FIXED: u16 = 0x0100;

/// Waitstates d'un accès DMA (mGBA `memory.c`, `WAITCNT = 0`) : EWRAM 2/5,
/// ROM0 N16 4 / S16 2 / N32 7 / S32 5, BIOS et IWRAM 0.
fn attente(addr: u32, word32: bool, premier: bool) -> u64 {
    match addr >> 24 {
        0x02 => {
            if word32 {
                5
            } else {
                2
            }
        }
        0x08 | 0x09 => match (word32, premier) {
            (true, true) => 7,
            (true, false) => 5,
            (false, true) => 4,
            (false, false) => 2,
        },
        _ => 0,
    }
}

/// Échéance finale d'un transfert immédiat : 1er service à `t_enable + 3`,
/// un mot par échéance (`2 + attente(src) + attente(dst)`, N puis S), puis
/// pénalité `+2` si une extrémité est sous ROM0 (`_dmaEvent` L347-349).
fn cycle_fin_dma(sad: u32, dad: u32, unités: u32, word32: bool) -> u64 {
    let cout1 = 2 + attente(sad, word32, true) + attente(dad, word32, true);
    let coutn = 2 + attente(sad, word32, false) + attente(dad, word32, false);
    let n = u64::from(unités);
    let dernier_service = 3 + if n > 1 { cout1 + (n - 2) * coutn } else { 0 };
    let cout_dernier = if n > 1 { coutn } else { cout1 };
    let pénalité = if sad < 0x0800_0000 || dad < 0x0800_0000 {
        2
    } else {
        0
    };
    dernier_service + cout_dernier + pénalité
}

/// Avance de `cycles` depuis l'instant courant en consommant les échéances
/// du scheduler une à une : avec un transfert daté mot par mot, un seul
/// chunk qui enjambe plusieurs échéances repousserait les services suivants.
/// Sur la base synchrone, c'est un `tick(cycles)` unique.
fn tick_jusqu_a_echeance(map: &mut MemoryMap, cycles: u64) {
    let cible = map.scheduler().now().saturating_add(cycles);
    while let Some(at) = map.scheduler().next_cycle() {
        if at > cible {
            break;
        }
        let now = map.scheduler().now();
        map.tick(at.saturating_sub(now));
    }
    let now = map.scheduler().now();
    if now < cible {
        map.tick(cible - now);
    }
}

/// **C1 (R2)** — latch 16 bits dupliqué sur une lecture DMA 32 bits depuis
/// la BIOS (source `< 02000000h` : latch **non rafraîchi**, mGBA `dma.c`).
#[test]
fn c1_le_latch_16_bits_est_duplique_sur_une_lecture_32_bits_depuis_la_bios() {
    let mut map = MemoryMap::new();

    // Passe 1 : transfert 16 bits depuis IWRAM — le latch mémorise 0xBABE.
    map.write32(0x0300_0000, 0x1234_BABE);
    map.write32(DMA1_SAD, 0x0300_0000);
    map.write32(DMA1_DAD, 0x0300_0300);
    map.write16(DMA1_CNT_L, 1);
    map.write16(DMA1_CNT_H, ENABLE); // immédiat, 16 bits
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(0x0300_0000, 0x0300_0300, 1, false)); // 7
    assert_eq!(
        map.read16(0x0300_0300),
        0xBABE,
        "prérequis : le demi-mot 0xBABE est copié (passe 16 bits)"
    );

    // Passe 2 : lecture DMA **32 bits** depuis la BIOS — source
    // < 0x02000000 : le latch n'est pas rafraîchi (mGBA `dma.c`), la
    // destination reçoit la valeur DUPLIQUÉE du latch.
    map.write32(DMA1_SAD, 0x0000_0100);
    map.write32(DMA1_DAD, 0x0300_0310);
    map.write16(DMA1_CNT_L, 1);
    map.write16(DMA1_CNT_H, ENABLE | WORD32);
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(0x0000_0100, 0x0300_0310, 1, true)); // 7

    assert_eq!(
        map.read32(0x0300_0310),
        0xBABE_BABE,
        "C1 : la lecture 32 bits depuis la BIOS restitue le latch 16 bits \
         DUPLIQUÉ (0xBABEBABE, mGBA `latch |= latch << 16`) — et non le \
         demi-mot brut 0x0000BABE"
    );

    // Variante : source < 0x02000000 SANS latch préalable → latch zéro.
    let mut vierge = MemoryMap::new();
    vierge.write32(DMA1_SAD, 0x0000_0100);
    vierge.write32(DMA1_DAD, 0x0300_0320);
    vierge.write16(DMA1_CNT_L, 1);
    vierge.write16(DMA1_CNT_H, ENABLE | WORD32);
    tick_jusqu_a_echeance(
        &mut vierge,
        cycle_fin_dma(0x0000_0100, 0x0300_0320, 1, true),
    ); // 7
    assert_eq!(
        vierge.read32(0x0300_0320),
        0,
        "C1 variante : sans latch préalable, la source BIOS/inutilisée \
         restitue 0 (aucune valeur à dupliquer)"
    );
}

/// **C2 (R3)** — source GamePak ROM : l'incrément est **forcé** malgré un
/// réglage d'ajustement source « fixe » (mGBA `dma.c` : `sourceOffset =
/// width` si la source ∈ `[08000000h, 0E000000h)`).
#[test]
fn c2_source_rom_force_l_incrementation_meme_avec_un_reglage_fixe() {
    let mut map = MemoryMap::new();

    // ROM de test déterministe (aucune ROM externe — ADR-003) : quatre
    // mots distincts aux adresses SAD, SAD+4, SAD+8, SAD+12.
    let rom: Vec<u8> = [0x1111_1111_u32, 0x2222_2222, 0x3333_3333, 0x4444_4444]
        .iter()
        .flat_map(|mot| mot.to_le_bytes())
        .collect();
    map.load_rom(&rom);

    // Contrat : SAD en ROM, ajustement source = fixé (bits 7-8 = 2),
    // count = 4, 32 bits → la destination reçoit QUATRE MOTS DISTINCTS.
    map.write32(DMA3_SAD, 0x0800_0000);
    map.write32(DMA3_DAD, 0x0300_0410);
    map.write16(DMA3_CNT_L, 4);
    map.write16(DMA3_CNT_H, ENABLE | WORD32 | SRC_FIXED);
    // ROM→IWRAM, 4 mots : 3 + 9 + 2×7 + 7 + 2 = 35.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(0x0800_0000, 0x0300_0410, 4, true));

    let lus = [
        map.read32(0x0300_0410),
        map.read32(0x0300_0414),
        map.read32(0x0300_0418),
        map.read32(0x0300_041C),
    ];
    assert_eq!(
        lus,
        [0x1111_1111, 0x2222_2222, 0x3333_3333, 0x4444_4444],
        "C2 : source en ROM → l'incrément est FORCÉ (mGBA `dma.c`) malgré \
         le réglage fixe : quatre mots distincts SAD, SAD+4, SAD+8, SAD+12"
    );

    // Contrôle négatif (vert aujourd'hui) : même réglage, mais source
    // IWRAM — l'ajustement « fixe » s'applique littéralement : quatre fois
    // le même mot (la règle R3 ne doit PAS être appliquée hors ROM).
    map.write32(0x0300_0010, 0xCAFE_0001);
    map.write32(DMA3_SAD, 0x0300_0010);
    map.write32(DMA3_DAD, 0x0300_0420);
    map.write16(DMA3_CNT_L, 4);
    map.write16(DMA3_CNT_H, ENABLE | WORD32 | SRC_FIXED);
    // IWRAM→IWRAM, 4 mots : 3 + 2 + 2×2 + 2 + 2 = 13.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(0x0300_0010, 0x0300_0420, 4, true));

    let controle = [
        map.read32(0x0300_0420),
        map.read32(0x0300_0424),
        map.read32(0x0300_0428),
        map.read32(0x0300_042C),
    ];
    assert_eq!(
        controle, [0xCAFE_0001; 4],
        "C2 contrôle négatif : source IWRAM + réglage fixe → quatre fois \
         le même mot (l'ajustement littéral reste appliqué hors ROM)"
    );
}

/// **C3 (R4)** — latch conservé sur le double passage : séquence `R+0x10`
/// de la suite `dma.c` (passe 1 = ROM 16 bits, passe 2 = BIOS `SAD=0x10`
/// 32 bits) → les quatre mots de destination valent `0xDEADDEAD`.
#[test]
fn c3_le_latch_est_conserve_entre_les_deux_passages_rom_puis_bios() {
    let mut map = MemoryMap::new();

    // `srcR[]` de la suite (`dma.c`) chargée en ROM : la passe 1 la lit en
    // 16 bits depuis `&srcR[3]` (offset 0x0C).
    let src_r = [
        0xDEAD_BEEC_u32,
        0xDEAD_BEED,
        0xDEAD_BEEE,
        0xDEAD_BEEF,
        0xDEAD_BEF0,
        0xDEAD_BEF1,
        0xDEAD_BEF2,
    ];
    let rom: Vec<u8> = src_r.iter().flat_map(|mot| mot.to_le_bytes()).collect();
    map.load_rom(&rom);

    // Passe 1 (motif `runTest`, dma.c) : 16 bits, SAD = &srcR[3] (ROM),
    // DAD = tampon EWRAM, count = 4 — bits 7-8 du CNT_H à « fixe »
    // (control 0x8100 de la suite : le premier passage masque le bit large).
    map.write32(DMA1_SAD, 0x0800_000C); // &srcR[3]
    map.write32(DMA1_DAD, 0x0200_0100);
    map.write16(DMA1_CNT_L, 4);
    map.write16(DMA1_CNT_H, ENABLE | SRC_FIXED); // 16 bits, immédiat
    // ROM→EWRAM, 4 demi-mots (N16 = 4, S16 = 2 ; EWRAM 2) :
    // 3 + 8 + 2×6 + 6 + 2 = 31.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(0x0800_000C, 0x0200_0100, 4, false));
    map.write16(DMA1_CNT_H, 0); // fin de passe (dma.c : `dma[2] = 0`)

    // Passe 2 : 32 bits, SAD = 0x10 (BIOS), DAD = destination finale —
    // source < 0x02000000 : le latch de la passe 1 n'est pas rafraîchi.
    map.write32(DMA1_SAD, 0x0000_0010);
    map.write32(DMA1_DAD, 0x0300_0500);
    map.write16(DMA1_CNT_L, 4);
    map.write16(DMA1_CNT_H, ENABLE | WORD32 | SRC_FIXED);
    // BIOS→IWRAM, 4 mots : 3 + 2 + 2×2 + 2 + 2 = 13.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(0x0000_0010, 0x0300_0500, 4, true));

    let lus = [
        map.read32(0x0300_0500),
        map.read32(0x0300_0504),
        map.read32(0x0300_0508),
        map.read32(0x0300_050C),
    ];
    assert_eq!(
        lus, [0xDEAD_DEAD; 4],
        "C3 : la passe 1 (ROM, incrément forcé) doit alimenter le latch en \
         0xDEADDEAD (dernier demi-mot lu = haut de srcR[4]) ; la passe 2 \
         (BIOS, SAD=0x10) ne rafraîchit PAS le latch → les quatre mots de \
         destination conservent 0xDEADDEAD"
    );
}
