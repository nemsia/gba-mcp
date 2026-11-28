//! Tests d'acceptation du décodeur **ARM 32-bit** (ticket S1-03).
//!
//! Périmètre `@qa-reviewer`. Spécification : GBATEK / ARM ARM — les vecteurs
//! ci-dessous sont écrits **avant** l'implémentation (TDD) et restent
//! `#[ignore = "WIP"]` tant que `gba_cpu::decode_arm` est un stub
//! (`feat/cpu-decode-arm` de `@dev-core`).

use gba_cpu::{AluOp, ArmKind, Condition, Instruction, Operand, Shift, decode_arm};

#[test]
#[ignore = "WIP"]
fn mov_immediat_sans_drapeaux() {
    // MOV r0, #0x42 — cond = AL, S = 0.
    assert_eq!(
        decode_arm(0xE3A0_0042),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::DataProcessing {
                op: AluOp::Mov,
                set_flags: false,
                rn: 0,
                rd: 0,
                operand: Operand::Immediate(0x42),
            },
        }
    );
}

#[test]
#[ignore = "WIP"]
fn movs_immediat_positionne_les_drapeaux() {
    // MOVS r0, #0x42 — S = 1.
    assert_eq!(
        decode_arm(0xE3B0_0042),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::DataProcessing {
                op: AluOp::Mov,
                set_flags: true,
                rn: 0,
                rd: 0,
                operand: Operand::Immediate(0x42),
            },
        }
    );
}

#[test]
#[ignore = "WIP"]
fn add_registre_avec_barrel_shifter() {
    // ADD r2, r1, r3, LSL #0.
    assert_eq!(
        decode_arm(0xE081_2003),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::DataProcessing {
                op: AluOp::Add,
                set_flags: false,
                rn: 1,
                rd: 2,
                operand: Operand::Register {
                    rm: 3,
                    shift: Shift::Lsl(0),
                },
            },
        }
    );
}

#[test]
#[ignore = "WIP"]
fn cmp_immediat_force_le_bit_s() {
    // CMP r0, #0 — opcode Cmp, S = 1 imposé.
    assert_eq!(
        decode_arm(0xE350_0000),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::DataProcessing {
                op: AluOp::Cmp,
                set_flags: true,
                rn: 0,
                rd: 0,
                operand: Operand::Immediate(0),
            },
        }
    );
}

#[test]
#[ignore = "WIP"]
fn condition_ne_sur_un_branchement() {
    // BNE +0 — cond = NE.
    assert_eq!(
        decode_arm(0x1AFF_FFFF),
        Instruction::Arm {
            cond: Condition::Ne,
            kind: ArmKind::Branch {
                link: false,
                offset: -4,
            },
        }
    );
}

#[test]
#[ignore = "WIP"]
fn branche_avec_et_sans_liaison() {
    // B +0 puis BL +0 (imm24 = 0 -> offset 0 octet).
    assert_eq!(
        decode_arm(0xEA00_0000),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::Branch {
                link: false,
                offset: 0,
            },
        }
    );
    assert_eq!(
        decode_arm(0xEB00_0000),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::Branch {
                link: true,
                offset: 0,
            },
        }
    );
}

#[test]
#[ignore = "WIP"]
fn branch_exchange_vers_le_registre_lien() {
    // BX lr.
    assert_eq!(
        decode_arm(0xE12F_FF1E),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::BranchExchange { rm: 14 },
        }
    );
}

#[test]
#[ignore = "WIP"]
fn lecture_du_cpsr_via_mrs() {
    // MRS r0, CPSR.
    assert_eq!(
        decode_arm(0xE10F_0000),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::MoveFromStatus { to_spsr: false },
        }
    );
}

#[test]
#[ignore = "WIP"]
fn interruption_logicielle() {
    // SWI 0.
    assert_eq!(
        decode_arm(0xEF00_0000),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::SoftwareInterrupt { comment: 0 },
        }
    );
}

#[test]
#[ignore = "WIP"]
fn encodages_inconnus_retournent_undecoded() {
    // Coprocesseur : absent du matériel GBA (aucun CP15).
    assert_eq!(decode_arm(0xEE00_0000), Instruction::Undecoded(0xEE00_0000));
    // Motif ARM7 « indéfini ».
    assert_eq!(decode_arm(0xE7F0_00F0), Instruction::Undecoded(0xE7F0_00F0));
}

#[test]
#[ignore = "WIP"]
fn decode_arm_est_pure_et_totale() {
    // Même entrée -> même sortie, sans effet de bord (désassembleur live).
    for word in [0x0000_0000, 0xFFFF_FFFF, 0xE3A0_0042, 0x1234_5678] {
        assert_eq!(decode_arm(word), decode_arm(word));
    }
}
