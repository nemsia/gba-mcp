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
//! Noyau applicatif déterministe (S3-05, vague W5) : l'avance est cadencée
//! uniquement par les cycles injectés via [`App::advance_cycles`]. La fenêtre
//! `eframe`/`egui` et la sortie audio `cpal` restent tracées pour W6.
//!
//! Le temps est **injecté** par `advance_cycles` : aucune horloge système ni
//! génération aléatoire n'est utilisée dans ce crate, tout est cadencé par
//! les cycles transmis par l'appelant. Le rythme est dérivé de GBATEK via
//! `gba-core::constants` : 1232 cycles par scanline, 228 scanlines par frame,
//! 160 lignes visibles.

use gba_core::constants::{CYCLES_PER_SCANLINE, SCANLINES_PER_FRAME, VISIBLE_SCANLINES};
use gba_ppu::Ppu;

/// Noyau applicatif déterministe.
///
/// État complet sérialisable pour le mode Time-Travel : unité de rendu, reste
/// de cycles, compteur de frames, masque du registre `KEYINPUT` et indice de
/// la prochaine scanline. Tous les champs sont sérialisés (aucun `skip`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct App {
    /// Unité de rendu. Son framebuffer est pré-alloué à
    /// `SCREEN_WIDTH × SCREEN_HEIGHT` demi-mots RGB555 (constantes de
    /// `gba-core::constants`).
    #[serde(default)]
    ppu: Ppu,
    /// Cycles injectés mais non encore consommés. Le reste est conservé entre
    /// deux appels, sans perte ni double comptage (GBATEK : 1232 cycles par
    /// scanline).
    #[serde(default)]
    cycle_remainder: u64,
    /// Nombre de frames complètes avancées (228 scanlines par frame).
    #[serde(default)]
    frame_count: u64,
    /// Masque du registre `KEYINPUT` (bit à zéro = touche pressée).
    #[serde(default)]
    keypad: u16,
    /// Indice de la prochaine ligne à rendre dans la frame courante, dans
    /// `[0, SCANLINES_PER_FRAME)`. Fait partie de l'état Time-Travel ;
    /// `#[serde(default)]` accepte les instantanés antérieurs au noyau.
    #[serde(default)]
    scanline: u16,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    /// Construit un état neutre : écran noir, aucune frame, clavier relâché.
    pub fn new() -> Self {
        Self {
            ppu: Ppu::default(),
            cycle_remainder: 0,
            frame_count: 0,
            keypad: 0,
            scanline: 0,
        }
    }

    /// Injecte le temps dans l'émulateur ; c'est l'appelant qui le fournit,
    /// sans lecture d'une horloge système.
    ///
    /// Dérivation GBATEK : une scanline dure 1232 cycles, soit 960 cycles de
    /// HDraw (dessin) suivis de 272 cycles de HBlank ; une frame complète
    /// compte 228 scanlines (160 lignes visibles et 68 lignes de VBlank).
    /// L'accumulateur est strictement linéaire : chaque tranche entière de
    /// 1232 cycles consomme exactement une scanline, et le reste inférieur à
    /// une scanline est conservé tel quel pour être repris à l'appel suivant
    /// — ni perte, ni double comptage, aucun amorçage.
    ///
    /// Chaque scanline acquise rend sa ligne via `Ppu::render_scanline`
    /// lorsqu'elle est visible (`y < VISIBLE_SCANLINES`). Les lignes
    /// `y >= VISIBLE_SCANLINES` sont des lignes de HBlank/VBlank : elles font
    /// progresser la frame mais ne touchent pas au framebuffer (GBATEK).
    pub fn advance_cycles(&mut self, cycles: u64) {
        let disponible = self.cycle_remainder.saturating_add(cycles);
        let scanlines = disponible / CYCLES_PER_SCANLINE;
        self.cycle_remainder = disponible % CYCLES_PER_SCANLINE;

        for _ in 0..scanlines {
            self.rendre_ligne();
        }
    }

    /// Avance d'une scanline : rend la ligne visible correspondante, puis
    /// boucle l'indice à la fin de la frame (228 scanlines, GBATEK).
    ///
    /// Sans allocation : le PPU écrit directement dans son framebuffer
    /// pré-alloué ; seule la ligne courante est consultée.
    fn rendre_ligne(&mut self) {
        if self.scanline < VISIBLE_SCANLINES {
            let _ = self.ppu.render_scanline(self.scanline);
        }
        self.scanline += 1;
        if self.scanline == SCANLINES_PER_FRAME {
            self.scanline = 0;
            self.frame_count = self.frame_count.saturating_add(1);
        }
    }

    /// Framebuffer RGB555 pré-alloué, `SCREEN_WIDTH × SCREEN_HEIGHT` demi-mots
    /// (constantes de `gba-core::constants`).
    pub fn framebuffer(&self) -> &[u16] {
        self.ppu.framebuffer()
    }

    /// Nombre de frames complètes avancées.
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    /// Restitue le masque courant du registre `KEYINPUT`.
    pub fn keypad_state(&self) -> u16 {
        self.keypad
    }

    /// Stocke le masque du registre `KEYINPUT`.
    pub fn set_keypad(&mut self, bits: u16) {
        self.keypad = bits;
    }

    /// Cycles injectés non encore consommés, toujours inférieurs à une
    /// scanline (1232 cycles) : aucune ligne entière n'est laissée en attente.
    pub fn cycle_remainder(&self) -> u64 {
        self.cycle_remainder
    }

    /// Amorce d'API de la fenêtre desktop : implémentation par le ticket
    /// S3-06 (vague W6).
    ///
    /// Le corps reste inerte : aucune fenêtre n'est ouverte et aucune boucle
    /// d'événements n'est démarrée à ce stade. L'horloge réelle n'entre que
    /// dans l'adaptateur GUI, jamais dans le noyau déterministe cadencé par
    /// [`App::advance_cycles`].
    ///
    /// API publique intentionnellement encore non appelée ; les contrats
    /// incluent cette source comme module privé, d'où l'attribut local.
    #[allow(dead_code)]
    pub fn run(&mut self) {
        let _ = self;
    }
}
