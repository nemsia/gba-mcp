//! Tests d'acceptation des **lectures I/O** : masques, *write-only* et
//! *open bus* (ticket S2-10, revue des 130 tests *I/O read*).
//!
//! Périmètre `@qa-reviewer`. Contrat double :
//!
//! - **suite `mgba-emu/suite` (`io-read.c`)** : chaque registre est écrit
//!   avec `0xFFFF` puis relu — la valeur attendue est le *masque* de
//!   lecture (GBATEK), l'**open bus** (`0xDEAD`, le test place
//!   `.word 0xDEADDEAD` derrière le `ldrh` pour rendre la valeur du bus
//!   déterministe) ou `0` (adresses inutilisées documentées) ;
//! - **GBATEK** : les registres *write-only* (scroll, affine, fenêtres,
//!   FIFO, DMA SAD/DAD…) et la zone `04000400h-0FFFFFFFh` ne miroitent pas
//!   et lisent la **dernière instruction pré-fetchée** (ADR-004 §2 révisé,
//!   contrat `Bus::set_open_bus`).
//!
//! Sans ces règles, `suite.gba` relevait `Got 0xFFFF vs 0x…: FAIL` sur
//! 120 des 130 tests *I/O read* (bus retournant la valeur stockée nue).

use gba_core::{Bus, Machine};
use gba_cpu::{Cpu, FLAG_T, ROM_BASE};
use gba_mem::MemoryMap;

/// Adresse bus d'un registre I/O (`offset` depuis `0x0400_0000`).
const fn io(offset: u16) -> u32 {
    0x0400_0000 + offset as u32
}

/// Écrit `0xFFFF` (comme `_runTest` de la suite) puis relit.
fn ecrit_puis_lit(map: &mut MemoryMap, offset: u16) -> u16 {
    map.write16(io(offset), 0xFFFF);
    map.read16(io(offset))
}

/// Masques de lecture des registres **lisibles** : après une écriture de
/// `0xFFFF`, la relecture vaut `masque` (attentes de la suite + GBATEK).
const MASQUES: [(u16, u16); 33] = [
    // BGxCNT : bit 13 inutilisé sur BG0/BG1 (GBATEK), pleinement lisible
    // sur BG2/BG3 (Display Area Overflow).
    (0x0008, 0xDFFF),
    (0x000A, 0xDFFF),
    (0x000C, 0xFFFF),
    (0x000E, 0xFFFF),
    // Fenêtres + alpha blending.
    (0x0048, 0x3F3F),
    (0x004A, 0x3F3F),
    (0x0050, 0x3FFF),
    (0x0052, 0x1F1F),
    // Son PSG (masques d'écriture GBATEK).
    (0x0060, 0x007F),
    (0x0062, 0xFFC0),
    (0x0064, 0x4000),
    (0x0068, 0xFFC0),
    (0x006C, 0x4000),
    (0x0070, 0x00E0),
    (0x0072, 0xE000),
    (0x0074, 0x4000),
    (0x0078, 0xFF00),
    (0x007C, 0x40FF),
    (0x0080, 0xFF77),
    (0x0082, 0x770F),
    (0x0084, 0x0080),
    // Wave RAM : pleinement lisible/écrit.
    (0x0090, 0xFFFF),
    (0x0092, 0xFFFF),
    (0x0094, 0xFFFF),
    (0x0096, 0xFFFF),
    (0x0098, 0xFFFF),
    (0x009A, 0xFFFF),
    (0x009C, 0xFFFF),
    (0x009E, 0xFFFF),
    // DMA CNT_H : bits « Not used » lisent 0 (DRQ bit 10, réserves).
    (0x00BA, 0xF7E0),
    (0x00C6, 0xF7E0),
    (0x00D2, 0xF7E0),
    (0x00DE, 0xFFE0),
];

/// Adresses **inutilisées documentées** (GBATEK) + `DMAxCNT_LO` (count
/// interne non exposé, GBATEK/suite) : lisent toujours `0`.
const A_ZERO: [u16; 18] = [
    0x0066, 0x006A, 0x006E, 0x0076, 0x007A, 0x007E, 0x0086, 0x008A, // réserves son
    0x00B8, 0x00C4, 0x00D0, 0x00DC, // DMAxCNT_LO
    0x0136, 0x0142, 0x015A, 0x0206, 0x020A, 0x0302, // réserves SIO / internes
];

/// Registres **write-only** (GBATEK) : la lecture renvoie l'open bus.
const WRITE_ONLY: [u16; 78] = [
    // Scroll BG0..3 (8).
    0x0010, 0x0012, 0x0014, 0x0016, 0x0018, 0x001A, 0x001C, 0x001E,
    // Référence affine BG2/BG3 : PA..PD + X/Y (16).
    0x0020, 0x0022, 0x0024, 0x0026, 0x0028, 0x002A, 0x002C, 0x002E, 0x0030, 0x0032, 0x0034, 0x0036,
    0x0038, 0x003A, 0x003C, 0x003E,
    // Fenêtres (4) + MOSAIC + réserve 4E + BLDY + réserves (5).
    0x0040, 0x0042, 0x0044, 0x0046, 0x004C, 0x004E, 0x0054, 0x0056, 0x0058, 0x005A, 0x005C, 0x005E,
    // Réserves 8C/8E.
    0x008C, 0x008E, // FIFO_A/B (4) + réserves (4).
    0x00A0, 0x00A2, 0x00A4, 0x00A6, 0x00A8, 0x00AA, 0x00AC, 0x00AE,
    // DMA SAD/DAD (16).
    0x00B0, 0x00B2, 0x00B4, 0x00B6, 0x00BC, 0x00BE, 0x00C0, 0x00C2, 0x00C8, 0x00CA, 0x00CC, 0x00CE,
    0x00D4, 0x00D6, 0x00D8, 0x00DA, // Zone inutilisée E0..FF (16).
    0x00E0, 0x00E2, 0x00E4, 0x00E6, 0x00E8, 0x00EA, 0x00EC, 0x00EE, 0x00F0, 0x00F2, 0x00F4, 0x00F6,
    0x00F8, 0x00FA, 0x00FC, 0x00FE,
];

#[test]
fn masques_de_lecture_des_registres_lisibles() {
    let mut map = MemoryMap::new();
    for (offset, masque) in MASQUES {
        assert_eq!(
            ecrit_puis_lit(&mut map, offset),
            masque,
            "masque du registre I/O 0x{offset:04X}"
        );
    }
    // Cas emblématiques de la suite :
    assert_eq!(
        ecrit_puis_lit(&mut map, 0x0008),
        0xDFFF,
        "BG0CNT : bit 13 (overflow) inutilisé lit 0"
    );
    assert_eq!(
        ecrit_puis_lit(&mut map, 0x00DE),
        0xFFE0,
        "DMA3CNT_HI : bits « Not used » lisent 0"
    );
}

#[test]
fn adresses_inutilisees_lisent_zero() {
    let mut map = MemoryMap::new();
    for offset in A_ZERO {
        assert_eq!(
            ecrit_puis_lit(&mut map, offset),
            0,
            "adresse inutilisée 0x{offset:04X} doit lire 0"
        );
    }
}

#[test]
fn registres_write_only_retournent_open_bus() {
    let mut map = MemoryMap::new();
    map.set_open_bus(0xDEAD);
    for offset in WRITE_ONLY {
        assert_eq!(
            ecrit_puis_lit(&mut map, offset),
            0xDEAD,
            "registre write-only 0x{offset:04X} lit l'open bus"
        );
    }

    // Découpe octet : l'open bus se lit avec la parité de l'adresse
    // (mêmes lanes que GBATEK/mGBA).
    map.write16(io(0x0010), 0xFFFF); // BG0HOFS
    assert_eq!(map.read8(io(0x0010)), 0xAD, "octet bas de l'open bus");
    assert_eq!(map.read8(io(0x0011)), 0xDE, "octet haut de l'open bus");

    // 32 bits : deux lectures de demi-mot = `open | open << 16`.
    map.write32(io(0x00B0), 0xFFFF_FFFF); // DMA0SAD
    assert_eq!(
        map.read32(io(0x00B0)),
        0xDEAD_DEAD,
        "lecture 32 bits d'un registre write-only"
    );
}

#[test]
fn zone_io_inutilisee_retourne_open_bus_sans_miroir() {
    let mut map = MemoryMap::new();

    // Défaut ADR-004 §2 : 0 tant que le CPU n'a pas poussé l'open bus.
    assert_eq!(
        map.read16(0x0400_0400),
        0,
        "zone inutilisée lit 0 par défaut"
    );

    map.set_open_bus(0xDEAD);
    assert_eq!(
        map.read16(0x0400_0400),
        0xDEAD,
        "04000400h : GBATEK « inutilisé », pas de miroir — open bus"
    );
    assert_eq!(
        map.read16(0x0400_100C),
        0xDEAD,
        "0400100Ch : au-delà de la fenêtre I/O — open bus (attente de la suite)"
    );

    // Une écriture dans la zone inutilisée est ignorée (aucun miroir).
    map.write16(0x0400_0400, 0x1234);
    map.set_open_bus(0xDEAD);
    assert_eq!(map.read16(0x0400_0400), 0xDEAD, "écriture ignorée");
    assert_eq!(
        map.read16(0x0400_0000),
        0,
        "l'écriture ne retombe pas sur DISPCNT (pas de miroir)"
    );
}

/// Chaîne complète CPU → bus : l'exécuteur pousse la dernière instruction
/// pré-fetchée (`fetch + 4` en Thumb) avant chaque instruction — c'est cette
/// valeur que les registres write-only restituent (modèle pipeline à deux
/// profondeurs, ADR-004 §2).
#[test]
fn le_cpu_pousse_l_open_bus_vers_le_bus() {
    // - 0x00 : LDR  r0, [pc, #4]  → r0 = 0x04000010 (BG0HOFS)
    // - 0x02 : LDRH r1, [r0, #0]  → lit l'open bus = demi-mot à 0x06 = 0x232A
    // - 0x04 : NOP
    // - 0x06 : MOVS r3, #0x2A     (valeur « open bus », exécution inoffensive)
    // - 0x08 : 0x04000010 (literal)
    let programme: [u16; 6] = [0x4801, 0x8801, 0x0000, 0x232A, 0x0010, 0x0400];
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + programme.len() * 2];
    for (index, halfword) in programme.iter().enumerate() {
        let bytes = halfword.to_le_bytes();
        rom[index * 2..index * 2 + 2].copy_from_slice(&bytes);
    }

    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.registers_mut().set_flag(FLAG_T, true);

    cpu.step_instruction(); // LDR r0
    cpu.step_instruction(); // LDRH r1, [r0] — open bus pendant l'exécution

    assert_eq!(
        cpu.registers().get(1),
        Some(0x232A),
        "LDRH sur write-only = dernier mot pré-fetché (demi-mot à fetch + 4)"
    );
    assert_eq!(
        cpu.registers().pc(),
        ROM_BASE + 4,
        "deux instructions consommées"
    );
}
