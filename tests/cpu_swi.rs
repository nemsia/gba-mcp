//! Tests d'acceptation du **HLE BIOS minimal** (ticket S2-07).
//!
//! Périmètre `@qa-reviewer`. Appels système implémentés dans l'exécuteur :
//! `Div` (0x06), `DivArm` (0x07), `Sqrt` (0x08) — semantics GBATEK
//! (`r0` = quotient, `r1` = reste, `r3` = valeur absolue du quotient).

mod common;

use common::FlatBus;
use gba_core::Machine;
use gba_cpu::Cpu;

fn machine(code: &[u32]) -> Cpu<FlatBus> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + code.len() * 4];
    for (index, word) in code.iter().enumerate() {
        let bytes = word.to_le_bytes();
        let start = index * 4;
        rom[start..start + 4].copy_from_slice(&bytes);
    }
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu
}

fn machine_thumb(code: &[u16]) -> Cpu<FlatBus> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + code.len() * 2];
    for (index, halfword) in code.iter().enumerate() {
        let bytes = halfword.to_le_bytes();
        let start = index * 2;
        rom[start..start + 2].copy_from_slice(&bytes);
    }
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.registers_mut().set_flag(gba_cpu::FLAG_T, true);
    cpu
}

#[test]
fn swi_div_renvoie_quotient_reste_et_valeur_absolue() {
    // MVN r0, #6 (r0 = -7) ; MOV r1, #2 ; SWI Div
    let mut cpu = machine(&[0xE3E0_0006, 0xE3A0_1002, 0xEF06_0000]);
    for _ in 0..3 {
        cpu.step_instruction();
    }
    assert_eq!(cpu.registers().get(0), Some(0xFFFF_FFFD), "-7 / 2 = -3");
    assert_eq!(cpu.registers().get(1), Some(0xFFFF_FFFF), "-7 % 2 = -1");
    assert_eq!(cpu.registers().get(3), Some(3), "|quotient| = 3");
}

#[test]
fn swi_div_arm_inverse_les_operandes() {
    // DivArm : dividende = r1 (7), diviseur = r0 (2).
    let mut cpu = machine(&[0xE3A0_0002, 0xE3A0_1007, 0xEF07_0000]);
    for _ in 0..3 {
        cpu.step_instruction();
    }
    assert_eq!(cpu.registers().get(0), Some(3), "7 / 2 = 3");
    assert_eq!(cpu.registers().get(1), Some(1), "7 % 2 = 1");
    assert_eq!(cpu.registers().get(3), Some(3));
}

#[test]
fn swi_div_avec_diviseur_nul() {
    // Division par zéro : quotient = ±1, reste = dividende (GBATEK,
    // à confirmer sur les BIOS math tests — S2-10).
    let mut cpu = machine(&[0xE3A0_0005, 0xE3A0_1000, 0xEF06_0000]);
    for _ in 0..3 {
        cpu.step_instruction();
    }
    assert_eq!(cpu.registers().get(0), Some(0xFFFF_FFFF), "+5 -> -1");
    assert_eq!(cpu.registers().get(1), Some(5), "reste = dividende");
    assert_eq!(cpu.registers().get(3), Some(1));
}

#[test]
fn swi_sqrt_racine_carree_entiere() {
    let mut cpu = machine(&[0xE3A0_0064, 0xEF08_0000]); // MOV r0, #100 ; SWI Sqrt
    cpu.step_instruction();
    cpu.step_instruction();
    assert_eq!(cpu.registers().get(0), Some(10));

    let mut cpu = machine(&[0xE3A0_00C8, 0xEF08_0000]); // 200 -> 14 (14² = 196)
    cpu.step_instruction();
    cpu.step_instruction();
    assert_eq!(cpu.registers().get(0), Some(14));
}

#[test]
fn swi_accepte_les_deux_conventions_de_numero() {
    // Convention directe (commentaire < 0x100) : swi 6 = 0xEF000006.
    let mut cpu = machine(&[0xE3A0_0009, 0xE3A0_1004, 0xEF00_0006]);
    for _ in 0..3 {
        cpu.step_instruction();
    }
    assert_eq!(cpu.registers().get(0), Some(2), "9 / 4 = 2");
    assert_eq!(cpu.registers().get(1), Some(1));
}

#[test]
fn swi_thumb_utilise_le_commentaire_direct() {
    // MOVS r1, #7 ; MOVS r0, #2 ; SWI 7 (DivArm)
    let mut cpu = machine_thumb(&[0x2107, 0x2002, 0xDF07]);
    for _ in 0..3 {
        cpu.step_instruction();
    }
    assert_eq!(cpu.registers().get(0), Some(3), "7 / 2 = 3");
    assert_eq!(cpu.registers().get(1), Some(1));
    assert_eq!(cpu.registers().get(3), Some(3));
}
