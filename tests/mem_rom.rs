//! Tests d'acceptation de la **région GamePak ROM** (ticket S2-10).
//!
//! Périmètre `@qa-reviewer`. GBATEK « Bus-Width and Access Widths » :
//! GamePak ROM lit 8/16/32 bits mais **n'accepte aucune écriture**
//! (Write `-`) — le chargement d'image passe par `Bus::load_rom`
//! (contrat, `arch/bus-load-rom`). Lecture **hors bornes** (image plus
//! petite que sa fenêtre de 32 Mo) : le bus cartouche renvoie
//! `(adresse >> 1)` découpé en octets — attentes de `suite.gba`
//! (« ROM out-of-bounds load », base `0x092468AC`) et mGBA `LOAD_CART`.

use gba_core::{Bus, Machine};
use gba_cpu::{Cpu, ROM_BASE};
use gba_mem::MemoryMap;

/// Image minimale (header + motif `0xC3` — aucun octet nul).
fn une_rom() -> Vec<u8> {
    vec![0xC3; gba_core::GBA_HEADER_SIZE + 16]
}

fn cpu_avec_rom() -> Cpu<MemoryMap> {
    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&une_rom()), Ok(()));
    cpu
}

#[test]
fn rom_gamepak_les_ecritures_sont_ignorees() {
    let mut cpu = cpu_avec_rom();
    let image = une_rom();
    let origin = cpu.bus_mut().read32(ROM_BASE);
    assert_eq!(origin, 0xC3C3_C3C3, "chargement en place via Bus::load_rom");

    cpu.bus_mut().write32(ROM_BASE, 0xDEAD_BEEF);
    cpu.bus_mut().write16(ROM_BASE + 8, 0x1234);
    cpu.bus_mut().write8(ROM_BASE + 1, 0x99);
    // Écriture au-delà de l'image : ignorée aussi (pas de croissance).
    cpu.bus_mut().write32(
        ROM_BASE + u32::try_from(image.len()).unwrap_or(0),
        0xFFFF_FFFF,
    );

    assert_eq!(cpu.bus_mut().read32(ROM_BASE), origin, "32 bits ignoré");
    assert_eq!(cpu.bus_mut().read16(ROM_BASE + 8), 0xC3C3, "16 bits ignoré");
    assert_eq!(cpu.bus_mut().read8(ROM_BASE + 1), 0xC3, "8 bits ignoré");
    assert_eq!(
        cpu.bus_mut()
            .read8(ROM_BASE + u32::try_from(image.len()).unwrap_or(0)),
        u8::try_from(((ROM_BASE + u32::try_from(image.len()).unwrap_or(0)) >> 1) & 0xFF)
            .unwrap_or(0),
        "pas de croissance : l'octet reste hors bornes (formule)"
    );
}

#[test]
fn rom_hors_bornes_renvoie_la_formule_du_bus_cartouche() {
    let mut map = MemoryMap::new(); // ROM vide : tout est hors bornes
    // Base du test `testLoadROMBad` de suite.gba (0x092468AC) : le bus
    // renvoie `(adresse >> 1)` little-endian — et non 0.
    assert_eq!(map.read16(0x0924_68AC), 0x3456, "demi-mot");
    assert_eq!(map.read8(0x0924_68AC), 0x56, "octet pair");
    assert_eq!(map.read8(0x0924_68AD), 0x34, "octet impair");
    assert_eq!(map.read32(0x0924_68AC), 0x3457_3456, "mot = deux demi-mots");

    // Fenêtres GamePak : mêmes 16 bits quel que soit le lot (0x08/0A/0C).
    assert_eq!(map.read16(0x0A24_68AC), 0x3456, "fenêtre 1");
    assert_eq!(map.read16(0x0C24_68AC), 0x3456, "fenêtre 2");
}

#[test]
fn rom_frontiere_entre_bornes_et_hors_bornes() {
    let mut cpu = cpu_avec_rom();
    let image = une_rom();
    let len = u32::try_from(image.len()).unwrap_or(0);

    // Dernier octet de l'image : contenu chargé.
    assert_eq!(
        cpu.bus_mut().read8(ROM_BASE + len - 1),
        0xC3,
        "dernier octet"
    );
    // Premier octet hors bornes : formule du bus cartouche.
    let hors = ROM_BASE + len;
    assert_eq!(
        cpu.bus_mut().read8(hors),
        u8::try_from((hors >> 1) & 0xFF).unwrap_or(0),
        "premier octet hors bornes"
    );
}
