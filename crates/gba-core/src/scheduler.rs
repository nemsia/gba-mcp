//! Ordonnanceur central d'événements (*Cycle Scheduler*).
//!
//! Sur GBA, le CPU, le PPU, les Timers et le DMA avancent à des rythmes liés
//! à l'horloge maître (16,78 MHz). Ce module fournit **la seule horloge
//! partagée** du système : aucune référence croisée `Arc<Mutex<...>>` n'est
//! nécessaire, les crates publient leurs événements ici et consomment ceux
//! qui leur appartiennent.
//!
//! Le comportement est strictement déterministe : deux exécutions partant du
//! même état produisent la même séquence d'événements, au cycle près.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use serde::{Deserialize, Serialize};

/// Compteur de cycles depuis le démarrage de la machine (horloge maître).
pub type CycleCount = u64;

/// Événements déclenchés par le [`Scheduler`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    /// Fin de la phase de dessin de la scanline (960 cycles) : début du HBlank.
    HBlankStart,
    /// Entrée en VBlank (scanline 160).
    VBlankStart,
    /// Fin de la trame courante (scanline 228).
    FrameComplete,
    /// Débordement du compteur du Timer `0..=3`.
    TimerOverflow(u8),
    /// Requête de transfert du canal DMA `0..=3`.
    DmaRequest(u8),
    /// Achèvement d'un transfert série Normal8 / Normal32 (GBATEK : `SIOCNT`
    /// bit 7 `Start` retombé à 0). L'échéance est celle de
    /// `GBASIOTransferCycles` (mGBA `sio.c` L351-366 : `8`/`32` bits ×
    /// `MASTER_CLOCK_HZ` / ((horloge interne ? 2048 : 256) × 1024)).
    ///
    /// L'IRQ `SIO` est levée à l'échéance matérielle `+7` quand le bit `Irq`
    /// (`SIOCNT` bit 14) est posé (mGBA `GBATestIRQ`, `gba.c` L591-597) ; le
    /// réveil de `Halt`/`IntrWait` suit `_triggerIRQ` (`gba.c` L1035-1047).
    /// Le délai et la levée `IF` restent appliqués par le bus au service de
    /// l'événement, jamais par `gba-core`.
    ///
    /// **Signal d'achèvement sans donnée** : ni valeur reçue, ni index de
    /// timer, ni canal. Cette variante remplace le jeton emprunté
    /// `Event::TimerOverflow(u8::MAX)` (ADR-008) et ne doit jamais être
    /// exposée comme un débordement de Timer aux consommateurs d'événements.
    SioComplete,
}

/// Entrée du tas : un événement planifié à un cycle donné.
///
/// `seq` est un numéro d'ordre (FIFO) pour départager les événements
/// simultanés et permettre l'annulation par jeton.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct ScheduledEvent {
    /// Cycle cible.
    at: CycleCount,
    /// Numéro d'ordre attribué lors de la planification.
    seq: u64,
    /// Événement à déclencher.
    event: Event,
}

/// Ordre **inversé** : `BinaryHeap` est un tas max et l'on veut extraire
/// l'événement le plus ancien (cycle le plus petit) en tête. À cycle égal,
/// l'ordre d'insertion (FIFO) est respecté.
impl Ord for ScheduledEvent {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .at
            .cmp(&self.at)
            .then_with(|| other.seq.cmp(&self.seq))
    }
}

impl PartialOrd for ScheduledEvent {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Ordonnanceur déterministe piloté par les cycles.
///
/// # Exemple
///
/// ```
/// use gba_core::{Event, Scheduler};
///
/// let mut scheduler = Scheduler::new();
/// scheduler.schedule(1232, Event::HBlankStart);
///
/// scheduler.advance(1232);
/// let (cycle, event) = scheduler.pop_due().unwrap_or((0, Event::FrameComplete));
/// assert_eq!((cycle, event), (1232, Event::HBlankStart));
/// ```
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Scheduler {
    /// Cycle courant de la machine.
    now: CycleCount,
    /// Compteur attribuant un numéro d'ordre unique à chaque planification.
    next_seq: u64,
    /// Tas d'événements en attente (tête = cycle le plus proche).
    queue: BinaryHeap<ScheduledEvent>,
}

impl Scheduler {
    /// Crée un ordonnanceur initialisé au cycle 0.
    pub fn new() -> Self {
        Self::default()
    }

    /// Cycle courant de la machine.
    pub fn now(&self) -> CycleCount {
        self.now
    }

    /// Avance l'horloge locale de `cycles`.
    pub fn advance(&mut self, cycles: CycleCount) {
        self.now = self.now.saturating_add(cycles);
    }

    /// Planifie `event` à `delay` cycles du moment courant.
    ///
    /// Retourne un **jeton** utilisable avec [`Scheduler::cancel`].
    pub fn schedule(&mut self, delay: CycleCount, event: Event) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let at = self.now.saturating_add(delay);
        self.queue.push(ScheduledEvent { at, seq, event });
        seq
    }

    /// Annule l'événement identifié par `token`.
    ///
    /// Retourne `true` s'il était toujours présent dans le tas.
    pub fn cancel(&mut self, token: u64) -> bool {
        let before = self.queue.len();
        self.queue.retain(|scheduled| scheduled.seq != token);
        self.queue.len() != before
    }

    /// Cycle du prochain événement, `None` si le tas est vide.
    pub fn next_cycle(&self) -> Option<CycleCount> {
        self.queue.peek().map(|scheduled| scheduled.at)
    }

    /// Retire et retourne le prochain événement **arrivé à échéance**
    /// (`at <= now`), ou `None` si le tas est vide ou si le prochain événement
    /// est encore dans le futur.
    pub fn pop_due(&mut self) -> Option<(CycleCount, Event)> {
        let is_due = match self.queue.peek() {
            Some(scheduled) => scheduled.at <= self.now,
            None => false,
        };
        if !is_due {
            return None;
        }
        self.queue
            .pop()
            .map(|scheduled| (scheduled.at, scheduled.event))
    }
}

#[cfg(test)]
mod tests {
    use super::{Event, Scheduler};

    #[test]
    fn les_evenements_sortent_par_cycle_croissant() {
        let mut scheduler = Scheduler::new();
        scheduler.schedule(64, Event::HBlankStart);
        scheduler.schedule(32, Event::TimerOverflow(0));
        scheduler.schedule(64, Event::DmaRequest(1));

        assert_eq!(scheduler.pop_due(), None);

        scheduler.advance(32);
        assert_eq!(scheduler.pop_due(), Some((32, Event::TimerOverflow(0))));
        assert_eq!(scheduler.pop_due(), None);

        scheduler.advance(32);
        assert_eq!(scheduler.pop_due(), Some((64, Event::HBlankStart)));
        // À cycle égal, l'ordre d'insertion (FIFO) est conservé.
        assert_eq!(scheduler.pop_due(), Some((64, Event::DmaRequest(1))));
        assert_eq!(scheduler.pop_due(), None);
    }

    #[test]
    fn les_evenements_en_retard_sortent_immediatement() {
        let mut scheduler = Scheduler::new();
        scheduler.schedule(10, Event::FrameComplete);

        scheduler.advance(100);
        assert_eq!(scheduler.pop_due(), Some((10, Event::FrameComplete)));
    }

    #[test]
    fn l_annulation_retire_l_evenement_du_tas() {
        let mut scheduler = Scheduler::new();
        let token = scheduler.schedule(16, Event::VBlankStart);

        assert!(scheduler.cancel(token));
        assert!(!scheduler.cancel(token));

        scheduler.advance(16);
        assert_eq!(scheduler.pop_due(), None);
    }
}
