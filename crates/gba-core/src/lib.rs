//! `gba-core` — **contrats partagés** du projet GBA-MCP.
//!
//! Ce crate est la source de vérité des interfaces inter-crates : traits
//! fondamentaux, constantes matérielles GBATEK et types d'état sérialisables.
//!
//! # Invariants
//!
//! - **Zéro logique métier** : aucune instruction CPU, aucun rendu, aucun son.
//!   Si une évolution d'interface est nécessaire, elle passe par `@architect`
//!   sur une branche `arch/*` (voir `docs/agents/architect.md`).
//! - **Sérialisation universelle** : toute structure d'état matériel dérive
//!   [`serde::Serialize`] et [`serde::Deserialize`] (contrainte du mode
//!   *Time-Travel*, voir [`savestate::Savestate`]).
//! - **Déterminisme strict** : aucun accès à l'horloge système ni génération
//!   aléatoire ; tout est cadencé par le cycle courant du [`Scheduler`].
//! - **Zéro panique** : les lints du workspace interdisent `.unwrap()`,
//!   `.expect()` et `panic!()` dans ce crate.
//!
//! # Modules
//!
//! | Module | Contenu |
//! | :--- | :--- |
//! | [`constants`] | Constantes matérielles (horloge, résolution, cadence scanline, timers). |
//! | [`bus`] | Trait [`Bus`] : lectures/écritures mémoire du CPU et du PPU. |
//! | [`audio`] | Miroir d'écriture audio et contrat du consommateur APU (ADR-007). |
//! | [`scheduler`] | Ordonnanceur d'événements centralisé ([`Scheduler`]). |
//! | [`savestate`] | Contrat [`Savestate`] appliqué à toute structure d'état. |
//! | [`machine`] | Porte d'entrée unique d'une console émulée ([`Machine`], ADR-001). |
//! | [`irq`] | Description matérielle de la fenêtre d'IRQ ([`IrqWindow`], ADR-009). |

pub mod audio;
pub mod bus;
pub mod constants;
pub mod irq;
pub mod machine;
pub mod savestate;
pub mod scheduler;

pub use audio::{AudioRegisterWrite, AudioWriteSink};
pub use bus::Bus;
pub use constants::{
    CYCLES_PER_HBLANK, CYCLES_PER_SCANLINE, MASTER_CLOCK_HZ, SCANLINES_PER_FRAME, SCREEN_HEIGHT,
    SCREEN_WIDTH, TIMER_ENABLE_MASK, TIMER_PRESCALER_MASK, TMNCNT_H_BASE, TMNCNT_L_BASE,
    VISIBLE_SCANLINES,
};
pub use irq::{IRQ_FLAG_ADDR, IRQ_HANDLER_POINTER_ADDR, IRQ_VECTOR_ADDR, IrqRegister, IrqWindow};
pub use machine::{GBA_HEADER_SIZE, Machine, RomError};
pub use savestate::Savestate;
pub use scheduler::{CycleCount, Event, Scheduler};
