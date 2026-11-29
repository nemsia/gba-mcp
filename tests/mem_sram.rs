//! Tests d'acceptation de la **SRAM (bus 8 bits)** — ticket S2-10.
//!
//! Périmètre `@qa-reviewer`. GBATEK « Bus Width and Access Widths » :
//! GamePak SRAM lit/écrit en **8 bits uniquement**. Verdict de
//! `suite.gba` (sections « SRAM load/store ± mirror », 71 échecs) :
//!
//! - **miroir `0F000000h`** = SRAM (mGBA `GBA_REGION_SRAM_MIRROR`) ;
//! - **lecture** : la valeur = l'octet de l'adresse **exacte** dupliqué
//!   sur la largeur (16 bits ×2, 32 bits ×4) — pas d'alignement ;
//! - **écriture** : l'adresse est **alignée** (STR forcé) et seul l'octet
//!   de poids faible est écrit.

use gba_core::Bus;
use gba_mem::MemoryMap;

const SRAM: u32 = 0x0E00_0000;
const SRAM_MIRROR: u32 = 0x0F00_0000;

#[test]
fn sram_miroir_0f_miroite_la_sram() {
    let mut map = MemoryMap::new();
    map.write32(SRAM, 0x0000_0047); // bus 8 bits : seul l'octet 0x47 est écrit
    assert_eq!(map.read8(SRAM), 0x47, "octet de base");
    assert_eq!(map.read8(SRAM_MIRROR), 0x47, "miroir 0F lit le même octet");

    map.write8(SRAM_MIRROR + 1, 0x61);
    assert_eq!(map.read8(SRAM + 1), 0x61, "écriture via le miroir");
}

#[test]
fn sram_lecture_duplique_octet_adresse_exacte() {
    let mut map = MemoryMap::new();
    map.write8(SRAM, 0x47);
    map.write8(SRAM + 1, 0x61);
    map.write8(SRAM + 2, 0x47);
    map.write8(SRAM + 3, 0x47);

    // Aligné : l'octet de l'adresse.
    assert_eq!(map.read16(SRAM), 0x4747, "read16 aligné = octet ×2");
    assert_eq!(map.read32(SRAM), 0x4747_4747, "read32 aligné = octet ×4");
    // Non aligné : octet de l'adresse EXACTE (mGBA GBALoad8(as-given),
    // suite.gba : 06100061h après LDRH impair, 61616161h après LDR +1).
    assert_eq!(
        map.read16(SRAM + 1),
        0x6161,
        "read16 impair = octet impair ×2"
    );
    assert_eq!(
        map.read32(SRAM + 1),
        0x6161_6161,
        "read32 +1 = octet exact ×4"
    );
    assert_eq!(
        map.read32(SRAM + 3),
        0x4747_4747,
        "read32 +3 = octet exact ×4"
    );
}

#[test]
fn sram_ecriture_adresse_exacte_et_octet_de_poids_faible() {
    // Bus 8 bits : pas d'alignement — l'adresse est utilisée telle que,
    // seul l'octet de poids faible est écrit (suite.gba : le STRH impair
    // écrit l'octet IMPAIR, laissant l'octet pair intact).
    let mut map = MemoryMap::new();
    map.write8(SRAM, 0x66);
    map.write8(SRAM + 1, 0x66);
    map.write8(SRAM + 2, 0x66);
    map.write8(SRAM + 3, 0x66);

    map.write16(SRAM + 1, 0xC7D8);
    assert_eq!(map.read8(SRAM), 0x66, "write16 impair : octet pair intact");
    assert_eq!(
        map.read8(SRAM + 1),
        0xD8,
        "write16 impair : octet bas à l'adresse exacte"
    );

    map.write32(SRAM + 2, 0xA5B6_C7D8);
    assert_eq!(map.read8(SRAM + 2), 0xD8, "write32 +2 : octet bas exact");
    assert_eq!(map.read8(SRAM), 0x66, "write32 : le reste est intact");
}
