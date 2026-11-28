//! Tests d'acceptation de l'**exécuteur Thumb** (ticket S1-06).
//!
//! Périmètre `@qa-reviewer`. Tous ces tests sont `#[ignore = "WIP"]` : le mode
//! Thumb n'est pas encore exécuté (`Cpu::step_instruction` retourne `0` tant
//! que `feat/cpu-exec-thumb` n'a pas livré les formats 1 à 19).
//!
//! Bus à mémoire plate fourni par [`common`] (ADR-003). Encodages vérifiés
//! contre un désassembleur de référence (Capstone).
//!
//! Note de cadrage : les deux moitiés d'un `BL` sont décodées avec un offset
//! par moitié ; l'implémentation S1-06 devra composer `LR` (préfixe : `hi << 12`)
//! puis la cible (suffixe : `lo << 1`) — voir l'ARM ARM, format 18.

mod common;

use common::{FlatBus, IWRAM_BASE};
use gba_core::{Bus, Machine};
use gba_cpu::{Cpu, FLAG_C, FLAG_N, FLAG_T, FLAG_V, FLAG_Z, ROM_BASE, USER_STACK};

/// Machine amorcée en mode Thumb avec `program` (demi-mots) en tête de ROM.
fn une_machine_thumb(program: &[u16]) -> Cpu<FlatBus> {
    let mut rom = vec![0; gba_core::GBA_HEADER_SIZE + program.len() * 2];
    for (index, halfword) in program.iter().enumerate() {
        let bytes = halfword.to_le_bytes();
        let start = index * 2;
        rom[start..start + 2].copy_from_slice(&bytes);
    }

    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.registers_mut().set_flag(FLAG_T, true);
    cpu
}

#[test]
#[ignore = "WIP"]
fn movs_imm_met_a_jour_le_registre_et_le_pc_de_2() {
    let mut cpu = une_machine_thumb(&[0x2042]); // MOV r0, #0x42

    let cycles = cpu.step_instruction();

    assert!(cycles > 0, "l'exécuteur Thumb doit consommer des cycles");
    assert_eq!(cpu.registers().get(0), Some(0x42));
    assert_eq!(cpu.registers().pc(), ROM_BASE + 2);
    assert_eq!(cpu.cycle(), cycles);
}

#[test]
#[ignore = "WIP"]
fn adds_imm8_positionne_les_drapeaux() {
    let mut cpu = une_machine_thumb(&[0x3142]); // ADDS r1, #0x42
    cpu.registers_mut().set(1, 1);

    cpu.step_instruction();

    assert_eq!(cpu.registers().get(1), Some(0x43));
    assert!(!cpu.registers().flag(FLAG_N));
    assert!(!cpu.registers().flag(FLAG_Z));
    assert!(!cpu.registers().flag(FLAG_C));
    assert!(!cpu.registers().flag(FLAG_V));
}

#[test]
#[ignore = "WIP"]
fn subs_registre_sans_emprunt() {
    // SUBS r2, r0, r5 : 10 - 4 = 6, pas d'emprunt -> C = 1.
    let mut cpu = une_machine_thumb(&[0x1B42]);
    cpu.registers_mut().set(0, 10);
    cpu.registers_mut().set(5, 4);

    cpu.step_instruction();

    assert_eq!(cpu.registers().get(2), Some(6));
    assert!(cpu.registers().flag(FLAG_C));
    assert!(!cpu.registers().flag(FLAG_Z));
    assert!(!cpu.registers().flag(FLAG_N));
    assert_eq!(cpu.registers().pc(), ROM_BASE + 2);
}

#[test]
#[ignore = "WIP"]
fn operation_alu_format_4() {
    // EORS r2, r0 : 0x0F ^ 0xFF = 0xF0 (drapeaux mis à jour).
    let mut cpu = une_machine_thumb(&[0x4042]);
    cpu.registers_mut().set(0, 0x0000_00FF);
    cpu.registers_mut().set(2, 0x0000_000F);

    cpu.step_instruction();

    assert_eq!(cpu.registers().get(2), Some(0xF0));
    assert!(!cpu.registers().flag(FLAG_Z));
    assert!(!cpu.registers().flag(FLAG_N));
}

#[test]
#[ignore = "WIP"]
fn lecture_de_pc_donne_pc_plus_4_en_mode_thumb() {
    // ADR r0, #0 (format 12) : base = PC aligné + 4 (pipeline Thumb).
    let mut cpu = une_machine_thumb(&[0xA000]);

    cpu.step_instruction();

    assert_eq!(cpu.registers().get(0), Some(ROM_BASE + 4));
    assert_eq!(cpu.registers().pc(), ROM_BASE + 2);
}

#[test]
#[ignore = "WIP"]
fn stockage_et_relecture_offset_imm_5_bits() {
    // STR r2, [r0, #4] ; LDR r2, [r0, #4].
    let mut cpu = une_machine_thumb(&[0x6042, 0x6842]);
    cpu.registers_mut().set(0, IWRAM_BASE + 0x10);
    cpu.registers_mut().set(2, 0x0000_ABCD);

    cpu.step_instruction();
    cpu.step_instruction();

    assert_eq!(cpu.bus_mut().read32(IWRAM_BASE + 0x14), 0x0000_ABCD);
    assert_eq!(cpu.registers().get(2), Some(0x0000_ABCD));
    assert_eq!(cpu.registers().pc(), ROM_BASE + 4);
}

#[test]
#[ignore = "WIP"]
fn push_puis_pop_restaur_la_pile_et_le_registre() {
    // PUSH {r0} puis POP {r0}.
    let mut cpu = une_machine_thumb(&[0xB401, 0xBC01]);
    cpu.registers_mut().set(0, 0x1234_5678);

    cpu.step_instruction();
    assert_eq!(cpu.registers().sp(), USER_STACK - 4);
    assert_eq!(cpu.bus_mut().read32(USER_STACK - 4), 0x1234_5678);

    cpu.step_instruction();
    assert_eq!(cpu.registers().sp(), USER_STACK);
    assert_eq!(cpu.registers().get(0), Some(0x1234_5678));
    assert_eq!(cpu.registers().pc(), ROM_BASE + 4);
}

#[test]
#[ignore = "WIP"]
fn branche_conditionnelle_prenante_saute_une_instruction() {
    // MOVS r0, #0 (Z = 1) ; BEQ +0 -> cible = fetch + 4 ;
    // MOV r1, #1 est sauté ; MOV r1, #0x42 s'exécute.
    let mut cpu = une_machine_thumb(&[0x2000, 0xD000, 0x2101, 0x2142]);

    cpu.step_instruction();
    cpu.step_instruction();
    assert_eq!(cpu.registers().pc(), ROM_BASE + 6);
    assert_eq!(
        cpu.registers().get(1),
        Some(0),
        "l'instruction sautée ne doit pas s'exécuter"
    );

    cpu.step_instruction();
    assert_eq!(cpu.registers().get(1), Some(0x42));
}

#[test]
#[ignore = "WIP"]
fn branche_conditionnelle_non_prenante_continue() {
    // MOVS r1, #1 (Z = 0) ; BEQ : condition fausse -> PC + 2.
    let mut cpu = une_machine_thumb(&[0x2101, 0xD000]);

    cpu.step_instruction();
    cpu.step_instruction();

    assert_eq!(cpu.registers().pc(), ROM_BASE + 4);
    assert_eq!(cpu.registers().get(1), Some(1));
}

#[test]
#[ignore = "WIP"]
fn branche_avec_liaison_sur_deux_demi_mots() {
    // F000 F800 : BL. Capstone donne la cible (ROM_BASE + 4) : le préfixe
    // arme LR, le suffixe branche et pose LR = (retour) | 1.
    let mut cpu = une_machine_thumb(&[0xF000, 0xF800]);

    cpu.step_instruction();
    cpu.step_instruction();

    assert_eq!(cpu.registers().pc(), ROM_BASE + 4);
    assert_eq!(cpu.registers().lr(), (ROM_BASE + 6) | 1);
    assert!(cpu.registers().flag(FLAG_T), "le mode Thumb est conservé");
}

#[test]
#[ignore = "WIP"]
fn branch_exchange_retourne_en_mode_arm() {
    // BX lr avec un LR aligné sur mot -> T = 0, PC aligné sur 4.
    let mut cpu = une_machine_thumb(&[0x4770]);
    cpu.registers_mut().set(14, ROM_BASE + 8);

    cpu.step_instruction();

    assert_eq!(cpu.registers().pc(), ROM_BASE + 8);
    assert!(!cpu.registers().flag(FLAG_T));
}
