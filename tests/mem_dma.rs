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

const ENABLE: u16 = 0x8000;
const WORD32: u16 = 0x1000;
const TIMING_VBLANK: u16 = 0x2000;
const TIMING_HBLANK: u16 = 0x4000;
const REPEAT: u16 = 0x0020;
const IRQ: u16 = 0x0004;
const DEST_FIXED: u16 = 0x0200;
const SRC_DEC: u16 = 0x0040;

fn cycle_vblank() -> u64 {
    u64::from(VISIBLE_SCANLINES) * CYCLES_PER_SCANLINE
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

    assert_eq!(map.read32(0x0300_0020), 0xDEAD_BEEF);
}

#[test]
fn count_zero_signifie_16384_transferts() {
    let mut map = MemoryMap::new();
    map.write32(0x0200_0000, 0xAABB_CCDD);
    map.write32(0x0200_7FFC, 0x0102_0304); // dernière paire de demi-mots

    map.write32(DMA3_SAD, 0x0200_0000);
    map.write32(DMA3_DAD, 0x0300_0000);
    map.write16(DMA3_CNT_L, 0); // 0 -> 16384 demi-mots = 32 Ko
    map.write16(DMA3_CNT_H, ENABLE);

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
