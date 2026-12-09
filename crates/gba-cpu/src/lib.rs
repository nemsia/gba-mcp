//! `gba-cpu` — Cœur **ARM7TDMI** de la Game Boy Advance.
//!
//! # Périmètre (`@dev-core`)
//!
//! - Décodeur/exécuteur **ARM 32-bit** et **Thumb 16-bit** ;
//! - *Barrel Shifter* (décalages logiques, arithmétiques et rotations) ;
//! - Registres bankés (`IRQ`, `FIQ`, `SVC`, `ABT`, `UND`) et CPSR/SPSR ;
//! - Pipeline à 3 étages (pré-fetch `PC + 8` en ARM, `PC + 4` en Thumb).
//!
//! # Invariants techniques
//!
//! 1. **Séparation stricte décodage / exécution** : le décodage
//!    ([`decode::decode_arm`], [`decode::decode_thumb`]) est une fonction pure
//!    retournant un [`decode::Instruction`], sans accès mémoire ni effet de
//!    bord. Elle est réutilisée comme désassembleur live par `gba-mcp`.
//! 2. **Déterminisme strict** : aucun accès à l'horloge système, tout est
//!    cadencé par les cycles du `Scheduler` porté par le bus.
//! 3. Ce crate ne modifie jamais `gba-core` : toute évolution de contrat passe
//!    par `@architect`.
//!
//! # État d'avancement (Sprint 1)
//!
//! | Élément | Ticket | Statut |
//! | :--- | :--- | :--- |
//! | Registres bankés ([`Registers`]) + CPSR/SPSR | S1-02 | ✅ livré (contrat + logique) |
//! | Type [`Cpu`] générique sur le bus | S1-02 | ✅ livré (squelette, sans `step`) |
//! | Décodeur ARM/Thumb ([`decode`]) | S1-03 / S1-04 | ⬜ **contrat livré, corps à implémenter** |
//! | Exécuteur + pipeline | S1-05 / S1-06 | ⬜ à faire |

pub mod cpu;
pub mod decode;
pub mod exec;
pub mod registers;

pub use cpu::{
    ABT_STACK, CYCLES_PER_FRAME, Cpu, FIQ_STACK, IRQ_STACK, InstructionObservation, ROM_BASE,
    SVC_STACK, UND_STACK, USER_STACK,
};
pub use decode::{
    AluOp, ArmKind, BlockMode, Condition, HalfAccess, HalfOffset, HiOp, Instruction, Operand,
    Shift, ShiftOp, ThumbAluOp, ThumbKind, decode_arm, decode_thumb, instruction_mnemonic,
};
pub use registers::{CpuMode, FLAG_C, FLAG_F, FLAG_I, FLAG_N, FLAG_T, FLAG_V, FLAG_Z, Registers};
