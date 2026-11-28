//! Tests d'acceptation de l'**exécuteur ARM** (ticket S1-05).
//!
//! Périmètre `@qa-reviewer`. Ces tests étaient `#[ignore = "WIP"]` tant que
//! `Cpu::step_instruction()` retournait 0 ; la branche `feat/cpu-exec-arm`
//! les a activés avec l'implémentation de l'exécuteur.
//!
//! Bus à mémoire plate fourni par [`common`] (ADR-003). Encodages vérifiés
//! contre un désassembleur de référence (Capstone).

mod common;

use common::{FlatBus, IWRAM_BASE};
use gba_core::{Bus, Machine};
use gba_cpu::{
    CYCLES_PER_FRAME, Cpu, FLAG_C, FLAG_N, FLAG_T, FLAG_V, FLAG_Z, ROM_BASE, USER_STACK,
};

/// Image valide (header de 192 octets) contenant `code` en little-endian.
fn rom_avec(code: &[u32]) -> Vec<u8> {
    let mut rom = vec![0; gba_core::GBA_HEADER_SIZE + code.len() * 4];
    for (index, word) in code.iter().enumerate() {
        let bytes = word.to_le_bytes();
        let start = index * 4;
        rom[start..start + 4].copy_from_slice(&bytes);
    }
    rom
}

/// Machine amorcée avec `code` en tête de ROM (`PC = ROM_BASE`).
fn une_machine(code: &[u32]) -> Cpu<FlatBus> {
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom_avec(code)), Ok(()));
    cpu
}

#[test]
fn mov_imm_met_a_jour_le_registre_et_le_pc() {
    let mut cpu = une_machine(&[0xE3A0_0042]); // MOV r0, #0x42

    let cycles = cpu.step_instruction();

    assert!(cycles > 0, "l'exécuteur doit consommer des cycles");
    assert_eq!(cpu.registers().get(0), Some(0x42));
    assert_eq!(cpu.registers().pc(), ROM_BASE + 4);
    assert_eq!(cpu.cycle(), cycles, "le compteur suit les cycles rendus");
}

#[test]
fn cmp_positionne_les_drapeaux_nzcv() {
    // MOV r0, #0 ; CMP r0, #0 -> Z = 1, C = 1 (pas d'emprunt), N = V = 0.
    let mut cpu = une_machine(&[0xE3A0_0000, 0xE350_0000]);
    cpu.step_instruction();
    cpu.step_instruction();

    let registers = cpu.registers();
    assert!(registers.flag(FLAG_Z));
    assert!(!registers.flag(FLAG_N));
    assert!(registers.flag(FLAG_C));
    assert!(!registers.flag(FLAG_V));
    assert_eq!(cpu.registers().pc(), ROM_BASE + 8);
}

#[test]
fn cmp_soustraction_genere_un_emprunt() {
    // MOV r0, #0 ; CMP r0, #1 -> 0 - 1 : N = 1, C = 0 (emprunt), Z = 0.
    let mut cpu = une_machine(&[0xE3A0_0000, 0xE350_0001]);
    cpu.step_instruction();
    cpu.step_instruction();

    let registers = cpu.registers();
    assert!(registers.flag(FLAG_N));
    assert!(!registers.flag(FLAG_C));
    assert!(!registers.flag(FLAG_Z));
    assert!(!registers.flag(FLAG_V));
}

#[test]
fn adds_additionne_sans_debordement() {
    // MOV r1, #1 ; ADDS r2, r1, #2 -> r2 = 3.
    let mut cpu = une_machine(&[0xE3A0_1001, 0xE291_2002]);
    cpu.step_instruction();
    cpu.step_instruction();

    assert_eq!(cpu.registers().get(2), Some(3));
    assert!(!cpu.registers().flag(FLAG_N));
    assert!(!cpu.registers().flag(FLAG_Z));
    assert!(!cpu.registers().flag(FLAG_V));
}

#[test]
fn decalage_arithmetique_a_droite_remplit_uniquement_le_signe() {
    // Régression S1-07 (test ref n°158) : ASR sur valeur POSITIVE ne doit pas
    // être rempli de 1s (64 ASR 6 == 1), mais l'étendre si négatif.
    let mut cpu = une_machine(&[
        0xE3A0_0040, // MOV r0, #64
        0xE1A0_0340, // ASR r0, r0, #6
        0xE3A0_0080, // MOV r0, #0x80
        0xE1A0_0C00, // LSL r0, r0, #24
        0xE1A0_0FC0, // ASR r0, r0, #31
    ]);
    cpu.step_instruction();
    cpu.step_instruction();
    assert_eq!(cpu.registers().get(0), Some(1), "64 ASR 6 == 1 (positif)");

    cpu.step_instruction();
    cpu.step_instruction();
    cpu.step_instruction();
    assert_eq!(
        cpu.registers().get(0),
        Some(0xFFFF_FFFF),
        "0x80000000 ASR 31 == 0xFFFFFFFF (étend le signe)"
    );
}

#[test]
fn pc_comme_operande_avec_decalage_pregistre_vaut_fetch_plus_12() {
    // Régression S1-07 (tests ref n°224/n°225) : ARM7TDMI lit PC + 12 quand
    // la quantité de décalage vient d'un registre.
    let mut cpu = une_machine(&[
        0xE3A0_0000, // MOV r0, #0
        0xE1A0_001F, // MOV r0, PC, LSL r0   (décalage par registre)
        0xE150_000F, // CMP r0, PC           (décalage immédiat)
    ]);
    cpu.step_instruction();
    cpu.step_instruction();
    cpu.step_instruction();

    // mov lit 0x...10 + 12 = cmp + 8 (0x...1C) : les deux PC concordent.
    assert!(
        cpu.registers().flag(FLAG_Z),
        "CMP r0, pc doit voir l'égalité"
    );
    assert_eq!(
        cpu.registers().get(0),
        Some(ROM_BASE + 4 + 12),
        "PC lu avec décalage par registre = fetch + 12"
    );
}

#[test]
fn decalage_a_gauche_pregistre_de_32() {
    // Régression S1-07 (test ref n°152) : la quantité vient de la VALEUR de
    // Rs (32), pas de son numéro de registre. LSL #32 -> 0, Z = 1, C = bit 0.
    let mut cpu = une_machine(&[0xE3A0_0001, 0xE3A0_1020, 0xE1B0_0110]);
    // MOV r0, #1 ; MOV r1, #32 ; MOVS r0, r0, LSL r1
    cpu.step_instruction();
    cpu.step_instruction();
    cpu.step_instruction();

    assert_eq!(cpu.registers().get(0), Some(0));
    assert!(cpu.registers().flag(FLAG_Z));
    assert!(cpu.registers().flag(FLAG_C));
    assert!(!cpu.registers().flag(FLAG_N));
}

#[test]
fn lecture_de_pc_donne_pc_plus_8_en_mode_arm() {
    // Invariant pipeline à 3 étages : l'opérande PC lit fetch + 8.
    let mut cpu = une_machine(&[0xE1A0_000F]); // MOV r0, pc

    cpu.step_instruction();

    assert_eq!(cpu.registers().get(0), Some(ROM_BASE + 8));
    assert_eq!(cpu.registers().pc(), ROM_BASE + 4);
}

#[test]
fn ecriture_et_relecture_sur_iwram() {
    // STR r0, [r1] ; LDR r2, [r1] avec r0/r1 amorcés par le test.
    let mut cpu = une_machine(&[0xE581_0000, 0xE591_2000]);
    cpu.registers_mut().set(0, 0xDEAD_BEEF);
    cpu.registers_mut().set(1, IWRAM_BASE + 0x10);

    cpu.step_instruction();
    cpu.step_instruction();

    assert_eq!(cpu.registers().get(2), Some(0xDEAD_BEEF));
    assert_eq!(cpu.bus_mut().read32(IWRAM_BASE + 0x10), 0xDEAD_BEEF);
}

#[test]
fn multiplication_de_deux_registres() {
    // MOV r2, #3 ; MOV r3, #4 ; MUL r1, r2, r3 -> r1 = 12.
    let mut cpu = une_machine(&[0xE3A0_2003, 0xE3A0_3004, 0xE001_0392]);
    cpu.step_instruction();
    cpu.step_instruction();
    cpu.step_instruction();

    assert_eq!(cpu.registers().get(1), Some(12));
}

#[test]
fn branche_relative_saute_les_instructions_intermediaires() {
    // B +4 (imm24 = 1) : la cible vaut fetch + 8 + 4 = ROM_BASE + 12.
    let mut cpu = une_machine(&[0xEA00_0001, 0xE3A0_0001, 0xE3A0_0002]);

    cpu.step_instruction();

    assert_eq!(cpu.registers().pc(), ROM_BASE + 12);
    assert_eq!(
        cpu.registers().get(0),
        Some(0),
        "les instructions intermédiaires ne doivent pas s'exécuter"
    );
}

#[test]
fn branche_avec_liaison_ecrit_le_registre_lien() {
    // BL +4 : R14 = adresse de l'instruction suivante.
    let mut cpu = une_machine(&[0xEB00_0001, 0xE3A0_0001, 0xE3A0_0002]);

    cpu.step_instruction();

    assert_eq!(cpu.registers().pc(), ROM_BASE + 12);
    assert_eq!(cpu.registers().lr(), ROM_BASE + 4);
}

#[test]
fn branch_exchange_peut_passer_en_thumb() {
    // BX lr avec R14 = (ROM_BASE + 8) | 1 : bit 0 -> drapeau T, PC aligné.
    let mut cpu = une_machine(&[0xE12F_FF1E]);
    cpu.registers_mut().set(14, (ROM_BASE + 8) | 1);

    cpu.step_instruction();

    assert_eq!(cpu.registers().pc(), ROM_BASE + 8);
    assert!(cpu.registers().flag(FLAG_T));
}

#[test]
fn push_ecrit_sur_la_pile_utilisateur() {
    // PUSH {r0} = STMDB sp!, {r0} : mémoire[sp - 4] = r0, sp -= 4.
    let mut cpu = une_machine(&[0xE92D_0001]);
    cpu.registers_mut().set(0, 0x1234_5678);

    cpu.step_instruction();

    assert_eq!(cpu.registers().sp(), USER_STACK - 4);
    assert_eq!(cpu.bus_mut().read32(USER_STACK - 4), 0x1234_5678);
}

#[test]
fn run_frame_consomme_une_trame_complete() {
    // Le programme est du MOV inoffensif : la trame doit se terminer au bout
    // de 280 896 cycles (228 scanlines x 1232), jamais en boucle infinie.
    let mut cpu = une_machine(&[0xE1A0_0000]);

    let cycles = cpu.run_frame();

    assert_eq!(cycles, CYCLES_PER_FRAME);
    assert_eq!(cpu.cycle(), CYCLES_PER_FRAME);
}

#[test]
fn la_ram_n_est_pas_touchee_par_le_chargement_de_rom() {
    let mut cpu = une_machine(&[0xE1A0_0000]);

    assert_eq!(cpu.bus_mut().read32(IWRAM_BASE), 0);
    assert_eq!(cpu.bus_mut().read32(0x0200_0000), 0);
    assert_eq!(cpu.bus_mut().read8(ROM_BASE), 0x00); // MOV r0, r0 -> 0x00 little-endian
}
