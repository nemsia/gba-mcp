//! Tests d'acceptation du **chronométrage des transferts DMA** (ticket S2-19b).
//!
//! Périmètre `@qa-reviewer`. Spec exécutable (étape 2 du pipeline, branche
//! `test/mem-dma-cycles`) : six contrats en **comportement observable**,
//! anciennement sous attribut `WIP` et **RED vérifiés** à la rédaction
//! (aucune implémentation du timing DMA n'existait encore). Ils sont armés et
//! verts depuis la livraison. Source de vérité : **GBATEK** ; oracle :
//! **mGBA** `src/gba/dma.c` + `src/gba/memory.c` ; ancrages matériels :
//! `roms/mgba-suite/src/timing.c` L759+ (`Trivial`/`Short DMA`, 16/32,
//! ROM / to ROM / ROM to ROM).
//!
//! ## Dérivation des contrats (GBATEK → mGBA → observable)
//!
//! - **T1** — `GBADMAWriteCNT_HI` (`dma.c` L139) : au front 0→1 de l'enable,
//!   pour un DMA `NOW`, `when = mTimingCurrentTime() + 3` (« DMAs take 3 cycles
//!   to start ») puis `GBADMAUpdate`. Le transfert est **daté**, pas joué
//!   synchrone à l'écriture : `map.scheduler().next_cycle()` doit porter
//!   l'échéance `t_enable + 3`, et la destination doit rester intacte avant.
//!   `GBADMARunHblank`/`RunVblank` (L163/L183) appliquent la même règle avec
//!   `+3+cycles` (cycles = décalage dans la scanline).
//! - **T2** — `GBADMAService` (`dma.c` L259+) : `cycles = 2` ; **1er mot**
//!   `+= waitstatesNonseq{16,32}[sourceRegion] + waitstatesNonseq{16,32}[destRegion]`
//!   (mémorisé dans `info->cycles`) ; **mots suivants** `+= waitstatesSeq{16,32}[src]
//!   + waitstatesSeq{16,32}[dst]`. Les tables mGBA (`memory.c`) valent, en
//!   `WAITCNT = 0x0014` (WS0 N=3, S=1) : IWRAM `N/S32 = 0`, EWRAM `5/5`,
//!   ROM0 `N32 = 5`, `S32 = 3` — mêmes valeurs que `tests/mem_waitstates.rs`.
//!   Observable : la suite des échéances lues dans `Scheduler::next_cycle()`
//!   après chaque `tick` jusqu'au mot courant. Contrôle négatif : 1 mot vs
//!   4 mots (IWRAM→IWRAM : échéance finale 7 vs 11, soit `2 × 3` cycles de
//!     mots supplémentaires).
//! - **T3** — `_dmaEvent` (`dma.c` L347-349) : `nextCount |= 0x80000000` puis
//!   `when += 2` **si** `sourceRegion < ROM0` **ou** `destRegion < ROM0` ;
//!   aucune pénalité si les deux extrémités sont en ROM/plus haut. Contrat
//!   observable sur l'effacement **différé** du bit `ENABLE` de `CNT_H` :
//!   encore posé juste avant l'échéance finale, effacé à l'échéance.
//! - **T4** — `GBADMAReload` (`dma.c` L81-94) : `count = CNT_L` (16 bits) est
//!   mémorisé **au front d'enable**, `0 → 0x4000` (DMA0-2) / `0x10000`
//!   (DMA3) ; re-latch au rechargement repeat (`_dmaEvent` L221). Écrire
//!   `CNT_L` après l'enable ne change pas le nombre de mots. Lecture de
//!   `CNT_L` = 0 (registre *write-only*, `io.c` L879-887 — ce garde-fou est
//!   déjà vert ; la RED porte sur le gel du compteur). Deux variantes :
//!   DMA VBlank armé à `t=0` puis `CNT_L` réécrit avant le déclenchement, et
//!   DMA `NOW` avec réécriture dans la fenêtre de 3 cycles de setup.
//! - **T5** — `GBADMAService` L295/L315 (`gba->bus = info->latch` en 32 bits,
//!   `(latch & 0xFFFF) | (latch << 16)` en 16 bits) et `GBALoadBad`
//!   (`memory.c` L447) : une lecture CPU « bad » (mémoire inutilisée
//!   `01000000h`) après le transfert rend le **dernier mot du latch**, pas
//!   le pré-fetch. Montage ARM : `STRH` d'enable puis `LDR` sur l'inutilisé
//!   — à l'`LDR`, `PC − dmaPC == 4` (ARM), précisément la condition mGBA.
//!   Deux variantes : latch 16 bits dupliqué (`0xBABEBABE`) et mot 32 bits
//!   (`0xCAFEBABE`) ; le garde-fou « avant DMA = pré-fetch » reste vert.
//! - **T6** — `_dmaEvent` transmet `cyclesLate` à `GBARaiseIRQ` (L227) →
//!   `GBATestIRQ` programme l'échéance `at + 7` (ADR-004 §3), avec `at`
//!   l'échéance **du transfert** (fin de chunk + 2 si pénalité), pas la fin
//!   du chunk d'observation. `irq_dispatchable()` doit rester faux avant
//!   `at + 7` et vrai après (motif de `mem_irq_delay.rs` / G1-G5 de
//!   `mem_irq_granularity.rs`).
//!
//! **Résidu connu (finding O-1 de l'audit PR #53), HORS périmètre S2-19b :**
//! l'activation d'un Timer écrite par une DMA événementielle est datée à
//! `now` au lieu de `at` — dette suivie par S2-16. Aucun contrat O-1 ici.
//!
//! Journal RED historique (non rejoué) — exécution de l'époque :
//! `cargo test --test mem_dma_cycles -- --ignored --nocapture`. Attributs WIP
//! retirés par la PR d'implémentation
//! `feat/mem-dma-cycles` (aucune assertion n'est à modifier à cette occasion).
//! Les contrats sont armés et verts depuis la livraison.

use gba_core::{Bus, CYCLES_PER_SCANLINE, GBA_HEADER_SIZE, Machine, VISIBLE_SCANLINES};
use gba_cpu::Cpu;
use gba_mem::MemoryMap;

// DMA1 : SAD/DAD/CNT_L/CNT_H (même carte que tests/mem_dma.rs).
const DMA1_SAD: u32 = 0x0400_00BC;
const DMA1_DAD: u32 = 0x0400_00C0;
const DMA1_CNT_L: u32 = 0x0400_00C4;
const DMA1_CNT_H: u32 = 0x0400_00C6;
// DMA3 : SAD/DAD/CNT_L/CNT_H.
const DMA3_SAD: u32 = 0x0400_00D4;
const DMA3_DAD: u32 = 0x0400_00D8;
const DMA3_CNT_L: u32 = 0x0400_00DC;
const DMA3_CNT_H: u32 = 0x0400_00DE;

const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;
const WAITCNT: u32 = 0x0400_0204;

// Carte CNT_H GBATEK : enable 15, IRQ 14, timing 12-13, type 32 bits 10,
// repeat 9, source 7-8, destination 5-6.
const ENABLE: u16 = 0x8000;
const IRQ: u16 = 0x4000;
const WORD32: u16 = 0x0400;
const TIMING_VBLANK: u16 = 0x1000;
/// IE9 = DMA1 (GBATEK : IF8..11 pour DMA0..3).
const IE_DMA1: u16 = 0x0200;

/// Cycle du premier VBlank : `160 × 1232 = 197 120`.
fn cycle_vblank() -> u64 {
    u64::from(VISIBLE_SCANLINES) * CYCLES_PER_SCANLINE
}

/// Carte avec `WAITCNT` explicite — même helper que `tests/mem_waitstates.rs`.
fn carte(waitcnt: u16) -> MemoryMap {
    let mut map = MemoryMap::new();
    map.write16(WAITCNT, waitcnt);
    map
}

/// Décalage en octets d'un index de mot — conversion explicite, sans
/// troncature silencieuse (`usize` → `u32`).
fn decalage(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(0) * 4
}

/// Lit `n` mots consécutifs (contrôle de non-copie / copie partielle).
fn mots(map: &mut MemoryMap, base: u32, n: usize) -> Vec<u32> {
    (0..n).map(|i| map.read32(base + decalage(i))).collect()
}

/// Avance le scheduler à chacune des échéances attendues et relève ce que
/// `Scheduler::next_cycle()` annonce **après** consommation de l'événement :
/// la suite des prochaines échéances DMA. Aucun `.unwrap()` : une absence
/// d'événement est observable (`None`) et fait échouer le contrat.
fn releve_echeances(map: &mut MemoryMap, echeances: &[u64]) -> Vec<Option<u64>> {
    let mut releve = Vec::with_capacity(echeances.len());
    for &at in echeances {
        let now = map.scheduler().now();
        if at > now {
            map.tick(at - now);
        }
        releve.push(map.scheduler().next_cycle());
    }
    releve
}

// ============================================================================
// T1 — front d'enable : transfert DATÉ à t_enable + 3
// ============================================================================

#[test]
fn t1_le_front_d_enable_date_le_transfert_a_t_plus_trois() {
    let mut map = MemoryMap::new();
    map.write32(0x0300_0000, 0xCAFE_BABE);
    map.write32(DMA1_SAD, 0x0300_0000);
    map.write32(DMA1_DAD, 0x0300_0400);
    map.write16(DMA1_CNT_L, 1);

    let t_enable = map.scheduler().now();
    map.write16(DMA1_CNT_H, ENABLE | WORD32);

    // mGBA `GBADMAWriteCNT_HI` L139 : `when = now + 3` — l'événement est
    // dans le scheduler, pas un effet immédiat de l'écriture.
    assert_eq!(
        map.scheduler().next_cycle(),
        Some(t_enable + 3),
        "T1 : le DMA NOW est daté à t_enable+3 (pré-billing du setup)"
    );
    assert_eq!(
        map.read32(0x0300_0400),
        0,
        "T1 : à t_enable, aucune donnée n'est encore copiée"
    );

    map.tick(2); // t_enable + 2 : toujours rien.
    assert_eq!(
        map.read32(0x0300_0400),
        0,
        "T1 : à +2, le transfert n'a pas encore eu lieu"
    );

    map.tick(1); // t_enable + 3 : le mot est servi.
    assert_eq!(
        map.read32(0x0300_0400),
        0xCAFE_BABE,
        "T1 : à +3, le mot est copié"
    );
    assert_eq!(
        map.scheduler().now(),
        t_enable + 3,
        "T1 : l'horloge n'a avancé que des cycles explicitement tickés"
    );
}

// ============================================================================
// T2 — coût par mot : 1er N, suivants S (WAITCNT explicite)
// ============================================================================

#[test]
fn t2_premier_mot_nonseq_et_mots_suivants_seq_avec_waitcnt_explicite() {
    // WAITCNT = 0x0014 : WS0 N = 3 (bits 2-3 = 01), S = 1 (bit 4).
    // Tables mGBA : IWRAM N/S32 = 0 ; EWRAM 5/5 ; ROM0 N32 = 3+1+1 = 5,
    // S32 = 2×1+1 = 3 (identiques aux attentes de `mem_waitstates.rs`).
    const WS0_NS: u16 = 0x0014;

    // (a) IWRAM → IWRAM, 1 mot : 1er = 2+0+0 = 2 → mot à 3+2 = 5 ;
    //     pénalité finale +2 (src < ROM0) → échéance terminale 7.
    let mut a = carte(WS0_NS);
    a.write32(0x0300_0000, 0x1111_1111);
    a.write32(DMA1_SAD, 0x0300_0000);
    a.write32(DMA1_DAD, 0x0300_0500);
    a.write16(DMA1_CNT_L, 1);
    a.write16(DMA1_CNT_H, ENABLE | WORD32);
    let un_mot = releve_echeances(&mut a, &[3, 7]);
    assert_eq!(
        un_mot,
        vec![Some(7), None],
        "T2(a) : 1 mot interne = 2 cycles, échéance finale 3+2+2 = 7"
    );

    // (b) IWRAM → IWRAM, 4 mots : setup 3 + 1er mot 2 + 2×2 = 9 pour le
    //     dernier mot servi, puis coût du mot 2 + pénalité 2 → échéance
    //     finale 13 (modèle de l'en-tête, identique à T2(a)/T3(a)/T6).
    //     Le service du dernier mot programme directement la finalisation :
    //     il n'y a pas d'événement intermédiaire à 11.
    let mut b = carte(WS0_NS);
    for (i, mot) in [0x1111_1111_u32, 0x2222_2222, 0x3333_3333, 0x4444_4444]
        .iter()
        .enumerate()
    {
        b.write32(0x0300_0010 + decalage(i), *mot);
    }
    b.write32(DMA3_SAD, 0x0300_0010);
    b.write32(DMA3_DAD, 0x0300_0520);
    b.write16(DMA3_CNT_L, 4);
    b.write16(DMA3_CNT_H, ENABLE | WORD32);
    let quatre_mots = releve_echeances(&mut b, &[3, 5, 7, 9, 11]);
    assert_eq!(
        quatre_mots,
        vec![Some(5), Some(7), Some(9), Some(13), Some(13)],
        "T2(b) : 4 mots internes = services à 3,5,7,9 puis échéance finale 13"
    );
    // 11 n'est pas une échéance : la finalisation est programmée dès le
    // service du 4ᵉ mot (9 + 2 + 2 = 13), elle reste donc annoncée à 11.
    let finale = releve_echeances(&mut b, &[13]);
    assert_eq!(
        finale,
        vec![None],
        "T2(b) : l'événement final est consommé à 13"
    );

    // Contrôle négatif : 1 mot ≠ 4 mots — l'écart entre les échéances
    // terminales mesure exactement 3 mots × 2 cycles.
    assert_eq!(
        quatre_mots[3].unwrap_or(0) - un_mot[0].unwrap_or(0),
        6,
        "T2 contrôle négatif : 13 − 7 = 6 cycles pour 3 mots de plus"
    );
    assert_eq!(
        mots(&mut b, 0x0300_0520, 4),
        [0x1111_1111, 0x2222_2222, 0x3333_3333, 0x4444_4444],
        "T2(b) : les quatre mots sont bien transférés aux échéances attendues"
    );

    // (c) ROM → IWRAM, 4 mots : 1er = 2+5+0 = 7, suivants = 2+3+0 = 5.
    //     C'est la différence N32(5) vs S32(3) qui prouve le basculement
    //     nonseq → seq (un plateau à 7 serait un coût constant). Services
    //     à 3,10,15,20 puis échéance finale 20+5+2 = 27 : le service du
    //     4ᵉ mot programme directement la finalisation (pas d'événement à 25).
    let mut c = carte(WS0_NS);
    let image: Vec<u8> = [0xA0A0_A0A0_u32, 0xB0B0_B0B0, 0xC0C0_C0C0, 0xD0D0_D0D0]
        .iter()
        .flat_map(|mot| mot.to_le_bytes())
        .collect();
    c.load_rom(&image);
    c.write32(DMA3_SAD, 0x0800_0000);
    c.write32(DMA3_DAD, 0x0300_0540);
    c.write16(DMA3_CNT_L, 4);
    c.write16(DMA3_CNT_H, ENABLE | WORD32);
    let rom_iwram = releve_echeances(&mut c, &[3, 10, 15, 20, 25]);
    assert_eq!(
        rom_iwram,
        vec![Some(10), Some(15), Some(20), Some(27), Some(27)],
        "T2(c) : ROM→IWRAM — 1er mot 7, suivants 5 (N32=5, S32=3), finale 27"
    );
    let finale_c = releve_echeances(&mut c, &[27]);
    assert_eq!(
        finale_c,
        vec![None],
        "T2(c) : l'événement final ROM→IWRAM est consommé à 27"
    );

    // (d) EWRAM → IWRAM, 1 mot : 1er = 2+5+0 = 7 → mot à 10, finale 12.
    //     Contrôle de région : même WAITCNT, mais N32(EWRAM)=5 vs 0 (IWRAM).
    let mut d = carte(WS0_NS);
    d.write32(0x0200_0000, 0xFEED_FACE);
    d.write32(DMA1_SAD, 0x0200_0000);
    d.write32(DMA1_DAD, 0x0300_0560);
    d.write16(DMA1_CNT_L, 1);
    d.write16(DMA1_CNT_H, ENABLE | WORD32);
    // `Scheduler::pop_due()` ne consomme que `at <= now` : à 10
    // l'échéance 12 est encore annoncée (`[Some(12), Some(12)]`) ; il faut
    // ticker jusqu'à 12 pour consommer l'événement et observer `None`.
    let ewram_iwram = releve_echeances(&mut d, &[3, 12]);
    assert_eq!(
        ewram_iwram,
        vec![Some(12), None],
        "T2(d) : EWRAM→IWRAM — 1er mot 7 (2+5+0), finale 12"
    );
}

// ============================================================================
// T3 — pénalité finale +2 si une extrémité est < ROM0
// ============================================================================

#[test]
fn t3_penalite_finale_de_deux_cycles_si_source_ou_destination_sous_rom0() {
    // (a) IWRAM → IWRAM, 1 mot : mot servi à 3+2 = 5, `when += 2` → 7.
    //     L'enable one-shot ne doit être effacé qu'à l'échéance 7.
    let mut interne = MemoryMap::new();
    interne.write32(0x0300_0000, 0x1357_2468);
    interne.write32(DMA1_SAD, 0x0300_0000);
    interne.write32(DMA1_DAD, 0x0300_0600);
    interne.write16(DMA1_CNT_L, 1);
    interne.write16(DMA1_CNT_H, ENABLE | WORD32);

    interne.tick(6); // juste avant l'échéance 7
    assert_eq!(
        interne.read16(DMA1_CNT_H) & ENABLE,
        ENABLE,
        "T3(a) : +2 pénalité — à 6, l'enable est encore posé (fin attendue 7)"
    );
    assert_eq!(
        interne.read32(0x0300_0600),
        0x1357_2468,
        "T3(a) : le mot est servi dès 5 (avant la pénalité finale)"
    );
    interne.tick(1); // 7 : échéance finale
    assert_eq!(
        interne.read16(DMA1_CNT_H) & ENABLE,
        0,
        "T3(a) : à 7 (5+2), la DMA one-shot s'efface"
    );

    // (b) ROM → ROM, 1 mot, WAITCNT = 0x0014 : 1er = 2+5+5 = 12 → mot
    //     servi à 15 ; source et destination >= ROM0 → **aucun** +2,
    //     l'échéance finale est donc 15, pas 17.
    let mut rom_rom = carte(0x0014);
    let image: Vec<u8> = 0xDEAD_BEEF_u32.to_le_bytes().to_vec();
    rom_rom.load_rom(&image);
    // DMA3 uniquement : SAD/DAD sont masqués à 28 bits sur ce canal
    // (GBATEK). DMA0-2 ont un DAD 27 bits : une destination ROM y serait
    // tronquée en BIOS et la pénalité s'appliquerait à tort.
    rom_rom.write32(DMA3_SAD, 0x0800_0000);
    rom_rom.write32(DMA3_DAD, 0x0800_0100); // ROM : write '-' — chrono seul
    rom_rom.write16(DMA3_CNT_L, 1);
    rom_rom.write16(DMA3_CNT_H, ENABLE | WORD32);

    rom_rom.tick(14); // juste avant 15
    assert_eq!(
        rom_rom.read16(DMA3_CNT_H) & ENABLE,
        ENABLE,
        "T3(b) : pas de pénalité ROM→ROM — à 14 l'enable est encore posé"
    );
    rom_rom.tick(1); // 15
    assert_eq!(
        rom_rom.read16(DMA3_CNT_H) & ENABLE,
        0,
        "T3(b) : échéance finale 15 = 3+12 (un +2 naïf aurait donné 17)"
    );
}

// ============================================================================
// T4 — CNT_L figé au front d'enable (lecture write-only = 0)
// ============================================================================

#[test]
fn t4_cout_l_est_latche_au_front_d_enable_et_non_relu_a_chaque_mot() {
    let quatre = [0x1111_1111_u32, 0x2222_2222, 0x3333_3333, 0x4444_4444];

    // (a) DMA VBlank armé à t=0 avec CNT_L = 1 ; CNT_L est réécrit à 4
    //     AVANT le déclenchement. mGBA `GBADMAReload` a mémorisé 1 au front
    //     d'enable : un seul mot doit être transféré à 197123 = VBlank+3.
    let mut differe = MemoryMap::new();
    for (i, mot) in quatre.iter().enumerate() {
        differe.write32(0x0300_0010 + decalage(i), *mot);
    }
    differe.write32(DMA1_SAD, 0x0300_0010);
    differe.write32(DMA1_DAD, 0x0300_0700);
    differe.write16(DMA1_CNT_L, 1);
    differe.write16(DMA1_CNT_H, ENABLE | WORD32 | TIMING_VBLANK);

    // Garde-fou GBATEK : CNT_L est write-only (déjà vert sur cette branche).
    assert_eq!(differe.read16(DMA1_CNT_L), 0, "CNT_L se lit 0 (write-only)");
    // Réécriture après le front : sans latch, un transfert VBlank relirait 4.
    differe.write16(DMA1_CNT_L, 4);

    differe.tick(cycle_vblank()); // 197120 : VBlank, DMA daté à +3
    assert_eq!(
        mots(&mut differe, 0x0300_0700, 4),
        [0, 0, 0, 0],
        "T4(a) : au VBlank le transfert est seulement DATÉ (T1) — rien de copié"
    );
    differe.tick(3); // 197123 : échéance `now + 3 + cycles`
    assert_eq!(
        mots(&mut differe, 0x0300_0700, 4),
        [0x1111_1111, 0, 0, 0],
        "T4(a) : le compteur figé à 1 au front d'enable donne UN seul mot — \
         les 3 mots réécrits dans CNT_L sont ignorés"
    );

    // (b) DMA NOW : CNT_L = 1 au front, réécrit à 4 dans la fenêtre de
    //     setup de 3 cycles. Le gel du compteur doit l'emporter là aussi.
    let mut immediat = MemoryMap::new();
    for (i, mot) in quatre.iter().enumerate() {
        immediat.write32(0x0300_0020 + decalage(i), *mot);
    }
    immediat.write32(DMA3_SAD, 0x0300_0020);
    immediat.write32(DMA3_DAD, 0x0300_0720);
    immediat.write16(DMA3_CNT_L, 1);
    immediat.write16(DMA3_CNT_H, ENABLE | WORD32);
    immediat.write16(DMA3_CNT_L, 4); // avant t_enable+3
    // Assez loin pour couvrir même le scénario erroné d'un relatch à 4 mots
    // (12 = 3 setup + 4×2 mots + 2 pénalité) ; le compteur figé à 1 finit à 7.
    immediat.tick(12);

    assert_eq!(
        mots(&mut immediat, 0x0300_0720, 4),
        [0x1111_1111, 0, 0, 0],
        "T4(b) : CNT_L relu à l'échéance copierait 4 mots — le latch en veut 1"
    );
}

// ============================================================================
// T5 — open-bus post-DMA : lecture « bad » = latch (pas le pré-fetch)
// ============================================================================

/// `STRH r1, [r2]` puis `LDR r3, [r0]` : à l'`LDR`, `PC − dmaPC == 4` en ARM,
/// condition exacte de `GBALoadBad` (`memory.c` L447). Le mot à `0x0C` est
/// le pré-fetch ARM de l'`LDR` en `0x04` (`[$+8]`) : c'est la sentinelle que
/// la lecture inutilisée rendrait sans DMA — le contrat exige qu'elle soit
/// remplacée par le latch.
const STRH_ENABLE: u32 = 0xE1C2_10B0; // strh r1, [r2]
const LDR_R3: u32 = 0xE590_3000; // ldr r3, [r0]
const SENTINELLE_PREFETCH: u32 = 0x5A5A_5A5A;

/// Exécute les deux instructions avec un DMA pré-configuré sur la carte et
/// renvoie `r3` (résultat de la lecture « bad » en `01000000h`).
fn lecture_bad_apres_dma(valeur_source: u32, largeur_32: bool, count: u16) -> u32 {
    // 0x00 STRH (déclenche la DMA), 0x04 LDR, 0x08 mot quelconque,
    // 0x0C sentinelle = pré-fetch ARM du LDR ([$+8]).
    let programme = [STRH_ENABLE, LDR_R3, 0, SENTINELLE_PREFETCH];
    let mut rom = vec![0_u8; GBA_HEADER_SIZE + programme.len() * 4];
    for (index, word) in programme.iter().enumerate() {
        rom[index * 4..index * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }

    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.bus_mut().write32(0x0300_0000, valeur_source);
    cpu.bus_mut().write32(DMA1_SAD, 0x0300_0000);
    cpu.bus_mut().write32(DMA1_DAD, 0x0300_0800);
    cpu.bus_mut().write16(DMA1_CNT_L, count);
    cpu.registers_mut().set(0, 0x0100_0000); // adresse inutilisée
    cpu.registers_mut()
        .set(1, u32::from(ENABLE | if largeur_32 { WORD32 } else { 0 }));
    cpu.registers_mut().set(2, DMA1_CNT_H);

    cpu.step_instruction(); // STRH : front d'enable, DMA daté à +3
    cpu.step_instruction(); // LDR : lecture « bad »
    cpu.registers().get(3).unwrap_or(0)
}

#[test]
fn t5_lecture_bad_apres_dma_rend_le_latch_pas_le_prefetch() {
    // Contrôle négatif (déjà vert) : sans DMA, la lecture inutilisée rend le
    // pré-fetch assemblé (`cpu_open_bus.rs`). La sentinelle est à `[$+8]`.
    let mut rom = vec![0_u8; GBA_HEADER_SIZE + 12];
    rom[0..4].copy_from_slice(&LDR_R3.to_le_bytes());
    rom[8..12].copy_from_slice(&SENTINELLE_PREFETCH.to_le_bytes());
    let mut sans_dma = Cpu::new(MemoryMap::new());
    assert_eq!(sans_dma.load_rom(&rom), Ok(()));
    sans_dma.registers_mut().set(0, 0x0100_0000);
    sans_dma.step_instruction();
    assert_eq!(
        sans_dma.registers().get(3),
        Some(SENTINELLE_PREFETCH),
        "garde-fou : hors DMA, la lecture inutilisée rend le pré-fetch"
    );

    // 16 bits : mGBA duplique le demi-mot dans le latch 32 bits —
    // `gba->bus = (latch & FFFF) | (latch << 16)` → 0xBABEBABE.
    assert_eq!(
        lecture_bad_apres_dma(0x1234_BABE, false, 1),
        0xBABE_BABE,
        "T5 : lecture bad après DMA16 = latch dupliqué, pas la sentinelle 0x5A5A5A5A"
    );

    // 32 bits : le latch contient le dernier mot lu (mGBA L295 `gba->bus =
    // info->latch`) — la lecture bad doit rendre 0xCAFEBABE.
    assert_eq!(
        lecture_bad_apres_dma(0xCAFE_BABE, true, 1),
        0xCAFE_BABE,
        "T5 : lecture bad après DMA32 = dernier mot du latch"
    );
}

// ============================================================================
// T6 — IRQ de fin datée à l'échéance (cyclesLate), pas à la fin du chunk
// ============================================================================

#[test]
fn t6_irq_de_fin_est_due_a_lecheance_du_transfert_plus_sept() {
    let mut map = MemoryMap::new();
    map.write16(IE, IE_DMA1);
    map.write32(IME, 1);
    map.write32(0x0300_0000, 0xDEAD_BEEF);
    map.write32(DMA1_SAD, 0x0300_0000);
    map.write32(DMA1_DAD, 0x0300_0900);
    map.write16(DMA1_CNT_L, 1);
    map.write16(DMA1_CNT_H, ENABLE | WORD32 | IRQ);

    // IWRAM→IWRAM 1 mot : mot à 3+2 = 5, +2 pénalité → fin à 7,
    // échéance IRQ = 7+7 = 14. À t=0, `IF9` n'est pas encore posé.
    assert_eq!(
        map.read16(IF) & IE_DMA1,
        0,
        "T6 : IF9 ne doit pas être posé au front d'enable (fin de transfert à 7)"
    );
    assert_eq!(u8::from(map.irq_pending()), 0, "T6 : aucune ligne à t=0");

    // Un chunk de 10 cycles dépasse l'échéance 7 de 3 cycles (cyclesLate) :
    // l'IRQ reste datée à 14, certainement pas à 10+7 = 17 ni à 0+7 = 7.
    map.tick(10);
    assert_eq!(map.scheduler().now(), 10, "T6 : chunk jusqu'à 10");
    assert_eq!(
        map.read16(IF) & IE_DMA1,
        IE_DMA1,
        "T6 : IF9 posé à la fin du transfert (7), pas à la fin du chunk"
    );
    assert_eq!(
        u8::from(map.irq_pending()),
        1,
        "T6 : ligne haute dès la fin du transfert (latch immédiat)"
    );
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        0,
        "T6 : dispatch non dû à 10 — échéance 14 (pas fin de chunk + 7 = 17)"
    );

    map.tick(3); // 13
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        0,
        "T6 : toujours pas dû à 13 (= 7+7−1)"
    );
    map.tick(1); // 14
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        1,
        "T6 : dû à 14 — l'échéance suit le transfert daté, cyclesLate inclus"
    );
}
