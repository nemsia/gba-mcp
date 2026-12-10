#![cfg(feature = "audio")]
//! Sortie audio hôte optionnelle (W19-02 / G1) — adaptateur natif et sonde.
//!
//! Ce module n'est compilé que sous la feature `audio`, activée par défaut
//! depuis G1 (désactivable par `--no-default-features`). Le repli d'exécution
//! reste [`RecepteurApuSilencieux`] : aucune carte
//! son, aucun outillage système et aucune erreur d'ouverture ne doivent
//! provoquer de panique ni modifier l'état matériel sérialisé.
//!
//! Le pont ADR-007 est conservé telles quelles : les miroirs d'écriture du bus
//! sont livrés à l'APU possédé par l'adaptateur, puis la frontière de frame
//! consigne l'état typé avant l'avance par les cycles CPU. L'adaptateur n'insère
//! aucun cycle propre, ne lit aucune horloge système et ne génère aucun aléa.
//!
//! La cadence de extraction est dérivée de GBATEK : l'horloge maître divisée
//! par 512 donne 32768 Hz. Le rythme d'appel du périphérique n'est jamais pris
//! comme référence ; en cas de sous-débit du tampon, l'échantillon local est
//! neutre (silence), sans blocage.

use std::fmt;
use std::process::Command;
use std::sync::{Arc, Mutex};

use gba_core::audio::{AudioRegisterWrite, AudioWriteSink};
use gba_core::constants::MASTER_CLOCK_HZ;

use cpal::{
    BufferSize, OutputCallbackInfo, SampleRate, Stream, StreamConfig, default_host,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use crate::RecepteurApuSilencieux;

/// Diviseur GBATEK du générateur audio : 16,78 MHz / 512 = 32768 Hz.
const DIVISEUR_AUDIO: u64 = 512;
/// Nombre de canaux demandés au flux de sortie (stéréo).
const CANAUX: u16 = 2;
/// Profondeur du tampon circulaire pré-alloué une seule fois à l'ouverture.
/// Aucune allocation n'a lieu dans le callback ni à chaque échantillon.
const CAPACITE_TAMPON: usize = 4096;

/// Outil interrogé par la sonde, sans installation ni compilation.
const OUTIL_PKG_CONFIG: &str = "pkg-config";
/// Argument de la sonde : simple test d'existence, sans effet de bord.
const ARGUMENT_EXISTS: &str = "--exists";
/// Bibliothèque de développement cherchée par la sonde.
const BIBLIOTHEQUE_ALSA: &str = "alsa";
/// En-tête de développement cherché par la sonde.
const EN_TETE_ALSA: &str = "asoundlib.h";

/// Cause explicite d'un repli sur la sortie silencieuse.
///
/// Aucune variante ne porte de périphérique : le repli est total, jamais une
/// demi-initialisation silencieuse qui masquerait une sonde rouge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErreurAudio {
    /// Outil, fichier `.pc` ou en-tête absent.
    SondeNegative,
    /// Fréquence GBATEK non representable sur l'hôte.
    FrequenceInvalide,
    /// Aucun périphérique de sortie par défaut.
    PeripheriqueAbsent,
    /// Le flux n'a pas pu être construit (format ou cadence refusés).
    FluxIndisponible,
    /// Le flux a été construit mais n'a pas démarré.
    DemarrageImpossible,
}

impl fmt::Display for ErreurAudio {
    fn fmt(&self, formateur: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::SondeNegative => "outillage ALSA absent",
            Self::FrequenceInvalide => "cadence GBATEK non representable",
            Self::PeripheriqueAbsent => "aucun peripherique de sortie",
            Self::FluxIndisponible => "creation du flux refusee",
            Self::DemarrageImpossible => "demarrage du flux refuse",
        };
        formateur.write_str(message)
    }
}

impl std::error::Error for ErreurAudio {}

/// Vrai si l'en-tête de développement est lisible.
///
/// Le sysroot éventuellement fourni par la CI est honoré, sans panique ni
/// installation : une `PathBuf` est construite uniquement ici, à la sonde,
/// jamais par échantillon.
fn en_tete_present() -> bool {
    let racine = std::env::var("PKG_CONFIG_SYSROOT_DIR").unwrap_or_default();
    let chemins = [
        std::path::PathBuf::from(&racine)
            .join("usr/include/alsa")
            .join(EN_TETE_ALSA),
        std::path::PathBuf::from("/usr/include/alsa").join(EN_TETE_ALSA),
        std::path::PathBuf::from("/usr/local/include/alsa").join(EN_TETE_ALSA),
    ];
    chemins.iter().any(|chemin| chemin.is_file())
}

/// Sonde l'outillage ALSA : `pkg-config --exists alsa` et en-tête `asoundlib.h`.
///
/// Retourne `false` sans panique si l'un des deux manque. Aucun paquet n'est
/// installé, aucun binaire n'est compilé et aucune carte son n'est ouverte.
pub fn sonde_alsa_disponible() -> bool {
    let outillage = Command::new(OUTIL_PKG_CONFIG)
        .args([ARGUMENT_EXISTS, BIBLIOTHEQUE_ALSA])
        .status()
        .map(|etat| etat.success())
        .unwrap_or(false);
    outillage && en_tete_present()
}

/// Tampon circulaire SPSC de taille fixe, pré-alloué à la construction.
#[derive(Debug)]
struct TamponEchantillons {
    echantillons: [i16; CAPACITE_TAMPON],
    lecture: usize,
    ecriture: usize,
    compte: usize,
}

impl TamponEchantillons {
    fn new() -> Self {
        Self {
            echantillons: [0_i16; CAPACITE_TAMPON],
            lecture: 0_usize,
            ecriture: 0_usize,
            compte: 0_usize,
        }
    }

    /// Écrit un échantillon ; un débordement est ignoré, jamais bloquant.
    fn pousser(&mut self, valeur: i16) {
        if self.compte < self.echantillons.len() {
            self.echantillons[self.ecriture] = valeur;
            self.ecriture = (self.ecriture.saturating_add(1)) % self.echantillons.len();
            self.compte = self.compte.saturating_add(1);
        }
    }

    /// Lit un échantillon ; sous-débit = silence local et observable.
    fn tirer(&mut self) -> i16 {
        if self.compte == 0 {
            return 0_i16;
        }
        let valeur = self.echantillons[self.lecture];
        self.lecture = (self.lecture.saturating_add(1)) % self.echantillons.len();
        self.compte = self.compte.saturating_sub(1);
        valeur
    }
}

/// Adaptateur hôte : APU sérialisable, flux non sérialisable et tampon partagé.
///
/// Le flux reste confiné ici, jamais dans l'état Time-Travel consigné. Le Debug
/// est écrit à la main car `Stream` n'expose pas d'implémentation Debug portable.
pub struct AdaptateurCpal {
    recepteur: RecepteurApuSilencieux,
    tampon: Arc<Mutex<TamponEchantillons>>,
    /// Conservé vivant jusqu'à la fermeture de l'adaptateur : la lecture du
    /// flux est un effet de bord, aucune lecture du champ n'est nécessaire.
    #[allow(dead_code)]
    flux: Stream,
}

impl fmt::Debug for AdaptateurCpal {
    fn fmt(&self, formateur: &mut fmt::Formatter<'_>) -> fmt::Result {
        formateur
            .debug_struct("AdaptateurCpal")
            .field("recepteur", &self.recepteur)
            .field("tampon", &self.tampon)
            .finish_non_exhaustive()
    }
}

impl AdaptateurCpal {
    /// Ouvre un flux I16 stéréo à la cadence GBATEK, ou retourne une erreur
    /// explicite. Aucun `unwrap`, aucun `expect`, aucune panique, aucun `unsafe`.
    pub fn ouvrir() -> Result<Self, ErreurAudio> {
        if !sonde_alsa_disponible() {
            return Err(ErreurAudio::SondeNegative);
        }
        let hote = default_host();
        let peripherique = hote
            .default_output_device()
            .ok_or(ErreurAudio::PeripheriqueAbsent)?;
        let frequence = u32::try_from(MASTER_CLOCK_HZ / DIVISEUR_AUDIO)
            .map_err(|_erreur| ErreurAudio::FrequenceInvalide)?;
        if frequence == 0 {
            return Err(ErreurAudio::FrequenceInvalide);
        }
        let configuration = StreamConfig {
            channels: CANAUX,
            sample_rate: SampleRate(frequence),
            buffer_size: BufferSize::Default,
        };

        let tampon = Arc::new(Mutex::new(TamponEchantillons::new()));
        let partage = Arc::clone(&tampon);
        let flux = peripherique
            .build_output_stream::<i16, _, _>(
                &configuration,
                move |donnees: &mut [i16], _info: &OutputCallbackInfo| {
                    let Ok(mut files) = partage.lock() else {
                        for echantillon in donnees.iter_mut() {
                            *echantillon = 0_i16;
                        }
                        return;
                    };
                    for echantillon in donnees.iter_mut() {
                        *echantillon = files.tirer();
                    }
                },
                |_erreur| {},
                None,
            )
            .map_err(|_erreur| ErreurAudio::FluxIndisponible)?;
        flux.play()
            .map_err(|_erreur| ErreurAudio::DemarrageImpossible)?;
        Ok(Self {
            recepteur: RecepteurApuSilencieux::new(),
            tampon,
            flux,
        })
    }

    /// État matériel de l'APU de l'hôte, pour la consignation typée unique.
    pub fn recepteur(&self) -> &RecepteurApuSilencieux {
        &self.recepteur
    }

    /// Accès en écriture pour le collecteur ADR-007.
    pub fn recepteur_mut(&mut self) -> &mut RecepteurApuSilencieux {
        &mut self.recepteur
    }

    /// Avance l'APU des cycles déjà fournis par le CPU, sans cycle propre.
    pub fn step(&mut self, cycles: u64) {
        self.recepteur.step(cycles);
    }

    /// Niveau courant produit par l'APU (GBATEK PSG/FIFO).
    pub fn sample(&self) -> i16 {
        self.recepteur.sample()
    }

    /// Dépose un échantillon dans le tampon, sans allocation ni blocage.
    pub fn pousser_echantillon(&mut self, valeur: i16) {
        if let Ok(mut files) = self.tampon.lock() {
            files.pousser(valeur);
        }
    }
}

/// Pont ADR-007 : mêmes miroirs d'écriture que le récepteur silencieux.
impl AudioWriteSink for AdaptateurCpal {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        self.recepteur.accept_audio_write(write);
    }
}

/// Sortie hôte active : repli strict ou adaptateur ouvert avec succès.
#[derive(Debug)]
pub enum SortieAudioHote {
    /// Repli déterministe, sans périphérique (comportement par défaut).
    Silencieux(RecepteurApuSilencieux),
    /// Flux réellement ouvert et démarré.
    Cpal(AdaptateurCpal),
}

impl SortieAudioHote {
    /// État matériel exposé à `gba-mcp`, quelle que soit la variante active.
    pub fn recepteur(&self) -> &RecepteurApuSilencieux {
        match self {
            Self::Silencieux(recepteur) => recepteur,
            Self::Cpal(adaptateur) => adaptateur.recepteur(),
        }
    }

    /// Accès en écriture pour le collecteur des miroirs ADR-007.
    pub fn recepteur_mut(&mut self) -> &mut RecepteurApuSilencieux {
        match self {
            Self::Silencieux(recepteur) => recepteur,
            Self::Cpal(adaptateur) => adaptateur.recepteur_mut(),
        }
    }

    /// Avance l'APU des cycles CPU exacts, sans cycle propre.
    pub fn step(&mut self, cycles: u64) {
        match self {
            Self::Silencieux(recepteur) => recepteur.step(cycles),
            Self::Cpal(adaptateur) => adaptateur.step(cycles),
        }
    }

    /// Niveau courant de l'APU, fonction pure de l'état matériel.
    pub fn sample(&self) -> i16 {
        match self {
            Self::Silencieux(recepteur) => recepteur.sample(),
            Self::Cpal(adaptateur) => adaptateur.sample(),
        }
    }

    /// Dépose un échantillon dans le tampon quand un flux est ouvert.
    pub fn pousser_echantillon(&mut self, valeur: i16) {
        match self {
            Self::Silencieux(_recepteur) => {}
            Self::Cpal(adaptateur) => adaptateur.pousser_echantillon(valeur),
        }
    }
}

/// Délégation statique du pont ADR-007 à la variante active.
impl AudioWriteSink for SortieAudioHote {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        match self {
            Self::Silencieux(recepteur) => recepteur.accept_audio_write(write),
            Self::Cpal(adaptateur) => adaptateur.accept_audio_write(write),
        }
    }
}

/// Sélectionne la sortie : `Cpal` uniquement si la sonde et l'ouverture
/// réussissent, sinon repli strict sur `Silencieux`.
pub fn selectionner_sortie_audio() -> SortieAudioHote {
    if sonde_alsa_disponible() {
        match AdaptateurCpal::ouvrir() {
            Ok(adaptateur) => SortieAudioHote::Cpal(adaptateur),
            Err(_erreur) => SortieAudioHote::Silencieux(RecepteurApuSilencieux::new()),
        }
    } else {
        SortieAudioHote::Silencieux(RecepteurApuSilencieux::new())
    }
}
