//! Contrats TDD W19-02 — préparation d'un adaptateur `cpal` optionnel, sous porte humaine.
//!
//! Périmètre `@qa-reviewer` : **ce seul fichier**, révisé sous porte humaine
//! G0 (findings F3/F4). Aucun `crates/*`, aucun manifeste, aucun `Cargo.lock`,
//! aucune CI, aucun paquet, aucun document, script ni LEDGER n'est touché par
//! cette révision. Les commentaires périmés ont été soldés (F3) et les gardes
//! liées à l'alias de paquet ont été adaptées à la forme littérale (F4) :
//! aucune invocation `assert!` / `assert_eq!` n'est supprimée ni affaiblie,
//! aucun `#[ignore]` n'est ajouté ni retiré. Aucune dépendance n'est ajoutée,
//! aucun build `cpal` n'est lancé, aucun verdict de référence n'est rejoué ni
//! recopié, aucune lecture de `roms/` n'est faite à l'exécution (ADR-003).
//!
//! # Interface future (documentée ici, hors de ce commit)
//!
//! La décision humaine de W19 livre `cpal` **avec porte humaine** : en phase A,
//! seuls ces contrats sont écrits. Après la porte (manifeste/CI par
//! `@architect`), `@dev-media` livrera :
//!
//! - `crates/gba-app/src/audio_sortie.rs`, module déclaré depuis
//!   `crates/gba-app/src/lib.rs` ;
//! - `pub struct AdaptateurCpal` avec `impl AudioWriteSink for AdaptateurCpal`
//!   (pont ADR-007 : mêmes miroirs d'écriture que le récepteur silencieux) ;
//! - `pub fn sonde_alsa_disponible() -> bool` : sonde `pkg-config --exists alsa`
//!   et présence de l'en-tête `asoundlib.h`, retour `false` sans panique si
//!   l'outillage manque ;
//! - `pub enum SortieAudioHote` avec les variantes
//!   `Silencieux(RecepteurApuSilencieux)` et `Cpal(AdaptateurCpal)`, et
//!   `impl AudioWriteSink for SortieAudioHote` délégant à la variante active ;
//! - `pub fn selectionner_sortie_audio() -> SortieAudioHote` : `Cpal`
//!   uniquement si la sonde réussit, sinon **strictement** `Silencieux`.
//!
//! L'adaptateur est un périphérique hôte, non un état matériel : il n'a pas à
//! être sérialisé. L'état APU, lui, reste dans `RecepteurApuSilencieux`
//! (`Serialize`/`Deserialize`) et le format de savestate reste inchangé.
//!
//! # Journal RED historique (phase A — non rejoué ici)
//!
//! En phase A, avant la porte humaine, rien de cette interface n'existait : le
//! contrat C1 échouait par assertion sur l'absence du module, sans appeler une
//! API inexistante et sans erreur de compilation. Les deux autres contrats
//! étaient des gardes vertes : aucun manifeste ne déclarait `cpal` avant la
//! porte, et le drain ADR-007 ainsi que la boucle `gba-cli` restaient les
//! références inchangées.
//!
//! `cargo test --test w19_cpal_ready -- --ignored --nocapture` → code 101
//! obtenu en phase A : module d'adaptateur absent (cause matérielle),
//! compilation intacte. Ce journal est daté de la phase A, non rejoué ici.

const MODULE: &str = "crates/gba-app/src/audio_sortie.rs";
const LIB_APP: &str = "crates/gba-app/src/lib.rs";
const GUI_APP: &str = "crates/gba-app/src/gui.rs";
const BOUCLE_CLI: &str = "crates/gba-cli/src/lib.rs";
const MANIFESTES: [&str; 2] = ["Cargo.toml", "crates/gba-app/Cargo.toml"];

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat, jamais d'indexation non bornée).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : seuls les
/// usages réels du code sont vérifiés (modèle `tests/w15_silent_audio.rs`).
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

/// Section équilibrée qui suit `marqueur`, avec profondeur saturante : une
/// déclaration absente donne une chaîne vide, jamais une panique.
fn section_apres<'a>(source: &'a str, marqueur: &str, ouvrant: char, fermant: char) -> &'a str {
    let Some(position) = source.find(marqueur) else {
        return "";
    };
    let apres = position.saturating_add(marqueur.len());
    let Some(relative) = source.get(apres..).and_then(|reste| reste.find(ouvrant)) else {
        return "";
    };
    let debut = apres.saturating_add(relative);
    let mut profondeur = 0_usize;
    for (decalage, caractere) in source.get(debut..).unwrap_or("").char_indices() {
        if caractere == ouvrant {
            profondeur = profondeur.saturating_add(1);
        } else if caractere == fermant {
            profondeur = profondeur.saturating_sub(1);
            if profondeur == 0 {
                let fin = debut
                    .saturating_add(decalage)
                    .saturating_add(fermant.len_utf8());
                return source.get(debut..fin).unwrap_or("");
            }
        }
    }
    source.get(debut..).unwrap_or("")
}

/// Identifiant entier dans une portion de code (découpage sur les
/// non-alphanumériques), sans expression régulière ni panique.
fn a_identifiant(code: &str, identifiant: &str) -> bool {
    code.split(|caractere: char| !caractere.is_ascii_alphanumeric() && caractere != '_')
        .any(|mot| mot == identifiant)
}

/// Vrai si le manifeste déclare réellement la dépendance (les mentions en
/// commentaire ne comptent pas : `cpal` y est cité comme reporté).
fn declare_dependance(manifeste: &str, nom: &str) -> bool {
    manifeste.lines().any(|ligne| {
        ligne
            .trim_start()
            .strip_prefix(nom)
            .is_some_and(|reste| reste.trim_start().starts_with('='))
    })
}

/// C1 (RED à la rédaction) — l'interface de l'adaptateur `cpal` optionnel
/// devait exister : module déclaré, `AudioWriteSink`, sonde `pkg-config`/ALSA,
/// énumération à deux variantes et sélection repliée sur le récepteur
/// silencieux. Échec matériel sur la base à la rédaction (module absent),
/// compilation intacte, aucun appel à une API inexistante. Le module est livré
/// sous porte humaine G0 et le contrat est armé et vert, comme l'annonce
/// l'en-tête de ce fichier.
#[test]
fn adaptateur_cpal_optionnel_avec_repli_silencieux() {
    let module = sans_commentaires(&lire(MODULE));
    let noyau = sans_commentaires(&lire(LIB_APP));

    assert!(
        !module.trim().is_empty(),
        "W19-02 : `{MODULE}` n'existe pas encore dans ce commit ; \
         l'interface future de l'adaptateur cpal optionnel est documentée dans ce harnais, \
         sa livraison relève d'une porte humaine (cause matérielle, pas une erreur de compilation)"
    );
    assert!(
        noyau.contains("mod audio_sortie"),
        "W19-02 : `{LIB_APP}` doit déclarer le module `audio_sortie` de l'adaptateur"
    );
    assert!(
        module.contains("pub struct AdaptateurCpal"),
        "W19-02 : le module doit déclarer `pub struct AdaptateurCpal`"
    );
    assert!(
        module.contains("impl AudioWriteSink for AdaptateurCpal"),
        "W19-02 : l'adaptateur doit implémenter `AudioWriteSink` (pont ADR-007), \
         sans modifier le drain ni le modèle de cycles"
    );
    assert!(
        module.contains("pkg-config")
            && module.contains("--exists")
            && module.contains("alsa")
            && module.contains("asoundlib.h"),
        "W19-02 : la sonde doit interroger `pkg-config --exists alsa` et l'en-tête \
         `asoundlib.h`, sans installer ni compiler quoi que ce soit dans ce contrat"
    );
    assert!(
        module.contains("pub fn sonde_alsa_disponible() -> bool"),
        "W19-02 : la sonde doit être une fonction publique retournant `bool`, \
         `false` quand l'outillage est absent"
    );
    assert!(
        module.contains("enum SortieAudioHote")
            && module.contains("Silencieux(RecepteurApuSilencieux)")
            && module.contains("Cpal(AdaptateurCpal)"),
        "W19-02 : `SortieAudioHote` doit porter les variantes `Silencieux(RecepteurApuSilencieux)` \
         et `Cpal(AdaptateurCpal)`"
    );
    assert!(
        module.contains("impl AudioWriteSink for SortieAudioHote"),
        "W19-02 : l'énumération doit déléguer `AudioWriteSink` à sa variante active, \
         en dispatch statique"
    );

    let selection = section_apres(&module, "fn selectionner_sortie_audio", '{', '}');
    assert!(
        !selection.is_empty()
            && a_identifiant(selection, "sonde_alsa_disponible")
            && a_identifiant(selection, "Silencieux")
            && a_identifiant(selection, "Cpal"),
        "W19-02 : `selectionner_sortie_audio` doit tester la sonde et choisir `Cpal` \
         uniquement sur succès, sinon replier strictement sur `Silencieux`"
    );
    for interdit in [".unwrap(", ".expect(", "panic!", "unsafe"] {
        assert!(
            !module.contains(interdit),
            "W19-02 : aucun périphérique absent ne doit provoquer de panique ({interdit})"
        );
    }
}

/// G1 (révisée sous porte humaine G0) — après la porte, `cpal` est admis comme
/// paquet optionnel de `gba-app` derrière la feature `audio` ; `Cargo.lock` le
/// verrouille et les deux marqueurs de garde historiques restent présents,
/// leurs noms de fonctions inchangés.
#[test]
fn aucun_manifeste_modifie_avant_la_porte_humaine() {
    // Révision QA sous porte humaine G0.
    for manifeste in MANIFESTES {
        let contenu = sans_commentaires(&lire(manifeste));
        for interdit in ["rodio", "alsa", "alsa-sys", "libasound"] {
            assert_eq!(
                u8::from(declare_dependance(&contenu, interdit)),
                0,
                "W19-02 : `{manifeste}` ne doit déclarer aucune autre dépendance audio native ({interdit})"
            );
        }
    }

    // Révision QA sous porte G0 (F4) : le paquet est déclaré en forme littérale
    // `cpal = { version = "0.15.3", optional = true }`, derrière la seule
    // feature `audio`. Le manifeste racine reste sans `cpal`.
    let app = sans_commentaires(&lire("crates/gba-app/Cargo.toml"));
    assert!(
        declare_dependance(&app, "cpal"),
        "W19-02 : gba-app doit déclarer la dépendance littérale `cpal`"
    );
    assert!(
        app.contains("cpal = { version = \"0.15.3\", optional = true }"),
        "W19-02 : `cpal` doit rester une dépendance optionnelle épinglée en version 0.15.3"
    );
    assert!(
        app.contains("optional = true"),
        "W19-02 : `cpal` doit rester une dépendance optionnelle"
    );
    assert!(
        app.contains("audio = [\"dep:cpal\"]"),
        "W19-02 : `cpal` doit être déclaré derrière la feature `audio`"
    );
    assert_eq!(
        u8::from(app.contains("sortie_audio")),
        0,
        "W19-02 : aucun alias de paquet résiduel `sortie_audio` ne doit rester dans gba-app"
    );
    assert_eq!(
        u8::from(sans_commentaires(&lire("Cargo.toml")).contains("cpal")),
        0,
        "W19-02 : le manifeste racine ne doit pas déclarer `cpal`"
    );

    let module = sans_commentaires(&lire(MODULE));
    assert!(
        module.contains("use cpal::"),
        "W19-02 : `{MODULE}` doit importer `cpal::` pour l'adaptateur natif"
    );
    assert_eq!(
        u8::from(module.contains("use sortie_audio::") || module.contains("dep:sortie_audio")),
        0,
        "W19-02 : aucun alias de paquet résiduel ne doit subsister dans `{MODULE}`"
    );

    let verrou = lire("Cargo.lock");
    assert_eq!(
        u8::from(verrou.contains("name = \"cpal\"")),
        1,
        "W19-02 : `Cargo.lock` doit verrouiller `cpal` après la porte humaine G0"
    );
    for (fichier, marqueur) in [
        ("tests/app_gui.rs", "fn run_est_declare_et_eframe_sans_cpal"),
        (
            "tests/app_desktop.rs",
            "fn app_garde_dependances_et_code_sans_horloge_ni_panique",
        ),
    ] {
        assert!(
            lire(fichier).contains(marqueur),
            "W19-02 : le marqueur de garde historique `{marqueur}` dans `{fichier}` doit rester intact"
        );
    }
}

/// G2 (verte) — le drain ADR-007 et la boucle `gba-cli` restent inchangés :
/// miroirs drainés avant `Apu::step(cycles)`, cycles fournis par l'instruction,
/// aucun cycle propre ni horloge système. Les contrats nominatifs existants
/// restent en place ; l'adaptateur futur ne doit pas les déplacer.
#[test]
fn drain_adr007_et_boucle_cli_restent_inchanges() {
    let cli = sans_commentaires(&lire(BOUCLE_CLI));
    let hote = sans_commentaires(&lire(GUI_APP));

    for (nom, code) in [("gba-cli", &cli), ("gba-app", &hote)] {
        let drain = code.find("drain_audio_writes");
        let step = code.find(".step(");
        assert!(
            drain.is_some() && step.is_some(),
            "W19-02 : {nom} doit conserver le drain ADR-007 et l'appel à `step`"
        );
        assert!(
            drain.unwrap_or(usize::MAX) < step.unwrap_or(0),
            "W19-02 : dans {nom}, le drain doit précéder `step` (ADR-007 §3)"
        );
        for ligne in code.lines().filter(|ligne| ligne.contains(".step(")) {
            let arguments = ligne.split_once(".step(").map_or("", |(_, reste)| reste);
            assert!(
                arguments
                    .chars()
                    .all(|caractere| !caractere.is_ascii_digit()),
                "W19-02 : aucun nombre de cycles calé dans l'appel à step de {nom} : {ligne}"
            );
        }
        for interdit in [
            "Instant",
            "SystemTime",
            "rand::",
            "scheduler.advance(",
            ".tick(",
        ] {
            assert_eq!(
                u8::from(code.contains(interdit)),
                0,
                "W19-02 : {nom} ne doit pas introduire d'horloge, d'aléa ni de cycle propre ({interdit})"
            );
        }
    }

    for (fichier, marqueur) in [
        (
            "tests/cli_audio_loop.rs",
            "fn harnais_cli_porte_un_apu_et_draine_avant_le_step",
        ),
        (
            "tests/w15_silent_audio.rs",
            "fn recepteur_apu_silencieux_dans_gba_app",
        ),
    ] {
        assert!(
            lire(fichier).contains(marqueur),
            "W19-02 : le contrat existant `{marqueur}` dans `{fichier}` doit rester intact"
        );
    }
}
