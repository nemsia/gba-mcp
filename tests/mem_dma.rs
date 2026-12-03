//! Tests d'acceptation des **4 canaux DMA** (ticket S2-05).
//!
//! Périmètre `@qa-reviewer`. Registres SAD/DAD/CNT_L/CNT_H, transferts
//! immédiats 16/32 bits, ajustements source/destination, déclencheurs
//! VBlank/HBlank (one-shot et repeat), IRQ de fin de transfert (IF bits 8..11).

use gba_core::{Bus, CYCLES_PER_HBLANK, CYCLES_PER_SCANLINE, VISIBLE_SCANLINES};
use gba_mem::MemoryMap;

// DMA0 : SAD/DAD/CNT_L/CNT_H
const DMA0_SAD: u32 = 0x0400_00B0;
const DMA0_DAD: u32 = 0x0400_00B4;
const DMA0_CNT_L: u32 = 0x0400_00B8;
const DMA0_CNT_H: u32 = 0x0400_00BA;
// DMA1
const DMA1_SAD: u32 = 0x0400_00BC;
const DMA1_DAD: u32 = 0x0400_00C0;
const DMA1_CNT_L: u32 = 0x0400_00C4;
const DMA1_CNT_H: u32 = 0x0400_00C6;
// DMA3
const DMA3_SAD: u32 = 0x0400_00D4;
const DMA3_DAD: u32 = 0x0400_00D8;
const DMA3_CNT_L: u32 = 0x0400_00DC;
const DMA3_CNT_H: u32 = 0x0400_00DE;

const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;

// Carte CNT_H GBATEK (revue S2-10) : enable 15, IRQ 14, timing 12-13,
// type 32 bits 10, repeat 9, source 7-8, destination 5-6.
const ENABLE: u16 = 0x8000;
const WORD32: u16 = 0x0400;
const TIMING_VBLANK: u16 = 0x1000;
const TIMING_HBLANK: u16 = 0x2000;
const REPEAT: u16 = 0x0200;
const IRQ: u16 = 0x4000;
const DEST_FIXED: u16 = 0x0040; // bits 5-6 = 2
const SRC_DEC: u16 = 0x0080; // bits 7-8 = 1

fn cycle_vblank() -> u64 {
    u64::from(VISIBLE_SCANLINES) * CYCLES_PER_SCANLINE
}

/// Coût d'un mot DMA (oracle mGBA `src/gba/dma.c`, `GBADMAService` L259+) :
/// 2 cycles internes + waitstates source et destination. Avec `WAITCNT = 0`,
/// EWRAM vaut 2 (16 bits) / 5 (32 bits) et IWRAM 0 ; les tables N et S
/// coïncident ici — aucune discrimination empirique par largeur ou région.
fn cout_mot(ewram_source: bool, word32: bool) -> u64 {
    let attente = if ewram_source {
        if word32 { 5 } else { 2 }
    } else {
        0 // BIOS/IWRAM/IO/palette/VRAM/OAM (GBATEK)
    };
    2 + attente
}

/// Échéance **finale** d'un DMA immédiat : premier service à `t_enable + 3`
/// (`GBADMAWriteCNT_HI` L139), `unités` mots servis consécutivement, puis
/// coût du dernier mot et pénalité `+2` (`_dmaEvent` L347-349 : ici source
/// et destination sont toujours sous ROM0). Tick jusqu'à cette échéance
/// avant d'observer : valeurs, `IF8..11` et effacement de l'enable sont
/// également visibles sur l'implémentation synchrone d'origine.
fn cycle_fin_dma(unités: u32, ewram_source: bool, word32: bool) -> u64 {
    let cout = cout_mot(ewram_source, word32);
    3 + u64::from(unités).saturating_sub(1) * cout + cout + 2
}

/// Avance de `cycles` depuis l'instant courant en consommant **une échéance
/// du scheduler à la fois** : le service DMA est daté mot par mot, le
/// harnais ne doit donc pas observer à vue un chunk qui enjambe plusieurs
/// échéances. Sur la base synchrone (aucune échéance DMA) c'est un simple
/// `tick(cycles)`.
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

#[test]
fn transfert_immediat_16_bits() {
    let mut map = MemoryMap::new();
    map.write32(0x0200_0000, 0x1111_2222);
    map.write32(0x0200_0004, 0x3333_4444);

    map.write32(DMA3_SAD, 0x0200_0000);
    map.write32(DMA3_DAD, 0x0300_0010);
    map.write16(DMA3_CNT_L, 4); // 4 demi-mots
    map.write16(DMA3_CNT_H, ENABLE); // immédiat, 16 bits
    // 4 × (2 + EWRAM16 2) = 16 cycles de mots + 3 de setup + 2 de pénalité.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(4, true, false));

    assert_eq!(map.read32(0x0300_0010), 0x1111_2222, "copié (était 0)");
    assert_eq!(map.read32(0x0300_0014), 0x3333_4444);
    assert_eq!(map.read32(0x0200_0000), 0x1111_2222, "source intacte");
}

#[test]
fn transfert_immediat_32_bits() {
    let mut map = MemoryMap::new();
    map.write32(0x0200_0000, 0xDEAD_BEEF);

    map.write32(DMA3_SAD, 0x0200_0000);
    map.write32(DMA3_DAD, 0x0300_0020);
    map.write16(DMA3_CNT_L, 1);
    map.write16(DMA3_CNT_H, ENABLE | WORD32);
    // 1 mot EWRAM32 : 3 + (2 + 5) + 2 = 12.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(1, true, true));

    assert_eq!(map.read32(0x0300_0020), 0xDEAD_BEEF);
}

#[test]
fn count_zero_signifie_16384_transferts() {
    // GBATEK : DMA0-2 (CNT_L sur 14 bits) — zéro = 16384 unités. DMA3
    // (16 bits) vaut 65536 : voir `dma3_count_zero_faite_65536_unites`.
    let mut map = MemoryMap::new();
    map.write32(0x0200_0000, 0xAABB_CCDD);
    map.write32(0x0200_7FFC, 0x0102_0304); // dernière paire de demi-mots

    map.write32(DMA1_SAD, 0x0200_0000);
    map.write32(DMA1_DAD, 0x0300_0000);
    map.write16(DMA1_CNT_L, 0); // 0 -> 16384 demi-mots = 32 Ko
    map.write16(DMA1_CNT_H, ENABLE);
    // 16384 mots : 3 + 16383×4 + 4 + 2 = 65541.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(16_384, true, false));

    assert_eq!(map.read32(0x0300_0000), 0xAABB_CCDD, "début copié");
    assert_eq!(map.read32(0x0300_7FFC), 0x0102_0304, "fin copiée (32 Ko)");
}

#[test]
fn ajustements_source_decrement_et_destination_fixe() {
    let mut map = MemoryMap::new();
    map.write32(0x0200_000C, 0xBBBB_0002);
    map.write32(0x0200_0010, 0xAAAA_0001);

    map.write32(DMA0_SAD, 0x0200_0010);
    map.write32(DMA0_DAD, 0x0300_0020);
    map.write16(DMA0_CNT_L, 2);
    map.write16(DMA0_CNT_H, ENABLE | WORD32 | DEST_FIXED | SRC_DEC);
    // 2 mots EWRAM32 : 3 + (2 + 5) + (2 + 5) + 2 = 19.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(2, true, true));

    // Source décroissante : lit 0x0200_0010 puis 0x0200_000C ; destination
    // fixe : les deux écritures vont au même endroit -> la dernière gagne.
    assert_eq!(map.read32(0x0300_0020), 0xBBBB_0002, "destination fixe");
}

#[test]
fn declencheur_vblank_one_shot() {
    let mut map = MemoryMap::new();
    map.write32(0x0200_0000, 0xCAFE_0001);
    map.write32(DMA1_SAD, 0x0200_0000);
    map.write32(DMA1_DAD, 0x0300_0030);
    map.write16(DMA1_CNT_L, 1);
    map.write16(DMA1_CNT_H, ENABLE | WORD32 | TIMING_VBLANK); // sans REPEAT

    assert_eq!(map.read32(0x0300_0030), 0, "pas encore déclenché");
    map.tick(cycle_vblank());
    // Le service est daté au déclencheur +3, l'échéance finale est
    // déclencheur + 3 + (2 + 5) + 2 = +12 (mot EWRAM32 + pénalité).
    // 1 mot EWRAM32 : +3 setup, +7 mot, +2 pénalité = 12 après le VBlank.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(1, true, true));

    assert_eq!(map.read32(0x0300_0030), 0xCAFE_0001, "transféré au VBlank");
    assert_eq!(
        map.read16(DMA1_CNT_H) & ENABLE,
        0,
        "one-shot : enable effacé après le transfert (GBATEK)"
    );
}

#[test]
fn declencheur_vblank_avec_repeat() {
    let mut map = MemoryMap::new();
    map.write32(0x0200_0000, 0xFEED_0001);
    map.write32(DMA1_SAD, 0x0200_0000);
    map.write32(DMA1_DAD, 0x0300_0040);
    map.write16(DMA1_CNT_L, 1);
    map.write16(DMA1_CNT_H, ENABLE | WORD32 | TIMING_VBLANK | REPEAT);

    map.tick(cycle_vblank());
    // 1 mot EWRAM32 : +3 setup, +7 mot, +2 pénalité = 12 après le VBlank.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(1, true, true)); // mot servi à +3, fin à +12
    assert_eq!(map.read32(0x0300_0040), 0xFEED_0001);
    assert_ne!(
        map.read16(DMA1_CNT_H) & ENABLE,
        0,
        "repeat : l'enable reste posé"
    );
}

#[test]
fn declencheur_hblank() {
    let mut map = MemoryMap::new();
    map.write32(0x0200_0000, 0x600D_0001);
    map.write32(DMA1_SAD, 0x0200_0000);
    map.write32(DMA1_DAD, 0x0300_0050);
    map.write16(DMA1_CNT_L, 1);
    map.write16(DMA1_CNT_H, ENABLE | WORD32 | TIMING_HBLANK);

    map.tick(CYCLES_PER_SCANLINE - CYCLES_PER_HBLANK - 1);
    assert_eq!(map.read32(0x0300_0050), 0, "pas avant le HBlank");
    map.tick(1);
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(1, true, true)); // +3 setup, +7 mot, +2 pénalité
    assert_eq!(map.read32(0x0300_0050), 0x600D_0001, "transféré au HBlank");
}

#[test]
fn irq_de_fin_de_transfert_pose_if_bit8() {
    let mut map = MemoryMap::new();
    map.write32(0x0200_0000, 0x0BAD_F00D);
    map.write32(DMA0_SAD, 0x0200_0000);
    map.write32(DMA0_DAD, 0x0300_0060);
    map.write16(DMA0_CNT_L, 1);
    map.write16(IE, 0x0100); // IE8 : DMA0 = IF bit 8 (DMA3 = bit 11)
    map.write32(IME, 1);
    map.write16(DMA0_CNT_H, ENABLE | WORD32 | IRQ);
    // L'IRQ de fin est levée à l'échéance finale du transfert (1 mot
    // EWRAM32 : 3 + 7 + 2 = 12), pas à l'écriture de CNT_H.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(1, true, true));

    assert_eq!(map.read16(IF) & 0x0100, 0x0100, "IF8 posé");
    assert!(map.irq_pending());
}

#[test]
fn un_canal_desactive_ne_transfere_rien() {
    let mut map = MemoryMap::new();
    map.write32(0x0200_0000, 0x1234_5678);
    map.write32(DMA3_SAD, 0x0200_0000);
    map.write32(DMA3_DAD, 0x0300_0070);
    map.write16(DMA3_CNT_L, 4);

    map.tick(cycle_vblank());
    assert_eq!(map.read32(0x0300_0070), 0, "CNT_H = 0 : désactivé");
}

// ============================================================================
// Revue GBATEK (ticket S2-10) : carte CNT_H, alignement, masquage SAD/DAD,
// traces de bus sur les sources BIOS/inutilisées.
// ============================================================================

/// Charge un motif EWRAM→IWRAM pour « amorcer » les traces de bus DMA.
fn amorcer_les_traces(map: &mut MemoryMap) {
    map.write32(0x0200_0000, 0xFEED_FACE);
    map.write32(DMA1_SAD, 0x0200_0000);
    map.write32(DMA1_DAD, 0x0300_07F0);
    map.write16(DMA1_CNT_L, 1);
    map.write16(DMA1_CNT_H, ENABLE | WORD32);
    // Le latch de traces n'est alimenté qu'au service daté (3 + 7 + 2).
    tick_jusqu_a_echeance(map, cycle_fin_dma(1, true, true));
}

#[test]
fn dma_aligne_source_et_destination_sur_l_unite() {
    // GBATEK : le matériel n'utilise que les bits de poids faible restants —
    // la DMA16 ignore le bit 0, la DMA32 les bits 0-2 (suite.gba : les
    // entrées « (unaligned) » attendent la valeur ALIGNÉE, 0x0000FACE).
    let mut map = MemoryMap::new();
    map.write32(0x0200_0000, 0x1234_5678);

    // DMA32 : source et destination impaires → alignées vers le bas.
    map.write32(DMA3_SAD, 0x0200_0001);
    map.write32(DMA3_DAD, 0x0300_0013);
    map.write16(DMA3_CNT_L, 1);
    map.write16(DMA3_CNT_H, ENABLE | WORD32);
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(1, true, true)); // fin du transfert DMA32
    assert_eq!(
        map.read32(0x0300_0010),
        0x1234_5678,
        "DMA32 : SAD/DAD alignés sur 4"
    );

    // DMA16 : source impaire → alignée sur 2.
    // Le tick précédent a effacé l'enable one-shot : la nouvelle écriture
    // de CNT_H est bien un front 0→1.
    map.write32(DMA3_SAD, 0x0200_0001);
    map.write32(DMA3_DAD, 0x0300_0021);
    map.write16(DMA3_CNT_L, 1);
    map.write16(DMA3_CNT_H, ENABLE);
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(1, true, false)); // 3 + (2 + 2) + 2 = 9
    assert_eq!(map.read16(0x0300_0020), 0x5678, "DMA16 : SAD aligné sur 2");
}

#[test]
fn dma_masque_sad_dad_par_canal() {
    // GBATEK : DMA0SAD/DAD n'adressent que la mémoire interne (27 bits,
    // max 07FFFFFFh) ; DMA1-3 SAD et DMA3 DAD : 28 bits (0FFFFFFFh).
    // Une source ROM (08xxxxxxh) écrite dans DMA0SAD déborde donc dans la
    // zone BIOS inutilisée → traces de bus ; DMA1 lit la ROM.
    let mut map = MemoryMap::new();
    amorcer_les_traces(&mut map);

    map.write32(DMA0_SAD, 0x0800_0010);
    map.write32(DMA0_DAD, 0x0300_0100);
    map.write16(DMA0_CNT_L, 1);
    map.write16(DMA0_CNT_H, ENABLE);
    // SAD masqué en BIOS (0x0000_0010) : 3 + (2 + 0) + 2 = 7.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(1, false, false));
    assert_eq!(
        map.read16(0x0300_0100),
        0xFACE,
        "DMA0 SAD masqué 27 bits → zone BIOS inutilisée → traces"
    );
}

#[test]
fn dma_source_bios_ou_inutilise_retourne_les_traces() {
    // GBATEK « Unpredictable Things » : les régions BIOS/inutilisées
    // rendent des « traces » de l'opération précédente ayant utilisé le
    // bus — pour une DMA, la valeur du dernier transfert (suite.gba
    // attend 0xFEEDFACE, issue du transfert de purge depuis r2).
    let mut map = MemoryMap::new();
    amorcer_les_traces(&mut map);

    // Source BIOS (00000100h).
    map.write32(DMA1_SAD, 0x0000_0100);
    map.write32(DMA1_DAD, 0x0300_0200);
    map.write16(DMA1_CNT_L, 1);
    map.write16(DMA1_CNT_H, ENABLE);
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(1, false, false)); // BIOS : 3 + 2 + 2 = 7
    assert_eq!(map.read16(0x0300_0200), 0xFACE, "source BIOS → traces");

    // Source inutilisée (01000000h).
    map.write32(DMA1_SAD, 0x0100_0000);
    map.write32(DMA1_DAD, 0x0300_0210);
    map.write16(DMA1_CNT_L, 1);
    map.write16(DMA1_CNT_H, ENABLE);
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(1, false, false)); // zone inutilisée : 7
    assert_eq!(
        map.read16(0x0300_0210),
        0xFACE,
        "source inutilisée → traces"
    );

    // Ré-amorce des traces par un vrai transfert 32 bits, puis lecture
    // 32 bits des traces sur une source BIOS.
    map.write32(DMA1_SAD, 0x0200_0000); // EWRAM réel
    map.write32(DMA1_DAD, 0x0300_0218);
    map.write16(DMA1_CNT_L, 1);
    map.write16(DMA1_CNT_H, ENABLE | WORD32);
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(1, true, true)); // EWRAM32 : 3 + 7 + 2 = 12
    assert_eq!(
        map.read32(0x0300_0218),
        0xFEED_FACE,
        "vrai transfert 32 bits"
    );

    map.write32(DMA1_SAD, 0x0000_0200); // source BIOS
    map.write32(DMA1_DAD, 0x0300_0220);
    map.write16(DMA1_CNT_L, 1);
    map.write16(DMA1_CNT_H, ENABLE | WORD32);
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(1, false, true)); // BIOS32 : 3 + 2 + 2 = 7
    assert_eq!(
        map.read32(0x0300_0220),
        0xFEED_FACE,
        "traces 32 bits = dernier transfert DMA"
    );
}

#[test]
fn dma3_count_zero_faite_65536_unites() {
    // GBATEK : DMAxCNT_L « 14 bit, 1..4000h » (DMA0-2) mais DMA3CNT_L
    // « 16 bit, 1..10000h » — zéro = longueur max : 16384 pour DMA0-2,
    // 65536 pour DMA3.
    let mut map = MemoryMap::new();
    map.write32(0x0203_FFFC, 0x1357_2468); // unité 65535 (32 bits)
    map.write32(0x0200_FFFC, 0xAAAA_5555); // unité 16383

    map.write32(DMA3_SAD, 0x0200_0000);
    map.write32(DMA3_DAD, 0x0300_0000);
    map.write16(DMA3_CNT_L, 0); // 0 -> 65536 mots
    map.write16(DMA3_CNT_H, ENABLE | WORD32);
    // 65536 mots EWRAM32 : 3 + 65535×7 + 7 + 2 = 458757.
    tick_jusqu_a_echeance(&mut map, cycle_fin_dma(65_536, true, true));

    assert_eq!(
        map.read32(0x0300_7FFC),
        0x1357_2468,
        "dernière unité = 65535 (65536 mots pour DMA3)"
    );
}
