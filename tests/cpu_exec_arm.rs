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
fn cmp_avec_pc_comme_rd_restaure_le_cpsr() {
    // Régression S1-07 (ref n°234 « Bad CMP change the mode ») :
    // TST/TEQ/CMP/CMN avec Rd = 15 et S restaure CPSR <- SPSR.
    let mut cpu = une_machine(&[
        0xE329_F011, // MSR CPSR, #0x11 (mode FIQ)
        0xE369_F01F, // MSR SPSR, #0x1F (mode System)
        0xE15F_F000, // CMP PC, PC, R0  (Rd = 15, S = 1)
    ]);
    cpu.step_instruction();
    assert_eq!(
        cpu.registers().mode(),
        gba_cpu::CpuMode::Fiq,
        "bascule en FIQ"
    );

    cpu.step_instruction();
    cpu.step_instruction();
    assert_eq!(
        cpu.registers().mode(),
        gba_cpu::CpuMode::System,
        "le CMP « bad » doit restaurer CPSR depuis SPSR"
    );
    // Le pipeline n'est pas vidé : PC avance de 4.
    assert_eq!(cpu.registers().pc(), ROM_BASE + 12);
}

#[test]
fn ldm_liste_vide_ecrit_un_retour_de_64_octets() {
    // Régression S1-07 (ref n°227) : LDMIA avec liste vide avance Rn de 0x40.
    let mut cpu = une_machine(&[0xE8B0_0000]); // LDMIA r0!, {}
    cpu.registers_mut().set(0, 0x0300_1000);
    cpu.bus_mut().write32(0x0300_1000, ROM_BASE + 0x40);

    cpu.step_instruction();
    assert_eq!(
        cpu.registers().get(0),
        Some(0x0300_1040),
        "write-back de 0x40"
    );
    assert_eq!(cpu.registers().pc(), ROM_BASE + 0x40, "PC <- [base]");
}

#[test]
fn swap_mot_echange_registre_et_memoire() {
    // Régression S1-07 (ref n°450) : SWP lit l'ancienne valeur et écrit la
    // nouvelle (Rd = bits 15:12, Rn = bits 19:16).
    let mem = IWRAM_BASE + 0x3000;
    let mut cpu = une_machine(&[0xE3E0_0000, 0xE58B_0000, 0xE10B_1090]);
    // MVN r0, #0 ; STR r0, [r11] ; SWP r1, r0, [r11]
    cpu.registers_mut().set(11, mem);
    cpu.step_instruction();
    cpu.step_instruction();
    cpu.step_instruction();

    assert_eq!(
        cpu.registers().get(1),
        Some(0xFFFF_FFFF),
        "SWP lit l'ancienne valeur"
    );
    assert_eq!(
        cpu.bus_mut().read32(mem),
        0xFFFF_FFFF,
        "SWP écrit la nouvelle"
    );
}

#[test]
fn swap_octet_ne_touch_qu_un_octet() {
    // Régression S1-07 (ref n°451) : SWPB.
    let mem = IWRAM_BASE + 0x3000;
    let mut cpu = une_machine(&[0xE3E0_0000, 0xE58B_0000, 0xE14B_1090]);
    cpu.registers_mut().set(11, mem);
    cpu.step_instruction();
    cpu.step_instruction();
    cpu.step_instruction();

    assert_eq!(cpu.registers().get(1), Some(0xFF), "ancien octet");
    assert_eq!(cpu.bus_mut().read32(mem), 0xFFFF_FFFF, "mot intact");
}

#[test]
fn swap_mal_aligne_pivote_la_lecture() {
    // Régression S1-07 (ref n°452) : SWP en adresse impaire = lecture
    // pivotée (LDR) + écriture alignée.
    let mem = IWRAM_BASE + 0x3000;
    let mut cpu = une_machine(&[
        0xE3A0_0020, // MOV r0, #32
        0xE3A0_1040, // MOV r1, #64
        0xE58B_1000, // STR r1, [r11]
        0xE28B_2001, // ADD r2, r11, #1
        0xE102_3090, // SWP r3, r0, [r2]
    ]);
    cpu.registers_mut().set(11, mem);
    for _ in 0..5 {
        cpu.step_instruction();
    }

    assert_eq!(
        cpu.registers().get(3),
        Some(0x4000_0000),
        "lecture pivotée ror 8"
    );
    assert_eq!(
        cpu.bus_mut().read32(mem),
        0x0000_0020,
        "écriture alignée brute"
    );
}

#[test]
fn stmia_liste_vide_ecrit_fetch_plus_12() {
    // Régression S1-07 (ref n°515 « STMIA empty rlist ») : le STM vide
    // dépose la valeur « PC + 12 » à [base] (la ROM la compare ensuite à un
    // MOV PC subséquent) et repousse la base de 0x40.
    let base = IWRAM_BASE + 0x300;
    let mut cpu = une_machine(&[0xE8A0_0000]); // STMIA r0!, {}
    cpu.registers_mut().set(0, base);

    cpu.step_instruction();
    assert_eq!(
        cpu.bus_mut().read32(base),
        ROM_BASE + 12,
        "PC + 12 à [base]"
    );
    assert_eq!(
        cpu.registers().get(0),
        Some(base + 0x40),
        "write-back de 0x40"
    );
}

#[test]
fn stm_avec_pc_stocke_fetch_plus_12() {
    // Régression S1-07 (ref n°510 « Store PC + 4 »).
    let pile = IWRAM_BASE + 0x200;
    let mut cpu = une_machine(&[0xE92B_8001, 0xE1A0_000F, 0xE8BB_0006]);
    // STMDB r11!, {r0, pc} ; MOV r0, pc ; LDMIA r11!, {r1, r2}
    cpu.registers_mut().set(11, pile);
    cpu.registers_mut().set(0, 0x1234_5678);

    cpu.step_instruction(); // STM : [pile-8] = r0, [pile-4] = fetch + 12
    cpu.step_instruction(); // MOV r0, pc -> ROM_BASE + 4 + 8
    cpu.step_instruction(); // LDM : r1 = ancien r0, r2 = PC stocké

    assert_eq!(cpu.registers().get(1), Some(0x1234_5678));
    assert_eq!(
        cpu.registers().get(2),
        Some(ROM_BASE + 12),
        "STM de R15 = fetch + 12"
    );
    assert_eq!(
        cpu.registers().get(0),
        Some(ROM_BASE + 12),
        "MOV lit fetch + 8"
    );
    assert_eq!(
        cpu.registers().get(11),
        Some(pile),
        "STMDB repousse de 2 mots, le LDMIA les retire (retour à la base)"
    );
    assert_eq!(cpu.registers().get(1), Some(0x1234_5678), "r1 = ancien r0");
}

#[test]
fn stm_avec_anticip_de_banque_utilisateur() {
    // Régression S1-07 (ref n°511) : `stmdb r0, {r8, r9}^` écrit les
    // registres USER (r8 = 32), pas ceux du mode courant (r8 = 64 en FIQ).
    let base = IWRAM_BASE + 0x100;
    let mut cpu = une_machine(&[0xE329_F011, 0xE940_0300]);
    // MSR CPSR, #0x11 (FIQ) ; STMDB r0, {r8, r9}^
    cpu.registers_mut().set(0, base);
    cpu.registers_mut().set(8, 32); // banque USER
    cpu.registers_mut().set(9, 33);

    cpu.step_instruction();
    assert_eq!(cpu.registers().mode(), gba_cpu::CpuMode::Fiq);
    cpu.registers_mut().set(8, 64); // banque FIQ
    cpu.registers_mut().set(9, 65);

    cpu.step_instruction();
    assert_eq!(cpu.bus_mut().read32(base - 8), 32, "r8 USER stocké");
    assert_eq!(cpu.bus_mut().read32(base - 4), 33, "r9 USER stocké");
    assert_eq!(cpu.registers().get(8), Some(64), "r8 FIQ intact");
    assert_eq!(cpu.registers().get(0), Some(base), "sans write-back (W=0)");
}

#[test]
fn strh_impair_ecrit_sur_ladresse_paire() {
    // Régression S1-07 (ref n°407 « Aligned store halfword »).
    let mut cpu = une_machine(&[0xE3A0_0020, 0xE1C1_00B1]); // MOV r0,#32 ; STRH r0,[r1,#1]
    cpu.registers_mut().set(1, IWRAM_BASE + 0x10);
    cpu.step_instruction();
    cpu.step_instruction();

    assert_eq!(
        cpu.bus_mut().read16(IWRAM_BASE + 0x10),
        0x0020,
        "écrit aligné"
    );
    assert_eq!(
        cpu.bus_mut().read16(IWRAM_BASE + 0x12),
        0,
        "rien à l'adresse +2"
    );
}

#[test]
fn toutes_les_piles_de_mode_sont_semees_au_chargement() {
    // Régression S1-07 (divergence arm.gba) : un test qui bascule en FIQ
    // (`msr cpsr_c, #0x11`) doit trouver SP_fiq initialisé par le BIOS.
    let mut cpu = une_machine(&[0xE1A0_0000]);
    let attendues = [
        (gba_cpu::CpuMode::Fiq, gba_cpu::FIQ_STACK),
        (gba_cpu::CpuMode::Irq, gba_cpu::IRQ_STACK),
        (gba_cpu::CpuMode::Supervisor, gba_cpu::SVC_STACK),
        (gba_cpu::CpuMode::Abort, gba_cpu::ABT_STACK),
        (gba_cpu::CpuMode::Undefined, gba_cpu::UND_STACK),
        (gba_cpu::CpuMode::System, gba_cpu::USER_STACK),
    ];
    for (mode, pile) in attendues {
        cpu.registers_mut().switch_mode(mode);
        assert_eq!(cpu.registers().sp(), pile, "SP non initialisé en {mode:?}");
    }
}

#[test]
fn ldrsh_impair_se_comporte_comme_ldrsb() {
    // Régression S1-07 (ref Thumb n°212) : LDRSH sur adresse impaire charge
    // le octet exact et étend son signe (ARM7).
    // Forme immédiate : LDRSH r2, [r1, #1] (adresse impaire).
    let mut cpu = une_machine(&[0xE1D1_20F1]);
    cpu.registers_mut().set(1, IWRAM_BASE + 0x10);
    cpu.bus_mut().write16(IWRAM_BASE + 0x10, 0xFF00);

    cpu.step_instruction();
    assert_eq!(cpu.registers().get(2), Some(0xFFFF_FFFF), "impair -> LDRSB");

    // Adresse paire : étendue de signe du demi-mot.
    let mut cpu = une_machine(&[0xE1D1_20F0]); // LDRSH r2, [r1]
    cpu.registers_mut().set(1, IWRAM_BASE + 0x10);
    cpu.bus_mut().write16(IWRAM_BASE + 0x10, 0xFF00);
    cpu.step_instruction();
    assert_eq!(
        cpu.registers().get(2),
        Some(0xFFFF_FF00),
        "pair -> signe du half"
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

/// Coût d'une instruction ARM en ROM (WAITCNT = 0 → S32 = 5).
///
/// **Régression S2-12** : `step_instruction` relisait l'opcode avec
/// `read32(fetch)` **après** `set_speculative(false)`, alors que le mot
/// avait déjà été lu dans la fenêtre spéculative. Ce second fetch était
/// alors comptabilisé comme un accès de données (`N + 2` = 9) plus la
/// pénalité `N − S` (= 2) : la instruction coûtait **17 cycles au lieu
/// de 6**, soit `2×N16 + 3` de trop par instruction ARM — mesuré sur la
/// suite Timing (`nop` ARM : Got 17 vs 6), 1716 → 1262 échecs après
/// correctif.
///
/// Le chemin Thumb était épargné : il réutilise le `raw` déjà lu.
#[test]
fn une_instruction_arm_en_rom_coute_1_plus_s32() {
    // MOV r0, r0 (nop) en tête de ROM — ADR-004 §3.
    let mut cpu = une_machine(&[0xE1A0_0000]);

    let cycles = cpu.step_instruction();

    assert_eq!(
        cycles, 6,
        "1 (interne) + S32 ROM (WAITCNT=0 → 5) : le fetch spéculatif \
         ne doit PAS être recompté comme accès de données"
    );
}

#[test]
fn run_frame_consomme_une_trame_complete() {
    // Le programme est du MOV inoffensif : la trame doit se terminer au bout
    // de 280 896 cycles (228 scanlines x 1232), jamais en boucle infinie.
    let mut cpu = une_machine(&[0xE1A0_0000]);

    let cycles = cpu.run_frame();

    // Waitstates réels (S2-12) : l'instruction qui franchit la frontière
    // de trame la dépasse de son coût — la borne garantit l'absence de
    // dérive.
    assert!(
        (CYCLES_PER_FRAME..CYCLES_PER_FRAME + 64).contains(&cycles),
        "trame consommée en {cycles} cycles (attendu {CYCLES_PER_FRAME}±64)"
    );
    assert_eq!(cpu.cycle(), cycles, "le compteur suit les cycles rendus");
}

#[test]
fn la_ram_n_est_pas_touchee_par_le_chargement_de_rom() {
    let mut cpu = une_machine(&[0xE1A0_0000]);

    assert_eq!(cpu.bus_mut().read32(IWRAM_BASE), 0);
    assert_eq!(cpu.bus_mut().read32(0x0200_0000), 0);
    assert_eq!(cpu.bus_mut().read8(ROM_BASE), 0x00); // MOV r0, r0 -> 0x00 little-endian
}

/// Coûts **MUL / MLA / MULL** — GBATEK « Execution Time: 1S+mI ».
///
/// `m` dépend des bits de poids fort de **Rs** : 1 si les bits 31:8 sont
/// tous à 0 — ou tous à 1 en **signé** —, 2 pour 31:16, 3 pour 31:24,
/// 4 sinon. GBATEK p.12491. Les cas particuliers s'ajoutent en `+I` :
/// MLA `+1I`, UMULL/SMULL `+1I`, UMLAL/SMLAL `+2I`.
///
/// mGBA ajoute en outre l'attente **`N − S`** de la région d'exécution
/// (`DEFINE_MULTIPLY_INSTRUCTION_*` se termine par
/// `activeNonseqCycles32 - activeSeqCycles32`) **même sans accès de
/// données** — c'est ce terme que notre modèle ne comptait pas.
///
/// WAITCNT = 0 → ROM : `S32 = 5`, `N32 = 7`, donc `N − S = 2`.
/// Le total vaut donc `1 + 5 + wait + 2`.
#[test]
fn mul_arm_coute_1_plus_s_plus_m_plus_penalite() {
    // MUL r3, r2 (encodage 2 opérandes : Rs = Rd = r3).
    let mut cpu = une_machine(&[0xE003_0392]);
    cpu.registers_mut().set(3, 0x1200_0000); // 31:8 ni nuls ni tous à 1
    assert_eq!(
        cpu.step_instruction(),
        12,
        "MUL Rs=0x12000000 -> m=4 : 1 + 5 + 4 + 2"
    );

    let mut cpu = une_machine(&[0xE003_0392]);
    cpu.registers_mut().set(3, 0xFFFF_FFFF); // signé : 31:8 tous à 1
    assert_eq!(
        cpu.step_instruction(),
        9,
        "MUL Rs=0xFFFFFFFF -> m=1 (signé) : 1 + 5 + 1 + 2"
    );
}

/// MLA ajoute `+1I` au m de MUL (GBATEK : `1S+(m+1)I`).
#[test]
fn mla_ajoute_un_cycle_d_accumulation() {
    let mut cpu = une_machine(&[0xE020_2391]); // MLA r0, r1, r3, r2
    cpu.registers_mut().set(3, 0xFFFF_FFFF);

    assert_eq!(
        cpu.step_instruction(),
        10,
        "MLA : base 1 + m=1 -> 1 + 5 + 2 + 2"
    );
}

/// La règle `m` diffère entre **signé** et **non signé** : pour
/// `0xFFFFFFFF`, SMULL voit des bits 31:8 tous à 1 (`m = 1`) alors que
/// UMULL exige des zéros (`m = 4`).
#[test]
fn mull_distingue_les_regles_signee_et_non_signee() {
    let mut cpu = une_machine(&[0xE0C5_4392]); // SMULL r4, r5, r2, r3
    cpu.registers_mut().set(3, 0xFFFF_FFFF);
    assert_eq!(
        cpu.step_instruction(),
        10,
        "SMULL signé : base 1 + m=1 -> 1 + 5 + 2 + 2"
    );

    let mut cpu = une_machine(&[0xE085_4392]); // UMULL r4, r5, r2, r3
    cpu.registers_mut().set(3, 0xFFFF_FFFF);
    assert_eq!(
        cpu.step_instruction(),
        13,
        "UMULL non signé : base 1 + m=4 -> 1 + 5 + 5 + 2"
    );
}

/// UMLAL/SMLAL accumulent sur 64 bits : `+2I` (GBATEK `1S+mI+2I`).
#[test]
fn umlal_ajoute_deux_cycles_d_accumulation_64_bits() {
    let mut cpu = une_machine(&[0xE0A5_4392]); // UMLAL r4, r5, r2, r3
    cpu.registers_mut().set(3, 0xFFFF_FFFF);

    assert_eq!(
        cpu.step_instruction(),
        14,
        "UMLAL non signé : base 2 + m=4 -> 1 + 5 + 6 + 2"
    );
}

/// Le temps mort interne d'une multiplication passe par le même réglage
/// (mGBA `ARM_WAIT_SMUL` appelle `cpu->memory.stall`) : avec le prefetch
/// activé, le buffer paie l'attente et le cycle disparaît.
#[test]
fn mul_prefetch_reduit_le_temps_mort_interne() {
    // Prefetch OFF (par défaut) : 1 + S(5) + m(4) + pénalité(2) = 12.
    let mut cpu = une_machine(&[0xE003_0392]);
    cpu.registers_mut().set(3, 0x1200_0000);
    assert_eq!(cpu.step_instruction(), 12, "prefetch OFF");

    // Prefetch ON : GBAMemoryStall(4) = −2 (s = 2, n = 4) puis pénalité 2
    // -> 1 + 5 + 0 = 6.
    let mut cpu = une_machine(&[0xE003_0392]);
    cpu.registers_mut().set(3, 0x1200_0000);
    cpu.bus_mut().write16(0x0400_0204, 0x4000);
    assert_eq!(cpu.step_instruction(), 6, "prefetch ON : 1 + 5 + 0");
}
