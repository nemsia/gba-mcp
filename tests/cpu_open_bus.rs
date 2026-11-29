//! Tests d'acceptation de l'**open bus CPU sur mémoires inutilisées**
//! (ticket S2-10) — GBATEK « Unpredictable Things ».
//!
//! Périmètre `@qa-reviewer`. Les lectures de données vers les régions
//! inutilisées (`00004000h-01FFFFFFh`, `10000000h+`) retournent le
//! **pré-fetch** du CPU assemblé selon le mode d'exécution :
//!
//! - **ARM** : `WORD = [$+8]` (le mot deux instructions plus loin) ;
//! - **Thumb** : `LSW = MSW = [$+4]` (le demi-mot dupliqué) ;
//! - rotation selon l'adresse d'origine, isolement 8/16 bits.
//!
//! La **protection BIOS** (lecture avec PC hors BIOS = dernier opcode BIOS
//! fetché) exige une image BIOS réelle : hors périmètre, ticket dédié.
//! Les lectures **HLE** (`CpuSet`) restent à 0 : elles n'utilisent pas le
//! chemin d'accès données du CPU (attendus `{0}` de la suite).

use gba_core::{Bus, Machine};
use gba_cpu::{Cpu, FLAG_T, ROM_BASE};
use gba_mem::MemoryMap;

/// Exécute `program` (mots ARM) et renvoie le CPU après `steps` instructions.
fn machine_arm(program: &[u32], steps: usize) -> Cpu<MemoryMap> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + program.len() * 4];
    for (index, word) in program.iter().enumerate() {
        rom[index * 4..index * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    for _ in 0..steps {
        cpu.step_instruction();
    }
    cpu
}

#[test]
fn lecture_inutilisee_arm_renvoie_le_mot_prefetch() {
    // 0x00 : LDR r0, [pc, #12]   → literal 0x01000000 à 0x14
    // 0x04 : LDR r1, [r0]        → mémoire inutilisée → [$+8] = 0x0C
    // 0x08 : MOV r2, #1
    // 0x0C : 0xDEAD_BEEF          (valeur distinctive, jamais exécutée)
    let cpu = machine_arm(
        &[
            0xE59F_000C, // ldr r0, [pc, #12]
            0xE590_1000, // ldr r1, [r0]
            0xE3A0_2001, // mov r2, #1
            0xDEAD_BEEF, // pré-fetch de l'instruction en 0x04
            0xE1A0_0000, // nop
            0x0100_0000, // literal
        ],
        2,
    );
    assert_eq!(
        cpu.registers().get(1),
        Some(0xDEAD_BEEF),
        "ARM : WORD = [$+8]"
    );
}

#[test]
fn lecture_inutilisee_thumb_duplique_le_demimot() {
    // Thumb : LSW = MSW = [$+4].
    // 0x00 : LDR r0, [pc, #4]  → literal 0x01000000 à 0x08
    // 0x02 : LDR r1, [r0]      → [$+4] = demi-mot en 0x06 = 0x2345
    // 0x04 : nop
    // 0x06 : 0x2345            (demi-mot distinctif)
    // 0x08 : literal
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + 12];
    let thumb: [u16; 6] = [
        0x4801, // ldr r0, [pc, #4] (lit le mot à 0x08)
        0x6801, // ldr r1, [r0]
        0x0000, // nop
        0x2345, // pré-fetch distinctif à 0x06 ([+$4] du ldr en 0x02)
        0x0000, // mot literal bas → 0x00000000
        0x0100, // mot literal haut → 0x01000000
    ];
    for (index, halfword) in thumb.iter().enumerate() {
        rom[index * 2..index * 2 + 2].copy_from_slice(&halfword.to_le_bytes());
    }
    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.registers_mut().set_flag(FLAG_T, true);

    cpu.step_instruction(); // ldr r0
    cpu.step_instruction(); // ldr r1 → pré-fetch dupliqué

    assert_eq!(
        cpu.registers().get(1),
        Some(0x2345_2345),
        "Thumb : LSW = MSW = [$+4]"
    );
}

#[test]
fn cpu_set_depuis_memoire_inutilisee_reste_a_zero() {
    // Garde-fou : les lectures HLE (CpuSet) ne passent PAS par le chemin
    // d'accès données du CPU — la suite attend `{0}` pour CpuSet depuis
    // 0x01000000 (lignes « Out-of-bounds load »).
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + 8];
    rom[0..4].copy_from_slice(&0xEF0B_0000u32.to_le_bytes()); // swi CpuSet
    rom[4..8].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes()); // b .
    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.registers_mut().set(0, 0x0100_0000); // source inutilisée
    cpu.registers_mut().set(1, 0x0300_0040); // destination
    cpu.registers_mut().set(2, 4); // 4 demi-mots

    cpu.step_instruction(); // swi CpuSet

    assert_eq!(
        cpu.bus_mut().read32(0x0300_0040),
        0,
        "CpuSet depuis l'inutilisé : 0 (attendu par la suite)"
    );
    assert_eq!(ROM_BASE, 0x0800_0000, "ROM_BASE stable");
}
