//! Tests d'acceptation du décodeur **Thumb 16-bit** (ticket S1-04).
//!
//! Périmètre `@qa-reviewer`. Spécification : GBATEK / ARM ARM — tous les
//! encodages ont été vérifiés contre un désassembleur de référence (Capstone).
//! La branche `feat/cpu-decode` retire les `#[ignore = "WIP"]` : ces tests
//! tournent désormais à chaque exécution des garde-fous.

use gba_cpu::{HalfAccess, HiOp, Instruction, ShiftOp, ThumbAluOp, ThumbKind, decode_thumb};

#[test]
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
fn add_registre_avec_imm_3_bits() {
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
fn add_et_sub_registres() {
    // ADDS r2, r0, #5 puis SUBS r2, r0, r5 (format 2).
    assert_eq!(
        decode_thumb(0x1D42),
        Instruction::Thumb(ThumbKind::AddSubtract {
            subtract: false,
            immediate: true,
            rn_or_imm: 5,
            rs: 0,
            rd: 2,
        })
    );
    assert_eq!(
        decode_thumb(0x1B42),
        Instruction::Thumb(ThumbKind::AddSubtract {
            subtract: true,
            immediate: false,
            rn_or_imm: 5,
            rs: 0,
            rd: 2,
        })
    );
}

#[test]
fn mov_cmp_add_sub_avec_imm_8_bits() {
    // Formats 3 : MOV/CMP/ADD/SUB r1, #0x42.
    assert_eq!(
        decode_thumb(0x2042),
        Instruction::Thumb(ThumbKind::MoveCompareAddSubtract {
            op: gba_cpu::AluOp::Mov,
            rd: 0,
            imm: 0x42,
        })
    );
    assert_eq!(
        decode_thumb(0x2942),
        Instruction::Thumb(ThumbKind::MoveCompareAddSubtract {
            op: gba_cpu::AluOp::Cmp,
            rd: 1,
            imm: 0x42,
        })
    );
    assert_eq!(
        decode_thumb(0x3142),
        Instruction::Thumb(ThumbKind::MoveCompareAddSubtract {
            op: gba_cpu::AluOp::Add,
            rd: 1,
            imm: 0x42,
        })
    );
    assert_eq!(
        decode_thumb(0x3942),
        Instruction::Thumb(ThumbKind::MoveCompareAddSubtract {
            op: gba_cpu::AluOp::Sub,
            rd: 1,
            imm: 0x42,
        })
    );
}

#[test]
fn operations_alu_registre() {
    // Format 4 : EORS / BICS / RSBS (NEG) / MULS r2, r0.
    assert_eq!(
        decode_thumb(0x4042),
        Instruction::Thumb(ThumbKind::AluOperation {
            op: ThumbAluOp::Eor,
            rs: 0,
            rd: 2,
        })
    );
    assert_eq!(
        decode_thumb(0x4382),
        Instruction::Thumb(ThumbKind::AluOperation {
            op: ThumbAluOp::Bic,
            rs: 0,
            rd: 2,
        })
    );
    assert_eq!(
        decode_thumb(0x4241),
        Instruction::Thumb(ThumbKind::AluOperation {
            op: ThumbAluOp::Neg,
            rs: 0,
            rd: 1,
        })
    );
    assert_eq!(
        decode_thumb(0x4342),
        Instruction::Thumb(ThumbKind::AluOperation {
            op: ThumbAluOp::Mul,
            rs: 0,
            rd: 2,
        })
    );
}

#[test]
fn registres_hauts_mov() {
    // MOV r8, r8 (H1 = H2 = 1) : Rd = H1<<4 | bits 2:0, Rs = H2<<4 | bits 5:3.
    assert_eq!(
        decode_thumb(0x46C0),
        Instruction::Thumb(ThumbKind::HiRegisterOperation {
            op: HiOp::Mov,
            rd: 8,
            rs: 8,
        })
    );
    assert_eq!(
        decode_thumb(0x4688),
        Instruction::Thumb(ThumbKind::HiRegisterOperation {
            op: HiOp::Mov,
            rd: 8,
            rs: 1,
        })
    );
    assert_eq!(
        decode_thumb(0x4611),
        Instruction::Thumb(ThumbKind::HiRegisterOperation {
            op: HiOp::Mov,
            rd: 1,
            rs: 2,
        })
    );
}

#[test]
fn branch_exchange() {
    // BX lr (op = 11, Rm = bits 6:3 = 0b1110) puis BX r8.
    assert_eq!(
        decode_thumb(0x4770),
        Instruction::Thumb(ThumbKind::BranchExchange { rm: 14 })
    );
    assert_eq!(
        decode_thumb(0x4741),
        Instruction::Thumb(ThumbKind::BranchExchange { rm: 8 })
    );
}

#[test]
fn chargement_relative_au_pc() {
    // LDR r0, [PC, #0] puis LDR r2, [PC, #0x108] (imm8 ×4 = 0x108).
    assert_eq!(
        decode_thumb(0x4800),
        Instruction::Thumb(ThumbKind::PcRelativeLoad { rd: 0, imm: 0 })
    );
    assert_eq!(
        decode_thumb(0x4A42),
        Instruction::Thumb(ThumbKind::PcRelativeLoad { rd: 2, imm: 0x0108 })
    );
}

#[test]
fn load_store_registre_offset() {
    // STR r2, [r0, r1] (format 7, L = 0, B = 0).
    assert_eq!(
        decode_thumb(0x5042),
        Instruction::Thumb(ThumbKind::LoadStoreRegisterOffset {
            load: false,
            byte: false,
            ro: 1,
            rb: 0,
            rd: 2,
        })
    );
    // STRB r2, [r0, #1] (format 9, B = 1, imm5 = 1).
    assert_eq!(
        decode_thumb(0x7042),
        Instruction::Thumb(ThumbKind::LoadStoreImmOffset {
            load: false,
            byte: true,
            imm5: 1,
            rb: 0,
            rd: 2,
        })
    );
    // STR r2, [r0, #0x44] (format 9, imm5 = 0x44 / 4 = 17).
    assert_eq!(
        decode_thumb(0x6442),
        Instruction::Thumb(ThumbKind::LoadStoreImmOffset {
            load: false,
            byte: false,
            imm5: 17,
            rb: 0,
            rd: 2,
        })
    );
    // LDR r0, [r0] (format 9, L = 1).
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
fn load_store_demi_mot_registre() {
    // Format 8 : STRH / LDRSB / LDRH / LDRSH r2, [r0, r1].
    assert_eq!(
        decode_thumb(0x5242),
        Instruction::Thumb(ThumbKind::LoadStoreHalfwordReg {
            access: HalfAccess::StoreHalf,
            ro: 1,
            rb: 0,
            rd: 2,
        })
    );
    assert_eq!(
        decode_thumb(0x5642),
        Instruction::Thumb(ThumbKind::LoadStoreHalfwordReg {
            access: HalfAccess::LoadSignedByte,
            ro: 1,
            rb: 0,
            rd: 2,
        })
    );
    assert_eq!(
        decode_thumb(0x5A42),
        Instruction::Thumb(ThumbKind::LoadStoreHalfwordReg {
            access: HalfAccess::LoadHalf,
            ro: 1,
            rb: 0,
            rd: 2,
        })
    );
    assert_eq!(
        decode_thumb(0x5E42),
        Instruction::Thumb(ThumbKind::LoadStoreHalfwordReg {
            access: HalfAccess::LoadSignedHalf,
            ro: 1,
            rb: 0,
            rd: 2,
        })
    );
}

#[test]
fn load_store_demi_mot_offset_imm() {
    // STRH r0, [r0, #0] (format 11) puis LDRH r2, [r0, #2] (imm5 = 1, ×2).
    assert_eq!(
        decode_thumb(0x8000),
        Instruction::Thumb(ThumbKind::LoadStoreHalfword {
            access: HalfAccess::StoreHalf,
            imm5: 0,
            rb: 0,
            rd: 0,
        })
    );
    assert_eq!(
        decode_thumb(0x8842),
        Instruction::Thumb(ThumbKind::LoadStoreHalfword {
            access: HalfAccess::LoadHalf,
            imm5: 1,
            rb: 0,
            rd: 2,
        })
    );
}

#[test]
fn load_store_sp_relative() {
    // STR r0, [sp, #0x108] puis LDR r0, [sp, #0x108] (imm8 brut = 0x42, ×4).
    assert_eq!(
        decode_thumb(0x9042),
        Instruction::Thumb(ThumbKind::SpRelativeLoadStore {
            load: false,
            rd: 0,
            imm: 0x42,
        })
    );
    assert_eq!(
        decode_thumb(0x9842),
        Instruction::Thumb(ThumbKind::SpRelativeLoadStore {
            load: true,
            rd: 0,
            imm: 0x42,
        })
    );
}

#[test]
fn calcul_d_adresse_pc_et_sp() {
    // ADR r0, #0 puis ADD r0, sp, #0 (format 12).
    assert_eq!(
        decode_thumb(0xA000),
        Instruction::Thumb(ThumbKind::LoadAddress {
            sp_relative: false,
            rd: 0,
            imm: 0,
        })
    );
    assert_eq!(
        decode_thumb(0xA800),
        Instruction::Thumb(ThumbKind::LoadAddress {
            sp_relative: true,
            rd: 0,
            imm: 0,
        })
    );
}

#[test]
fn ajustement_du_pointeur_de_pile() {
    // SUB sp, #0x10 (imm7 = 4, ×4 = 16).
    assert_eq!(
        decode_thumb(0xB084),
        Instruction::Thumb(ThumbKind::AddAdjustSp {
            subtract: true,
            imm: 0x10,
        })
    );
    // ADD sp, #476 (imm7 = 119, ×4 = 476 > 255) : l'encodage imm7 ×4 va
    // jusqu'à 508 — la valeur ne doit PAS être tronquée dans un u8.
    // Régression S2-10 : try_from(u8) échouait -> unwrap_or(0) rendait
    // `add sp, #476` invisible (SP inchangé -> épilette lisait les variables
    // locales -> bx 0xFFFFBEEF dans suite.gba).
    assert_eq!(
        decode_thumb(0xB077),
        Instruction::Thumb(ThumbKind::AddAdjustSp {
            subtract: false,
            imm: 476,
        }),
        "ADD sp, #476 (max de l'encodage : 508)"
    );
    // Le maximum absolu de l'encodage (imm7 = 127 -> 508).
    assert_eq!(
        decode_thumb(0xB07F),
        Instruction::Thumb(ThumbKind::AddAdjustSp {
            subtract: false,
            imm: 508,
        })
    );
}

#[test]
fn push_et_pop() {
    // PUSH {LR} (extra = R = 1) puis POP {..., PC} (extra = 1).
    assert_eq!(
        decode_thumb(0xB500),
        Instruction::Thumb(ThumbKind::PushPop {
            pop: false,
            registers: 0,
            extra: true,
        })
    );
    assert_eq!(
        decode_thumb(0xBCFF),
        Instruction::Thumb(ThumbKind::PushPop {
            pop: true,
            registers: 0xFF,
            extra: false,
        })
    );
    assert_eq!(
        decode_thumb(0xBDFF),
        Instruction::Thumb(ThumbKind::PushPop {
            pop: true,
            registers: 0xFF,
            extra: true,
        })
    );
}

#[test]
fn transferts_de_bloc() {
    // STMIA r1!, {r1-r7} puis LDMIA r1!, {r0} (format 15).
    assert_eq!(
        decode_thumb(0xC1FE),
        Instruction::Thumb(ThumbKind::MultipleLoadStore {
            load: false,
            rb: 1,
            registers: 0xFE,
        })
    );
    assert_eq!(
        decode_thumb(0xC901),
        Instruction::Thumb(ThumbKind::MultipleLoadStore {
            load: true,
            rb: 1,
            registers: 0x01,
        })
    );
}

#[test]
fn branchement_conditionnel_et_inconditionnel() {
    // BEQ +0 (cond = EQ) puis B +0 (format 16).
    assert_eq!(
        decode_thumb(0xD000),
        Instruction::Thumb(ThumbKind::ConditionalBranch {
            cond: gba_cpu::Condition::Eq,
            offset: 0,
        })
    );
    assert_eq!(
        decode_thumb(0xE000),
        Instruction::Thumb(ThumbKind::Branch { offset: 0 })
    );
}

#[test]
fn interruption_logicielle() {
    // SWI 0 (format 16).
    assert_eq!(
        decode_thumb(0xDF00),
        Instruction::Thumb(ThumbKind::SoftwareInterrupt { comment: 0 })
    );
}

#[test]
fn branch_avec_liaison_sur_deux_demi_mots() {
    // Les deux moitiés d'un BL : préfixe (1111 0) puis suffixe (1111 1).
    assert_eq!(
        decode_thumb(0xF000),
        Instruction::Thumb(ThumbKind::BranchLinkPrefix { offset: 0 })
    );
    assert_eq!(
        decode_thumb(0xF800),
        Instruction::Thumb(ThumbKind::BranchLinkSuffix { offset: 0 })
    );
}

#[test]
fn suffixe_bl_est_non_signe() {
    // Régression S1-07 : la moitié basse d'un BL n'est JAMAIS signée (le
    // signe vit dans la moitié haute) — F7FF FFFB doit valoir +4086 et non
    // -10 (cible 0x0800054E depuis 0x08000554).
    assert_eq!(
        decode_thumb(0xFFFB),
        Instruction::Thumb(ThumbKind::BranchLinkSuffix { offset: 0x0FF6 })
    );
    assert_eq!(
        decode_thumb(0xF800),
        Instruction::Thumb(ThumbKind::BranchLinkSuffix { offset: 0 })
    );
    // Le préfixe, lui, est signé et poids fort : 0x7FF -> -4096.
    assert_eq!(
        decode_thumb(0xF7FF),
        Instruction::Thumb(ThumbKind::BranchLinkPrefix { offset: -4096 })
    );
}

#[test]
fn condition_reservee_retourne_undecoded() {
    // cond = 0b1110 est indéfinie en format 15 (B conditionnel).
    assert_eq!(decode_thumb(0xDE00), Instruction::Undecoded(0xDE00));
}

#[test]
fn decode_thumb_est_pure_et_totale() {
    for halfword in [0x0000, 0xFFFF, 0x46C0, 0x1234] {
        assert_eq!(decode_thumb(halfword), decode_thumb(halfword));
    }
}
