//! Tests d'acceptation de **`DISPSTAT`/`VCOUNT` réels** (ticket S2-08).
//!
//! Périmètre `@qa-reviewer`. Les drapeaux VBlank/HBlank/VCount sont
//! synthétisés depuis l'horloge du `Scheduler` — c'est ce qui remplace le
//! hack « front alternant » de l'ADR-003 et qui **débloque l'exécution de
//! `suite.gba`** (la suite sonde ces registres, bilan S2-10).

use gba_core::{Bus, CYCLES_PER_HBLANK, CYCLES_PER_SCANLINE, VISIBLE_SCANLINES};
use gba_mem::MemoryMap;

const DISPSTAT: u32 = 0x0400_0004;
const VCOUNT: u32 = 0x0400_0006;
const VBLANK_FLAG: u16 = 0x0001;
const HBLANK_FLAG: u16 = 0x0002;
const VCOUNT_FLAG: u16 = 0x0004;

#[test]
fn vcount_refle_la_scanline_courante() {
    let mut map = MemoryMap::new();
    assert_eq!(map.read8(VCOUNT), 0);

    map.tick(5 * CYCLES_PER_SCANLINE);
    assert_eq!(map.read8(VCOUNT), 5);

    map.tick(95 * CYCLES_PER_SCANLINE);
    assert_eq!(map.read8(VCOUNT), 100);

    map.tick(127 * CYCLES_PER_SCANLINE);
    assert_eq!(map.read8(VCOUNT), 227, "dernière scanline");
}

#[test]
fn le_drapeau_vblank_suit_la_trame() {
    let mut map = MemoryMap::new();
    assert_eq!(map.read16(DISPSTAT) & VBLANK_FLAG, 0, "ligne 0");

    map.tick(u64::from(VISIBLE_SCANLINES) * CYCLES_PER_SCANLINE);
    assert_eq!(map.read16(DISPSTAT) & VBLANK_FLAG, VBLANK_FLAG, "en VBlank");

    // Fin de trame : retour à la ligne 0.
    let reste = (228 - 160) * CYCLES_PER_SCANLINE;
    map.tick(reste);
    assert_eq!(map.read16(DISPSTAT) & VBLANK_FLAG, 0, "trame suivante");
}

#[test]
fn le_drapeau_hblank_suit_la_fin_de_dessin() {
    let mut map = MemoryMap::new();
    let hblank = CYCLES_PER_SCANLINE - CYCLES_PER_HBLANK; // 960

    map.tick(hblank - 1);
    assert_eq!(map.read16(DISPSTAT) & HBLANK_FLAG, 0, "pendant le dessin");

    map.tick(1);
    assert_eq!(
        map.read16(DISPSTAT) & HBLANK_FLAG,
        HBLANK_FLAG,
        "HBlank atteint"
    );

    map.tick(CYCLES_PER_SCANLINE - hblank);
    assert_eq!(map.read16(DISPSTAT) & HBLANK_FLAG, 0, "ligne suivante");
}

#[test]
fn le_drapeau_vcount_suit_la_ligne_conservee() {
    let mut map = MemoryMap::new();
    // VCount = 5 (bits 8..15), sans IRQ.
    map.write16(DISPSTAT, 0x0500);

    map.tick(5 * CYCLES_PER_SCANLINE);
    assert_eq!(map.read16(DISPSTAT) & VCOUNT_FLAG, VCOUNT_FLAG, "ligne 5");

    map.tick(CYCLES_PER_SCANLINE);
    assert_eq!(map.read16(DISPSTAT) & VCOUNT_FLAG, 0, "ligne 6");
}

#[test]
fn les_bits_matériels_sont_ignores_en_ecriture() {
    let mut map = MemoryMap::new();
    map.write16(DISPSTAT, 0x00FF);

    // bits 0..2 : lecture seule — ici seul VCount est actif car le réglage
    // par défaut vaut 0 et nous sommes en ligne 0 (aucun bit n'est STOCKÉ).
    assert_eq!(
        map.read8(DISPSTAT) & 0b111,
        0b100,
        "VCount posé (réglage 0 = ligne 0), bits non stockés"
    );
    assert_eq!(
        map.read8(DISPSTAT) & 0b1111_1000,
        0xF8,
        "enregistrements conservés"
    );
    assert_eq!(map.read16(DISPSTAT) >> 8, 0, "VCount conservé");
}

#[test]
fn vcount_est_lecture_seule() {
    let mut map = MemoryMap::new();
    map.write8(VCOUNT, 99);
    assert_eq!(map.read8(VCOUNT), 0, "impossible d'écrire le scanline");
}

#[test]
fn irq_vcount_sous_enable() {
    let mut map = MemoryMap::new();
    map.write16(DISPSTAT, 0x0520); // VCount = 5 + enable IRQ (bit 5)
    map.write16(0x0400_0200, 0x0004); // IE2 : VCount
    map.write32(0x0400_0208, 1); // IME

    map.tick(5 * CYCLES_PER_SCANLINE);
    assert_eq!(map.read16(0x0400_0202) & 0x0004, 0x0004, "IF2 posé");
    assert!(map.irq_pending(), "ligne IRQ VCount");

    // Effacement puis absence de repose (la ligne a changé).
    map.write16(0x0400_0202, 0x0004);
    assert!(!map.irq_pending());
    map.tick(CYCLES_PER_SCANLINE);
    assert_eq!(
        map.read16(0x0400_0202) & 0x0004,
        0,
        "front unique par passage"
    );
}

#[test]
fn les_enregistrements_ne_sont_plus_corrompus_par_les_lectures() {
    // Régression du hack précédent (XOR bit0 en stockage) : les bits 3..5
    // survivent à autant de lectures qu'on veut.
    let mut map = MemoryMap::new();
    map.write8(DISPSTAT, 0x38); // enables VBlank + HBlank + VCount
    for _ in 0..10 {
        let _ = map.read16(DISPSTAT);
    }
    assert_eq!(map.read8(DISPSTAT) & 0x38, 0x38, "enables intacts");
}
