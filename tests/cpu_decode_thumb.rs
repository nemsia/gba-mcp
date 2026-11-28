//! Tests d'acceptation du décodeur **Thumb 16-bit** (ticket S1-04).
//!
//! Périmètre `@qa-reviewer`. Spécification : GBATEK / ARM ARM — les vecteurs
//! ci-dessous sont écrits **avant** l'implémentation (TDD) et restent
//! `#[ignore = "WIP"]` tant que `gba_cpu::decode_thumb` est un stub
//! (`feat/cpu-decode-thumb` de `@dev-core`).

use gba_cpu::{AluOp, Condition, HalfAccess, HiOp, Instruction, ShiftOp, ThumbKind, decode_thumb};

#[test]
#[ignore = "WIP"]
fn decalage_immediat_a_gauche() {
    // LSL r0, r0, #0 (format 1) — aliasé « movs r0, r0 » par les
    // désassembleurs, mais l'encodage brut est bien un décalage.
    assert_eq!(
        decode_thumb(0x0000),
        Instruction::Thumb(ThumbKind::Shift {
            op: ShiftOp::Lsl,
            offset: 0,
            rs: 0,
            rd: 0,
        })
    );
}

#[test]
#[ignore = "WIP"]
fn add_imm_3_bits() {
    // ADD r0, r0, #0 (format 2, immédiat).
    assert_eq!(
        decode_thumb(0x1C00),
        Instruction::Thumb(ThumbKind::AddSubtract {
            subtract: false,
            immediate: true,
            rn_or_imm: 0,
            rs: 0,
            rd: 0,
        })
    );
}

#[test]
#[ignore = "WIP"]
fn sub_imm_3_bits() {
    // SUB r0, r0, #0 (format 2, immédiat, bit subtract = 1).
    assert_eq!(
        decode_thumb(0x1E00),
        Instruction::Thumb(ThumbKind::AddSubtract {
            subtract: true,
            immediate: true,
            rn_or_imm: 0,
            rs: 0,
            rd: 0,
        })
    );
}

#[test]
#[ignore = "WIP"]
fn mov_imm_8_bits() {
    // MOV r0, #0x42 (format 3).
    assert_eq!(
        decode_thumb(0x2042),
        Instruction::Thumb(ThumbKind::MoveCompareAddSubtract {
            op: AluOp::Mov,
            rd: 0,
            imm: 0x42,
        })
    );
}

#[test]
#[ignore = "WIP"]
fn registres_hauts_mov() {
    // MOV r8, r8 (format 5, H1 = H2 = 1).
    assert_eq!(
        decode_thumb(0x46C0),
        Instruction::Thumb(ThumbKind::HiRegisterOperation {
            op: HiOp::Mov,
            rd: 8,
            rs: 8,
        })
    );
}

#[test]
#[ignore = "WIP"]
fn branch_exchange_vers_le_registre_lien() {
    // BX lr (format 5, op = 11, Rm = bits 6:3 = 0b1110).
    assert_eq!(
        decode_thumb(0x4770),
        Instruction::Thumb(ThumbKind::BranchExchange { rm: 14 })
    );
}

#[test]
#[ignore = "WIP"]
fn chargement_relative_au_pc() {
    // LDR r0, [PC, #0] (format 6).
    assert_eq!(
        decode_thumb(0x4800),
        Instruction::Thumb(ThumbKind::PcRelativeLoad { rd: 0, imm: 0 })
    );
}

#[test]
#[ignore = "WIP"]
fn chargement_mot_offset_imm_5_bits() {
    // LDR r0, [r0, #0] (format 9).
    assert_eq!(
        decode_thumb(0x6800),
        Instruction::Thumb(ThumbKind::LoadStoreImmOffset {
            load: true,
            byte: false,
            imm5: 0,
            rb: 0,
            rd: 0,
        })
    );
}

#[test]
#[ignore = "WIP"]
fn stockage_demi_mot_offset_imm() {
    // STRH r0, [r0, #0] (format 11).
    assert_eq!(
        decode_thumb(0x8000),
        Instruction::Thumb(ThumbKind::LoadStoreHalfword {
            access: HalfAccess::StoreHalf,
            imm5: 0,
            rb: 0,
            rd: 0,
        })
    );
}

#[test]
#[ignore = "WIP"]
fn push_avec_le_registre_lien() {
    // PUSH {LR} (format 14, extra = R = 1).
    assert_eq!(
        decode_thumb(0xB500),
        Instruction::Thumb(ThumbKind::PushPop {
            pop: false,
            registers: 0,
            extra: true,
        })
    );
}

#[test]
#[ignore = "WIP"]
fn branchement_conditionnel_et_inconditionnel() {
    // BEQ +0 (format 15, cond = EQ) puis B +0 (format 16).
    assert_eq!(
        decode_thumb(0xD000),
        Instruction::Thumb(ThumbKind::ConditionalBranch {
            cond: Condition::Eq,
            offset: 0,
        })
    );
    assert_eq!(
        decode_thumb(0xE000),
        Instruction::Thumb(ThumbKind::Branch { offset: 0 })
    );
}

#[test]
#[ignore = "WIP"]
fn interruption_logicielle() {
    // SWI 0 (format 16).
    assert_eq!(
        decode_thumb(0xDF00),
        Instruction::Thumb(ThumbKind::SoftwareInterrupt { comment: 0 })
    );
}

#[test]
#[ignore = "WIP"]
fn condition_reservee_retourne_undecoded() {
    // cond = 0b1110 est indéfinie en format 15 (B conditionnel).
    assert_eq!(decode_thumb(0xDE00), Instruction::Undecoded(0xDE00));
}

#[test]
#[ignore = "WIP"]
fn decode_thumb_est_pure_et_totale() {
    for halfword in [0x0000, 0xFFFF, 0x46C0, 0x1234] {
        assert_eq!(decode_thumb(halfword), decode_thumb(halfword));
    }
}
