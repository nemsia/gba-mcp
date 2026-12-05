//! Adaptateur graphique de la fenêtre desktop (S3-06, vague W6).
//!
//! L'horloge réelle est lue **uniquement ici**, sous forme de delta de frame
//! `egui`, puis convertie en cycles injectés dans [`crate::App::advance_cycles`].
//! Le noyau déterministe ne voit ni horloge système ni génération aléatoire.
//! Aucune fenêtre n'est ouverte par les contrats : ce module est compilé
//! seulement hors `cfg(test)`.

use eframe::egui;
use gba_core::constants::{MASTER_CLOCK_HZ, SCREEN_HEIGHT, SCREEN_WIDTH};

use crate::App;

/// Convertit un delta de temps en secondes en cycles de l'horloge maître.
///
/// Seul point de conversion temps réel -> cycles. Une valeur non finie ou
/// négative est ignorée ; une pause très longue est bornée pour ne jamais
/// déborder le compteur. L'attribut local documente la seule conversion
/// numérique flottant -> entier de l'adaptateur (le noyau n'en a aucune).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn secondes_en_cycles(secondes: f64) -> u64 {
    if !secondes.is_finite() || secondes <= 0.0 {
        return 0;
    }
    let frequence = f64::from(u32::try_from(MASTER_CLOCK_HZ).unwrap_or_default());
    let cycles = secondes * frequence;
    if cycles >= f64::from(u32::MAX) {
        u64::from(u32::MAX)
    } else {
        cycles as u64
    }
}

/// Convertit un demi-mot RGB555 en pixel RGBA8 opaque (canal alpha à 255).
///
/// Échelle 5 bits -> 8 bits par division entière : aucun débordement, aucune
/// allocation, aucune conversion tronquante.
fn rgb555_vers_rgba8(demi_mot: u16) -> egui::Color32 {
    let rouge = u32::from((demi_mot >> 10) & 0x1F);
    let vert = u32::from((demi_mot >> 5) & 0x1F);
    let bleu = u32::from(demi_mot & 0x1F);
    let canal = |valeur: u32| -> u8 {
        let etendu = (valeur * 255) / 31;
        u8::try_from(etendu).unwrap_or_default()
    };
    egui::Color32::from_rgb(canal(rouge), canal(vert), canal(bleu))
}

/// État de la fenêtre : noyau déterministe et ressources graphiques
/// pré-allouées une seule fois à l'ouverture.
struct Fenetre {
    /// Noyau émulé, avancé uniquement par les cycles injectés.
    noyau: App,
    /// Image RGBA8 pré-allouée à 240 × 160, réutilisée à chaque frame.
    image: egui::ColorImage,
    /// Texture GPU créée au premier rendu puis mise à jour sur place.
    texture: Option<egui::TextureHandle>,
}

impl Fenetre {
    /// Pré-alloue l'image une seule fois, à l'ouverture de la fenêtre.
    fn nouveau(noyau: App) -> Self {
        let taille = [usize::from(SCREEN_WIDTH), usize::from(SCREEN_HEIGHT)];
        Self {
            noyau,
            image: egui::ColorImage::new(taille, egui::Color32::BLACK),
            texture: None,
        }
    }

    /// Mappe quelques touches de l'adaptateur sur le registre `KEYINPUT`.
    ///
    /// GBATEK : bit à zéro = touche pressée ; le masque complet est relâché.
    fn lire_clavier(&mut self, ctx: &egui::Context) {
        let masque = ctx.input(|entree| {
            let mut masque = 0x03FF_u16;
            for (cle, bit) in [
                (egui::Key::Z, 0_u32),      // A
                (egui::Key::X, 1_u32),      // B
                (egui::Key::Backspace, 2),  // Select
                (egui::Key::Enter, 3),      // Start
                (egui::Key::ArrowRight, 4), // Droite
                (egui::Key::ArrowLeft, 5),  // Gauche
                (egui::Key::ArrowUp, 6),    // Haut
                (egui::Key::ArrowDown, 7),  // Bas
                (egui::Key::Q, 8_u32),      // L
                (egui::Key::E, 9_u32),      // R
            ] {
                if entree.key_down(cle) {
                    masque &= !(1_u16 << bit);
                }
            }
            masque
        });
        self.noyau.set_keypad(masque);
    }
}

impl eframe::App for Fenetre {
    /// Une frame de l'adaptateur : injecte le temps, rend le framebuffer.
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Horloge réelle : unique entrée de temps, immédiatement convertie en
        // cycles. L'accumulateur de `advance_cycles` découple le rythme de la
        // fréquence de rafraîchissement de la fenêtre.
        let secondes = f64::from(ctx.input(|entree| entree.stable_dt.min(0.1)));
        self.noyau.advance_cycles(secondes_en_cycles(secondes));
        self.lire_clavier(ctx);

        egui::CentralPanel::default().show(ctx, |ui| {
            // Conversion RGB555 -> RGBA8 dans l'image pré-allouée.
            for (pixel, demi_mot) in self.image.pixels.iter_mut().zip(self.noyau.framebuffer()) {
                *pixel = rgb555_vers_rgba8(*demi_mot);
            }
            // Une seule copie de l'image par frame : `load_texture` et
            // `TextureHandle::set` prennent possession du `ColorImage` (Arc
            // interne) que le gestionnaire conserve jusqu'au rendu GPU. Le
            // tampon pré-alloué est réutilisé pour la conversion suivante.
            let image = self.image.clone();
            let options = egui::TextureOptions::NEAREST;
            if let Some(texture) = self.texture.as_mut() {
                texture.set(image, options);
            } else {
                self.texture = Some(ctx.load_texture("framebuffer-gba", image, options));
            }
            if let Some(texture) = self.texture.as_ref() {
                ui.image(texture);
            }
        });
    }
}

/// Ouvre la fenêtre et exécute la boucle d'événements `eframe`.
///
/// Un échec d'ouverture (par exemple absence de serveur d'affichage) ne
/// provoque aucune panique, mais le noyau a déjà été transféré ici par
/// [`crate::App::run`] via `std::mem::take` : l'appelant retrouve alors un état
/// par défaut, et non son état initial.
pub(crate) fn lancer(noyau: App) {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("GBA-MCP")
            .with_inner_size([480.0, 320.0]),
        ..eframe::NativeOptions::default()
    };
    let _ouverture = eframe::run_native(
        "GBA-MCP",
        options,
        Box::new(move |_contexte: &eframe::CreationContext<'_>| {
            let application: Box<dyn eframe::App> = Box::new(Fenetre::nouveau(noyau));
            Ok(application)
        }),
    );
}
