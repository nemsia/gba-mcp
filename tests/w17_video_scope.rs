//! Contrats TDD W17-05 — inventaire documentaire de la suite Video NON EXECUTE.
//!
//! Périmètre `@qa-reviewer`, fichier nouveau et disjoint de tout autre test :
//! aucun `crates/*`, aucun document, aucun script, aucun manifeste, aucun
//! LEDGER, aucune lecture du dossier des ROMs à l'exécution.
//!
//! # Observation, pas mesure
//!
//! Dans le verdict 14 suites, la suite Video est « NON EXECUTE ». Ce fichier
//! ne rejoue aucun verdict, ne charge aucune ROM, ne porte aucune valeur
//! d'oracle, aucun compteur de réussite, aucun PC, aucune touche ni aucun
//! score. Il verrouille seulement l'existence d'un **inventaire documentaire
//! nommé** qui explique ce statut et énumère les prérequis d'une exécution
//! future éventuelle.
//!
//! # Interface future (hors de ce commit)
//!
//! `tests/w17_video_scope/inventory.txt` est le chemin convenu. Le document
//! attendu est un Markdown léger :
//!
//! ```text
//! Statut : NON EXECUTE
//!
//! ## Raison
//! - <pourquoi la suite n'est pas exécutée : verdict visuel, absence de run()>
//!
//! ## Prérequis
//!
//! ### ROM épinglée
//! - <nom de la ROM .gba/.agb et sa provenance>
//!
//! ### Rubriques GBATEK
//! - <rubrique vidéo GBATEK>
//! - <rubrique vidéo GBATEK>
//! - <rubrique vidéo GBATEK>
//!
//! ### Source mGBA
//! - <référence de la suite amont mGBA>
//! ```
//!
//! Le premier contrat est resté `#[ignore = "WIP"]` et **rouge** sur la base :
//! le fichier d'interface n'existait pas encore dans ce commit (état à la
//! rédaction). L'échec était une cause matérielle (inventaire absent), jamais
//! une erreur de compilation ni une dépendance manquante.
//!
//! Depuis la livraison de l'inventaire, le contrat est armé et vert : l'attribut
//! a déjà été retiré ; les deux autres contrats sont des gardes structurelles
//! vertes.
//!
//! # Journal RED historique (avant armement, non rejoué)
//!
//! `cargo test --test w17_video_scope -- --ignored --nocapture`
//! (code 101 attendu : inventaire documentaire absent).

const INVENTAIRE: &str = "tests/w17_video_scope/inventory.txt";
const LEDGER: &str = "tests/README.md";
const HARNAIS: &str = "tests/w17_video_scope.rs";

/// Lecture sans panique : un fichier absent donne une chaîne vide, ce qui fait
/// échouer l'assertion concernée avec un diagnostic explicite (cause matérielle,
/// jamais une erreur de compilation).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Corps d'une rubrique `## titre` / `### titre`, jusqu'à la rubrique suivante.
/// Retourne une chaîne vide si la rubrique est absente (aucune panique).
fn corps_rubrique<'a>(document: &'a str, titre: &str) -> &'a str {
    let mut dans_rubrique = false;
    let mut debut = 0_usize;
    let mut curseur = 0_usize;
    for ligne in document.split_inclusive('\n') {
        let nettoye = ligne.trim();
        if nettoye.starts_with('#') {
            if dans_rubrique {
                return &document[debut..curseur];
            }
            dans_rubrique = nettoye
                .trim_start_matches('#')
                .trim()
                .eq_ignore_ascii_case(titre);
            debut = curseur + ligne.len();
        }
        curseur += ligne.len();
    }
    if dans_rubrique {
        &document[debut..]
    } else {
        ""
    }
}

/// Première puce non vide d'une rubrique, sans panique.
fn premiere_puce(rubrique: &str) -> &str {
    rubrique
        .lines()
        .map(str::trim)
        .find_map(|ligne| ligne.strip_prefix("- ").map(str::trim))
        .filter(|texte| !texte.is_empty())
        .unwrap_or("")
}

/// Puces non vides d'une rubrique (texte après `- `), sans allocation.
fn puces(rubrique: &str) -> impl Iterator<Item = &str> {
    rubrique
        .lines()
        .filter_map(|ligne| ligne.trim().strip_prefix("- ").map(str::trim))
        .filter(|texte| !texte.is_empty())
}

/// RED — l'interface documentaire nommée n'existe pas encore : le contrat
/// exige un statut, une raison et trois prérequis explicites. Échec matériel,
/// compilation intacte, aucune API inexistante appelée.
#[test]
fn inventaire_video_nomme_statut_raison_et_prerequis() {
    let inventaire = lire(INVENTAIRE);

    assert!(
        !inventaire.trim().is_empty(),
        "interface documentaire absente : `{INVENTAIRE}` n'existe pas dans ce commit ; \
         elle doit nommer le statut NON EXECUTE, la raison et les trois prérequis"
    );

    assert!(
        inventaire.lines().any(|ligne| {
            let ligne = ligne.trim();
            ligne.starts_with("Statut") && ligne.contains("NON EXECUTE")
        }),
        "l'inventaire doit énoncer explicitement le statut NON EXECUTE de la suite Video"
    );

    let raison = premiere_puce(corps_rubrique(&inventaire, "Raison"));
    assert!(
        raison.len() >= 24,
        "la rubrique `## Raison` doit expliquer pourquoi la suite Video n'est pas exécutée \
         (verdict visuel, absence de run()), sans texte vague"
    );

    let rom = premiere_puce(corps_rubrique(&inventaire, "ROM épinglée"));
    assert!(
        (rom.contains(".gba") || rom.contains(".agb")) && rom.len() >= 12,
        "la rubrique `### ROM épinglée` doit nommer la ROM de la suite et sa provenance"
    );

    let rubriques_connues = [
        "DISPCNT", "DISPSTAT", "VRAM", "OAM", "BG0CNT", "BG1CNT", "BG2CNT", "BG3CNT", "MOSAIC",
        "BLDCNT", "WIN0", "WIN1", "WINOUT",
    ];
    let mut reconnues = puces(corps_rubrique(&inventaire, "Rubriques GBATEK")).filter(|puce| {
        let majuscules = puce.to_ascii_uppercase();
        rubriques_connues
            .iter()
            .any(|nom| majuscules.contains(*nom))
    });
    assert!(
        reconnues.nth(2).is_some(),
        "la rubrique `### Rubriques GBATEK` doit nommer au moins trois rubriques vidéo GBATEK \
         (DISPCNT, DISPSTAT, VRAM, OAM, BGxCNT…)"
    );

    let source = premiere_puce(corps_rubrique(&inventaire, "Source mGBA"));
    assert!(
        source.to_ascii_lowercase().contains("mgba") && source.len() >= 16,
        "la rubrique `### Source mGBA` doit nommer la source amont de la suite Video"
    );
}

/// Garde verte — le harnais reste observationnel : aucune lecture de ROM,
/// aucun marqueur de verdict, aucune touche ni ancre d'adresse PC. Les motifs
/// interdits sont assemblés à l'exécution pour s'appliquer aussi à ce fichier.
#[test]
fn harnais_sans_lecture_de_rom_ni_marqueur_de_verdict() {
    let code = lire(HARNAIS);

    for interdit in [
        concat!("include_", "bytes!"),
        concat!("std::fs::", "read("),
        concat!("GBA_REF_", "ROMS"),
        concat!("ref_", "mgba_suite"),
        concat!("rom", "s/"),
        concat!("KEY", "_"),
        concat!("0x", "0800"),
        concat!("pass", "es"),
        concat!("total", "Results"),
    ] {
        assert!(
            !code.contains(interdit),
            "marqueur interdit « {interdit} » dans le harnais observationnel"
        );
    }
}

/// Garde verte — le statut documentaire de la suite Video reste NON EXECUTE
/// dans les deux colonnes du LEDGER : aucun score n'est fabriqué ni recopié.
#[test]
fn ledger_video_reste_non_execute_sans_score() {
    let ledger = lire(LEDGER);
    let ligne = ledger
        .lines()
        .find(|ligne| ligne.contains("Video tests"))
        .unwrap_or("");

    assert!(
        !ligne.is_empty(),
        "la ligne Video du LEDGER est absente de `{LEDGER}`"
    );
    assert!(
        ligne.contains("NON EXECUTE | NON EXECUTE"),
        "la suite Video doit rester NON EXECUTE dans les deux colonnes du verdict \
         tant que l'inventaire documentaire n'est pas livré"
    );
}
