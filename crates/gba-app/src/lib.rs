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
//! 3. ADR-011 : sur `Event::HBlankStart`, l'hôte transmet le bus qu'il possède
//!    en même temps que le PPU à [`App::on_event`] ; le PPU n'observe la vidéo
//!    que par `Bus::raw_read16`, sans cycle ni effet de bord.
//!
//! # État d'avancement
//!
//! Noyau applicatif déterministe (S3-05, vague W5) : l'avance est cadencée
//! uniquement par les cycles injectés via [`App::advance_cycles`]. La fenêtre
//! `eframe`/`egui` est livrée en S3-06 (vague W6) : l'horloge réelle n'alimente
//! que cet adaptateur, sous forme de cycles réinjectés dans le noyau. La sortie
//! audio `cpal` reste reportée en W7 (`alsa-sys` exige `pkg-config`).
//!
//! Le temps est **injecté** par `advance_cycles` : aucune horloge système ni
//! génération aléatoire n'est utilisée dans ce crate, tout est cadencé par
//! les cycles transmis par l'appelant. Le rythme est dérivé de GBATEK via
//! `gba-core::constants` : 1232 cycles par scanline, 228 scanlines par frame,
//! 160 lignes visibles.

// Conversion RGB555 unique, partagée par les deux adaptateurs hôtes : le GUI
// `egui` et l'encodeur PNG. Le framebuffer du PPU reste des demi-mots bruts.
mod rgb555;

// Réexport pour les adaptateurs hôtes (`gui`, `hote_video`). Plusieurs contrats
// compilent cette source comme module de test sans ces adaptateurs : l'import y
// est alors inutilisé, d'où l'attribut ciblé (le garde `cfg` aurait lui-même
// rendu la fonction publique inaccessible, signalée par `unreachable_pub`).
#[allow(unused_imports)]
pub use rgb555::rgb555_vers_rgb8;

use gba_apu::Apu;
use gba_core::audio::{AudioRegisterWrite, AudioWriteSink};
use gba_core::constants::{CYCLES_PER_SCANLINE, SCANLINES_PER_FRAME, VISIBLE_SCANLINES};
use gba_core::{Bus, Event};
use gba_mcp::{EtatRecepteurApu, FournirEtatRecepteurApu};
use gba_ppu::Ppu;

// Adaptateur graphique isolé du noyau déterministe : les contrats incluent
// cette source comme module privé dans un binaire compilé avec `cfg(test)`,
// où `eframe` n'est pas une dépendance. Le module n'y est donc pas compilé.
#[cfg(not(test))]
mod gui;

// Sortie audio hôte optionnelle (W19-02, porte G0). Le module est soustrait
// aux contrats qui incluent cette source comme module de test, et son contenu
// est lui-même subordonné à la feature `audio` : le repli silencieux reste le
// chemin par défaut et aucun outillage ALSA n'est requis pour compiler.
#[cfg(not(test))]
pub mod audio_sortie;

// Pont vidéo du binaire stdio : comme les autres adaptateurs d'hôte, il est
// soustrait aux contrats qui incluent cette source dans le crate racine (qui
// ne déclare pas `png` comme dépendance de test).
#[cfg(not(test))]
mod hote_video;

#[cfg(not(test))]
pub use hote_video::HoteMcpVideo;

/// Source des données vidéo observées par le PPU (ADR-011).
///
/// Deux sources seulement, toutes deux sans copie des régions ni cycle ajouté :
/// le bus partagé possédé par l'hôte (implémentation blanket pour tout
/// [`Bus`], lecture par `raw_read16`) et le bus vidéo interne du PPU pour le
/// chemin headless déterministe ([`VideoLocale`]). Le rendu reste ainsi une
/// seule opération [`Ppu::render_scanline_from`] — ou son équivalent local
/// zéro-allocation — quel que soit le propriétaire du bus.
pub trait SourceVideo {
    /// Compose la ligne `y` dans le framebuffer pré-alloué du PPU.
    fn composer(&self, ppu: &mut Ppu, y: u16);
}

impl<B: Bus> SourceVideo for B {
    fn composer(&self, ppu: &mut Ppu, y: u16) {
        let _ = ppu.render_scanline_from(y, self);
    }
}

/// Source vidéo du chemin headless : le bus vidéo déjà possédé par le PPU.
///
/// Marqueur sans état, sans allocation : l'hôte possède le bus partagé dans
/// la boucle de production (ADR-011), tandis que `advance_cycles` reste un
/// shim déterministe pour les contrats et le pilotage MCP sans ROM.
#[derive(Debug, Clone, Copy, Default)]
pub struct VideoLocale;

impl SourceVideo for VideoLocale {
    fn composer(&self, ppu: &mut Ppu, y: u16) {
        let _ = ppu.render_scanline_local(y);
    }
}

/// Récepteur silencieux des miroirs d'écriture audio du bus (ADR-007).
///
/// L'hôte de la boucle ROM possède ce récepteur : il draine les miroirs
/// émis par le bus avec [`Bus::drain_audio_writes`] **avant** de faire
/// consommer à l'APU les cycles déjà avancés par l'instruction
/// ([`Self::step`]). Le pont reste déterministe : aucun périphérique
/// (`cpal`/rodio/ALSA), aucune horloge système, aucun cycle propre et
/// aucune allocation par échantillon. L'APU possédé est sérialisé avec
/// le reste de l'état (ADR-001/ADR-012) ; le silence est la valeur par
/// défaut du canal PSG tant qu'aucune écriture matérielle ne l'a
/// redémarré (GBATEK NR14).
// Récepteur de l'adaptateur graphique : inutilisé quand le noyau est inclus
// comme module de test (`cfg(test)` n'y compile pas `gui.rs`).
#[allow(dead_code)]
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct RecepteurApuSilencieux {
    /// APU de l'hôte : registres miroir, FIFO Direct Sound et phase PSG.
    /// Pré-alloué une seule fois à la construction, sans allocation ensuite.
    apu: Apu,
}

impl Default for RecepteurApuSilencieux {
    fn default() -> Self {
        Self { apu: Apu::new() }
    }
}

#[allow(dead_code)] // idem : API de l'adaptateur, absente du noyau de test.
impl RecepteurApuSilencieux {
    /// Construit un récepteur au silence : APU neutre, aucune FIFO remplie.
    pub fn new() -> Self {
        Self::default()
    }

    /// Fait consommer à l'APU les cycles déjà avancés par l'instruction
    /// (ADR-007 §3). Aucun cycle n'est créé ici : les cycles transmis sont
    /// exactement ceux du CPU, comme dans la boucle de référence de la CLI.
    pub fn step(&mut self, cycles: u64) {
        self.apu.step(cycles);
    }

    /// Échantillon courant, sans périphérique audio : fonction pure de
    /// l'état matériel sérialisé, sans allocation.
    pub fn sample(&self) -> i16 {
        self.apu.sample()
    }
}

/// Pont ADR-007 : chaque miroir d'écriture du bus est délégué à
/// [`Apu::write16`], seule cible du contrat. Aucune file propre, aucun
/// cycle et aucune allocation : la délégation est statique.
impl AudioWriteSink for RecepteurApuSilencieux {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        self.apu.write16(write.addr, write.value);
    }
}

/// Pont typé vers `gba-mcp` : l'état matériel de l'APU de l'hôte est exposé
/// directement, sans blob JSON ni relais `params` (W16-04/W18-06). La
/// conversion est un mappage champ par champ de l'accesseur plat de
/// [`gba_apu::EtatApuPlat`] : dispatch statique, aucun `dyn`, aucun cycle
/// propre, aucune horloge système et aucune allocation par échantillon.
/// L'appel a lieu une seule fois par trame à la frontière de consignation.
impl FournirEtatRecepteurApu for RecepteurApuSilencieux {
    fn etat_recepteur_apu(&self) -> EtatRecepteurApu {
        let plat = self.apu.etat_plat();
        EtatRecepteurApu {
            sound1cnt_l: plat.sound1cnt_l,
            sound1cnt_h: plat.sound1cnt_h,
            sound1cnt_x: plat.sound1cnt_x,
            phase_abs: plat.phase_abs,
            sound1_actif: plat.sound1_actif,
            fifo_a: plat.fifo_a,
            fifo_b: plat.fifo_b,
            fifo_timers: plat.fifo_timers,
            tm_cnt_l: plat.tm_cnt_l,
            tm_cnt_h: plat.tm_cnt_h,
            tm_counter: plat.tm_counter,
            cycles_abs: plat.cycles_abs,
            tm_partiel: plat.tm_partiel,
            courant_a: plat.courant_a,
            courant_b: plat.courant_b,
        }
    }
}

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
    /// Une valeur saturée hors plage est ramenée à la dernière ligne valide
    /// à la désérialisation, sans débordement ni saut de frame (F-A).
    #[serde(default, deserialize_with = "normaliser_scanline")]
    scanline: u16,
}

/// Ramène un indice de scanline désérialisé dans la plage matérielle GBATEK.
///
/// Une valeur hors de `[0, SCANLINES_PER_FRAME)` (instantané Time-Travel
/// saturé ou corrompu) est ramenée à la dernière ligne valide : la frame en
/// cours sera complétée par la prochaine scanline, sans saut silencieux en
/// release ni gonflement du compteur avec les frames contenues dans la valeur
/// brute (F-A).
fn normaliser_scanline<'de, D>(deserialiseur: D) -> Result<u16, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let brut = <u16 as serde::Deserialize>::deserialize(deserialiseur)?;
    Ok(if brut < SCANLINES_PER_FRAME {
        brut
    } else {
        SCANLINES_PER_FRAME - 1
    })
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
    /// Chaque scanline acquise rend sa ligne via [`App::on_hblank`] sur la
    /// [`VideoLocale`] lorsqu'elle est visible (`y < VISIBLE_SCANLINES`) : le
    /// PPU compose depuis son bus vidéo par `raw_read16`, sur la pile, sans
    /// allocation ni cycle. Les lignes `y >= VISIBLE_SCANLINES` sont des lignes
    /// de HBlank/VBlank : elles font progresser la frame mais ne touchent pas
    /// au framebuffer (GBATEK). Le chemin de production, lui, est piloté par
    /// les événements du bus partagé (ADR-011).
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
    /// pré-alloué ; seule la ligne courante est consultée. L'incrément est
    /// saturant et l'indice est borné avant l'appel, pour qu'un état sérialisé
    /// hors plage ne puisse jamais déborder (F-A), même en mode débogage.
    fn rendre_ligne(&mut self) {
        if self.scanline >= SCANLINES_PER_FRAME {
            self.scanline = SCANLINES_PER_FRAME - 1;
        }
        if self.scanline < VISIBLE_SCANLINES {
            self.on_hblank(&VideoLocale);
        }
        self.scanline = self.scanline.saturating_add(1);
        if self.scanline >= SCANLINES_PER_FRAME {
            self.scanline = 0;
            self.frame_count = self.frame_count.saturating_add(1);
        }
    }

    /// Hook ADR-011 : l'hôte possède simultanément le bus et le PPU ; quand il
    /// consomme un événement du `Scheduler`, il le transmet ici avec le bus.
    ///
    /// Seul `Event::HBlankStart` (fin des 960 cycles de dessin, GBATEK)
    /// déclenche le rendu ; `Event::FrameComplete` ne fait que comptabiliser
    /// la frame et réinitialiser l'indice de ligne. Aucun autre événement
    /// n'est traité, sans cycle ajouté ni accès au bus. Le bus est transmis
    /// par référence immuable : le PPU ne peut y lire que par `raw_read16`,
    /// jamais par `read16`.
    #[allow(dead_code)] // hook d'hôte : inutilisé quand le noyau est inclus comme module de test
    pub fn on_event<B: Bus>(&mut self, event: Event, bus: &B) {
        match event {
            Event::HBlankStart => {
                // GBATEK : fin des 960 cycles de HDraw de la ligne courante.
                // On rend avant de l'incrémenter, puis on boucle à 228 sans
                // débordement. Aucun cycle n'est avancé ici : l'hôte ne fait
                // qu'observer une levée déjà émise par l'ordonnanceur.
                self.on_hblank(bus);
                let suivante = self.scanline.saturating_add(1);
                self.scanline = if suivante >= SCANLINES_PER_FRAME {
                    0
                } else {
                    suivante
                };
            }
            Event::FrameComplete => {
                // Fin de trame : aucun rendu, un seul comptage de frame.
                self.scanline = 0;
                self.frame_count = self.frame_count.saturating_add(1);
            }
            _ => {}
        }
    }

    /// Rend la scanline courante depuis la source vidéo transmise (ADR-011).
    ///
    /// Les lignes de VBlank/HBlank (`y >= VISIBLE_SCANLINES`) ne touchent pas
    /// au framebuffer (GBATEK). Aucune allocation : le PPU compose dans un
    /// tableau sur la pile et écrit dans son framebuffer pré-alloué. Le bus
    /// est toujours observé par référence immuable : aucun tick, aucune IRQ.
    pub fn on_hblank<S: SourceVideo>(&mut self, source: &S) {
        if self.scanline < VISIBLE_SCANLINES {
            source.composer(&mut self.ppu, self.scanline);
        }
    }

    /// Framebuffer RGB555 pré-alloué, `SCREEN_WIDTH × SCREEN_HEIGHT` demi-mots
    /// (constantes de `gba-core::constants`).
    pub fn framebuffer(&self) -> &[u16] {
        self.ppu.framebuffer()
    }

    /// Accès typé au framebuffer RGB555 natif pour la couche hôte du serveur
    /// MCP (`gba-mcp-server` dans ce crate).
    ///
    /// GBATEK : 240×160 demi-mots, soit 76 800 octets bruts, déjà pré-alloués
    /// dans le PPU. C'est le point d'entrée de `capture_screen`/`screenshot` :
    /// l'hôte lit ces demi-mots sans copie, sans cycle supplémentaire et sans
    /// dépendance `png` ni `gba-ppu` dans `gba-mcp` (la capture reste hébergée
    /// ici, conformément à l'Option B). Aucune allocation : la tranche est
    /// empruntée au tampon possédé par [`App`].
    // API de l'adaptateur serveur : inutilisée quand le noyau est inclus comme
    // module de test (`cfg(test)`), comme les autres hooks d'hôte ci-dessous.
    #[allow(dead_code)]
    pub fn framebuffer_rgb555(&self) -> &[u16] {
        self.framebuffer()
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

    /// Ouvre la fenêtre desktop et boucle sur ses événements (S3-06, W6).
    ///
    /// L'horloge réelle n'entre que dans l'adaptateur `gui` : le delta de
    /// temps d'une frame y est converti en cycles injectés dans la machine
    /// (CPU + bus partagé) quand une ROM est fournie, ou dans
    /// [`App::advance_cycles`] pour le mode headless. L'API headless reste
    /// inchangée : aucun contrat n'appelle cette méthode.
    ///
    /// En compilation normale, le noyau est transféré à l'adaptateur via
    /// `std::mem::take` : `self` est remplacé par un état par défaut, même si
    /// l'ouverture de la fenêtre échoue ensuite (aucune panique dans ce cas).
    ///
    /// En compilation de test (`cfg(test)`), le corps reste inerte : aucun
    /// test n'ouvre de fenêtre et `eframe` n'est pas requis par le binaire.
    #[allow(dead_code)]
    pub fn run(&mut self) {
        #[cfg(not(test))]
        {
            // Transfert du noyau dans l'adaptateur : la fenêtre le possède
            // pendant la boucle d'événements, sans emprunt à durée de vie.
            let noyau = std::mem::take(self);
            gui::lancer(noyau, None);
        }
        #[cfg(test)]
        {
            let _ = self;
        }
    }

    /// Ouvre la fenêtre avec une image ROM : l'adaptateur possède alors le
    /// CPU et le `MemoryMap`, draine ses événements et sert [`App::on_event`]
    /// sur chaque `Event::HBlankStart` (ADR-011).
    ///
    /// Aucun fichier n'est lu ici : l'appelant fournit les octets. Le noyau
    /// est transféré par `std::mem::take` exactement comme dans [`Self::run`].
    /// En compilation de test le corps reste inerte (pas de fenêtre, pas
    /// d'`eframe` requis par le binaire de test).
    #[allow(dead_code)]
    pub fn run_avec_rom(&mut self, image: &[u8]) {
        #[cfg(not(test))]
        {
            let noyau = std::mem::take(self);
            gui::lancer(noyau, Some(image));
        }
        #[cfg(test)]
        {
            let _ = (self, image);
        }
    }
}
