//! Tests d'acceptation de l'**exécuteur Thumb** (ticket S1-06).
//!
//! Périmètre `@qa-reviewer`. Ces tests étaient `#[ignore = "WIP"]` tant que le
//! mode Thumb n'était pas exécuté ; la branche `feat/cpu-exec-thumb` les a
//! activés avec l'implémentation des 19 formats.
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
fn movs_imm_met_a_jour_le_registre_et_le_pc_de_2() {
    let mut cpu = une_machine_thumb(&[0x2042]); // MOV r0, #0x42

    let cycles = cpu.step_instruction();

    assert!(cycles > 0, "l'exécuteur Thumb doit consommer des cycles");
    assert_eq!(cpu.registers().get(0), Some(0x42));
    assert_eq!(cpu.registers().pc(), ROM_BASE + 2);
    assert_eq!(cpu.cycle(), cycles);
}

#[test]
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
fn lecture_de_pc_donne_pc_plus_4_en_mode_thumb() {
    // ADR r0, #0 (format 12) : base = PC aligné + 4 (pipeline Thumb).
    let mut cpu = une_machine_thumb(&[0xA000]);

    cpu.step_instruction();

    assert_eq!(cpu.registers().get(0), Some(ROM_BASE + 4));
    assert_eq!(cpu.registers().pc(), ROM_BASE + 2);
}

#[test]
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
fn branche_conditionnelle_non_prenante_continue() {
    // MOVS r1, #1 (Z = 0) ; BEQ : condition fausse -> PC + 2.
    let mut cpu = une_machine_thumb(&[0x2101, 0xD000]);

    cpu.step_instruction();
    cpu.step_instruction();

    assert_eq!(cpu.registers().pc(), ROM_BASE + 4);
    assert_eq!(cpu.registers().get(1), Some(1));
}

#[test]
fn branche_avec_liaison_sur_deux_demi_mots() {
    // F000 F800 : BL. Capstone donne la cible (ROM_BASE + 4) : le préfixe
    // arme LR, le suffixe branche et pose LR = (instruction suivant la paire)
    // | 1 — soit ROM_BASE + 4 (GBATEK/ARM ARM : LR = adresse de la 2e paire
    // + 2 | 1). Régression S2-10 : la valeur ROM_BASE + 6 sautait une
    // instruction au retour (crt0 de suite.gba : `ldr r0` ignoré -> effacement
    // de 16,5 Mo d'IWRAM).
    let mut cpu = une_machine_thumb(&[0xF000, 0xF800]);

    cpu.step_instruction();
    cpu.step_instruction();

    assert_eq!(cpu.registers().pc(), ROM_BASE + 4);
    assert_eq!(cpu.registers().lr(), (ROM_BASE + 4) | 1);
    assert!(cpu.registers().flag(FLAG_T), "le mode Thumb est conservé");
}

#[test]
fn retour_de_sous_programme_bl_reprend_l_instruction_suivante() {
    // Régression S2-10 (suite.gba) : BL en 2 demi-mots puis `bx lr` doit
    // reprendre À L'INSTRUCTION SUIVANT LA PAIRE, pas une en dessous.
    // Paire en 0x00/0x02 -> retour attendu en 0x04.
    let mut cpu = une_machine_thumb(&[
        0xF000, 0xF802, // 0x00/0x02 : BL -> cible 0x08 (suffixe imm11 = 2 -> +4)
        0x4770, // 0x04 : bx lr (ne doit JAMAIS être atteint ici)
        0x46C0, // 0x06 : nop (mov r8, r8)
        0x2042, // 0x08 : movs r0, #0x42  (cible du BL)
        0x4770, // 0x0A : bx lr -> retour en 0x04
    ]);
    cpu.registers_mut().set(14, 0);

    cpu.step_instruction(); // préfixe BL
    cpu.step_instruction(); // suffixe BL -> 0x08
    assert_eq!(cpu.registers().pc(), ROM_BASE + 0x08, "cible du BL");
    assert_eq!(
        cpu.registers().lr(),
        (ROM_BASE + 0x04) | 1,
        "LR = fin de la paire | 1"
    );

    cpu.step_instruction(); // movs r0, #0x42
    cpu.step_instruction(); // bx lr
    assert_eq!(
        cpu.registers().pc(),
        ROM_BASE + 0x04,
        "retour exact à l'instruction suivant la paire"
    );
}

#[test]
fn stm_avec_base_premiere_de_la_liste_stocke_la_valeur_d_origine() {
    // Régression S1-07 (refs n°230 « base dans la liste » / n°232 « base
    // PREMIÈRE ») : originale si le registre est en tête, sinon post
    // write-back.
    let base = IWRAM_BASE + 0x40;
    let mut cpu = une_machine_thumb(&[0xC11E]); // STMIA r1!, {r1-r4}
    cpu.registers_mut().set(1, base);
    cpu.step_instruction();

    assert_eq!(
        cpu.registers().get(1),
        Some(base + 16),
        "write-back de 4 mots"
    );
    assert_eq!(
        cpu.bus_mut().read32(base),
        base,
        "premier : valeur d'origine"
    );

    let mut cpu = une_machine_thumb(&[0xC10F]); // STMIA r1!, {r0-r3}
    cpu.registers_mut().set(1, base);
    cpu.step_instruction();
    assert_eq!(
        cpu.bus_mut().read32(base + 4),
        base + 16,
        "milieu : post write-back"
    );
}

#[test]
fn ldmia_liste_vide_reculle_r0_de_0x40() {
    // Régression S1-07 (ref n°227) : LDMIA à liste vide -> Rb + 0x40.
    let mut cpu = une_machine_thumb(&[0xC800]); // LDMIA r0!, {}
    cpu.registers_mut().set(0, 0x0300_2000);
    // Le test dépose l'adresse de la suite dans [base] : le LDM vide la
    // recharge dans le PC (quirk ARM7).
    cpu.bus_mut().write32(0x0300_2000, ROM_BASE + 8);

    cpu.step_instruction();
    assert_eq!(
        cpu.registers().get(0),
        Some(0x0300_2040),
        "write-back de 0x40"
    );
    assert_eq!(cpu.registers().pc(), ROM_BASE + 8, "PC <- [base]");
}

#[test]
fn ldrsh_impair_se_comporte_comme_ldrsb() {
    // Régression S1-07 (ref n°212) : LDRSH impair = octet exact signé.
    let mut cpu = une_machine_thumb(&[0x5E42]); // LDRSH r2, [r0, r1]
    cpu.registers_mut().set(0, IWRAM_BASE + 0x10);
    cpu.registers_mut().set(1, 1);
    cpu.bus_mut().write16(IWRAM_BASE + 0x10, 0xFF00);

    cpu.step_instruction();
    assert_eq!(cpu.registers().get(2), Some(0xFFFF_FFFF));
}

#[test]
fn branch_exchange_retourne_en_mode_arm() {
    // BX lr avec un LR aligné sur mot -> T = 0, PC aligné sur 4.
    let mut cpu = une_machine_thumb(&[0x4770]);
    cpu.registers_mut().set(14, ROM_BASE + 8);

    cpu.step_instruction();

    assert_eq!(cpu.registers().pc(), ROM_BASE + 8);
    assert!(!cpu.registers().flag(FLAG_T));
}

#[test]
fn add_sp_au_dela_de_255_deplace_vraiment_la_pile() {
    // Régression S2-10 (suite.gba) : `add sp, #476` (imm7 ×4 > 255) était
    // silencieusement tronqué à 0 -> l'épilogue poppait depuis les variables
    // locales -> bx 0xFFFFBEEF. Le champ imm doit tenir jusqu'à 508.
    let mut cpu = une_machine_thumb(&[0xB077]); // add sp, #476
    cpu.registers_mut().set(13, 0x0300_7B0C);

    cpu.step_instruction();

    assert_eq!(
        cpu.registers().get(13),
        Some(0x0300_7B0C + 476),
        "add sp, #476 doit avancer SP de 476 octets"
    );
}

#[test]
fn sub_sp_au_dela_de_255_recale_vraiment_la_pile() {
    // Symétrique : SUB sp, #508 (maximum de l'encodage imm7 ×4).
    let mut cpu = une_machine_thumb(&[0xB0FF]); // sub sp, #508
    cpu.registers_mut().set(13, 0x0300_7F00);

    cpu.step_instruction();

    assert_eq!(
        cpu.registers().get(13),
        Some(0x0300_7F00 - 508),
        "sub sp, #508 doit reculer SP de 508 octets"
    );
}

/// Coûts **MUL Thumb** — GBATEK « 1S+mI », mGBA
/// `ARM_WAIT_SMUL(cpu->gprs[rd], 0)` : le comptage dépend de **Rd
/// original** (le multiplicande conservé), pas de Rs.
///
/// WAITCNT = 0 → ROM Thumb : `S16 = 2`, `N16 = 4`, donc `N − S = 2` —
/// ajouté par mGBA (`activeNonseqCycles16 - activeSeqCycles16`) même
/// sans accès de données. Total = `1 + 2 + m + 2`.
#[test]
fn mul_thumb_coute_1_plus_s_plus_m_plus_penalite() {
    // MUL r0, r1 (format 4, op = 1101) : Rd = r0, Rs = r1.
    let mut cpu = une_machine_thumb(&[0x4348]);
    cpu.registers_mut().set(0, 0x1200_0000); // 31:8 ni nuls ni tous à 1
    assert_eq!(
        cpu.step_instruction(),
        9,
        "MUL Thumb Rd=0x12000000 -> m=4 : 1 + 2 + 4 + 2"
    );

    let mut cpu = une_machine_thumb(&[0x4348]);
    cpu.registers_mut().set(0, 0xFFFF_FFFF); // signé : 31:8 tous à 1
    assert_eq!(
        cpu.step_instruction(),
        6,
        "MUL Thumb Rd=0xFFFFFFFF -> m=1 : 1 + 2 + 1 + 2"
    );
}
