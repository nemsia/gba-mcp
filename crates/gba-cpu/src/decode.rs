//! Contrat de **décodage** pur : `word -> Instruction`, sans accès mémoire ni
//! effet de bord (invariant n°1 de `gba-cpu`).
//!
//! Ce module est la source de vérité du décodage ARM 32-bit et Thumb 16-bit :
//! il sert à la fois d'entrée de l'exécuteur (`gba-cpu`) et de désassembleur
//! live (`gba-mcp`).
//!
//! # État d'avancement
//!
//! Les **types** ci-dessous constituent le contrat verrouillé (tickets S1-03 /
//! S1-04). Les fonctions [`decode_arm`] et [`decode_thumb`] sont pour l'instant
//! des **stubs** : elles retournent systématiquement [`Instruction::Undecoded`]
//! et seront implémentées par `@dev-core` sur `feat/cpu-decode-arm` puis
//! `feat/cpu-decode-thumb`, sous la supervision des tests d'acceptation
//! `tests/cpu_decode_arm.rs` et `tests/cpu_decode_thumb.rs`.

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

/// Opérations du bloc *Data Processing* (ARM) et *ALU* (Thumb format 4).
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

/// Mode de décalage du *Barrel Shifter*.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shift {
    /// Décalage logique à gauche (LSL) de `u8` bits.
    Lsl(u8),
    /// Décalage logique à droite (LSR) de `u8` bits.
    Lsr(u8),
    /// Décalage arithmétique à droite (ASR) de `u8` bits.
    Asr(u8),
    /// Rotation à droite (ROR) de `u8` bits.
    Ror(u8),
    /// LSL par registre : `u8` = numéro du registre Rs.
    LslByRegister(u8),
    /// LSR par registre : `u8` = numéro du registre Rs.
    LsrByRegister(u8),
    /// ASR par registre : `u8` = numéro du registre Rs.
    AsrByRegister(u8),
    /// ROR par registre (RRX si décalage nul) : `u8` = numéro du registre Rs.
    RorByRegister(u8),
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
        /// Accumulateur (MLA) / inutilisé (MUL).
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
    /// Formats 4/5 : LDR/STR (octet ou mot).
    SingleDataTransfer {
        /// LDR si vrai, STR sinon.
        load: bool,
        /// Transfert d'octet (B) plutôt que de mot.
        byte: bool,
        /// Destination / source.
        rd: u8,
        /// Base.
        rn: u8,
        /// Offset (immédiat ou registre).
        operand: Operand,
        /// Indexation pré (P) ou post (0) — l'écriture de base est forcée en post.
        pre_indexed: bool,
        /// Write-back (W).
        write_back: bool,
        /// Accès mode utilisateur (LDR/LTR en mode user) — encodage réservé, à valider.
        user_bank: bool,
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
        /// Registres du mode utilisateur (S bit).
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
    },
    /// Format 13 : MSR — écriture CPSR/SPSR (registre ou immédiat).
    MoveToStatus {
        /// SPSR si vrai, CPSR sinon.
        from_spsr: bool,
        /// Nouvelles valeurs (registre décalé ou immédiat reconstruit).
        operand: Operand,
        /// Masque des champs concernés (f : drapeaux, s : contrôle, x : extension, c : mode).
        mask: u8,
    },
    /// Format 14 : SWI.
    SoftwareInterrupt {
        /// Commentaire immédiat.
        comment: u32,
    },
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
        op: AluOp,
        /// Source.
        rs: u8,
        /// Destination.
        rd: u8,
    },
    /// Format 5 : registres hauts ADD/CMP/MOV.
    HiRegisterOperation {
        /// Opération.
        op: HiOp,
        /// Destination (bit 4 porté par H1).
        rd: u8,
        /// Source (bit 4 porté par H2).
        rs: u8,
    },
    /// Format 5 : BX Rm.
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
        /// Offset (×4 pour les mots).
        imm5: u8,
        /// Base.
        rb: u8,
        /// Destination / source.
        rd: u8,
    },
    /// Format 10 : LDRH/STRH offset immédiat 5 bits (×2).
    LoadStoreHalfword {
        /// Type d'accès (`StoreHalf` ou `LoadHalf`).
        access: HalfAccess,
        /// Offset (×2).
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
        /// Destination / source.
        rd: u8,
        /// Offset (×4).
        imm: u8,
    },
    /// Format 12 : ADR — calcul d'adresse PC ou SP-relative.
    LoadAddress {
        /// SP-relative si vrai, PC-relative sinon.
        sp_relative: bool,
        /// Destination.
        rd: u8,
        /// Offset (×4).
        imm: u16,
    },
    /// Format 13 : ADD SP, #imm / SUB SP, #imm.
    AddAdjustSp {
        /// SUB si vrai, ADD sinon.
        subtract: bool,
        /// Offset (×4).
        imm: u8,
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
    /// Format 16 : B inconditionnel (offset déjà converti en octets).
    Branch {
        /// Décalage signé en octets (imm11 * 2).
        offset: i32,
    },
    /// Format 15 : B conditionnel (offset déjà converti en octets).
    ConditionalBranch {
        /// Condition (0000..1110 ; 1111 est indéfini).
        cond: Condition,
        /// Décalage signé en octets (imm8 * 2).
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

/// Décodage d'un mot **ARM 32-bit** — fonction pure, sans effet de bord.
///
/// # Statut
///
/// **Stub** (S1-03) : retourne [`Instruction::Undecoded`] tant que `@dev-core`
/// n'a pas livré le décodeur sur `feat/cpu-decode-arm`. Les vecteurs
/// d'acceptation vivent dans `tests/cpu_decode_arm.rs`.
#[must_use]
pub fn decode_arm(word: u32) -> Instruction {
    // Contrat : total, pur, déterministe — aucun accès mémoire.
    Instruction::Undecoded(word)
}

/// Décodage d'un demi-mot **Thumb 16-bit** — fonction pure, sans effet de bord.
///
/// # Statut
///
/// **Stub** (S1-04) : retourne [`Instruction::Undecoded`] tant que `@dev-core`
/// n'a pas livré le décodeur sur `feat/cpu-decode-thumb`. Les vecteurs
/// d'acceptation vivent dans `tests/cpu_decode_thumb.rs`.
#[must_use]
pub fn decode_thumb(halfword: u16) -> Instruction {
    Instruction::Undecoded(u32::from(halfword))
}
