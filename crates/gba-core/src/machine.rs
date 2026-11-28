//! Contrat d'entrée machine — **ADR-001**.
//!
//! Une console émulée n'est pilotée que par ce trait : harnais de tests,
//! binaire CLI headless et application desktop partagent le même vocabulaire.
//!
//! # Garanties
//!
//! - **Sérialisation universelle** : le supertrait [`Savestate`] impose que
//!   l'état complet de la machine soit `Serialize + Deserialize`, condition du
//!   mode *Time-Travel*.
//! - **Zéro panique** : les erreurs de chargement sont exprimées par
//!   l'enum explicite [`RomError`], jamais par une assertion.
//! - **Généricité statique** : le trait étant non objet (supertrait `Savestate`),
//!   on l'utilise en `<M: Machine>`, sans dispatch dynamique dans les boucles.

use core::fmt;

use serde::{Deserialize, Serialize};

use crate::savestate::Savestate;

/// Taille minimale du header GBA (0x00..0xC0), source : GBATEK.
pub const GBA_HEADER_SIZE: usize = 192;

/// Erreurs de chargement d'une image ROM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RomError {
    /// L'image est plus courte que le header attendu.
    TooSmall {
        /// Nombre d'octets réellement fournis.
        len: usize,
    },
    /// Le header est malformé (logo Nintendo ou somme de complément invalide).
    InvalidHeader,
}

impl fmt::Display for RomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooSmall { len } => write!(
                f,
                "image ROM trop courte : {len} octets (header attendu : {GBA_HEADER_SIZE})"
            ),
            Self::InvalidHeader => write!(
                f,
                "header GBA invalide (logo Nintendo ou somme de complément)"
            ),
        }
    }
}

impl std::error::Error for RomError {}

/// Porte d'entrée unique d'une console émulée (voir ADR-001).
///
/// # Exemple d'usage générique
///
/// ```
/// use gba_core::Machine;
///
/// fn exécute_une_trame<M: Machine>(machine: &mut M) -> u64 {
///     machine.run_frame()
/// }
/// ```
pub trait Machine: Savestate {
    /// Charge une image ROM après validation de son header.
    fn load_rom(&mut self, rom: &[u8]) -> Result<(), RomError>;

    /// Exécute la prochaine instruction et retourne les cycles consommés.
    fn step_instruction(&mut self) -> u64;

    /// Exécute jusqu'à la fin de la trame courante et retourne les cycles consommés.
    fn run_frame(&mut self) -> u64;

    /// Cycle courant, aligné sur le [`Scheduler`](crate::Scheduler) partagé.
    fn cycle(&self) -> u64;

    /// Remise à zéro complète : registres, mémoire et périphériques.
    fn reset(&mut self);
}
