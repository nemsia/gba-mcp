//! Contrat et **implémentation** du décodage pur : `word -> Instruction`,
//! sans accès mémoire ni effet de bord (invariant n°1 de `gba-cpu`).
//!
//! Ce module est la source de vérité du décodage ARM 32-bit et Thumb 16-bit :
//! il sert à la fois d'entrée de l'exécuteur (`gba-cpu`) et de désassembleur
//! live (`gba-mcp`).
//!
//! # Garanties
//!
//! - **Pur** : mêmes entrées -> mêmes sorties, aucun état global ;
//! - **Total** : toute séquence d'octets produit un [`Instruction`], les
//!   encodages indéfinis/devinés donnant [`Instruction::Undecoded`] ;
//! - **Conforme GBATEK / ARM ARM** : les vecteurs d'acceptation de
//!   `tests/cpu_decode_arm.rs` et `tests/cpu_decode_thumb.rs` ont été
//!   vérifiés contre un désassembleur de référence.
//!
//! # Référence des vecteurs
//!
//! | Encodage | Instruction vérifiée |
//! | :--- | :--- |
//! | `0xE3A00042` | `mov r0, #0x42` |
//! | `0xE7910002` | `ldr r0, [r1, r2]` |
//! | `0xE92D4FF0` | `push {r4-r11, lr}` |
//! | `0x46C0` / `0x4770` | `mov r8, r8` / `bx lr` |

use serde::{Deserialize, Serialize};

/// Condition d'exécution d'une instruction ARM (`cond`, bits 31:28).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    /// EQ : Z = 1.
    Eq,
    /// NE : Z = 0.
    Ne,
    /// CS/HS : C = 1.
    Cs,
    /// CC/LO : C = 0.
    Cc,
    /// MI : N = 1.
    Mi,
    /// PL : N = 0.
    Pl,
    /// VS : V = 1.
    Vs,
    /// VC : V = 0.
    Vc,
    /// HI : C = 1 et Z = 0.
    Hi,
    /// LS : C = 0 ou Z = 1.
    Ls,
    /// GE : N = V.
    Ge,
    /// LT : N != V.
    Lt,
    /// GT : Z = 0 et N = V.
    Gt,
    /// LE : Z = 1 ou N != V.
    Le,
    /// AL : toujours.
    Al,
    /// NV : jamais (réservé, jamais exécuté).
    Nv,
}

impl Condition {
    /// Décode les 4 bits de condition.
    pub fn from_bits(bits: u32) -> Self {
        match bits & 0xF {
            0b0000 => Self::Eq,
            0b0001 => Self::Ne,
            0b0010 => Self::Cs,
            0b0011 => Self::Cc,
            0b0100 => Self::Mi,
            0b0101 => Self::Pl,
            0b0110 => Self::Vs,
            0b0111 => Self::Vc,
            0b1000 => Self::Hi,
            0b1001 => Self::Ls,
            0b1010 => Self::Ge,
            0b1011 => Self::Lt,
            0b1100 => Self::Gt,
            0b1101 => Self::Le,
            0b1110 => Self::Al,
            _ => Self::Nv,
        }
    }
}

/// Opérations du bloc *Data Processing* (ARM) et *ALU immédiat* (Thumb format 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AluOp {
    /// AND
    And,
    /// EOR
    Eor,
    /// SUB
    Sub,
    /// RSB (soustraction inverse)
    Rsb,
    /// ADD
    Add,
    /// ADC (addition avec retenue)
    Adc,
    /// SBC (soustraction avec emprunt)
    Sbc,
    /// RSC
    Rsc,
    /// TST (test bits, S = 1 obligatoire)
    Tst,
    /// TEQ (test équivalence, S = 1 obligatoire)
    Teq,
    /// CMP (comparaison, S = 1 obligatoire)
    Cmp,
    /// CMN (comparaison négative, S = 1 obligatoire)
    Cmn,
    /// ORR
    Orr,
    /// MOV (transfert)
    Mov,
    /// BIC (effacement de bits)
    Bic,
    /// MVN (transfert complémenté)
    Mvn,
}

/// Opérations ALU registre du format 4 Thumb.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThumbAluOp {
    /// AND
    And,
    /// EOR
    Eor,
    /// LSL (décalage par registre)
    Lsl,
    /// LSR (décalage par registre)
    Lsr,
    /// ASR (décalage par registre)
    Asr,
    /// ADC
    Adc,
    /// SBC
    Sbc,
    /// ROR (rotation par registre)
    Ror,
    /// TST
    Tst,
    /// NEG (= RSB #0)
    Neg,
    /// CMP
    Cmp,
    /// CMN
    Cmn,
    /// ORR
    Orr,
    /// MUL
    Mul,
    /// BIC
    Bic,
    /// MVN
    Mvn,
}

/// Mode de décalage du *Barrel Shifter*.
///
/// Pour les décalages **immédiats** : `Lsr(0)` et `Asr(0)` valent `#32`
/// (convention ARM), et `Ror(0)` est le `RRX`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shift {
    /// Décalage logique à gauche (LSL) de `u8` bits.
    Lsl(u8),
    /// Décalage logique à droite (LSR) de `u8` bits (0 = `#32`).
    Lsr(u8),
    /// Décalage arithmétique à droite (ASR) de `u8` bits (0 = `#32`).
    Asr(u8),
    /// Rotation à droite (ROR) de `u8` bits (0 = `RRX`).
    Ror(u8),
    /// LSL par registre : `u8` = numéro du registre Rs.
    LslByRegister(u8),
    /// LSR par registre : `u8` = numéro du registre Rs.
    LsrByRegister(u8),
    /// ASR par registre : `u8` = numéro du registre Rs.
    AsrByRegister(u8),
    /// ROR par registre : `u8` = numéro du registre Rs.
    RorByRegister(u8),
}

/// Opérations spécifiques Thumb format 5 (registres hauts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HiOp {
    /// ADD Rd, Rs
    Add,
    /// CMP Rd, Rs
    Cmp,
    /// MOV Rd, Rs
    Mov,
}

/// Opérations de décalage Thumb (format 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShiftOp {
    /// LSL Rd, Rs, #offset
    Lsl,
    /// LSR Rd, Rs, #offset
    Lsr,
    /// ASR Rd, Rs, #offset
    Asr,
}

/// Source d'opérande d'une instruction ARM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Operand {
    /// Registre `rm` décalé par `shift`.
    Register { rm: u8, shift: Shift },
    /// Valeur immédiate **après** rotation (8 bits reconstruits).
    Immediate(u32),
}

/// Accès sur demi-mot (bits H/S des instructions à demi-mot).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HalfAccess {
    /// STRH : stockage de 16 bits.
    StoreHalf,
    /// LDRH : chargement non signé de 16 bits.
    LoadHalf,
    /// LDRSB : chargement signé de 8 bits.
    LoadSignedByte,
    /// LDRSH : chargement signé de 16 bits.
    LoadSignedHalf,
}

/// Offset d'une instruction de transfert à demi-mot (immédiat ou registre,
/// sans Barrel Shifter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HalfOffset {
    /// Décalage immédiat (8 bits).
    Immediate(u8),
    /// Registre Rm.
    Register(u8),
}

/// Mode d'adressage d'un transfert de bloc (LDM/STM).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockMode {
    /// Incrément avant (IA).
    Ia,
    /// Incrément après (IB).
    Ib,
    /// Décrément avant (DA).
    Da,
    /// Décrément après (DB).
    Db,
}

/// Catégories d'instructions **ARM 32-bit**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArmKind {
    /// Format 1 : Data Processing (AND..MVN, y compris TST/TEQ/CMP/CMN).
    DataProcessing {
        /// Opération.
        op: AluOp,
        /// Positionne les drapeaux NZCV (S).
        set_flags: bool,
        /// Opérande de gauche (Rn).
        rn: u8,
        /// Registre de destination (Rd).
        rd: u8,
        /// Opérande de droite.
        operand: Operand,
    },
    /// Formats 2/3 : MUL / MLA.
    Multiply {
        /// MLA : accumulation dans Rn.
        accumulate: bool,
        /// Positionne les drapeaux (S).
        set_flags: bool,
        /// Destination.
        rd: u8,
        /// Accumulateur (MLA).
        rn: u8,
        /// Opérande Rs.
        rs: u8,
        /// Opérande Rm.
        rm: u8,
    },
    /// Formats 2/3 : MULL / MLAL (signées ou non).
    MultiplyLong {
        /// Signed : UMULL/UMLAL vs SMULL/SMLAL.
        signed: bool,
        /// Accumulation dans RdHi:RdLo.
        accumulate: bool,
        /// Positionne les drapeaux (S).
        set_flags: bool,
        /// Haute moitié du résultat.
        rd_hi: u8,
        /// Basse moitié du résultat.
        rd_lo: u8,
        /// Opérande Rs.
        rs: u8,
        /// Opérande Rm.
        rm: u8,
    },
    /// Formats 4/5 : LDR/STR (octet ou mot), offset immédiat ou registre.
    SingleDataTransfer {
        /// LDR si vrai, STR sinon.
        load: bool,
        /// Transfert d'octet (B) plutôt que de mot.
        byte: bool,
        /// Destination / source.
        rd: u8,
        /// Base.
        rn: u8,
        /// Offset (immédiat 12 bits, ou registre décalé).
        operand: Operand,
        /// Indexation pré (P) ; faux = indexation post.
        pre_indexed: bool,
        /// Ajoute l'offset à la base (U) ; faux = soustrait.
        up: bool,
        /// Écrit la base calculée (W).
        write_back: bool,
    },
    /// Formats 7/8 : transferts à demi-mot et signés (LDRH/STRH/LDRSB/LDRSH).
    HalfwordTransfer {
        /// Type d'accès.
        access: HalfAccess,
        /// Destination / source.
        rd: u8,
        /// Base.
        rn: u8,
        /// Offset.
        offset: HalfOffset,
        /// Ajoute l'offset à la base (U).
        up: bool,
        /// Indexation pré (P) ; faux = indexation post.
        pre_indexed: bool,
        /// Écrit la base calculée (W).
        write_back: bool,
    },
    /// Format 9 : LDM/STM.
    BlockTransfer {
        /// LDM si vrai, STM sinon.
        load: bool,
        /// Write-back (W).
        write_back: bool,
        /// Base.
        rn: u8,
        /// Masque des registres R0..R15.
        registers: u16,
        /// Mode d'adressage.
        mode: BlockMode,
        /// Banque utilisateur (S) ; `false` = banque courante.
        user_bank: bool,
    },
    /// Format 10 : B / BL (offset déjà converti en octets).
    Branch {
        /// BL : mise à jour de R14.
        link: bool,
        /// Décalage signé en octets (imm24 * 4).
        offset: i32,
    },
    /// Format 11 : BX Rm.
    BranchExchange {
        /// Registre contenant la cible.
        rm: u8,
    },
    /// Format 10 (SWP) : SWP / SWPB.
    Swap {
        /// SWPB : octet.
        byte: bool,
        /// Destination.
        rd: u8,
        /// Adresse.
        rn: u8,
        /// Valeur.
        rm: u8,
    },
    /// Format 13 : MRS — lecture CPSR/SPSR.
    MoveFromStatus {
        /// SPSR si vrai, CPSR sinon.
        to_spsr: bool,
        /// Registre de destination.
        rd: u8,
    },
    /// Format 13 : MSR — écriture CPSR/SPSR (registre ou immédiat).
    MoveToStatus {
        /// SPSR si vrai, CPSR sinon.
        from_spsr: bool,
        /// Nouvelles valeurs (registre décalé ou immédiat reconstruit).
        operand: Operand,
        /// Masque des champs (f : drapeaux, s : contrôle, x : extension, c : mode).
        mask: u8,
    },
    /// Format 14 : SWI.
    SoftwareInterrupt {
        /// Commentaire immédiat.
        comment: u32,
    },
}

/// Catégories d'instructions **Thumb 16-bit**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThumbKind {
    /// Format 1 : décalage immédiat.
    Shift {
        /// Opération.
        op: ShiftOp,
        /// Décalage (0..=31).
        offset: u8,
        /// Source.
        rs: u8,
        /// Destination.
        rd: u8,
    },
    /// Format 2 : ADD/SUB avec registre ou immédiat 3 bits.
    AddSubtract {
        /// SUB si vrai, ADD sinon.
        subtract: bool,
        /// Opérande immédiate si vrai, registre Rn sinon.
        immediate: bool,
        /// Rn ou immédiat 3 bits.
        rn_or_imm: u8,
        /// Source.
        rs: u8,
        /// Destination.
        rd: u8,
    },
    /// Format 3 : MOV/CMP/ADD/SUB avec immédiat 8 bits.
    MoveCompareAddSubtract {
        /// Opération (MOV, CMP, ADD ou SUB uniquement).
        op: AluOp,
        /// Destination.
        rd: u8,
        /// Immédiat 8 bits.
        imm: u8,
    },
    /// Format 4 : opérations ALU registre (AND..MVN).
    AluOperation {
        /// Opération.
        op: ThumbAluOp,
        /// Source.
        rs: u8,
        /// Destination.
        rd: u8,
    },
    /// Format 5 : registres hauts ADD/CMP/MOV.
    HiRegisterOperation {
        /// Opération.
        op: HiOp,
        /// Destination (bit 4 porté par H1, bits 7 et 2:0).
        rd: u8,
        /// Source (bit 4 porté par H2, bits 6 et 5:3).
        rs: u8,
    },
    /// Format 5 : BX Rm (bits 6:3).
    BranchExchange {
        /// Registre contenant la cible.
        rm: u8,
    },
    /// Format 6 : LDR Rd, \[PC, #imm\] (offset aligné sur 4 octets).
    PcRelativeLoad {
        /// Destination.
        rd: u8,
        /// Offset en octets, déjà aligné.
        imm: u16,
    },
    /// Format 7 : LDR/STR registre offset.
    LoadStoreRegisterOffset {
        /// LDR si vrai, STR sinon.
        load: bool,
        /// Octet si vrai.
        byte: bool,
        /// Offset.
        ro: u8,
        /// Base.
        rb: u8,
        /// Destination / source.
        rd: u8,
    },
    /// Format 8 : LDRH/STRH/LDRSB/LDRSH registre offset.
    LoadStoreHalfwordReg {
        /// Type d'accès.
        access: HalfAccess,
        /// Offset.
        ro: u8,
        /// Base.
        rb: u8,
        /// Destination / source.
        rd: u8,
    },
    /// Format 9 : LDR/STR mot ou octet, offset immédiat 5 bits.
    LoadStoreImmOffset {
        /// LDR si vrai, STR sinon.
        load: bool,
        /// Octet si vrai.
        byte: bool,
        /// Décalage brut (×4 pour les mots, ×1 pour les octets).
        imm5: u8,
        /// Base.
        rb: u8,
        /// Destination / source.
        rd: u8,
    },
    /// Format 10 : LDRH/STRH offset immédiat 5 bits.
    LoadStoreHalfword {
        /// Type d'accès (`StoreHalf` ou `LoadHalf`).
        access: HalfAccess,
        /// Décalage brut (×2).
        imm5: u8,
        /// Base.
        rb: u8,
        /// Destination / source.
        rd: u8,
    },
    /// Format 11 : LDR/STR SP-relative.
    SpRelativeLoadStore {
        /// LDR si vrai, STR sinon.
        load: bool,
        /// Destination / source (bits 10:8).
        rd: u8,
        /// Décalage brut (×4).
        imm: u8,
    },
    /// Format 12 : ADR — calcul d'adresse PC ou SP-relative.
    LoadAddress {
        /// SP-relative si vrai, PC-relative sinon.
        sp_relative: bool,
        /// Destination.
        rd: u8,
        /// Offset en octets (imm8 ×4).
        imm: u16,
    },
    /// Format 13 : ADD SP, #imm / SUB SP, #imm.
    AddAdjustSp {
        /// SUB si vrai, ADD sinon.
        subtract: bool,
        /// Offset en octets (imm7 ×4) — va de 0 à **508** : le champ est
        /// `u16`, pas `u8` (régression S2-10, voir le décodeur).
        imm: u16,
    },
    /// Format 14 : PUSH/POP.
    PushPop {
        /// POP si vrai, PUSH sinon.
        pop: bool,
        /// Masque R0..R7.
        registers: u8,
        /// LR (PUSH) ou PC (POP).
        extra: bool,
    },
    /// Format 15 : LDMIA/STMIA.
    MultipleLoadStore {
        /// LDMIA si vrai, STMIA sinon.
        load: bool,
        /// Base.
        rb: u8,
        /// Masque R0..R7.
        registers: u8,
    },
    /// Format 16 : B inconditionnel (offset signé en octets, imm11 ×2).
    Branch {
        /// Décalage signé en octets.
        offset: i32,
    },
    /// Format 15 : B conditionnel (imm8 ×2).
    ConditionalBranch {
        /// Condition (0000..1101 ; 1110 est indéfini).
        cond: Condition,
        /// Décalage signé en octets.
        offset: i32,
    },
    /// Format 18 (première moitié) : préfixe de BL — l'offset signé vaut
    /// `imm11 << 12` ; l'exécuteur l'ajoute à `LR` puis compose avec la
    /// seconde moitié (`imm11 << 1`).
    BranchLinkPrefix {
        /// Décalage signé de la moitié basse.
        offset: i32,
    },
    /// Format 18 (seconde moitié) : suffixe de BL.
    BranchLinkSuffix {
        /// Décalage signé de la moitié haute.
        offset: i32,
    },
    /// Format 16 : SWI.
    SoftwareInterrupt {
        /// Commentaire immédiat.
        comment: u8,
    },
}

/// Instruction décodée — contrat commun exécuteur et désassembleur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Instruction {
    /// Encodage non reconnu ou indéfini (GBATEK : UNDEFINED).
    Undecoded(u32),
    /// Instruction ARM : condition + catégorie.
    Arm { cond: Condition, kind: ArmKind },
    /// Instruction Thumb (toujours exécutée, pas de condition).
    Thumb(ThumbKind),
}

// ============================================================================
// Helpers de décodage
// ============================================================================

/// Extrait `mask` bits à gauche de `shift`.
const fn field(word: u32, shift: u32, mask: u32) -> u32 {
    (word >> shift) & mask
}

/// Registre ARM sur 4 bits (bits `shift+3..=shift`).
fn arm_reg(word: u32, shift: u32) -> u8 {
    u8::try_from(field(word, shift, 0xF)).unwrap_or(0)
}

/// Registre Thumb sur 3 bits (bits `shift+2..=shift`).
fn thumb_reg(word: u32, shift: u32) -> u8 {
    u8::try_from(field(word, shift, 0x7)).unwrap_or(0)
}

/// Opérande immédiat ARM : `imm8` pivoté de `rotate * 2` bits à droite.
fn immediate_operand(word: u32) -> Operand {
    let rotate = field(word, 8, 0xF) * 2;
    Operand::Immediate((word & 0xFF).rotate_right(rotate))
}

/// Décalage immédiat du Barrel Shifter : `LSR/ASR #0` = `#32`, `ROR #0` = `RRX`.
fn shift_amount(shift_type: u32, amount: u32) -> Shift {
    let amount = u8::try_from(amount & 0x1F).unwrap_or(0);
    match shift_type & 0x3 {
        0b00 => Shift::Lsl(amount),
        0b01 => Shift::Lsr(if amount == 0 { 32 } else { amount }),
        0b10 => Shift::Asr(if amount == 0 { 32 } else { amount }),
        _ => Shift::Ror(amount),
    }
}

/// Décalage par registre (Rs) du Barrel Shifter.
fn shift_by_register(shift_type: u32, rs: u8) -> Shift {
    match shift_type & 0x3 {
        0b00 => Shift::LslByRegister(rs),
        0b01 => Shift::LsrByRegister(rs),
        0b10 => Shift::AsrByRegister(rs),
        _ => Shift::RorByRegister(rs),
    }
}

/// Opcode `Data Processing` -> opération (les 4 bits sont toujours valides).
fn alu_op(opcode: u32) -> Option<AluOp> {
    Some(match opcode & 0xF {
        0b0000 => AluOp::And,
        0b0001 => AluOp::Eor,
        0b0010 => AluOp::Sub,
        0b0011 => AluOp::Rsb,
        0b0100 => AluOp::Add,
        0b0101 => AluOp::Adc,
        0b0110 => AluOp::Sbc,
        0b0111 => AluOp::Rsc,
        0b1000 => AluOp::Tst,
        0b1001 => AluOp::Teq,
        0b1010 => AluOp::Cmp,
        0b1011 => AluOp::Cmn,
        0b1100 => AluOp::Orr,
        0b1101 => AluOp::Mov,
        0b1110 => AluOp::Bic,
        _ => AluOp::Mvn,
    })
}

// ============================================================================
// Décodage ARM
// ============================================================================

/// Décodage d'un mot **ARM 32-bit** — fonction pure, sans effet de bord.
#[must_use]
pub fn decode_arm(word: u32) -> Instruction {
    let cond = Condition::from_bits(field(word, 28, 0xF));
    let kind = match field(word, 25, 0x7) {
        0b000 | 0b001 => match decode_arm_misc(word) {
            Some(kind) => kind,
            // Encodage indéfini (BLX/CLZ ARMv5, LDRD/STRD, TST sans S, ...)
            None => return Instruction::Undecoded(word),
        },
        0b010 | 0b011 => match decode_single_data_transfer(word) {
            Some(kind) => kind,
            None => return Instruction::Undecoded(word),
        },
        0b100 => decode_block_transfer(word),
        0b101 => decode_branch(word),
        // 0b110 | 0b111 : SWI ou coprocesseur (aucun CP sur GBA -> indéfini).
        _ if field(word, 24, 0xF) == 0b1111 => ArmKind::SoftwareInterrupt {
            comment: word & 0x00FF_FFFF,
        },
        _ => return Instruction::Undecoded(word),
    };
    Instruction::Arm { cond, kind }
}

/// Groupe `bits 27:25 = 00x` : BX, MUL, MULL, SWP, demi-mots, PSR, Data Processing.
fn decode_arm_misc(word: u32) -> Option<ArmKind> {
    // BX : 0x012FFF1x
    if word & 0x0FFF_FFF0 == 0x012F_FF10 {
        return Some(ArmKind::BranchExchange {
            rm: arm_reg(word, 0),
        });
    }

    // BLX (registre) : instruction ARMv5, inexistante sur ARM7TDMI.
    if word & 0x0FFF_FFF0 == 0x012F_FF30 {
        return None;
    }

    // MUL / MLA : bits 27:22 = 000000, bits 7:4 = 1001.
    if word & 0x0FC0_00F0 == 0x0000_0090 {
        return Some(ArmKind::Multiply {
            accumulate: field(word, 21, 0x1) == 1,
            set_flags: field(word, 20, 0x1) == 1,
            rd: arm_reg(word, 16),
            rn: arm_reg(word, 12),
            rs: arm_reg(word, 8),
            rm: arm_reg(word, 0),
        });
    }

    // UMULL/UMLAL/SMULL/SMLAL : bits 27:23 = 00001, bits 7:4 = 1001.
    if word & 0x0F80_00F0 == 0x0080_0090 {
        return Some(ArmKind::MultiplyLong {
            signed: field(word, 22, 0x1) == 1,
            accumulate: field(word, 21, 0x1) == 1,
            set_flags: field(word, 20, 0x1) == 1,
            rd_hi: arm_reg(word, 16),
            rd_lo: arm_reg(word, 12),
            rs: arm_reg(word, 8),
            rm: arm_reg(word, 0),
        });
    }

    // SWP / SWPB : bits 27:23 = 00010, bits 21:20 = 00, bits 11:4 = 10010000.
    if word & 0x0FB0_0FF0 == 0x0100_0090 {
        return Some(ArmKind::Swap {
            byte: field(word, 22, 0x1) == 1,
            // SWP : Rd en 15:12, Rn en 19:16 (inversés par rapport aux
            // transferts simples — régression ref n°450).
            rd: arm_reg(word, 12),
            rn: arm_reg(word, 16),
            rm: arm_reg(word, 0),
        });
    }

    // Transferts à demi-mot / signés : seulement si I (bit 25) = 0.
    // Sans ce test, un Data Processing à opérande immédiate dont l'octet
    // porte les bits 7 et 4 (ex. 0xFF : MOV r0, #0xFF) serait indûment
    // rejeté comme un encodage indéfini — régression attrapée par le test
    // ref_arm (n°106 « Overflow flag addition »).
    if field(word, 25, 0x1) == 0 && field(word, 7, 0x1) == 1 && field(word, 4, 0x1) == 1 {
        return decode_halfword_transfer(word);
    }

    // MRS : bits 27:21 = 00010R00, bits 19:16 = 1111, bits 11:0 = 0.
    if word & 0x0FBF_0FFF == 0x010F_0000 {
        return Some(ArmKind::MoveFromStatus {
            to_spsr: field(word, 22, 0x1) == 1,
            rd: arm_reg(word, 12),
        });
    }

    // MSR (registre) : bits 27:20 = 00010R10, bits 15:12 = 1111, bits 11:4 = 0.
    if word & 0x0FB0_FFF0 == 0x0120_F000 {
        return Some(ArmKind::MoveToStatus {
            from_spsr: field(word, 22, 0x1) == 1,
            operand: Operand::Register {
                rm: arm_reg(word, 0),
                shift: Shift::Lsl(0),
            },
            mask: u8::try_from(field(word, 16, 0xF)).unwrap_or(0),
        });
    }

    // MSR (immédiat) : bits 27:20 = 00110R10, bits 15:12 = 1111.
    if word & 0x0FB0_F000 == 0x0320_F000 {
        return Some(ArmKind::MoveToStatus {
            from_spsr: field(word, 22, 0x1) == 1,
            operand: immediate_operand(word),
            mask: u8::try_from(field(word, 16, 0xF)).unwrap_or(0),
        });
    }

    decode_data_processing(word)
}

/// Transferts à demi-mot / signés (bits 7:4 = x1x1). `None` = indéfini
/// (`LDRD`/`STRD` n'existent pas sur l'ARM7TDMI, motif `SH=01|11` avec `L=0`).
fn decode_halfword_transfer(word: u32) -> Option<ArmKind> {
    let load = field(word, 20, 0x1) == 1;
    let half = field(word, 5, 0x3);
    let access = match (load, half) {
        // SH = 01 : demi-mot (STRH / LDRH).
        (false, 0b01) => HalfAccess::StoreHalf,
        (true, 0b01) => HalfAccess::LoadHalf,
        // SH = 10 : octet signé (LDRSB).
        (true, 0b10) => HalfAccess::LoadSignedByte,
        // SH = 11 : demi-mot signé (LDRSH).
        (true, 0b11) => HalfAccess::LoadSignedHalf,
        // SH = 00 indéfini ; SH = 10/11 avec L = 0 : LDRD/STRD (ARMv5+,
        // inexistants sur l'ARM7TDMI).
        _ => return None,
    };

    let offset = if field(word, 22, 0x1) == 1 {
        // Offset immédiat sur 8 bits : immH (11:8) complété par immL (3:0).
        let raw = (field(word, 8, 0xF) << 4) | field(word, 0, 0xF);
        HalfOffset::Immediate(u8::try_from(raw).unwrap_or(0))
    } else {
        HalfOffset::Register(arm_reg(word, 0))
    };

    Some(ArmKind::HalfwordTransfer {
        access,
        rd: arm_reg(word, 12),
        rn: arm_reg(word, 16),
        offset,
        up: field(word, 23, 0x1) == 1,
        pre_indexed: field(word, 24, 0x1) == 1,
        write_back: field(word, 21, 0x1) == 1,
    })
}

/// Data Processing (bits 27:26 = 00, hors encodages spéciaux).
fn decode_data_processing(word: u32) -> Option<ArmKind> {
    let op = alu_op(field(word, 21, 0xF))?;
    let set_flags = field(word, 20, 0x1) == 1;

    // TST/TEQ/CMP/CMN imposent S = 1 (encodage sinon indéfini).
    if matches!(op, AluOp::Tst | AluOp::Teq | AluOp::Cmp | AluOp::Cmn) && !set_flags {
        return None;
    }

    let operand = if field(word, 25, 0x1) == 1 {
        immediate_operand(word)
    } else {
        let rm = arm_reg(word, 0);
        match (field(word, 7, 0x1), field(word, 4, 0x1)) {
            // Décalage immédiat : bits 11:7 = quantité (bit 7 compris),
            // bits 6:5 = type. `LSR/ASR #0` valent `#32`, `ROR #0` = `RRX`.
            (_, 0) => Operand::Register {
                rm,
                shift: shift_amount(field(word, 5, 0x3), field(word, 7, 0x1F)),
            },
            // Décalage par registre : bits 11:8 = Rs, bit 7 = 0, bits 6:5 = type.
            (0, 1) => Operand::Register {
                rm,
                shift: shift_by_register(field(word, 5, 0x3), arm_reg(word, 8)),
            },
            // Motif 1x11 restant (BLX/CLZ ARMv5...) : indéfini sur ARM7.
            _ => return None,
        }
    };

    Some(ArmKind::DataProcessing {
        op,
        set_flags,
        rn: arm_reg(word, 16),
        rd: arm_reg(word, 12),
        operand,
    })
}

/// LDR/STR (bits 27:26 = 01).
fn decode_single_data_transfer(word: u32) -> Option<ArmKind> {
    let operand = if field(word, 25, 0x1) == 0 {
        Operand::Immediate(field(word, 0, 0xFFF))
    } else if field(word, 4, 0x1) == 0 {
        // Offset registre à décalage immédiat (décalage par registre :
        // indéfini sur ARM7 pour LDR/STR).
        Operand::Register {
            rm: arm_reg(word, 0),
            shift: shift_amount(field(word, 5, 0x3), field(word, 7, 0x1F)),
        }
    } else {
        return None;
    };

    Some(ArmKind::SingleDataTransfer {
        load: field(word, 20, 0x1) == 1,
        byte: field(word, 22, 0x1) == 1,
        rd: arm_reg(word, 12),
        rn: arm_reg(word, 16),
        operand,
        pre_indexed: field(word, 24, 0x1) == 1,
        up: field(word, 23, 0x1) == 1,
        write_back: field(word, 21, 0x1) == 1,
    })
}

/// LDM/STM (bits 27:25 = 100).
fn decode_block_transfer(word: u32) -> ArmKind {
    let mode = match (field(word, 24, 0x1), field(word, 23, 0x1)) {
        (1, 1) => BlockMode::Ib,
        (1, 0) => BlockMode::Db,
        (0, 1) => BlockMode::Ia,
        _ => BlockMode::Da,
    };

    ArmKind::BlockTransfer {
        load: field(word, 20, 0x1) == 1,
        write_back: field(word, 21, 0x1) == 1,
        rn: arm_reg(word, 16),
        registers: u16::try_from(field(word, 0, 0xFFFF)).unwrap_or(0),
        mode,
        user_bank: field(word, 22, 0x1) == 1,
    }
}

/// B/BL (bits 27:25 = 101).
fn decode_branch(word: u32) -> ArmKind {
    let imm24 = field(word, 0, 0xFF_FFFF);
    // Signe sur 24 bits puis ×4 : (imm24 << 8) porte le signe en bit 31.
    let offset = ((imm24 << 8) as i32) >> 6;
    ArmKind::Branch {
        link: field(word, 24, 0x1) == 1,
        offset,
    }
}

// ============================================================================
// Décodage Thumb
// ============================================================================

/// Décodage d'un demi-mot **Thumb 16-bit** — fonction pure, sans effet de bord.
#[must_use]
pub fn decode_thumb(halfword: u16) -> Instruction {
    let word = u32::from(halfword);
    match decode_thumb_kind(word) {
        Some(kind) => Instruction::Thumb(kind),
        None => Instruction::Undecoded(word),
    }
}

/// Décodage Thumb par région `bits 15:13` ; `None` = encodage indéfini.
fn decode_thumb_kind(word: u32) -> Option<ThumbKind> {
    match word >> 13 {
        // 000 : formats 1 (décalage) et 2 (ADD/SUB).
        0b000 => match field(word, 11, 0x1F) {
            op @ 0b00000..=0b00010 => Some(ThumbKind::Shift {
                op: match op & 0x3 {
                    0 => ShiftOp::Lsl,
                    1 => ShiftOp::Lsr,
                    _ => ShiftOp::Asr,
                },
                offset: u8::try_from(field(word, 6, 0x1F)).unwrap_or(0),
                rs: thumb_reg(word, 3),
                rd: thumb_reg(word, 0),
            }),
            0b00011 => Some(ThumbKind::AddSubtract {
                subtract: field(word, 9, 0x1) == 1,
                immediate: field(word, 10, 0x1) == 1,
                rn_or_imm: thumb_reg(word, 6),
                rs: thumb_reg(word, 3),
                rd: thumb_reg(word, 0),
            }),
            _ => None,
        },

        // 001 : format 3, MOV/CMP/ADD/SUB avec immédiat 8 bits.
        0b001 => Some(ThumbKind::MoveCompareAddSubtract {
            op: match field(word, 11, 0x3) {
                0b00 => AluOp::Mov,
                0b01 => AluOp::Cmp,
                0b10 => AluOp::Add,
                _ => AluOp::Sub,
            },
            rd: thumb_reg(word, 8),
            imm: u8::try_from(field(word, 0, 0xFF)).unwrap_or(0),
        }),

        // 010 : formats 4 (ALU), 5 (registres hauts/BX), 6 (LDR PC) et 7/8.
        0b010 => decode_thumb_region_010(word),

        // 011 : format 9, LDR/STR offset immédiat.
        0b011 => Some(ThumbKind::LoadStoreImmOffset {
            load: field(word, 11, 0x1) == 1,
            byte: field(word, 12, 0x1) == 1,
            imm5: u8::try_from(field(word, 6, 0x1F)).unwrap_or(0),
            rb: thumb_reg(word, 3),
            rd: thumb_reg(word, 0),
        }),

        // 100 : format 10 (bit12 = 0, LDRH/STRH imm) et
        //       format 11 (bit12 = 1, LDR/STR SP-relative).
        0b100 => {
            if field(word, 12, 0x1) == 0 {
                Some(ThumbKind::LoadStoreHalfword {
                    access: if field(word, 11, 0x1) == 1 {
                        HalfAccess::LoadHalf
                    } else {
                        HalfAccess::StoreHalf
                    },
                    imm5: u8::try_from(field(word, 6, 0x1F)).unwrap_or(0),
                    rb: thumb_reg(word, 3),
                    rd: thumb_reg(word, 0),
                })
            } else {
                Some(ThumbKind::SpRelativeLoadStore {
                    load: field(word, 11, 0x1) == 1,
                    rd: thumb_reg(word, 8),
                    imm: u8::try_from(field(word, 0, 0xFF)).unwrap_or(0),
                })
            }
        }

        // 101 : formats 12 (ADR) et 13 (ADD/SUB SP) / 14 (PUSH/POP).
        0b101 => decode_thumb_region_101(word),

        // 110 : format 15 (LDMIA/STMIA) et branches conditionnelles/SWI.
        0b110 => decode_thumb_region_110(word),

        // 111 : format 16 (B) et format 18 (BL).
        _ => decode_thumb_region_111(word),
    }
}

/// Région `010x x` : formats 4, 5, 6, 7 et 8.
fn decode_thumb_region_010(word: u32) -> Option<ThumbKind> {
    match (
        field(word, 12, 0x1),
        field(word, 11, 0x1),
        field(word, 10, 0x1),
    ) {
        // Format 4 : opérations ALU registre.
        (0, 0, 0) => Some(ThumbKind::AluOperation {
            op: match field(word, 6, 0xF) {
                0b0000 => ThumbAluOp::And,
                0b0001 => ThumbAluOp::Eor,
                0b0010 => ThumbAluOp::Lsl,
                0b0011 => ThumbAluOp::Lsr,
                0b0100 => ThumbAluOp::Asr,
                0b0101 => ThumbAluOp::Adc,
                0b0110 => ThumbAluOp::Sbc,
                0b0111 => ThumbAluOp::Ror,
                0b1000 => ThumbAluOp::Tst,
                0b1001 => ThumbAluOp::Neg,
                0b1010 => ThumbAluOp::Cmp,
                0b1011 => ThumbAluOp::Cmn,
                0b1100 => ThumbAluOp::Orr,
                0b1101 => ThumbAluOp::Mul,
                0b1110 => ThumbAluOp::Bic,
                _ => ThumbAluOp::Mvn,
            },
            rs: thumb_reg(word, 3),
            rd: thumb_reg(word, 0),
        }),

        // Format 5 : registres hauts ADD/CMP/MOV, ou BX.
        (0, 0, 1) => {
            // Le bit H (H1 bit 7 / H2 bit 6) porte le bit 3 du registre
            // : Rd/Rs = 0..15, pas 0..31.
            let high_h1 = field(word, 7, 0x1) << 3;
            let high_h2 = field(word, 6, 0x1) << 3;
            match field(word, 8, 0x3) {
                0b11 => Some(ThumbKind::BranchExchange {
                    rm: u8::try_from(high_h2 | u32::from(thumb_reg(word, 3))).unwrap_or(0),
                }),
                op => Some(ThumbKind::HiRegisterOperation {
                    op: match op {
                        0b00 => HiOp::Add,
                        0b01 => HiOp::Cmp,
                        _ => HiOp::Mov,
                    },
                    rd: u8::try_from(high_h1 | u32::from(thumb_reg(word, 0))).unwrap_or(0),
                    rs: u8::try_from(high_h2 | u32::from(thumb_reg(word, 3))).unwrap_or(0),
                }),
            }
        }

        // Format 6 : LDR Rd, [PC, #imm] (imm8 ×4).
        (0, 1, _) => Some(ThumbKind::PcRelativeLoad {
            rd: thumb_reg(word, 8),
            imm: u16::try_from(field(word, 0, 0xFF) * 4).unwrap_or(0),
        }),

        // Formats 7 (bit9 = 0) et 8 (bit9 = 1) : offset registre.
        (_, _, _) => {
            let ro = thumb_reg(word, 6);
            let rb = thumb_reg(word, 3);
            let rd = thumb_reg(word, 0);
            if field(word, 9, 0x1) == 0 {
                Some(ThumbKind::LoadStoreRegisterOffset {
                    load: field(word, 11, 0x1) == 1,
                    byte: field(word, 10, 0x1) == 1,
                    ro,
                    rb,
                    rd,
                })
            } else {
                let access = match (field(word, 11, 0x1), field(word, 10, 0x1)) {
                    (0, 0) => HalfAccess::StoreHalf,
                    (0, 1) => HalfAccess::LoadSignedByte,
                    (1, 0) => HalfAccess::LoadHalf,
                    _ => HalfAccess::LoadSignedHalf,
                };
                Some(ThumbKind::LoadStoreHalfwordReg { access, ro, rb, rd })
            }
        }
    }
}

/// Région `101x x` : format 12 (ADR) ou région `1011` (SP, PUSH/POP).
fn decode_thumb_region_101(word: u32) -> Option<ThumbKind> {
    if field(word, 12, 0x1) == 0 {
        // Format 12 : ADR / ADD Rd, SP, #imm (imm8 ×4).
        return Some(ThumbKind::LoadAddress {
            sp_relative: field(word, 11, 0x1) == 1,
            rd: thumb_reg(word, 8),
            imm: u16::try_from(field(word, 0, 0xFF) * 4).unwrap_or(0),
        });
    }

    match field(word, 8, 0xFF) {
        // Format 13 : ADD/SUB SP, #imm (imm7 ×4, max 508 — tient en u16 ;
        // l'ancien `u8::try_from(...).unwrap_or(0)` TRONQUAIT silencieusement
        // tout imm ≥ 64 à 0 : régression S2-10 de suite.gba).
        0xB0 => Some(ThumbKind::AddAdjustSp {
            subtract: field(word, 7, 0x1) == 1,
            imm: u16::try_from(field(word, 0, 0x7F) * 4).unwrap_or(0),
        }),
        // Format 14 : PUSH/POP (bits 10:9 = 10).
        _ if field(word, 9, 0x3) == 0b10 => Some(ThumbKind::PushPop {
            pop: field(word, 11, 0x1) == 1,
            registers: u8::try_from(field(word, 0, 0xFF)).unwrap_or(0),
            extra: field(word, 8, 0x1) == 1,
        }),
        _ => None,
    }
}

/// Région `110x x` : format 15 (LDMIA/STMIA), branches conditionnelles, SWI.
fn decode_thumb_region_110(word: u32) -> Option<ThumbKind> {
    if field(word, 12, 0x1) == 0 {
        return Some(ThumbKind::MultipleLoadStore {
            load: field(word, 11, 0x1) == 1,
            rb: thumb_reg(word, 8),
            registers: u8::try_from(field(word, 0, 0xFF)).unwrap_or(0),
        });
    }

    let cond = field(word, 8, 0xF);
    match cond {
        // SWI.
        0b1111 => Some(ThumbKind::SoftwareInterrupt {
            comment: u8::try_from(field(word, 0, 0xFF)).unwrap_or(0),
        }),
        // 1110 est une condition réservée en format 15 : indéfini.
        0b1110 => None,
        // B conditionnel (imm8 ×2, signe sur 8 bits).
        _ => {
            let imm8 = field(word, 0, 0xFF);
            Some(ThumbKind::ConditionalBranch {
                cond: Condition::from_bits(cond),
                offset: ((imm8 << 24) as i32) >> 23,
            })
        }
    }
}

/// Région `111x x` : format 16 (B) et format 18 (BL, deux moitiés).
fn decode_thumb_region_111(word: u32) -> Option<ThumbKind> {
    let imm11 = field(word, 0, 0x7FF);
    // Signe sur 11 bits puis ×2 : (imm11 << 21) porte le signe en bit 31.
    let offset = ((imm11 << 21) as i32) >> 20;
    match field(word, 11, 0x1F) {
        0b11100 => Some(ThumbKind::Branch { offset }),
        // Préfixe : le offset réel vaut imm11 << 12 (composé par l'exécuteur
        // avec le suffixe, imm11 << 1) — ARM ARM format 18.
        0b11110 => Some(ThumbKind::BranchLinkPrefix {
            offset: ((imm11 << 21) as i32) >> 9,
        }),
        // Le suffixe porte la PARTIE BASSE : non signée (le signe est
        // entièrement dans la moitié haute) — ARM ARM format 18.
        0b11111 => Some(ThumbKind::BranchLinkSuffix {
            offset: i32::try_from(imm11 * 2).unwrap_or(0),
        }),
        _ => None,
    }
}

// ============================================================================
// Mnémonique statique (point d'observation W15-02)
// ============================================================================

/// Mnémonique d'une opération ALU — table statique, aucun texte fabriqué.
const fn alu_mnemonic(op: AluOp) -> &'static str {
    match op {
        AluOp::And => "and",
        AluOp::Eor => "eor",
        AluOp::Sub => "sub",
        AluOp::Rsb => "rsb",
        AluOp::Add => "add",
        AluOp::Adc => "adc",
        AluOp::Sbc => "sbc",
        AluOp::Rsc => "rsc",
        AluOp::Tst => "tst",
        AluOp::Teq => "teq",
        AluOp::Cmp => "cmp",
        AluOp::Cmn => "cmn",
        AluOp::Orr => "orr",
        AluOp::Mov => "mov",
        AluOp::Bic => "bic",
        AluOp::Mvn => "mvn",
    }
}

/// Mnémonique des opérations ALU registre Thumb (format 4).
const fn thumb_alu_mnemonic(op: ThumbAluOp) -> &'static str {
    match op {
        ThumbAluOp::And => "and",
        ThumbAluOp::Eor => "eor",
        ThumbAluOp::Lsl => "lsl",
        ThumbAluOp::Lsr => "lsr",
        ThumbAluOp::Asr => "asr",
        ThumbAluOp::Adc => "adc",
        ThumbAluOp::Sbc => "sbc",
        ThumbAluOp::Ror => "ror",
        ThumbAluOp::Tst => "tst",
        ThumbAluOp::Neg => "neg",
        ThumbAluOp::Cmp => "cmp",
        ThumbAluOp::Cmn => "cmn",
        ThumbAluOp::Orr => "orr",
        ThumbAluOp::Mul => "mul",
        ThumbAluOp::Bic => "bic",
        ThumbAluOp::Mvn => "mvn",
    }
}

/// Mnémonique d'un transfert à demi-mot ou signé.
const fn half_access_mnemonic(access: HalfAccess) -> &'static str {
    match access {
        HalfAccess::StoreHalf => "strh",
        HalfAccess::LoadHalf => "ldrh",
        HalfAccess::LoadSignedByte => "ldrsb",
        HalfAccess::LoadSignedHalf => "ldrsh",
    }
}

/// Mnémonique d'une instruction déjà décodée — fonction pure, sans effet de
/// bord et sans allocation : le résultat est toujours un `&'static str` issu
/// des tables ci-dessus.
///
/// Ce point d'observation est **passif** : il dérive uniquement de
/// [`Instruction`], jamais du contenu d'une ROM de référence ni du compteur
/// de cycles. Le mnémonique est celui de la catégorie (le suffixe de
/// condition ARM et les opérandes ne font pas partie de l'observation).
#[must_use]
pub fn instruction_mnemonic(instruction: &Instruction) -> &'static str {
    match instruction {
        Instruction::Undecoded(_) => "undefined",
        Instruction::Arm { kind, .. } => match kind {
            ArmKind::DataProcessing { op, .. } => alu_mnemonic(*op),
            ArmKind::Multiply { accumulate, .. } => {
                if *accumulate {
                    "mla"
                } else {
                    "mul"
                }
            }
            ArmKind::MultiplyLong {
                signed, accumulate, ..
            } => match (*signed, *accumulate) {
                (false, false) => "umull",
                (false, true) => "umlal",
                (true, false) => "smull",
                (true, true) => "smlal",
            },
            ArmKind::SingleDataTransfer { load, byte, .. } => match (*load, *byte) {
                (true, false) => "ldr",
                (true, true) => "ldrb",
                (false, false) => "str",
                (false, true) => "strb",
            },
            ArmKind::HalfwordTransfer { access, .. } => half_access_mnemonic(*access),
            ArmKind::BlockTransfer { load, .. } => {
                if *load {
                    "ldm"
                } else {
                    "stm"
                }
            }
            ArmKind::Branch { link, .. } => {
                if *link {
                    "bl"
                } else {
                    "b"
                }
            }
            ArmKind::BranchExchange { .. } => "bx",
            ArmKind::Swap { byte, .. } => {
                if *byte {
                    "swpb"
                } else {
                    "swp"
                }
            }
            ArmKind::MoveFromStatus { .. } => "mrs",
            ArmKind::MoveToStatus { .. } => "msr",
            ArmKind::SoftwareInterrupt { .. } => "swi",
        },
        Instruction::Thumb(kind) => match kind {
            ThumbKind::Shift { op, .. } => match op {
                ShiftOp::Lsl => "lsl",
                ShiftOp::Lsr => "lsr",
                ShiftOp::Asr => "asr",
            },
            ThumbKind::AddSubtract { subtract, .. } => {
                if *subtract {
                    "sub"
                } else {
                    "add"
                }
            }
            ThumbKind::MoveCompareAddSubtract { op, .. } => alu_mnemonic(*op),
            ThumbKind::AluOperation { op, .. } => thumb_alu_mnemonic(*op),
            ThumbKind::HiRegisterOperation { op, .. } => match op {
                HiOp::Add => "add",
                HiOp::Cmp => "cmp",
                HiOp::Mov => "mov",
            },
            ThumbKind::BranchExchange { .. } => "bx",
            ThumbKind::PcRelativeLoad { .. } => "ldr",
            ThumbKind::LoadStoreRegisterOffset { load, byte, .. } => match (*load, *byte) {
                (true, false) => "ldr",
                (true, true) => "ldrb",
                (false, false) => "str",
                (false, true) => "strb",
            },
            ThumbKind::LoadStoreHalfwordReg { access, .. } => half_access_mnemonic(*access),
            ThumbKind::LoadStoreImmOffset { load, byte, .. } => match (*load, *byte) {
                (true, false) => "ldr",
                (true, true) => "ldrb",
                (false, false) => "str",
                (false, true) => "strb",
            },
            ThumbKind::LoadStoreHalfword { access, .. } => half_access_mnemonic(*access),
            ThumbKind::SpRelativeLoadStore { load, .. } => {
                if *load {
                    "ldr"
                } else {
                    "str"
                }
            }
            ThumbKind::LoadAddress { sp_relative, .. } => {
                if *sp_relative {
                    "add"
                } else {
                    "adr"
                }
            }
            ThumbKind::AddAdjustSp { subtract, .. } => {
                if *subtract {
                    "sub"
                } else {
                    "add"
                }
            }
            ThumbKind::PushPop { pop, .. } => {
                if *pop {
                    "pop"
                } else {
                    "push"
                }
            }
            ThumbKind::MultipleLoadStore { load, .. } => {
                if *load {
                    "ldmia"
                } else {
                    "stmia"
                }
            }
            ThumbKind::Branch { .. } => "b",
            ThumbKind::ConditionalBranch { .. } => "b",
            ThumbKind::BranchLinkPrefix { .. } | ThumbKind::BranchLinkSuffix { .. } => "bl",
            ThumbKind::SoftwareInterrupt { .. } => "swi",
        },
    }
}
