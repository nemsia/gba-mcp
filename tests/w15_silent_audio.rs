//! Contrats TDD — récepteur audio silencieux de l'hôte `gba-app` (W15-05).
//!
//! Périmètre `@qa-reviewer`, branche `test/w15-silent-audio-contracts` : un
//! seul fichier ajouté. Aucune assertion existante n'est modifiée, aucun
//! `#[ignore]` n'est ajouté ailleurs, aucun verdict de référence n'est
//! recopié. Les contrats ont été rédigés **avant** l'implémentation : ils
//! portaient `#[ignore = "WIP"]` et leur état Rouge a été journalisé dans
//! `/tmp/opencode/w15-05-silent-audio-red.log`; ils sont désormais tous verts
//! et ne portent plus `#[ignore]`.
//!
//! # Dérivation matérielle (GBATEK / ADR-007, aucune valeur d'oracle)
//!
//! GBATEK « Timers » : `TMnCNT_L` = `04000100h + 4n` (recharge), `TMnCNT_H` =
//! `04000102h + 4n` (bit 7 = validation). Un débordement du Timer 0 après
//! `1_0000h − FE00h` cycles prélève un échantillon de la FIFO A `040000A0h`
//! (préscaleur 1). GBATEK « Sound » : un échantillon Direct Sound est un
//! demi-mot signé ; le niveau est maintenu jusqu'à l'échéance suivante.
//!
//! ADR-007 §2-§3 : le bus émet des **miroirs d'écriture** ; l'hôte les draine
//! dans l'APU **avant** `Apu::step(cycles)`, avec les cycles déjà consommés par
//! l'instruction — sans cycle propre, sans avancer le `Scheduler`, sans
//! périphérique audio. Depuis la porte humaine G0, `cpal` est une dépendance
//! optionnelle de `gba-app` derrière la feature `audio`, activée par défaut
//! depuis la porte humaine G1 (révision QA sous porte humaine G1) : le repli
//! d'exécution reste strict sur `RecepteurApuSilencieux` si la sonde échoue,
//! sans allocation ni horloge par échantillon. Aucun contrat ici ne construit
//! l'adaptateur natif ni ne lance de périphérique audio.
//!
//! Aucun test n'ouvre de fenêtre, aucun ne lance la suite de référence et
//! aucun ne modifie la boucle de `gba-cli` : `tests/cli_audio_loop.rs` reste
//! inchangé et vert. À la rédaction, avant la livraison, les deux premiers
//! contrats échouaient sur l'absence du récepteur dans `gba-app`
//! (jamais par erreur de compilation) ; le troisième verrouillait la séquence
//! matérielle sur le bus et l'APU réels (état à la rédaction).
//!
//! Depuis la livraison, les trois contrats sont armés et verts : l'attribut a
//! déjà été retiré, sans modifier la moindre vérification.

use gba_apu::Apu;
use gba_core::Bus;
use gba_core::audio::{AudioRegisterWrite, AudioWriteSink};
use gba_core::constants::{TIMER_ENABLE_MASK, TMNCNT_H_BASE, TMNCNT_L_BASE};
use gba_mem::MemoryMap;

/// GBATEK : registre de données FIFO A (`040000A0h`).
const FIFO_A: u32 = 0x0400_00A0;
/// GBATEK : recharge du Timer 0, débordement après `1_0000h − FE00h` cycles.
const RECHARGE_TM0: u16 = 0xFE00;
/// Échantillon signé d'observation, sans rapport avec un score.
const ECHANTILLON: i16 = 0x1234;

/// `1_0000h − recharge` cycles CPU par débordement du Timer 0 (GBATEK).
fn periode_tm0() -> u64 {
    0x1_0000 - u64::from(RECHARGE_TM0)
}

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust : les interdits sont cités en documentation,
/// seuls les usages réels du code sont vérifiés.
fn sans_commentaires(source: &str) -> String {
    let mut sortie = String::new();
    let mut en_bloc = false;
    for ligne in source.lines() {
        let mut code = String::new();
        let mut caracteres = ligne.chars().peekable();
        while let Some(caractere) = caracteres.next() {
            if en_bloc {
                if caractere == '*' && caracteres.peek() == Some(&'/') {
                    caracteres.next();
                    en_bloc = false;
                }
                continue;
            }
            if caractere == '/' && caracteres.peek() == Some(&'/') {
                break;
            }
            if caractere == '/' && caracteres.peek() == Some(&'*') {
                caracteres.next();
                en_bloc = true;
                continue;
            }
            code.push(caractere);
        }
        sortie.push_str(&code);
        sortie.push('\n');
    }
    sortie
}

/// Corps délimité par accolades qui suit une ouverture connue. Une définition
/// absente donne une chaîne vide : le contrat échoue par assertion, pas par
/// indexation non bornée.
fn corps_depuis(source: &str, ouverture: usize) -> &str {
    let mut profondeur = 0_usize;
    for (decalage, caractere) in source[ouverture..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return &source[ouverture..ouverture + decalage + 1];
                }
            }
            _ => {}
        }
    }
    &source[ouverture..]
}

/// Dernier attribut `#[derive(...)]` avant une définition, y compris sur
/// plusieurs lignes : aucune structure d'état ne doit échapper à serde.
fn derive_avant(source: &str, position: usize) -> &str {
    let avant = &source[..position];
    let Some(debut) = avant.rfind("#[derive(") else {
        return "";
    };
    let attribute = &avant[debut..];
    let Some(fin) = attribute.find(")]") else {
        return "";
    };
    &attribute[..fin + 2]
}

/// Position et corps de `struct {nom}`, ou chaînes vides si absent.
fn definition_struct<'a>(source: &'a str, nom: &str) -> (usize, &'a str) {
    let entete = format!("struct {nom}");
    let Some(debut) = source.find(&entete) else {
        return (0, "");
    };
    let Some(relative) = source[debut..].find('{') else {
        return (debut, "");
    };
    let ouverture = debut + relative;
    (debut, corps_depuis(source, ouverture))
}

/// Nom du type et corps d'un `impl AudioWriteSink for ...`. Sans implémentation,
/// le nom est vide et le premier contrat échoue sur une cause matérielle.
fn impl_recepteur<'a>(source: &'a str, trait_: &str) -> (&'a str, &'a str) {
    let marqueur = format!("impl {trait_} for ");
    let Some(debut) = source.find(&marqueur) else {
        return ("", "");
    };
    let apres_marqueur = debut + marqueur.len();
    let nom = source[apres_marqueur..]
        .split(|caractere: char| caractere.is_whitespace() || caractere == '{' || caractere == '<')
        .next()
        .unwrap_or_default();
    let Some(relative) = source[apres_marqueur..].find('{') else {
        return (nom, "");
    };
    (nom, corps_depuis(source, apres_marqueur + relative))
}

/// Vrai si le manifeste déclare réellement la dépendance (les mentions en
/// commentaire ne comptent pas : `cpal` y était cité comme reporté avant la
/// porte humaine G0).
fn declare_dependance(manifeste: &str, nom: &str) -> bool {
    manifeste.lines().any(|ligne| {
        ligne
            .trim_start()
            .strip_prefix(nom)
            .is_some_and(|reste| reste.trim_start().starts_with('='))
    })
}

/// Témoin de drain : vérifie qu'un demi-mot FIFO A produit exactement un
/// miroir livré au récepteur, sans fabriquer d'adresse ni consommer de cycle.
#[derive(Debug, Default)]
struct Observateur {
    fifo_a: usize,
}

impl AudioWriteSink for Observateur {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        if write.addr == FIFO_A {
            self.fifo_a = self.fifo_a.saturating_add(1);
        }
    }
}

/// W15-05 — `gba-app` doit posséder un récepteur APU silencieux : le pont
/// ADR-007 (`AudioWriteSink`) implémenté par une structure d'état sérialisable
/// qui détient son APU, sans audio natif, sans horloge et sans allocation par
/// échantillon. Le manifeste ne doit pas réintroduire `rodio`/ALSA ; `cpal`
/// n'est admis qu'en dépendance optionnelle derrière `audio` (activée par
/// défaut depuis G1, avec repli silencieux si la sonde échoue).
#[test]
fn recepteur_apu_silencieux_dans_gba_app() {
    let noyau = sans_commentaires(&lire("crates/gba-app/src/lib.rs"));
    let graphique = sans_commentaires(&lire("crates/gba-app/src/gui.rs"));
    let source = format!("{noyau}\n{graphique}");

    let (nom, corps_recepteur) = impl_recepteur(&source, "AudioWriteSink");
    assert!(
        !nom.is_empty(),
        "W15-05 : gba-app doit déclarer un récepteur implémentant AudioWriteSink — \
         c'est le pont ADR-007 qui livre les miroirs du bus à l'APU de l'hôte"
    );

    let (position, champs) = definition_struct(&source, nom);
    assert!(
        !champs.is_empty(),
        "le récepteur `{nom}` doit être une structure déclarée dans gba-app"
    );
    let derive = derive_avant(&source, position);
    assert!(
        derive.contains("Serialize") && derive.contains("Deserialize"),
        "toute structure d'état matériel doit dériver Serialize/Deserialize (Time-Travel) : {derive}"
    );
    assert!(
        champs.contains("Apu"),
        "le récepteur silencieux doit détenir son propre APU pour recevoir les échantillons"
    );
    assert!(
        corps_recepteur.contains("write16(") || corps_recepteur.contains("let _ = write"),
        "le récepteur doit déléguer le miroir à Apu::write16 ou l'ignorer explicitement (silence)"
    );

    for interdit in [
        "cpal",
        "rodio",
        "alsa",
        "std::time",
        "Instant",
        "SystemTime",
        "rand::",
        "Vec::new(",
        "vec![",
        "with_capacity(",
        "Box::new(",
        "format!(",
        "to_vec(",
    ] {
        assert_eq!(
            u8::from(corps_recepteur.contains(interdit)),
            0,
            "aucun périphérique, horloge ni allocation par échantillon ({interdit})"
        );
    }

    // Révision QA sous porte humaine G0 (F4), amendée en révision QA sous
    // porte humaine G1 : `cpal` est admis en dépendance optionnelle
    // (`optional = true`), derrière la seule feature `audio` avec
    // `default = ["audio"]` : la sortie native est la voie par défaut, le
    // repli strict sur `RecepteurApuSilencieux` restant exigé si la sonde
    // échoue. `rodio`/ALSA restent interdits ; la garde d'origine est conservée.
    let manifeste = sans_commentaires(&lire("crates/gba-app/Cargo.toml"));
    for interdit in ["rodio", "alsa"] {
        assert_eq!(
            u8::from(declare_dependance(&manifeste, interdit)),
            0,
            "aucune dépendance audio native ne doit être ajoutée à gba-app ({interdit})"
        );
    }
    assert!(
        declare_dependance(&manifeste, "cpal"),
        "W15-05 : `cpal` doit être déclaré en dépendance optionnelle de gba-app après la porte G0"
    );
    assert!(
        manifeste.contains("cpal = { version = \"0.15.3\", optional = true }"),
        "W15-05 : `cpal` doit rester une dépendance optionnelle épinglée en version 0.15.3"
    );
    assert!(
        manifeste.contains("audio = [\"dep:cpal\"]"),
        "W15-05 : `cpal` doit être déclaré derrière la seule feature `audio`"
    );
    assert!(
        manifeste.contains("default = [\"audio\"]"),
        "W15-05 (révision QA sous porte humaine G1) : la feature `audio` est activée par défaut ; le repli strict sur `RecepteurApuSilencieux` reste exigé si la sonde échoue"
    );
    assert_eq!(
        u8::from(manifeste.contains("sortie_audio")),
        0,
        "W15-05 : aucun alias de paquet résiduel `sortie_audio` ne doit rester dans gba-app"
    );
    assert_eq!(
        u8::from(sans_commentaires(&lire("Cargo.toml")).contains("cpal")),
        0,
        "W15-05 : le manifeste racine ne doit pas déclarer `cpal`"
    );
}

/// W15-05 — la boucle de production de `gba-app` doit brancher le même chemin
/// que `gba-cli` : miroirs drainés avant `Apu::step(cycles)`, cycles fournis
/// par l'instruction (aucune valeur calée), aucun périphérique audio. La
/// boucle CLI reste la référence inchangée.
#[test]
fn hote_gba_app_draine_les_miroirs_avant_apu_step() {
    let code = sans_commentaires(&lire("crates/gba-app/src/gui.rs"));

    assert!(
        code.contains("Apu"),
        "l'hôte gba-app doit posséder un APU : sans lui, aucun échantillon n'est produit"
    );
    let drain = code.find("drain_audio_writes");
    let step = code.find(".step(");
    assert!(
        drain.is_some(),
        "ADR-007 §3 : l'hôte doit appeler bus.drain_audio_writes(&mut apu)"
    );
    assert!(step.is_some(), "l'hôte doit cadencer Apu::step(cycles)");
    if let (Some(drain), Some(step)) = (drain, step) {
        assert!(
            drain < step,
            "le drain doit précéder Apu::step (ADR-007 §3) : drain en {drain}, step en {step}"
        );
    }

    for ligne in code.lines().filter(|ligne| ligne.contains(".step(")) {
        let arguments = ligne.split_once(".step(").map_or("", |(_, reste)| reste);
        assert!(
            arguments
                .chars()
                .all(|caractere| !caractere.is_ascii_digit()),
            "aucun nombre de cycles calé dans l'appel à step : {ligne}"
        );
    }
    for interdit in [
        "cpal",
        "rodio",
        "alsa",
        "Instant",
        "SystemTime",
        "rand::",
        "scheduler.advance(",
        ".tick(",
    ] {
        assert_eq!(
            u8::from(code.contains(interdit)),
            0,
            "aucun périphérique, horloge ni cycle propre sur le chemin audio ({interdit})"
        );
    }

    // Référence inchangée : la boucle gba-cli reste le chemin de drain de
    // l'ADR-007, sans modification ni déplacement de l'appel à step.
    let cli = sans_commentaires(&lire("crates/gba-cli/src/lib.rs"));
    let cli_drain = cli.find("drain_audio_writes");
    let cli_step = cli.find(".step(");
    assert!(
        cli_drain.is_some() && cli_step.is_some(),
        "tests/cli_audio_loop.rs et la boucle CLI doivent rester inchangés"
    );
    if let (Some(drain), Some(step)) = (cli_drain, cli_step) {
        assert!(
            drain < step,
            "la boucle CLI inchangée reste la référence du chemin de drain"
        );
    }
}

/// Non-régression matérielle : sur le bus et l'APU réels, drainer avant
/// l'échéance du Timer 0 livre l'échantillon FIFO A de façon déterministe,
/// sans avancer le `Scheduler` ni ajouter de cycle. Un APU neutre reste au
/// silence (GBATEK NR14 : le canal PSG ne démarre qu'après un « Restart »).
#[test]
fn drain_avant_step_est_deterministe_et_sans_cycle_propre() {
    fn montage() -> (MemoryMap, Apu) {
        let mut bus = MemoryMap::new();
        let mut apu = Apu::new();
        apu.set_fifo_timer(0, 0);
        bus.write16(TMNCNT_L_BASE, RECHARGE_TM0);
        bus.write16(TMNCNT_H_BASE, TIMER_ENABLE_MASK);
        bus.write16(FIFO_A, u16::from_ne_bytes(ECHANTILLON.to_ne_bytes()));
        (bus, apu)
    }

    let (mut bus, mut apu) = montage();
    let cycle = bus.scheduler().now();
    bus.drain_audio_writes(&mut apu);
    assert_eq!(
        bus.scheduler().now(),
        cycle,
        "ADR-007 §3 : le drain ne cadence ni le Scheduler ni les timers du bus"
    );
    apu.step(periode_tm0());
    let premier = apu.sample();
    assert_eq!(
        premier, ECHANTILLON,
        "GBATEK : le drain avant une échéance Timer 0 maintient l'échantillon FIFO A"
    );

    let (mut bus2, _) = montage();
    let mut observateur = Observateur::default();
    bus2.drain_audio_writes(&mut observateur);
    assert_eq!(
        observateur.fifo_a, 1,
        "un demi-mot FIFO A doit produire exactement un miroir livré au récepteur"
    );
    assert_eq!(
        bus2.scheduler().now(),
        cycle,
        "le récepteur ne doit jamais avancer le temps matériel"
    );

    let (mut bus3, mut apu3) = montage();
    bus3.drain_audio_writes(&mut apu3);
    apu3.step(periode_tm0());
    assert_eq!(
        apu3.sample(),
        premier,
        "la séquence drain → step doit être déterministe d'une exécution à l'autre"
    );

    assert_eq!(
        Apu::new().sample(),
        0,
        "GBATEK NR14 : sans redémarrage du canal 1, la sortie reste silencieuse"
    );
}
