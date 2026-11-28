//! Tests d'acceptation de la **carte mémoire** (ticket S2-02, ADR-004).
//!
//! Périmètre `@qa-reviewer`. Régions, miroirs matériels, fenêtres GamePak,
//! bus 8 bits du SRAM, BIOS en ROM et adresses non mappées.

use gba_core::Bus;
use gba_mem::MemoryMap;

fn une_carte() -> MemoryMap {
    MemoryMap::new()
}

#[test]
fn regions_independantes() {
    let mut map = une_carte();
    map.write32(0x0200_0000, 0xAAAA_0001); // EWRAM
    map.write32(0x0300_0000, 0xAAAA_0002); // IWRAM
    map.write32(0x0400_0000, 0xAAAA_0003); // I/O
    map.write32(0x0500_0000, 0xAAAA_0004); // Palette
    map.write32(0x0600_0000, 0xAAAA_0005); // VRAM
    map.write32(0x0700_0000, 0xAAAA_0006); // OAM
    map.write32(0x0E00_0000, 0xAAAA_0007); // SRAM

    assert_eq!(map.read32(0x0200_0000), 0xAAAA_0001);
    assert_eq!(map.read32(0x0300_0000), 0xAAAA_0002);
    assert_eq!(map.read32(0x0400_0000), 0xAAAA_0003);
    assert_eq!(map.read32(0x0500_0000), 0xAAAA_0004);
    assert_eq!(map.read32(0x0600_0000), 0xAAAA_0005);
    assert_eq!(map.read32(0x0700_0000), 0xAAAA_0006);
    assert_eq!(map.read32(0x0E00_0000) & 0xFF, 0x07, "SRAM bus 8 bits");
    // Aucune contamination croisée.
    assert_eq!(map.read32(0x0300_0004), 0);
    assert_eq!(map.read32(0x0600_0004), 0);
}

#[test]
fn ewram_miroit_toutes_les_256_ko() {
    let mut map = une_carte();
    map.write32(0x0200_0000, 0x1234_5678);
    assert_eq!(map.read32(0x0204_0000), 0x1234_5678, "miroir +256 Ko");
    map.write32(0x0204_0004, 0x0BAD_F00D);
    assert_eq!(
        map.read32(0x0200_0004),
        0x0BAD_F00D,
        "retour au premier bloc"
    );
}

#[test]
fn iwram_miroit_toutes_les_32_ko() {
    let mut map = une_carte();
    map.write32(0x0300_0010, 0x0C0F_FEE1);
    assert_eq!(map.read32(0x0300_8010), 0x0C0F_FEE1, "miroir +32 Ko");
}

#[test]
fn palette_oam_et_io_miroit_1_ko() {
    let mut map = une_carte();
    map.write16(0x0500_0000, 0x7FFF);
    map.write16(0x0700_0000, 0x1234);
    map.write16(0x0400_0000, 0x0403);

    assert_eq!(map.read16(0x0500_0400), 0x7FFF, "palette +1 Ko");
    assert_eq!(map.read16(0x0700_0400), 0x1234, "OAM +1 Ko");
    assert_eq!(map.read16(0x0400_0400), 0x0403, "I/O +1 Ko");
}

#[test]
fn bios_en_rom_les_ecritures_sont_ignorees() {
    let mut map = une_carte();
    map.write32(0x0000_0000, 0xDEAD_BEEF);
    assert_eq!(map.read32(0x0000_0000), 0, "BIOS en ROM : lecture seule");
    map.write32(0x0000_0010, 0xDEAD_BEEF);
    assert_eq!(map.read32(0x0000_0010), 0);
}

#[test]
fn vram_96k_avec_miroir_des_32k_superieures() {
    let mut map = une_carte();
    map.write32(0x0600_0000, 0x1111_2222);
    // 0x0601_8000 miroite 0x0600_0000 : MÊME cellule (règle S2-02,
    // confirmée sur les démos TONC au Sprint 3).
    assert_eq!(
        map.read32(0x0601_8000),
        0x1111_2222,
        "lecture via le miroir"
    );
    map.write32(0x0601_8000, 0x3333_4444);
    assert_eq!(
        map.read32(0x0600_0000),
        0x3333_4444,
        "écriture via le miroir"
    );
    // Dernière adresse utile : hors miroir, cellule indépendante.
    map.write32(0x0601_7FFC, 0x5555_6666);
    assert_eq!(map.read32(0x0601_7FFC), 0x5555_6666, "0x0601_7FFC utile");
    assert_eq!(map.read32(0x0600_7FFC), 0, "cellule distincte du miroir");
}

#[test]
fn rom_miroit_sur_les_fenetres_gamepak() {
    let mut map = une_carte();
    // Chargement octet par octet (comme Cpu::load_rom).
    for (index, byte) in [0x42u8, 0x00, 0xA0, 0xE3].iter().enumerate() {
        let offset = u32::try_from(index).unwrap_or(0);
        map.write8(0x0800_0000 + offset, *byte);
    }
    assert_eq!(map.read32(0x0800_0000), 0xE3A0_0042);
    assert_eq!(map.read32(0x0A00_0000), 0xE3A0_0042, "fenêtre 0x0A");
    assert_eq!(map.read32(0x0C00_0000), 0xE3A0_0042, "fenêtre 0x0C");
    assert_eq!(map.read8(0x0800_0004), 0, "ROM au-delà de l'image = 0");
}

#[test]
fn sram_bus_huit_bits() {
    let mut map = une_carte();
    map.write16(0x0E00_0000, 0x1234);
    // Lecture 16 bits : l'octet est dupliqué (bus 8 bits, GBATEK).
    assert_eq!(map.read16(0x0E00_0000), 0x3434);
    assert_eq!(map.read32(0x0E00_0000), 0x3434_3434);
    // Écriture 16 bits : seul l'octet de poids faible est stocké.
    assert_eq!(map.read8(0x0E00_0001), 0, "pas d'octet de poids fort");
    map.write32(0x0E00_0100, 0xFFFF_FFAB);
    assert_eq!(map.read8(0x0E00_0100), 0xAB);
}

#[test]
fn little_endian_dans_les_ram() {
    let mut map = une_carte();
    map.write32(0x0200_0000, 0x1122_3344);
    assert_eq!(
        map.read8(0x0200_0000),
        0x44,
        "octet de poids faible d'abord"
    );
    assert_eq!(map.read8(0x0200_0003), 0x11);
    assert_eq!(map.read16(0x0200_0002), 0x1122);
}

#[test]
fn adresses_non_mappees_lisent_zero_et_ignorent_les_ecritures() {
    let mut map = une_carte();
    for addr in [0x0100_0000u32, 0x0F00_0000, 0x1000_0000, 0xFFFF_FFFC] {
        map.write32(addr, 0xFFFF_FFFF);
        assert_eq!(map.read32(addr), 0, "0x{addr:08X} non mappée");
    }
}

#[test]
fn dispstat_alterne_temporairement_jusqua_s2_08() {
    // Hack conservé de l'ADR-003 : le front VBlank alterne à chaque lecture
    // pour débloquer m_vsync des suites de référence — remplacé par le vrai
    // DISPSTAT au ticket S2-08.
    let mut map = une_carte();
    let first = map.read32(0x0400_0004) & 1;
    let second = map.read32(0x0400_0004) & 1;
    assert_ne!(first, second, "front VBlank alternant");
}
