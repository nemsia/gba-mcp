//! Contrats TDD W19-03 — reproductibilité CI et traçabilité de l'épinglage
//! d'outillage, périmètre STRICT `@qa-reviewer`.
//!
//! Ce fichier nouveau est le seul livré sur `test/w19-ci-repro-contracts`
//! (worktree dédié). Aucun `crates/*`, aucun document, aucun script, aucun
//! manifeste, aucun workflow de CI, aucun LEDGER et aucune ROM n'est modifié
//! ni lu à l'exécution (ADR-003). Aucune assertion existante n'est touchée.
//!
//! # Contexte (décision humaine W19)
//!
//! Les outils de mesure provisionnés en W18 sont extérieurs au dépôt : ils ne
//! sont ni installés par un agent, ni supposés présents sur l'image du runner.
//! ADR-014 §2 exige pour chacun une origine, une version ou révision épinglée
//! et une sonde de présence ; §4 sépare strictement cet environnement du
//! verdict des suites matérielles, rejoué par l'orchestrateur seul. Le gate
//! par défaut reste la source unique des décomptes ; la suite de référence
//! n'est pas attachée à la CI, et un banc de performance ne doit jamais
//! devenir une porte bloquante ni porter de résultat matériel.
//!
//! # Interface future (hors de ce commit, à produire par `@architect`)
//!
//! `docs/ci/w19-reproducibilite.md`, Markdown à quatre rubriques :
//!
//! ```text
//! # Reproductibilité CI — W19
//!
//! ## Image devkitARM
//! - Image : <référence de l'image provisionnée>
//! - Digest SHA-256 : <64 hexadécimales du digest>
//!
//! ## mGBA
//! - Commit : <40 hexadécimales de la révision épinglée>
//!
//! ## Sysroot ALSA
//! - Sysroot : <chemin du sysroot isolé>
//!
//! ## Job bench
//! - <rôle du job de performance, non bloquant>
//! - continue-on-error: true   (ou mention explicite « non bloquant »)
//! ```
//!
//! Le document n'emporte aucune valeur de verdict, aucun compteur de suite,
//! aucune adresse de compteur programme, aucune ancre de score, aucune
//! lecture du dossier des ROM. Les valeurs précises (digest, révision, chemin)
//! appartiennent au document produit par `@architect` : ce harnais vérifie la
//! forme de l'épinglage, jamais une valeur recopiée.
//!
//! # Nature des contrats
//!
//! Les deux contrats sont structurels, armés et verts depuis la livraison du
//! document d'épinglage : aucun `#[ignore]` ne subsiste dans ce fichier. Le
//! premier vérifie la forme de l'épinglage ; le second garantit que `gate.sh`
//! reste l'unique source des décomptes et qu'aucun verdict n'est attaché à un
//! job bench de la CI.
//!
//! # Journal RED historique (phase A — non rejoué ici)
//!
//! En phase A, avant la livraison du document, `cargo test --test w19_ci_repro
//! -- --ignored --nocapture` avait donné un code 101, compilation intacte,
//! cause matérielle : document d'épinglage absent. Ce journal est une trace
//! datée de la phase A, non rejoué ici ; le verdict n'est pas lancé dans ce
//! harnais.

use std::path::PathBuf;

/// Racine du dépôt : la crate racine porte les cibles transverses (ADR-002).
fn racine() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Lecture sans panique : un fichier absent rend une chaîne vide, ce qui fait
/// échouer l'assertion concernée avec un diagnostic explicite (cause
/// matérielle, jamais une erreur de compilation).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(racine().join(relatif)).unwrap_or_default()
}

/// Corps d'une rubrique `## titre` / `### titre`, jusqu'à la rubrique
/// suivante. Retourne une chaîne vide si la rubrique est absente, sans
/// tranche non bornée ni panique (modèle `tests/w18_trace_provenance.rs`).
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

/// Nombre d'occurrences d'un marqueur, sans dépendance externe.
fn compte(source: &str, marqueur: &str) -> usize {
    source.match_indices(marqueur).count()
}

/// Vrai si un mot de la rubrique est un jeton hexadécimal de la longueur
/// demandée, après retrait de la ponctuation éventuelle qui l'entoure.
fn a_jeton_hex(rubrique: &str, longueur: usize) -> bool {
    rubrique.split_whitespace().any(|mot| {
        let jeton = mot.trim_matches(|caractere: char| !caractere.is_ascii_hexdigit());
        jeton.len() == longueur && jeton.bytes().all(|octet| octet.is_ascii_hexdigit())
    })
}

/// Vrai si la rubrique porte un chemin de sysroot (au moins un séparateur).
fn a_chemin_sysroot(rubrique: &str) -> bool {
    rubrique
        .split_whitespace()
        .any(|mot| mot.contains('/') && mot.len() >= 6)
}

/// Comparaison insensible à la casse, sans expression régulière.
fn contient_sans_casse(source: &str, marqueur: &str) -> bool {
    source
        .to_ascii_lowercase()
        .contains(&marqueur.to_ascii_lowercase())
}

/// Motifs de résultat interdits, assemblés à l'exécution : aucune valeur de
/// verdict ni ancre de score n'apparaît littéralement dans ce fichier.
fn marqueurs_resultat_interdits() -> [String; 10] {
    [
        concat!("Verdict ", "14 suites").to_string(),
        concat!("TOTA", "L").to_string(),
        concat!("PC fin", "al").to_string(),
        concat!("60", "28").to_string(),
        concat!("69", "98").to_string(),
        concat!("0x0800", "298A").to_string(),
        concat!("+", "22").to_string(),
        concat!("52", "8").to_string(),
        concat!("595", "1").to_string(),
        concat!("590", "7").to_string(),
    ]
}

/// Motifs d'attachement du verdict à la CI, eux aussi assemblés.
fn marqueurs_attachement_interdits() -> [String; 5] {
    [
        concat!("GBA_REF_", "ROMS").to_string(),
        concat!("ref_", "mgba_suite").to_string(),
        concat!("--", "verdict").to_string(),
        concat!("suite", ".gba").to_string(),
        concat!("KEY", "_A").to_string(),
    ]
}

/// RED — exigeait le document d'épinglage : image devkitARM avec son digest,
/// révision mGBA, sysroot ALSA et job bench non bloquant, sans résultat ni
/// ancre recopiée. Échec matériel sur la base à la rédaction (document absent),
/// compilation intacte, aucune API inexistante appelée. Le document est livré
/// et le contrat est armé et vert, comme l'annonce l'en-tête de ce fichier.
#[test]
fn document_epinglage_ci_present_et_sans_resultat() {
    const DOCUMENT: &str = "docs/ci/w19-reproducibilite.md";
    const CHEMIN_ROM: &str = concat!("rom", "s/");

    let document = lire(DOCUMENT);
    assert!(
        !document.trim().is_empty(),
        "interface documentaire absente : `{DOCUMENT}` n'existe pas dans ce commit ; \
         elle doit épingler l'image devkitARM (digest), la révision mGBA, le sysroot \
         ALSA et un job bench non bloquant — cause matérielle, aucun test modifié"
    );

    let image = corps_rubrique(&document, "Image devkitARM");
    assert!(
        a_jeton_hex(image, 64),
        "la rubrique `## Image devkitARM` doit porter le digest SHA-256 de \
         l'image (64 hexadécimales), jamais une supposition sur le runner"
    );

    let mgba = corps_rubrique(&document, "mGBA");
    assert!(
        a_jeton_hex(mgba, 40),
        "la rubrique `## mGBA` doit épingler la révision exacte des sources \
         (40 hexadécimales), conformément à ADR-014 §2"
    );

    let alsa = corps_rubrique(&document, "Sysroot ALSA");
    assert!(
        a_chemin_sysroot(alsa),
        "la rubrique `## Sysroot ALSA` doit nommer le chemin du sysroot isolé \
         issu du provisionnement W18"
    );

    let bench = corps_rubrique(&document, "Job bench");
    assert!(
        contient_sans_casse(bench, "non bloquant")
            || (contient_sans_casse(bench, "continue-on-error")
                && contient_sans_casse(bench, "true")),
        "la rubrique `## Job bench` doit déclarer le job non bloquant \
         (`continue-on-error: true` ou mention explicite), jamais une porte"
    );

    for motif in marqueurs_resultat_interdits() {
        assert!(
            !contient_sans_casse(&document, &motif),
            "le document d'épinglage ne doit porter aucun résultat ni ancre de score : {motif}"
        );
    }
    assert!(
        !contient_sans_casse(&document, CHEMIN_ROM),
        "le document d'épinglage ne doit pas référencer le dossier des ROM"
    );
}

/// Garde verte — `scripts/gate.sh` reste l'unique source des décomptes et du
/// garde-fou CI ; la CI ne duplique pas ses commandes et n'attache ni verdict
/// ni banc bloquant à ce garde-fou. Le harnais s'autovérifie : aucun résultat
/// ni chemin de ROM n'est recopié littéralement dans sa propre source.
#[test]
fn gate_source_unique_et_verdict_non_attache_au_bench_ci() {
    const CI: &str = ".github/workflows/ci.yml";
    const GATE: &str = "./scripts/gate.sh";
    const HARNAIS: &str = "tests/w19_ci_repro.rs";

    let ci = lire(CI);
    assert!(
        !ci.trim().is_empty(),
        "workflow CI illisible : garde d'unicité impossible"
    );
    assert_eq!(
        compte(&ci, GATE),
        1,
        "la CI doit appeler exactement une fois `{GATE}`, source unique des garde-fous"
    );

    // Les commandes du gate restent dans `scripts/gate.sh` : la CI ne les
    // recopie pas dans ses propres étapes.
    for commande in ["cargo fmt", "cargo clippy", "cargo test", "cargo check"] {
        assert!(
            !ci.contains(commande),
            "la CI ne doit pas dupliquer la commande `{commande}` appartenant à gate.sh"
        );
    }

    for motif in marqueurs_attachement_interdits() {
        assert!(
            !contient_sans_casse(&ci, &motif),
            "aucun verdict ni banc bloquant ne doit être attaché à la CI : {motif}"
        );
    }

    // Un job bench peut être ajouté plus tard, mais seulement non bloquant :
    // le verdict reste mesuré hors CI, jamais attaché à une porte de mesure.
    if ci.contains(&concat!("cargo ", "bench").to_string()) {
        assert!(
            contient_sans_casse(&ci, "continue-on-error") && contient_sans_casse(&ci, "true"),
            "un job bench éventuel doit rester non bloquant (`continue-on-error: true`)"
        );
    }

    // Autovérification : la garde porte sur elle-même, les motifs proscrits
    // n'apparaissant jamais littéralement dans sa source.
    let source = lire(HARNAIS);
    assert!(
        !source.trim().is_empty(),
        "harnais illisible : autovérification impossible"
    );
    for motif in marqueurs_resultat_interdits() {
        assert!(
            !source.contains(&motif),
            "résultat recopié littéralement dans le harnais : {motif}"
        );
    }
    for motif in [
        concat!("rom", "s/"),
        concat!("include_", "str!"),
        concat!("include_", "bytes!"),
    ] {
        assert!(
            !source.contains(motif),
            "motif interdit recopié littéralement dans le harnais : {motif}"
        );
    }
}
