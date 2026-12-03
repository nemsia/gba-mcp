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
//!   les tampons de travail sont pré-alloués dans la structure d'état ;
//! - Toute structure d'état dérive `Serialize` + `Deserialize` (mode Time-Travel).
//!
//! # État d'avancement
//!
//! Le rendu bitmap **mode 3** est implémenté (S3-01) : `render_scanline` lit
//! la VRAM en demi-mots RGB555 little-endian et alimente le framebuffer
//! pré-alloué. Les autres modes (0-2 tuiles/affine, 4-5 bitmap), les sprites,
//! les fenêtres et le blending restent à implémenter.

use gba_core::constants::{SCREEN_HEIGHT, SCREEN_WIDTH};

/// État du PPU : mémoire vidéo (96 Ko) et tampon de l'écran en RGB555.
///
/// Structure sérialisable pour le mode Time-Travel ; le framebuffer est
/// pré-alloué à la construction afin d'éviter toute allocation par scanline.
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

    /// Rend la ligne `y` en mode 3 et renvoie ses `SCREEN_WIDTH` demi-mots RGB555.
    ///
    /// Chaque pixel est lu en VRAM à l'octet `2 * (y * SCREEN_WIDTH + x)` sous
    /// forme little-endian (octet faible puis octet fort), sans conversion de
    /// couleur, puis écrit dans la ligne correspondante du framebuffer interne.
    /// Une ligne hors écran (`y >= SCREEN_HEIGHT`) renvoie des zéros sans
    /// toucher au framebuffer.
    pub fn render_scanline(&mut self, y: u16) -> Vec<u16> {
        let width = usize::from(SCREEN_WIDTH);
        let mut line = vec![0u16; width];

        if y >= SCREEN_HEIGHT {
            return line;
        }

        let row_start = usize::from(y) * width;

        for (x, pixel) in line.iter_mut().enumerate() {
            let offset = 2 * (row_start + x);

            let low = match self.vram.get(offset) {
                Some(&byte) => u16::from(byte),
                None => 0u16,
            };
            let high = match self.vram.get(offset + 1) {
                Some(&byte) => u16::from(byte),
                None => 0u16,
            };

            *pixel = low | (high << 8);

            if let Some(slot) = self.framebuffer.get_mut(row_start + x) {
                *slot = *pixel;
            }
        }

        line
    }

    /// Tampon de l'écran complet, `SCREEN_WIDTH * SCREEN_HEIGHT` demi-mots.
    pub fn framebuffer(&self) -> &[u16] {
        &self.framebuffer
    }
}
