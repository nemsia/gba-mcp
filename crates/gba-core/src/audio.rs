//! Pont d'écritures audio entre le bus et l'APU (ADR-007).
//!
//! Le bus (`gba-mem`) possède les registres I/O et le `Scheduler` ; l'APU
//! (`gba-apu`) possède sa propre copie miroir des registres `TMnCNT_*` et des
//! FIFO Direct Sound. Pour que les FIFO soient cadencées en émulation
//! complète, le bus doit pouvoir **notifier** ses écritures sans dépendre de
//! l'APU : ce module fournit la valeur sérialisable échangée et le contrat du
//! consommateur. Aucune file, aucun `dyn` et aucune référence croisée ne sont
//! stockés dans `gba-core` — l'émetteur garde sa file dans son propre état
//! sérialisable (voir [`Bus::note_audio_write`],
//! [`Bus::drain_audio_writes`](crate::Bus::drain_audio_writes)).
//!
//! # Sémantique GBATEK (source de vérité)
//!
//! Les quatre timers occupent 4 octets chacun, à partir de `040000100h` :
//!
//! | Registre | Adresse | Rôle |
//! | :--- | :--- | :--- |
//! | `TMnCNT_L` | `0x0400_0100 + 4n` | valeur de recharge du compteur |
//! | `TMnCNT_H` | `0x0400_0102 + 4n` | contrôle |
//!
//! Dans `TMnCNT_H`, le **bit 7** valide le timer (`0` = arrêt, `1` = marche)
//! et les **bits 0-1** choisissent le préscaleur (`0` = /1, `1` = /64,
//! `2` = /256, `3` = /1024). La notification décrite ici est un **miroir
//! d'écriture** : elle répète une écriture I/O qui a déjà eu lieu dans le bus,
//! elle ne modifie ni le modèle de cycles, ni le `Scheduler`, ni le compteur
//! du timer. L'APU reste libre de réagir à ce miroir (recharge, front montant
//! de validation) dans son propre état.

use serde::{Deserialize, Serialize};

/// Écriture 16 bits miroir vers un registre I/O audio/timer.
///
/// Valeur de données **pure** : `addr` est une adresse bus canonique alignée
/// sur 2 octets (GBATEK « Timers » / « Sound »), `value` est le demi-mot
/// effectivement écrit. Le type dérive `Serialize`/`Deserialize` : une file
/// de ces écritures peut faire partie de l'état matériel sérialisé exigé par
/// le mode *Time-Travel* (ADR-001), sans pointeur ni trait objet dedans.
///
/// # Exemple
///
/// ```
/// use gba_core::audio::{AudioRegisterWrite, AudioWriteSink};
///
/// #[derive(Debug, Default)]
/// struct Recepteur(Vec<AudioRegisterWrite>);
///
/// impl AudioWriteSink for Recepteur {
///     fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
///         self.0.push(write);
///     }
/// }
///
/// let mut recepteur = Recepteur::default();
/// let ecriture = AudioRegisterWrite::new(0x0400_0102, 0x0080); // TM0CNT_H : enable
/// recepteur.accept_audio_write(ecriture);
/// assert_eq!(recepteur.0, vec![ecriture]);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioRegisterWrite {
    /// Adresse bus du registre écrit (par exemple `0x0400_0102` = `TM0CNT_H`).
    pub addr: u32,
    /// Demi-mot écrit dans ce registre.
    pub value: u16,
}

impl AudioRegisterWrite {
    /// Construit une notification d'écriture 16 bits.
    ///
    /// L'adresse n'est pas validée ici : un consommateur ignorera les
    /// adresses qu'il ne connaît pas (comportement actuel de `Apu::write16`).
    pub const fn new(addr: u32, value: u16) -> Self {
        Self { addr, value }
    }

    /// Adresse canonique de `TMnCNT_L` (`0x0400_0100 + 4n`) pour
    /// `timer` dans `0..=3`, `None` sinon (aucune panique).
    pub const fn timer_reload_addr(timer: u8) -> Option<u32> {
        match timer {
            0 => Some(crate::constants::TMNCNT_L_BASE),
            1 => Some(crate::constants::TMNCNT_L_BASE + 4),
            2 => Some(crate::constants::TMNCNT_L_BASE + 8),
            3 => Some(crate::constants::TMNCNT_L_BASE + 12),
            _ => None,
        }
    }

    /// Adresse canonique de `TMnCNT_H` (`0x0400_0102 + 4n`) pour
    /// `timer` dans `0..=3`, `None` sinon (aucune panique).
    pub const fn timer_control_addr(timer: u8) -> Option<u32> {
        match timer {
            0 => Some(crate::constants::TMNCNT_H_BASE),
            1 => Some(crate::constants::TMNCNT_H_BASE + 4),
            2 => Some(crate::constants::TMNCNT_H_BASE + 8),
            3 => Some(crate::constants::TMNCNT_H_BASE + 12),
            _ => None,
        }
    }
}

/// Consommateur de notifications d'écriture audio (ADR-007).
///
/// Implémenté côté `gba-apu` en délégant à `Apu::write16(addr, value)` : le
/// contrat n'impose aucune logique d'échantillonnage et ne modifie pas le
/// modèle de cycles. Le trait reste non objet dans les chemins critiques :
/// [`Bus::drain_audio_writes`](crate::Bus::drain_audio_writes) reçoit
/// `&mut S` avec `S: AudioWriteSink` (dispatch statique).
pub trait AudioWriteSink {
    /// Reçoit une écriture miroir ; implémentation par défaut **neutre**
    /// (aucun effet), pour que les consommateurs de test ne soient pas
    /// obligés de tout implémenter.
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        let _ = write;
    }
}
