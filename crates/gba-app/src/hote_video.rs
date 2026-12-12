//! Pont vidéo de l'hôte `gba-app` vers le serveur MCP (`gba-mcp`).
//!
//! L'hôte possède le PPU et son framebuffer RGB555 pré-alloué : c'est ici que
//! sont consommés les événements matériels drainés par `gba-mcp` et qu'est
//! encodée une vraie image PNG. Aucun cycle n'est ajouté, aucune horloge
//! système n'est lue et aucun événement n'est fabriqué : `on_events` ne fait
//! que relayer les levées déjà émises par l'ordonnanceur du bus.

use gba_core::Event;
use gba_core::constants::{SCREEN_HEIGHT, SCREEN_WIDTH};
use gba_mcp::{CapturePng, HoteVideo};
use gba_mem::MemoryMap;

use crate::{App, rgb555_vers_rgb8};

/// Hôte vidéo du binaire stdio : noyau applicatif possédant le PPU.
#[derive(Debug)]
pub struct HoteMcpVideo {
    /// Noyau déterministe : PPU, accumulateur de cycles et index de scanline.
    app: App,
}

impl Default for HoteMcpVideo {
    fn default() -> Self {
        Self::new()
    }
}

impl HoteMcpVideo {
    /// Construit un hôte vierge : écran noir, aucune frame avancée.
    #[must_use]
    pub fn new() -> Self {
        Self { app: App::new() }
    }
}

impl HoteVideo for HoteMcpVideo {
    /// Relaie chaque événement matériel au noyau, avec le bus en lecture seule.
    ///
    /// `App::on_event` ne rend que sur `Event::HBlankStart` (fin des 960 cycles
    /// de dessin, GBATEK) et ne comptabilise que `Event::FrameComplete` : aucun
    /// cycle propre, aucune lecture d'horloge et aucun événement synthétique.
    fn on_events(&mut self, evenements: &[Event], bus: &MemoryMap) {
        for evenement in evenements {
            self.app.on_event(*evenement, bus);
        }
    }

    /// Encode le framebuffer RGB555 natif en PNG et décrit le fichier produit.
    ///
    /// Un chemin vide est refusé avant toute écriture : le serveur MCP peut
    /// ainsi signaler des paramètres invalides sans effet de bord. Les trois
    /// composantes 5 bits sont étendues sur 8 bits par `composante * 255 / 31`
    /// (GBATEK), sans conversion tronquante.
    fn capture_png(&self, chemin: &str) -> Result<CapturePng, String> {
        if chemin.is_empty() {
            return Err(String::from("chemin de capture PNG vide"));
        }

        let largeur = u32::from(SCREEN_WIDTH);
        let hauteur = u32::from(SCREEN_HEIGHT);
        let attendu = usize::from(SCREEN_WIDTH).saturating_mul(usize::from(SCREEN_HEIGHT));
        let framebuffer = self.app.framebuffer_rgb555();
        if framebuffer.len() != attendu {
            return Err(format!(
                "framebuffer RGB555 inattendu : {} demi-mots au lieu de {attendu}",
                framebuffer.len()
            ));
        }

        // Un seul tampon pré-alloué pour les 240 × 160 triplets R/G/B : aucune
        // allocation par pixel, seulement deux tables allouées par capture.
        // La décomposition GBATEK est déléguée à la fonction partagée, dans
        // l'ordre R, G, B ; aucun bit haut n'est lu localement.
        let mut pixels = Vec::with_capacity(attendu.saturating_mul(3));
        for mot in framebuffer {
            let (r, g, b) = rgb555_vers_rgb8(*mot);
            pixels.push(r);
            pixels.push(g);
            pixels.push(b);
        }

        let mut octets = Vec::new();
        let mut encodeur = png::Encoder::new(&mut octets, largeur, hauteur);
        encodeur.set_color(png::ColorType::Rgb);
        encodeur.set_depth(png::BitDepth::Eight);
        let mut ecrivain = encodeur
            .write_header()
            .map_err(|cause| format!("en-tête PNG impossible : {cause}"))?;
        ecrivain
            .write_image_data(&pixels)
            .map_err(|cause| format!("encodage PNG impossible : {cause}"))?;
        ecrivain
            .finish()
            .map_err(|cause| format!("finalisation PNG impossible : {cause}"))?;

        std::fs::write(chemin, &octets)
            .map_err(|cause| format!("écriture de {chemin} impossible : {cause}"))?;
        Ok(CapturePng {
            largeur,
            hauteur,
            octets: u64::try_from(octets.len()).unwrap_or(u64::MAX),
        })
    }

    /// Remet l'`App` possédée à un état neuf après un chargement de ROM réussi.
    ///
    /// Aucun cycle n'est avancé, aucune horloge n'est lue et aucune E/S n'est
    /// effectuée : seul l'état possédé (PPU, framebuffer RGB555 pré-alloué,
    /// index de scanline, reste de cycles, compteur de frames et miroir clavier)
    /// est remplacé par une construction vierge.
    fn reinitialiser(&mut self) {
        self.app = App::new();
    }
}
