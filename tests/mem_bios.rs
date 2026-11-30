//! Tests d'acceptation de la **protection BIOS** (ticket S2-10, ADR-004 §2).
//!
//! GBATEK « BIOS Readonly Memory » : quand le CPU **n'exécute pas** dans la
//! région BIOS (`00000000h-00003FFFh`), les lectures de données y
//! restituent le **dernier opcode fetché** (open bus BIOS), pas le contenu
//! physique de l'image. Vérifié par `suite.gba` (section « BIOS load »,
//! 10 échecs) et modélisé par mGBA (`memory->biosPrefetch`,
//! `GBASetActiveRegion`).
//!
//! Périmètre `@qa-reviewer`. Aucune ROM externe : l'image est fabriquée
//! ici (octets du vrai BIOS aux offsets qui comptent — `18h`, `128h-13Ch`,
//! `188h/190h`).

mod common;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::Cpu;
use gba_mem::MemoryMap;

/// Image BIOS factice 16 Ko : vecteur IRQ + dispatch réel (octets du BIOS
/// officiel, identiques à notre stub HLE) et séquence de retour SWI
/// `movs pc, lr` (`188h`) suivie du mot `E3A02004` (`190h`).
fn bios_synthe() -> Vec<u8> {
    let mut image = vec![0_u8; 0x4000];
    for (offset, word) in [
        (0x00_usize, 0xEA00_0018_u32), // b 0x068 (marqueur image brute)
        (0x18, 0xEA00_0042),           // b 0x128 (vecteur IRQ)
        (0x128, 0xE92D_500F),          // stmfd sp!, {r0-r3, r12, lr}
        (0x12C, 0xE3A0_0301),          // mov r0, #0x04000000
        (0x130, 0xE28F_E000),          // add lr, pc, #0 (LR = 0x138)
        (0x134, 0xE510_F004),          // ldr pc, [r0, #-4] -> [03007FFC]
        (0x138, 0xE8BD_500F),          // ldmfd sp!, {r0-r3, r12, lr}
        (0x13C, 0xE25E_F004),          // subs pc, lr, #4 (retour IRQ)
        (0x188, 0xE1B0_F00E),          // movs pc, lr (retour SWI)
        (0x190, 0xE3A0_2004),          // mov r2, #4 — dernier prefetch SWI
    ] {
        image[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    }
    image
}

#[test]
fn bios_swi_restitue_le_dernier_opcode_fetche() {
    let mut map = MemoryMap::new();
    map.load_bios(&bios_synthe());

    // Avant SWI : pas de dernier opcode connu → 0 (iso mGBA,
    // `biosPrefetch` initialisé à 0).
    assert_eq!(
        map.read32(0x0000_0000),
        0,
        "aucun SWI : pas de valeur de protection"
    );

    // Le SWI HLE notifie le retour du BIOS : `bios_prefetch` = image[190h].
    map.note_swi();
    assert_eq!(
        map.read32(0x0000_0000),
        0xE3A0_2004,
        "mot lu à l'adresse 0 après SWI"
    );
    // Lanes par adresse (mGBA `GBALoad16/8` : décalage du prefetch) —
    // la rotation pour les adresses non alignées est celle du CPU.
    assert_eq!(map.read16(0x0000_0000), 0x2004, "demi-mot @0");
    assert_eq!(
        map.read16(0x0000_0001),
        0x2004,
        "demi-mot @1 : lane (a&2)=0"
    );
    assert_eq!(map.read16(0x0000_0002), 0xE3A0, "demi-mot @2 : lane 16");
    assert_eq!(map.read8(0x0000_0001), 0x20, "octet @1");
    assert_eq!(map.read8(0x0000_0003), 0xE3, "octet @3");
}

#[test]
fn bios_execution_sert_limage_et_la_sortie_capture_le_prefetch() {
    let mut map = MemoryMap::new();
    map.load_bios(&bios_synthe());

    // Exécution dans la région BIOS : image brute (fetch du dispatch
    // IRQ — c'est ce qui se passe pendant les 7 instructions du vecteur).
    map.set_bios_exec(true, 0);
    assert_eq!(
        map.read32(0x0000_0018),
        0xEA00_0042,
        "vecteur : image brute"
    );
    assert_eq!(map.read32(0x0000_0128), 0xE92D_500F, "dispatch @128h");
    assert_eq!(map.read8(0x0000_0190), 0x04, "octet brut @190h");

    // Sortie de la région : le dernier pré-fetch (mot à PC+8 de la
    // dernière instruction exécutée en BIOS) devient la valeur de
    // protection restituée aux lectures de données.
    map.set_bios_exec(false, 0x9F00_0CE5);
    assert_eq!(
        map.read32(0x0000_0000),
        0x9F00_0CE5,
        "protection : dernier opcode fetché"
    );
    assert_eq!(map.read8(0x0000_0002), 0x00, "lane octet @2 du prefetch");
    assert_eq!(map.read16(0x0000_0003), 0x9F00, "lane demi-mot @3");
}

/// Parcours CPU complet (SWI HLE → lectures protégées avec rotations
/// ARM7) — c'est exactement le chemin de la section « BIOS load » de la
/// suite : `VBlankIntrWait` puis `LDR/LDRB/LDRH` sur l'adresse 0.
#[test]
fn cpu_protecte_les_lectures_bios_apres_swi() {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + 4 * 4];
    // MOV r2, #0 ; SWI Sqrt (HLE) ; LDR r1, [r2] ; LDR r3, [r2, #1]
    for (index, word) in [0xE3A0_2000_u32, 0xEF08_0000, 0xE592_1000, 0xE592_3001]
        .into_iter()
        .enumerate()
    {
        let start = index * 4;
        rom[start..start + 4].copy_from_slice(&word.to_le_bytes());
    }
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.bus_mut().load_bios(&bios_synthe());

    for _ in 0..4 {
        cpu.step_instruction();
    }
    assert_eq!(
        cpu.registers().get(1),
        Some(0xE3A0_2004),
        "LDR aligné : dernier opcode fetché"
    );
    assert_eq!(
        cpu.registers().get(3),
        Some(0x04E3_A020),
        "LDR @1 : rotation ARM7 ROR 8 du prefetch"
    );
}
