//! Contrats TDD W18-04 — provenance documentée d'une trace externe, sans ROM ni score.
//!
//! Périmètre `@qa-reviewer`, fichier nouveau et disjoint de tout autre test :
//! aucun `crates/*`, aucun autre test, aucun document, aucun script, aucun
//! manifeste, aucun LEDGER et aucune lecture du dossier des ROMs à l'exécution.
//!
//! # Observation, pas mesure
//!
//! Ce harnais ne rejoue aucun verdict, ne charge aucune ROM, ne porte aucune
//! valeur d'oracle, aucun compteur de réussite, aucune adresse de compteur de
//! programme et aucune touche. Il verrouille seulement l'existence d'un
//! **sidecar de provenance** qui atteste l'origine externe d'une trace, son
//! empreinte, les versions des outils, la date de production et l'absence de
//! ROM versionnée.
//!
//! # Interface future (hors de ce commit)
//!
//! `tests/w18_trace_provenance/provenance.txt` est le chemin convenu. Le
//! document attendu est un Markdown léger :
//!
//! ```text
//! # Provenance de trace externe
//!
//! ## Origine externe
//! - <chemin ou URL de la trace produite hors dépôt, jamais un extrait de trace>
//!
//! ## Empreinte
//! - SHA-256 : <64 hexadécimales du fichier de trace>
//!
//! ## Outils
//! - <outil> <version>
//! - <outil> <version>
//!
//! ## Production
//! - AAAA-MM-JJ
//!
//! ## ROM versionnée
//! - aucune
//! ```
//!
//! Le sidecar d'interface est désormais livré avec ce harnais
//! (`tests/w18_trace_provenance/provenance.txt`) : le premier contrat est
//! **vert** sur la base, comme les deux gardes qui protègent le harnais contre
//! tout encastrement de trace et tout marqueur de verdict. Aucun contrat
//! n'est marqué WIP.
//!
//! # Preuve RED historique
//!
//! Avant la livraison du sidecar, la preuve RED était
//! `cargo test --test w18_trace_provenance -- --ignored --nocapture`
//! (code 101, cause matérielle : document absent). Le journal correspondant
//! est conservé hors dépôt ; aucun RED n'est rejoué ici.

const PROVENANCE: &str = "tests/w18_trace_provenance/provenance.txt";
const HARNAIS: &str = "tests/w18_trace_provenance.rs";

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

/// Puces non vides d'une rubrique (texte après `- `), sans allocation de trace.
fn puces(rubrique: &str) -> impl Iterator<Item = &str> {
    rubrique
        .lines()
        .filter_map(|ligne| ligne.trim().strip_prefix("- ").map(str::trim))
        .filter(|texte| !texte.is_empty())
}

/// Date au format `AAAA-MM-JJ` : validation de forme, sans horloge système ni
/// dépendance externe, et sans panique (les tranches ne sont prises qu'après
/// le contrôle de longueur, court-circuité par `&&`).
fn date_iso_possible(texte: &str) -> bool {
    let octets = texte.as_bytes();
    octets.len() >= 10
        && octets[0..4].iter().all(u8::is_ascii_digit)
        && octets[4] == b'-'
        && octets[5..7].iter().all(u8::is_ascii_digit)
        && octets[7] == b'-'
        && octets[8..10].iter().all(u8::is_ascii_digit)
}

/// RED — le sidecar d'interface n'existait pas encore à la rédaction : le
/// contrat exigeait une origine externe, une empreinte complète, au moins deux
/// outils versionnés, une date de production et la déclaration d'absence de ROM
/// versionnée. Le sidecar est livré et le contrat est armé et vert, comme
/// l'annonce l'en-tête de ce fichier. Échec matériel constaté alors, compilation
/// intacte, aucune API inexistante appelée.
#[test]
fn provenance_trace_externe_est_documentee_sans_rom() {
    let sidecar = lire(PROVENANCE);

    assert!(
        !sidecar.trim().is_empty(),
        "interface documentaire absente : `{PROVENANCE}` n'existe pas dans ce commit ; \
         elle doit nommer l'origine externe, l'empreinte, les outils, la date et l'absence de ROM versionnée"
    );

    let origine = premiere_puce(corps_rubrique(&sidecar, "Origine externe"));
    assert!(
        origine.len() >= 20 && !origine.contains('{') && !origine.contains('"'),
        "la rubrique `## Origine externe` doit nommer la source hors dépôt de la trace \
         (chemin ou URL), jamais un extrait de trace"
    );

    let empreinte = premiere_puce(corps_rubrique(&sidecar, "Empreinte"));
    assert!(
        empreinte
            .split_whitespace()
            .any(|mot| mot.len() == 64 && mot.bytes().all(|octet| octet.is_ascii_hexdigit())),
        "la rubrique `## Empreinte` doit porter l'empreinte complète du fichier de trace \
         (64 hexadécimales, SHA-256)"
    );

    let outils: Vec<&str> = puces(corps_rubrique(&sidecar, "Outils"))
        .filter(|puce| puce.bytes().any(|octet| octet.is_ascii_digit()))
        .collect();
    assert!(
        outils.len() >= 2,
        "la rubrique `## Outils` doit nommer au moins deux outils avec leur version"
    );

    let production = premiere_puce(corps_rubrique(&sidecar, "Production"));
    assert!(
        date_iso_possible(production),
        "la rubrique `## Production` doit porter une date de production au format AAAA-MM-JJ"
    );

    let rom = premiere_puce(corps_rubrique(&sidecar, "ROM versionnée")).to_ascii_lowercase();
    assert!(
        rom.contains("aucune") || rom.contains("absente") || rom.contains("non versionn"),
        "la rubrique `## ROM versionnée` doit déclarer explicitement l'absence de ROM versionnée"
    );
}

/// Garde verte — le harnais ne peut pas encastrer de trace : ni macro
/// d'inclusion de fichier, ni lecture directe, ni chemin de ROM, ni extrait
/// JSON de trace. Les motifs sont assemblés à l'exécution : aucun n'apparaît
/// littéralement dans ce fichier, y compris dans cette documentation.
#[test]
fn harnais_sans_encastrement_de_trace_ni_lecture_de_rom() {
    let code = lire(HARNAIS);
    assert!(
        !code.trim().is_empty(),
        "harnais illisible : garde d'absence d'encastrement impossible"
    );

    for interdit in [
        concat!("include_", "str!"),
        concat!("include_", "bytes!"),
        concat!("std::fs::", "read("),
        concat!("GBA_REF_", "ROMS"),
        concat!("ref_", "mgba_suite"),
        concat!("rom", "s/"),
        concat!("KEY", "_"),
        concat!("0x", "0800"),
        concat!("pass", "es"),
        concat!("total", "Results"),
        concat!("\"pc\"", ":\""),
        concat!("\"mnemonic\"", ":\""),
        concat!("\"cycles\"", ":"),
    ] {
        assert!(
            !code.contains(interdit),
            "marqueur interdit « {interdit} » dans le harnais W18-04"
        );
    }
}

/// Garde verte — aucun marqueur de verdict ni de score n'est recopié : le
/// sidecar atteste une origine et une empreinte, il ne porte aucun résultat.
/// Les motifs sont eux aussi assemblés à l'exécution.
#[test]
fn harnais_sans_verdict_ni_marqueur_de_score() {
    let code = lire(HARNAIS);
    assert!(
        !code.trim().is_empty(),
        "harnais illisible : garde d'absence de verdict impossible"
    );

    for interdit in [
        concat!("Verdict ", "14 suites"),
        concat!("TOTA", "L"),
        concat!("PC fin", "al"),
        concat!("NON EXECUTE", " | NON EXECUTE"),
    ] {
        assert!(
            !code.contains(interdit),
            "marqueur de verdict interdit « {interdit} » dans le harnais W18-04"
        );
    }
}
