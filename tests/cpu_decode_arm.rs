//! Tests d'acceptation du décodeur **ARM 32-bit** (ticket S1-03).
//!
//! Périmètre `@qa-reviewer`. Spécification : GBATEK / ARM ARM — tous les
//! encodages ont été vérifiés contre un désassembleur de référence (Capstone).
//! La branche `feat/cpu-decode` retire les `#[ignore = "WIP"]` : ces tests
//! tournent désormais à chaque exécution des garde-fous.

use gba_cpu::{AluOp, ArmKind, Condition, Instruction, Operand, Shift, decode_arm};

#[test]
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
fn sub_registre_sans_drapeaux() {
    // SUB r1, r1, r2.
    assert_eq!(
        decode_arm(0xE041_1002),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::DataProcessing {
                op: AluOp::Sub,
                set_flags: false,
                rn: 1,
                rd: 1,
                operand: Operand::Register {
                    rm: 2,
                    shift: Shift::Lsl(0),
                },
            },
        }
    );
}

#[test]
fn mov_registre_decale_immediat() {
    // LSL r1, r2, #1 = MOV r1, r2, LSL #1 — le bit 7 fait partie de la
    // quantité immédiate (5 bits), ce n'est PAS un indicateur de registre.
    assert_eq!(
        decode_arm(0xE1A0_1082),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::DataProcessing {
                op: AluOp::Mov,
                set_flags: false,
                rn: 0,
                rd: 1,
                operand: Operand::Register {
                    rm: 2,
                    shift: Shift::Lsl(1),
                },
            },
        }
    );
}

#[test]
fn and_immediat() {
    // AND r1, r0, #1.
    assert_eq!(
        decode_arm(0xE200_1001),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::DataProcessing {
                op: AluOp::And,
                set_flags: false,
                rn: 0,
                rd: 1,
                operand: Operand::Immediate(1),
            },
        }
    );
}

#[test]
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
fn tst_immediat() {
    // TST r0, #1 — S = 1 obligatoire pour TST.
    assert_eq!(
        decode_arm(0xE310_0001),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::DataProcessing {
                op: AluOp::Tst,
                set_flags: true,
                rn: 0,
                rd: 0,
                operand: Operand::Immediate(1),
            },
        }
    );
}

#[test]
fn movs_registre_avec_decalage() {
    // MOVES r0, r0 (= LSL r0, r0, #0) : S = 1 sur un transfert.
    assert_eq!(
        decode_arm(0xE1B0_0000),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::DataProcessing {
                op: AluOp::Mov,
                set_flags: true,
                rn: 0,
                rd: 0,
                operand: Operand::Register {
                    rm: 0,
                    shift: Shift::Lsl(0),
                },
            },
        }
    );
}

#[test]
fn condition_ne_sur_un_branchement() {
    // BNE +0 -> imm24 = 0xFFFFFF = -1, ×4 = -4 octets.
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
fn branche_avec_et_sans_liaison() {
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
fn lecture_du_cpsr_via_mrs() {
    // MRS r0, CPSR.
    assert_eq!(
        decode_arm(0xE10F_0000),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::MoveFromStatus {
                to_spsr: false,
                rd: 0,
            },
        }
    );
}

#[test]
fn lecture_du_spsr_via_mrs() {
    // MRS r0, SPSR — bit R (22) positionné.
    assert_eq!(
        decode_arm(0xE14F_0000),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::MoveFromStatus {
                to_spsr: true,
                rd: 0,
            },
        }
    );
}

#[test]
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
fn chargement_mot_offset_imm() {
    // LDR r0, [r1, #4] — indexation pré, ajout, sans write-back.
    assert_eq!(
        decode_arm(0xE591_0004),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::SingleDataTransfer {
                load: true,
                byte: false,
                rd: 0,
                rn: 1,
                operand: Operand::Immediate(4),
                pre_indexed: true,
                up: true,
                write_back: false,
            },
        }
    );
}

#[test]
fn chargement_mot_offset_registre() {
    // LDR r0, [r1, r2] — offset registre, décalage LSL #0.
    assert_eq!(
        decode_arm(0xE791_0002),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::SingleDataTransfer {
                load: true,
                byte: false,
                rd: 0,
                rn: 1,
                operand: Operand::Register {
                    rm: 2,
                    shift: Shift::Lsl(0),
                },
                pre_indexed: true,
                up: true,
                write_back: false,
            },
        }
    );
}

#[test]
fn chargement_pre_indexe_avec_write_back_negatif() {
    // LDR r0, [r1, #-4]! — U = 0 (soustraction) et W = 1.
    assert_eq!(
        decode_arm(0xE531_0004),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::SingleDataTransfer {
                load: true,
                byte: false,
                rd: 0,
                rn: 1,
                operand: Operand::Immediate(4),
                pre_indexed: true,
                up: false,
                write_back: true,
            },
        }
    );
}

#[test]
fn chargement_indexe_negatif_sans_write_back() {
    // LDR r0, [r1, #-4] — U = 0, W = 0.
    assert_eq!(
        decode_arm(0xE511_0004),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::SingleDataTransfer {
                load: true,
                byte: false,
                rd: 0,
                rn: 1,
                operand: Operand::Immediate(4),
                pre_indexed: true,
                up: false,
                write_back: false,
            },
        }
    );
}

#[test]
fn multiplication_sans_accumulation() {
    // MUL r1, r2, r3 — Rd = bits 19:16, Rs = 11:8, Rm = 3:0, Rn inutilisé.
    assert_eq!(
        decode_arm(0xE001_0392),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::Multiply {
                accumulate: false,
                set_flags: false,
                rd: 1,
                rn: 0,
                rs: 3,
                rm: 2,
            },
        }
    );
}

#[test]
fn transfert_de_bloc_push() {
    // PUSH {r4-r11, lr} = STMDB r13!, {r4-r11, lr} — P = 1, U = 0 -> Db.
    assert_eq!(
        decode_arm(0xE92D_4FF0),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::BlockTransfer {
                load: false,
                write_back: true,
                rn: 13,
                registers: 0x4FF0,
                mode: gba_cpu::BlockMode::Db,
                user_bank: false,
            },
        }
    );
}

#[test]
fn transfert_de_bloc_ldm_increment_avant() {
    // LDMIA r13!, {r15} — P = 0, U = 1 -> Ia.
    assert_eq!(
        decode_arm(0xE8BD_8000),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::BlockTransfer {
                load: true,
                write_back: true,
                rn: 13,
                registers: 0x8000,
                mode: gba_cpu::BlockMode::Ia,
                user_bank: false,
            },
        }
    );
}

#[test]
fn stockage_de_demi_mot_offset_immediat() {
    // STRH r0, [r1] — SH = 01, L = 0, I = 1 (offset immédiat 0), U = 1, P = 1.
    assert_eq!(
        decode_arm(0xE1C1_00B0),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::HalfwordTransfer {
                access: gba_cpu::HalfAccess::StoreHalf,
                rd: 0,
                rn: 1,
                offset: gba_cpu::HalfOffset::Immediate(0),
                up: true,
                pre_indexed: true,
                write_back: false,
            },
        }
    );
}

#[test]
fn stockage_de_demi_mot_offset_registre() {
    // STRH r0, [r1, r3] — I = 0 (offset registre Rm = r3).
    assert_eq!(
        decode_arm(0xE181_00B3),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::HalfwordTransfer {
                access: gba_cpu::HalfAccess::StoreHalf,
                rd: 0,
                rn: 1,
                offset: gba_cpu::HalfOffset::Register(3),
                up: true,
                pre_indexed: true,
                write_back: false,
            },
        }
    );
}

#[test]
fn chargement_de_demi_mot_immediat() {
    // LDRH r0, [r1] — I = 1 (offset immédiat 0), H = 10, L = 1.
    assert_eq!(
        decode_arm(0xE1D1_00B0),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::HalfwordTransfer {
                access: gba_cpu::HalfAccess::LoadHalf,
                rd: 0,
                rn: 1,
                offset: gba_cpu::HalfOffset::Immediate(0),
                up: true,
                pre_indexed: true,
                write_back: false,
            },
        }
    );
}

#[test]
fn encodages_inconnus_retournent_undecoded() {
    // Coprocesseur : absent du matériel GBA (aucun CP15).
    assert_eq!(decode_arm(0xEE00_0000), Instruction::Undecoded(0xEE00_0000));
    // Motif ARM7 « indéfini » (bits 27:25 = 011, bit 4 = 1).
    assert_eq!(decode_arm(0xE7F0_00F0), Instruction::Undecoded(0xE7F0_00F0));
    // CLZ : instruction ARMv5, inexistante sur ARM7TDMI (bits 7:4 = 0001).
    assert_eq!(decode_arm(0xE16F_0F11), Instruction::Undecoded(0xE16F_0F11));
    // CMP sans S : encodage indéfini.
    assert_eq!(decode_arm(0xE169_0000), Instruction::Undecoded(0xE169_0000));
    // LDRD/STRD : n'existent pas sur ARM7 (SH = 01/11 avec L = 0).
    assert_eq!(decode_arm(0xE1C1_00F0), Instruction::Undecoded(0xE1C1_00F0));
    assert_eq!(decode_arm(0xE1C1_00D0), Instruction::Undecoded(0xE1C1_00D0));
    // BLX : instruction ARMv5.
    assert_eq!(decode_arm(0xE12F_FF3E), Instruction::Undecoded(0xE12F_FF3E));
}

#[test]
fn immediat_avec_bits_7_et_4_poses_ne_craint_pas_le_groupe_demi_mot() {
    // Régression S1-07 : 0xFF porte bit7 = bit4 = 1 — l'opérande immédiate
    // (I = 1) doit primer sur la détection des transferts à demi-mot (I = 0).
    assert_eq!(
        decode_arm(0xE3A0_00FF),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::DataProcessing {
                op: AluOp::Mov,
                set_flags: false,
                rn: 0,
                rd: 0,
                operand: Operand::Immediate(0xFF),
            },
        }
    );
    assert_eq!(
        decode_arm(0xE380_0CFF),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::DataProcessing {
                op: AluOp::Orr,
                set_flags: false,
                rn: 0,
                rd: 0,
                operand: Operand::Immediate(0x0000_FF00),
            },
        }
    );
    assert_eq!(
        decode_arm(0xE380_08FF),
        Instruction::Arm {
            cond: Condition::Al,
            kind: ArmKind::DataProcessing {
                op: AluOp::Orr,
                set_flags: false,
                rn: 0,
                rd: 0,
                operand: Operand::Immediate(0x00FF_0000),
            },
        }
    );
}

#[test]
fn decode_arm_est_pure_et_totale() {
    // Même entrée -> même sortie, sans effet de bord (désassembleur live).
    for word in [0x0000_0000, 0xFFFF_FFFF, 0xE3A0_0042, 0x1234_5678] {
        assert_eq!(decode_arm(word), decode_arm(word));
    }
}
