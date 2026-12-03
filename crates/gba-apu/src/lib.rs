//! `gba-apu` — Unité audio (*Audio Processing Unit*).
//!
//! # Périmètre (`@dev-media`)
//!
//! - 4 canaux legacy **PSG** hérités de la DMG (2 sons, 1 onde, 1 bruit) ;
//! - 2 canaux **Direct Sound** (FIFO A / B) pilotés par les Timers 0/1 et le DMA ;
//! - Mixage, registres `SOUNDCNT_x`, `SOUNDBIAS` et séquenceur de canaux.
//!
//! # Invariants techniques
//!
//! - **Zéro allocation** par échantillon : tampons pré-alloués dans l'état.
//! - **Déterminisme strict** : la génération d'échantillons est cadencée par
//!   les cycles du `Scheduler` (pas de `std::time::Instant`).
//! - Toute structure d'état dérive `Serialize` + `Deserialize` (mode Time-Travel).
//!
//! # État d'avancement
//!
//! Canal 1 PSG (onde carrée, ticket S4-03) opérationnel : les registres
//! `SOUND1CNT_*` pilotent le duty, la fréquence et le redémarrage de phase.
//! L'échantillonnage est une fonction pure de la **phase absolue** sérialisée,
//! sans allocation. La position dans la demi-période et la polarité en sont
//! dérivées, si bien qu'un aller-retour `serde` conserve exactement la suite
//! d'échantillons à venir, sans champ reconstruit.
//!
//! **Dettes documentées** (hors contrats S4-03) : l'enveloppe (`SOUND1CNT_H`
//! bits 8-15), le balayage (`SOUND1CNT_L`), la longueur, les canaux 2 à 4 et
//! les FIFO Direct Sound ne sont pas encore modélisés ; l'amplitude reste
//! normalisée en attendant le mixage et le contrôle de volume.

/// Amplitude normalisée du signal PSG, en attendant le mixage final.
const AMPLITUDE: i16 = 4096;

/// État de l'APU : registres et phase absolue du canal 1 (PSG à onde carrée).
///
/// Adresses GBATEK : `SOUND1CNT_L` = `0x0400_0060`, `SOUND1CNT_H` =
/// `0x0400_0062`, `SOUND1CNT_X` = `0x0400_0064`.
///
/// `phase_abs` compte les cycles écoulés depuis le dernier redémarrage, bornés
/// modulo la période complète `2 * 8 * (2048 - x)`. Tout état matériel est
/// sérialisé : aucun champ n'est exclu ni reconstruit à la désérialisation.
/// De `phase_abs` on dérive en lecture seule :
///
/// - la position dans la demi-période : `phase_abs % demi_periode` ;
/// - la polarité (alternance des demi-périodes) : `(phase_abs / demi_periode) % 2`.
///
/// L'aller-retour `serde` préserve donc la totalité du générateur : les cycles
/// futurs produisent exactement les mêmes échantillons avant et après
/// restauration.
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Apu {
    /// `SOUND1CNT_L` (NR10) — balayage, adresse `0x0400_0060`.
    /// Conservé tel quel ; le balayage est une dette documentée.
    sound1cnt_l: u16,
    /// `SOUND1CNT_H` (NR11/NR12) — duty (bits 6-7), adresse `0x0400_0062`.
    /// L'enveloppe (bits 8-15) est une dette documentée.
    sound1cnt_h: u16,
    /// `SOUND1CNT_X` (NR13/NR14) — fréquence (bits 0-10) et redémarrage
    /// (bit 15), adresse `0x0400_0064`.
    sound1cnt_x: u16,
    /// Cycles depuis le dernier redémarrage, modulo la période complète.
    /// Sérialisé comme n'importe quel autre champ d'état matériel.
    phase_abs: u64,
}

impl Apu {
    /// Construit un APU neutre (tous les registres et la phase à zéro).
    pub fn new() -> Self {
        Self::default()
    }

    /// Stocke une écriture 16 bits dans le registre GBATEK correspondant.
    ///
    /// Une écriture de `SOUND1CNT_X` avec le bit 15 à 1 redémarre la phase
    /// absolue du canal 1. Toute adresse inconnue est ignorée.
    pub fn write16(&mut self, addr: u32, value: u16) {
        match addr {
            0x0400_0060 => self.sound1cnt_l = value,
            0x0400_0062 => self.sound1cnt_h = value,
            0x0400_0064 => {
                self.sound1cnt_x = value;
                if value & 0x8000 != 0 {
                    self.phase_abs = 0;
                }
            }
            _ => {}
        }
    }

    /// Durée d'une demi-période de l'onde carrée, en cycles CPU.
    ///
    /// GBATEK donne `f = 2^24 / (16 * (2048 - x))` Hz pour une horloge de
    /// 2^24 Hz : la période complète dure `16 * (2048 - x)` cycles, donc la
    /// demi-période `8 * (2048 - x)` cycles. Le masque 11 bits borne `x` et
    /// le plancher évite toute valeur nulle.
    fn demi_periode_cycles(&self) -> u64 {
        let x = u64::from(self.sound1cnt_x & 0x07FF);
        8 * 2048_u64.saturating_sub(x).max(1)
    }

    /// Durée de la partie haute sur une demi-période.
    ///
    /// `SOUND1CNT_H` bits 6-7 : 0 = 12,5 %, 1 = 25 %, 2 = 50 %, 3 = 75 %.
    fn cycles_haut(&self, demi_periode: u64) -> u64 {
        let pas = demi_periode / 8;
        match (self.sound1cnt_h >> 6) & 0x03 {
            0 => pas,
            1 => 2 * pas,
            2 => 4 * pas,
            _ => 6 * pas,
        }
    }

    /// Avance la phase absolue du canal 1 de `cycles` cycles.
    ///
    /// Le modulo est calculé sur la période complète : la position dans la
    /// demi-période et la polarité sont dérivées en lecture seule par
    /// [`Apu::sample`], sans état auxiliaire à maintenir ni à restaurer.
    pub fn step(&mut self, cycles: u64) {
        let periode = 2 * self.demi_periode_cycles();
        self.phase_abs = self.phase_abs.wrapping_add(cycles % periode) % periode;
    }

    /// Échantillon audio courant du canal 1 : `+A`/`-A` selon le duty et la
    /// polarité de la demi-période en cours.
    ///
    /// La position dans la demi-période vaut `phase_abs % demi_periode` et la
    /// polarité `(phase_abs / demi_periode) % 2`. Fonction pure de la phase et
    /// des registres : aucun état modifié, aucune allocation, déterminisme
    /// strict.
    pub fn sample(&self) -> i16 {
        let demi_periode = self.demi_periode_cycles();
        let position = self.phase_abs % demi_periode;
        let polarite = (self.phase_abs / demi_periode) % 2 == 1;
        let haut = position < self.cycles_haut(demi_periode);
        if haut != polarite {
            AMPLITUDE
        } else {
            -AMPLITUDE
        }
    }
}
