//! `gba-ppu` — Unité de rendu (*Picture Processing Unit*).
//!
//! # Périmètre (`@dev-media`)
//!
//! - Rendu **par scanline** : à la fin des 960 cycles de dessin (`HDraw`),
//!   production d'un tampon de 240 pixels RGB555 puis déclenchement de
//!   l'événement `HBlank` sur le `Scheduler` ;
//! - Modes 0 à 2 (tuiles + affine/rotation-zoom), Modes 3 à 5 (bitmap) ;
//! - 128 sprites (OAM), fenêtres WIN0/WIN1 et *alpha blending* ;
//! - Registres `DISPCNT`, `BGxCNT`, `WININ`/`WINOUT`, `BLDCNT`/`BLDALPHA`.
//!
//! # Invariants techniques
//!
//! - **Zéro allocation** dans les fonctions appelées à chaque scanline :
//!   les tampons de travail sont pré-alloués dans la structure d'état.
//! - Toute structure d'état dérive `Serialize` + `Deserialize` (mode Time-Travel).
//!
//! # État d'avancement
//!
//! Amorce d'API non fonctionnelle (vague W1) : les pipelines de rendu sont
//! encore à implémenter. `render_scanline` renvoie des valeurs neutres et ne
//! lit pas la VRAM ; aucun test de rendu ne doit passer tant que la logique
//! n'est pas écrite.

use gba_core::constants::{SCREEN_HEIGHT, SCREEN_WIDTH};

/// État du PPU : mémoire vidéo (96 Ko) et tampon de l'écran en RGB555.
///
/// Structure sérialisable pour le mode Time-Travel ; aucun pipeline de rendu
/// n'est encore implémenté à ce stade.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Ppu {
    vram: Vec<u8>,
    framebuffer: Vec<u16>,
}

impl Default for Ppu {
    fn default() -> Self {
        Self {
            vram: vec![0u8; 0x18000],
            framebuffer: vec![0u16; usize::from(SCREEN_WIDTH) * usize::from(SCREEN_HEIGHT)],
        }
    }
}

impl Ppu {
    /// Mémoire vidéo complète (`[0x0600_0000, 0x0601_8000)`).
    pub fn vram(&self) -> &[u8] {
        &self.vram
    }

    /// Accès mutable à la mémoire vidéo (écriture des Registres et des tuiles).
    pub fn vram_mut(&mut self) -> &mut [u8] {
        &mut self.vram
    }

    /// Renvoie une ligne neutre de `SCREEN_WIDTH` demi-mots RGB555.
    ///
    /// Comportement volontairement inerte : la ligne `y` est ignorée et la
    /// VRAM n'est pas lue. L'implémentation du rendu est l'objet de S3-01.
    pub fn render_scanline(&self, y: u16) -> Vec<u16> {
        let _ = y;
        vec![0u16; usize::from(SCREEN_WIDTH)]
    }

    /// Tampon de l'écran complet, `SCREEN_WIDTH * SCREEN_HEIGHT` demi-mots.
    pub fn framebuffer(&self) -> &[u16] {
        &self.framebuffer
    }
}
