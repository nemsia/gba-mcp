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
//! Amorce d'API non fonctionnelle (vague W3) : [`Apu`] conserve les registres
//! `SOUND1CNT_*` mais ne génère aucun échantillon. [`Apu::sample`] renvoie
//! toujours `0` et [`Apu::step`] n'a aucun effet observable. L'implémentation
//! du PSG (canal 1, onde carrée) est l'objet du ticket S4-03 : les contrats QA
//! doivent rester rouges jusqu'à sa livraison.

/// État de l'APU : registres du canal 1 (PSG à onde carrée).
///
/// Amorce d'API, implémentation par le ticket S4-03 : aucune forme d'onde,
/// aucun enregistrement de phase ni effet audible n'est produit ici. Les
/// valeurs sont stockées telles quelles, sans règle métier.
///
/// Adresses GBATEK : `SOUND1CNT_L` = `0x0400_0060`, `SOUND1CNT_H` =
/// `0x0400_0062`, `SOUND1CNT_X` = `0x0400_0064`.
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Apu {
    /// `SOUND1CNT_L` (NR10) — balayage, adresse `0x0400_0060`.
    sound1cnt_l: u16,
    /// `SOUND1CNT_H` (NR11/NR12) — duty (bits 6-7), adresse `0x0400_0062`.
    sound1cnt_h: u16,
    /// `SOUND1CNT_X` (NR13/NR14) — fréquence (bits 0-10) et redémarrage
    /// (bit 15), adresse `0x0400_0064`.
    sound1cnt_x: u16,
}

impl Apu {
    /// Construit un APU neutre (tous les registres à zéro).
    pub fn new() -> Self {
        Self::default()
    }

    /// Stocke une écriture 16 bits dans le registre GBATEK correspondant.
    ///
    /// Amorce d'API, implémentation par le ticket S4-03 : les valeurs sont
    /// conservées sans décodage du duty, de la fréquence ni du redémarrage.
    /// Toute adresse inconnue est ignorée.
    pub fn write16(&mut self, addr: u32, value: u16) {
        match addr {
            0x0400_0060 => self.sound1cnt_l = value,
            0x0400_0062 => self.sound1cnt_h = value,
            0x0400_0064 => self.sound1cnt_x = value,
            _ => {}
        }
    }

    /// Avance l'état de `cycles` cycles.
    ///
    /// Amorce d'API, implémentation par le ticket S4-03 : aucun effet
    /// observable à ce stade (ni phase, ni compteur).
    pub fn step(&mut self, cycles: u64) {
        let _ = cycles;
    }

    /// Échantillon audio courant.
    ///
    /// Amorce d'API, implémentation par le ticket S4-03 : renvoie toujours
    /// `0`, quelles que soient les écritures de registres et l'avance des
    /// cycles. Aucune allocation, déterminisme strict.
    pub fn sample(&self) -> i16 {
        0
    }
}
