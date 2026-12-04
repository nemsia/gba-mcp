//! `gba-app` — Application desktop de l'émulateur.
//!
//! # Périmètre (`@dev-media`)
//!
//! - Boucle principale d'émulation et fenêtre (`eframe`/`egui`) ;
//! - Sortie audio (`cpal`) branchée sur `gba-apu` ;
//! - Vues de debug : tuiles VRAM, palette, OAM, timeline de rembobinage ;
//! - Contrôles clavier/manette mappés sur le keypad virtuel.
//!
//! # Invariants techniques
//!
//! 1. L'avance de l'émulateur est **découplée** du taux de rafraîchissement de
//!    l'écran via un accumulateur de cycles, tout en exposant des hooks pour le
//!    pilotage externe par `gba-mcp`.
//! 2. Seul crate autorisé à dépendre de `gba-mcp`.
//!
//! # État d'avancement
//!
//! Squelette initial (Sprint 3 « PPU & Affichage ») : la boucle et la fenêtre
//! sont à implémenter.
//!
//! # Amorce d'API (PR A de la vague W5 — ticket S3-05)
//!
//! Le noyau applicatif ci-dessous est une **amorce d'API non fonctionnelle** :
//! l'implémentation est prévue par le ticket S3-05. Aucune boucle, aucun rendu
//! de ligne et aucune avancée de cycles ne sont réalisés ici.
//!
//! Le temps est **injecté** par `advance_cycles` : aucune horloge système ni
//! génération aléatoire n'est utilisée dans ce crate, tout sera cadencé par
//! les cycles transmis par l'appelant.

use gba_ppu::Ppu;

/// Amorce d'API du noyau applicatif — implémentation par le ticket S3-05.
///
/// État complet sérialisable pour le mode Time-Travel : unité de rendu, reste
/// de cycles, compteur de frames et masque du registre `KEYINPUT`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct App {
    /// Unité de rendu. Son framebuffer est pré-alloué à
    /// `SCREEN_WIDTH × SCREEN_HEIGHT` demi-mots RGB555 (constantes de
    /// `gba-core::constants`) ; l'amorce le laisse à zéro.
    #[serde(default)]
    ppu: Ppu,
    /// Cycles injectés mais non encore consommés : l'implémentation S3-05
    /// conservera le reste entre deux appels, sans perte ni double comptage.
    #[serde(default)]
    cycle_remainder: u64,
    /// Nombre de frames complètes avancées (amorce : toujours à zéro).
    #[serde(default)]
    frame_count: u64,
    /// Masque du registre `KEYINPUT` (bit à zéro = touche pressée).
    #[serde(default)]
    keypad: u16,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    /// Construit un état neutre.
    ///
    /// Amorce d'API, implémentation par le ticket S3-05.
    pub fn new() -> Self {
        Self {
            ppu: Ppu::default(),
            cycle_remainder: 0,
            frame_count: 0,
            keypad: 0,
        }
    }

    /// Injecte le temps dans l'émulateur ; c'est l'appelant qui le fournit,
    /// sans lecture d'une horloge système.
    ///
    /// Amorce d'API, implémentation par le ticket S3-05 : cette méthode est
    /// **inerte** — aucune ligne n'est rendue, ni le compteur de frames ni le
    /// reste de cycles ne sont modifiés.
    pub fn advance_cycles(&mut self, cycles: u64) {
        let _ = cycles;
    }

    /// Framebuffer RGB555 pré-alloué, `SCREEN_WIDTH × SCREEN_HEIGHT` demi-mots
    /// (constantes de `gba-core::constants`).
    ///
    /// Amorce d'API, implémentation par le ticket S3-05 : tous les pixels sont
    /// à zéro.
    pub fn framebuffer(&self) -> &[u16] {
        self.ppu.framebuffer()
    }

    /// Nombre de frames avancées.
    ///
    /// Amorce d'API, implémentation par le ticket S3-05.
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    /// Restitue le masque courant du registre `KEYINPUT`.
    pub fn keypad_state(&self) -> u16 {
        self.keypad
    }

    /// Stocke le masque du registre `KEYINPUT`.
    ///
    /// Seule partie fonctionnelle de l'amorce, nécessaire à la compilation
    /// des contrats.
    pub fn set_keypad(&mut self, bits: u16) {
        self.keypad = bits;
    }

    /// Cycles injectés non encore consommés.
    ///
    /// Amorce d'API, implémentation par le ticket S3-05 : le reste reste à
    /// zéro, aucune avancée n'étant effectuée.
    pub fn cycle_remainder(&self) -> u64 {
        self.cycle_remainder
    }
}
