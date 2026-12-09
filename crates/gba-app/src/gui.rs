//! Adaptateur graphique de la fenêtre desktop (S3-06, vague W6).
//!
//! L'horloge réelle est lue **uniquement ici**, sous forme de delta de frame
//! `egui`, puis convertie en cycles. Quand une ROM est chargée, ces cycles
//! font avancer le CPU sur le `MemoryMap` possédé par l'adaptateur : les
//! événements du bus sont drainés à la frontière de chaque instruction et
//! transmis à [`crate::App::on_event`], qui rend par
//! [`crate::App::on_hblank`] sur le bus partagé (ADR-011). Sans ROM, le mode
//! headless [`crate::App::advance_cycles`] reste disponible.
//!
//! Le noyau déterministe ne voit ni horloge système ni génération aléatoire :
//! tout est cadencé par les cycles injectés. Aucune fenêtre n'est ouverte par
//! les contrats : ce module est compilé seulement hors `cfg(test)`.

use eframe::egui;
use gba_core::audio::{AudioRegisterWrite, AudioWriteSink};
use gba_core::constants::{MASTER_CLOCK_HZ, SCREEN_HEIGHT, SCREEN_WIDTH};
use gba_core::{Bus, Event, Machine};
use gba_cpu::Cpu;
use gba_mcp::McpServer;
use gba_mem::MemoryMap;

#[cfg(not(feature = "audio"))]
use crate::RecepteurApuSilencieux as SortieAudioHote;
#[cfg(feature = "audio")]
use crate::audio_sortie::{SortieAudioHote, selectionner_sortie_audio};
use crate::{App, RecepteurApuSilencieux};

/// Repli strict : le récepteur silencieux reste la sortie par défaut.
#[cfg(not(feature = "audio"))]
fn selectionner_sortie_audio() -> SortieAudioHote {
    SortieAudioHote::new()
}

/// File d'observation pré-allouée des levées du bus (ADR-011).
///
/// Une instruction peut franchir au plus une frame GBATEK (228 HBlank) ;
/// 512 entrées couvrent cette borne avec marge, sans jamais d'allocation
/// dans la boucle de production.
const CAPACITE_EVENEMENTS: usize = 512;

/// File pré-allouée des miroirs d'écriture audio observés (ADR-007).
///
/// Même borne que les événements : une instruction ne peut émettre plus
/// d'écritures que de fronts matériels dans une frame. Le tampon est alloué
/// une seule fois à l'ouverture, jamais par scanline ni par échantillon.
const CAPACITE_ECRITURES: usize = 512;

/// Sink de collecte ADR-007 : chaque miroir d'écriture du bus est livré au
/// récepteur APU de l'hôte **et** enregistré tel quel dans le tampon, pour
/// une consignation typée unique en frontière de frame. Aucune écriture n'est
/// fabriquée : seules les notifications réellement émises par le bus traversent
/// ce pont. Aucun cycle propre, aucune allocation : la structure vit sur la
/// pile, les références pointent vers des champs pré-alloués de la fenêtre.
struct CollecteurAudio<'a> {
    /// Récepteur APU possédé par l'hôte, alimenté par délégation statique.
    recepteur: &'a mut SortieAudioHote,
    /// Tampon d'enregistrement pré-alloué, accumulé sur toute la frame.
    ecritures: &'a mut [AudioRegisterWrite; CAPACITE_ECRITURES],
    /// Nombre d'entrées valides, remis à zéro en frontière de frame
    /// (jamais à chaque instruction) et borné par la capacité du tampon.
    compte: &'a mut usize,
}

impl AudioWriteSink for CollecteurAudio<'_> {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        self.recepteur.accept_audio_write(write);
        if *self.compte < self.ecritures.len() {
            self.ecritures[*self.compte] = write;
            *self.compte = self.compte.saturating_add(1);
        }
    }
}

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
    /// Noyau émulé : état sérialisable et framebuffer pré-alloué.
    noyau: App,
    /// Sortie APU possédée par l'hôte (ADR-007) : drainée avant que l'APU ne
    /// consomme les cycles déjà avancés par l'instruction. Repli silencieux
    /// par défaut ; adaptateur natif uniquement sous la feature `audio`.
    recepteur_apu: SortieAudioHote,
    /// Serveur MCP possédant la machine réelle (CPU + bus partagé). La
    /// machine est attachée au serveur, jamais dupliquée dans la fenêtre :
    /// tout accès passe par `machine_mut()`, l'hôte cadence et le serveur
    /// observe la session consignable. Absente en mode headless sans ROM.
    serveur: McpServer,
    /// Accumulateur de cycles découplant l'horloge réelle de l'émulation.
    budget: u64,
    /// File FIFO pré-allouée des événements du bus, réutilisée à chaque pas.
    evenements: [Event; CAPACITE_EVENEMENTS],
    /// Nombre d'entrées valides dans `evenements` pour le pas courant.
    compte_evenements: usize,
    /// Miroirs d'écriture audio observés, pré-alloués une seule fois et
    /// accumulés sur toute la frame, dans l'ordre d'émission du bus.
    ecritures: [AudioRegisterWrite; CAPACITE_ECRITURES],
    /// Nombre d'entrées valides dans `ecritures` pour la frame courante.
    /// Remis à zéro une seule fois par frame, pas à chaque instruction.
    compte_ecritures: usize,
    /// Image RGBA8 pré-allouée à 240 × 160, réutilisée à chaque frame.
    image: egui::ColorImage,
    /// Texture GPU créée au premier rendu puis mise à jour sur place.
    texture: Option<egui::TextureHandle>,
}

impl Fenetre {
    /// Pré-alloue l'image et la file d'événements une seule fois, à
    /// l'ouverture de la fenêtre. Le chargement ROM, s'il y a lieu, est lui
    /// aussi unique : aucune allocation dans la boucle de scanline.
    fn nouveau(noyau: App, image: Option<&[u8]>) -> Self {
        let taille = [usize::from(SCREEN_WIDTH), usize::from(SCREEN_HEIGHT)];
        let mut serveur = McpServer::new();
        if let Some(octets) = image {
            let mut machine = Cpu::new(MemoryMap::new());
            let _ = machine.load_rom(octets);
            serveur.attacher_machine(machine);
        }
        Self {
            noyau,
            recepteur_apu: selectionner_sortie_audio(),
            serveur,
            budget: 0,
            evenements: [Event::SioComplete; CAPACITE_EVENEMENTS],
            compte_evenements: 0,
            ecritures: [AudioRegisterWrite::new(0, 0); CAPACITE_ECRITURES],
            compte_ecritures: 0,
            image: egui::ColorImage::new(taille, egui::Color32::BLACK),
            texture: None,
        }
    }

    /// Mappe quelques touches de l'adaptateur sur le registre `KEYINPUT`.
    ///
    /// GBATEK : bit à zéro = touche pressée ; le masque complet est relâché.
    /// Le masque est retourné pour pouvoir être écrit soit dans le noyau
    /// (mode headless), soit dans le `MemoryMap` (mode ROM).
    fn masque_clavier(&self, ctx: &egui::Context) -> u16 {
        ctx.input(|entree| {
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
        })
    }
}

impl eframe::App for Fenetre {
    /// Une frame de l'adaptateur : injecte le temps, avance la machine, rend
    /// le framebuffer.
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Horloge réelle : unique entrée de temps, immédiatement convertie en
        // cycles. L'accumulateur découple l'avance de l'émulateur de la
        // fréquence de rafraîchissement de la fenêtre (invariant 3).
        let secondes = f64::from(ctx.input(|entree| entree.stable_dt.min(0.1)));
        let cycles = secondes_en_cycles(secondes);
        let masque = self.masque_clavier(ctx);
        self.noyau.set_keypad(masque);

        if self.serveur.machine().is_some() {
            // GBATEK `KEYINPUT` : le registre matériel est actif à bas ; le
            // hook MCP stocke lui aussi un masque actif à bas, d'où la
            // conversion complémentaire sur 10 bits.
            if let Some(machine) = self.serveur.machine_mut() {
                machine.bus_mut().set_keys((!masque) & 0x03FF);
            }
            self.budget = self.budget.saturating_add(cycles);

            // Frontière de frame : unique remise à zéro du tampon d'écritures.
            // Les miroirs ADR-007 s'accumulent ensuite sur toutes les
            // instructions de la frame, sans allocation et sans remise à zéro
            // par instruction.
            self.compte_ecritures = 0;

            // Cycles CPU exacts consommés pendant la frame, additionnés sans
            // arrondi : l'APU ne reçoit qu'une avance en frontière de trame,
            // après la consignation. Aucun cycle propre, aucune valeur calée.
            let mut cycles_apu = 0_u64;

            // Exclusivité des chemins : ici `advance_cycles` n'est jamais
            // appelé, sinon scanline/frame_count avanceraient deux fois.
            while self.budget > 0 {
                // La machine appartient au serveur MCP : l'hôte la cadence
                // par emprunts successifs et le serveur observe la session.
                let consommes = {
                    let Some(machine) = self.serveur.machine_mut() else {
                        break;
                    };
                    let consommes = machine.step_instruction();
                    if consommes == 0 {
                        break;
                    }
                    consommes
                };
                self.budget = self.budget.saturating_sub(consommes);
                // Seuls les cycles réellement avancés par le CPU sont additionnés
                // pour l'avance APU unique de la frame (ADR-007 §3).
                cycles_apu = cycles_apu.saturating_add(consommes);

                // ADR-007 §3 : le bus émet des miroirs d'écriture audio ; le
                // collecteur les livre au récepteur de l'hôte et les enregistre
                // tels quels dans le tampon de la frame. Aucun cycle propre,
                // aucune écriture fabriquée, aucune allocation par instruction.
                {
                    let Some(machine) = self.serveur.machine_mut() else {
                        break;
                    };
                    machine.bus_mut().drain_audio_writes(&mut CollecteurAudio {
                        recepteur: &mut self.recepteur_apu,
                        ecritures: &mut self.ecritures,
                        compte: &mut self.compte_ecritures,
                    });
                }

                // La consignation typée n'a pas lieu ici : une seule par
                // frontière de frame, après cette dernière écriture observée
                // et avant l'avance APU finale.

                // Drainage FIFO sans allocation ni cycle propre : les levées
                // sont déjà émises par l'ordonnanceur du bus (ADR-011).
                {
                    let Some(machine) = self.serveur.machine_mut() else {
                        break;
                    };
                    machine.bus_mut().pour_chaque_evenement(|evenement| {
                        if self.compte_evenements < CAPACITE_EVENEMENTS {
                            self.evenements[self.compte_evenements] = evenement;
                            self.compte_evenements = self.compte_evenements.saturating_add(1);
                        }
                    });
                    for evenement in self.evenements[..self.compte_evenements].iter().copied() {
                        self.noyau.on_event(evenement, machine.bus());
                    }
                }
                self.compte_evenements = 0;
            }

            // Frontière de trame : une seule consignation typée, après le
            // drain ADR-007 de la dernière instruction et avant l'avance APU
            // finale. Le serveur reçoit l'état du récepteur et les seules
            // écritures réellement observées pendant la frame, sans injection
            // JSON côté hôte ni allocation par instruction ou échantillon.
            let ecritures = &self.ecritures[..self.compte_ecritures];
            #[cfg(not(feature = "audio"))]
            let recepteur: &RecepteurApuSilencieux = &self.recepteur_apu;
            #[cfg(feature = "audio")]
            let recepteur: &RecepteurApuSilencieux = self.recepteur_apu.recepteur();
            let serveur = &mut self.serveur;
            serveur.consigner_audio_hote(recepteur, ecritures);
            self.recepteur_apu.step(cycles_apu);

            // Sous la feature audio seulement, le niveau courant est déposé
            // dans le tampon pré-alloué de l'adaptateur. Aucun cycle ajouté,
            // aucune granularité calée : la cadence d'extraction reste une
            // question ouverte sous G0, et le sous-débit vaut silence local.
            #[cfg(feature = "audio")]
            {
                let echantillon = self.recepteur_apu.sample();
                self.recepteur_apu.pousser_echantillon(echantillon);
            }
        } else {
            // Sans ROM : le noyau reste pilotable par injection de cycles
            // (headless MCP), sans bus partagé à drainer.
            self.noyau.advance_cycles(cycles);
        }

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
pub(crate) fn lancer(noyau: App, image: Option<&[u8]>) {
    // Copie unique de l'image ROM avant la closure `'static` : aucune
    // allocation ensuite, ni à l'ouverture de la fenêtre ni par scanline.
    let rom = image.map(<[u8]>::to_vec);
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
            let application: Box<dyn eframe::App> =
                Box::new(Fenetre::nouveau(noyau, rom.as_deref()));
            Ok(application)
        }),
    );
}
