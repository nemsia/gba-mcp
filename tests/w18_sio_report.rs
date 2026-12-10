//! Contrats TDD W18-03 — rapport structuré de divergence SIO.
//!
//! Périmètre `@qa-reviewer` : ce fichier est le **seul** livrable (`tests/`
//! nouveau). Aucun `crates/*`, aucun autre test, aucun document, script,
//! manifeste ni LEDGER n'est touché. Aucune ROM, aucun BIOS et aucune suite de
//! référence ne sont lus à l'exécution : les trois contrats armés inspectent un
//! rapport texte comme preuve de traçabilité ; ils étaient rouges sur son
//! absence, jamais sur une erreur de compilation ni sur une API inexistante.
//! Le rapport est livré et les contrats sont armés et verts. Les deux dernières
//! fonctions sont des gardes vertes.
//!
//! # Pourquoi un rapport
//!
//! `tests/tools/sio_diff.rs` (W16-02) renvoie une `DivergenceSio` structurée
//! `(rang, observe, reference)` et `tests/tools/sio_trace_format.rs` (W17-03)
//! valide chaque entrée de la trace externe. Ces deux outils mesurent, mais ne
//! consignent rien : une mesure sans trace de sa provenance ni preuve de
//! reproductibilité ne peut étayer un ticket de cycles. Le rapport doit donc
//! enregistrer, **sans score ni oracle** :
//!
//! 1. l'origine externe de la trace (`GBA_SIO_TRACE`), son chemin et son
//!    empreinte — jamais un fichier versionné ni un fichier encastré ;
//! 2. deux passes indépendantes dont les résultats structurés sont identiques
//!    (reproductibilité ×2), aucune valeur n'étant attendue par avance ;
//! 3. la première divergence avec son rang et, des deux côtés, l'adresse de
//!    fetch, le mnémonique de base et le coût cyclique.
//!
//! GBATEK reste la source de vérité matérielle. Le verdict 14 suites appartient
//! à l'orchestrateur : il n'est ni relancé, ni recopié, ni comparé ici. Aucune
//! colonne d'oracle, aucun décalage plat, aucune ancre de score, aucun
//! special-casing de ROM/PC/touche et aucune valeur d'oracle ne sont tolérés.
//!
//! # Interface attendue (documentaire — le rapport est hors de ce commit)
//!
//! ```text
//! // tests/w18_sio_report/report.txt — fichier texte produit après mesure.
//! Statut : <mesure consignée>
//!
//! ## Provenance
//! - chemin : <chemin externe fourni par GBA_SIO_TRACE>
//! - origine : GBA_SIO_TRACE (<outil producteur externe>)
//! - empreinte : <empreinte du fichier de trace>
//!
//! ## Reproductibilité
//! - passe 1 : <résultat structuré de la première mesure>
//! - passe 2 : <résultat structuré de la seconde mesure>
//!
//! ## Première divergence
//! - rang : <indice entier de la première entrée différente>
//! - observe.pc : <adresse de fetch du côté émulateur>
//! - observe.mnemonic : <mnémonique de base du côté émulateur>
//! - observe.cycles : <coût du côté émulateur>
//! - reference.pc : <adresse de fetch du côté trace>
//! - reference.mnemonic : <mnémonique de base du côté trace>
//! - reference.cycles : <coût du côté trace>
//! ```
//!
//! Les deux lignes de passe sont comparées telles quelles : la
//! reproductibilité est une égalité entre deux mesures, pas une conformité à
//! une valeur figée. Aucun champ n'a de valeur attendue dans ce fichier.
//!
//! # Journal RED historique (avant armement, non rejoué)
//!
//! `cargo test --test w18_sio_report -- --ignored --nocapture` :
//! code 101 attendu, trois échecs sur l'absence de
//! `tests/w18_sio_report/report.txt`, compilation intacte.

const RAPPORT: &str = "tests/w18_sio_report/report.txt";
const HARNAIS: &str = "tests/tools/sio_diff.rs";
const VALIDATEUR: &str = "tests/tools/sio_trace_format.rs";
const TABLE: &str = include_str!("cpu_halt_irq.rs");

/// Lecture sans panique : un fichier absent donne une chaîne vide, ce qui fait
/// échouer l'assertion concernée avec un diagnostic explicite (cause matérielle,
/// jamais une erreur de compilation).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : seuls les
/// usages réels du code sont vérifiés (modèle `tests/w16_sio_diff.rs`).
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

/// Identifiant entier dans une portion de code (découpage sur les
/// non-alphanumériques), sans expression régulière.
fn a_identifiant(code: &str, identifiant: &str) -> bool {
    code.split(|caractere: char| !caractere.is_ascii_alphanumeric() && caractere != '_')
        .any(|mot| mot == identifiant)
}

/// Corps d'une rubrique `## titre` d'un rapport Markdown, jusqu'à la rubrique
/// suivante. Retourne une chaîne vide si la rubrique est absente, sans panique.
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

/// Valeur d'une puce `clé : valeur` d'une rubrique, sans panique. Une clé
/// absente ou vide donne une chaîne vide : l'assertion échoue alors sur une
/// cause explicite, pas sur une indexation.
fn champ<'a>(rubrique: &'a str, cle: &str) -> &'a str {
    for ligne in rubrique.lines() {
        let nettoye = ligne.trim().trim_start_matches("- ").trim();
        if let Some((nom, valeur)) = nettoye.split_once(':') {
            if nom.trim().eq_ignore_ascii_case(cle) {
                let valeur = valeur.trim();
                if !valeur.is_empty() {
                    return valeur;
                }
            }
        }
    }
    ""
}

/// Motifs proscrits dans le rapport, assemblés à l'exécution : la garde qui les
/// cherche dans son propre fichier ne doit pas y trouver une copie littérale.
/// Aucune valeur de verdict ni d'oracle n'est écrite en dur ici.
fn motifs_interdits() -> Vec<String> {
    [
        concat!("expect", "ed"),
        concat!("+", "22"),
        concat!("OFFSET", "_PLAT"),
        concat!("suite", ".gba"),
        concat!("KEY_", "A"),
        concat!("calibr", "er"),
        concat!("60", "28"),
        concat!("69", "98"),
        concat!("0x0800", "298A"),
        concat!("5", "28"),
        concat!("59", "51"),
        concat!("59", "07"),
    ]
    .iter()
    .map(|motif| motif.to_ascii_lowercase())
    .collect()
}

/// Patterns d'encastrement d'une trace, assemblés à l'exécution pour que la
/// garde puisse s'appliquer à son propre code.
fn motifs_encastrement_trace() -> [&'static str; 2] {
    [concat!("include_", "str!"), concat!("include_", "bytes!")]
}

/// Pattern de lecture d'un fichier versionné, assemblé à l'exécution.
fn motif_rom_versionnee() -> String {
    concat!("rom", "s/").to_ascii_lowercase()
}

fn assert_sans_motifs(code: &str, motifs: &[String], contexte: &str) {
    let bas = code.to_ascii_lowercase();
    let presents: Vec<&str> = motifs
        .iter()
        .map(String::as_str)
        .filter(|motif| bas.contains(motif))
        .collect();
    assert!(
        presents.is_empty(),
        "{contexte} contient des motifs interdits : {presents:?}"
    );
}

/// Le rapport est un document : il peut décrire l'absence de ROM versionnée,
/// mais jamais encastrer une trace à la compilation.
fn assert_sans_trace_encastree(code: &str, contexte: &str) {
    let bas = code.to_ascii_lowercase();
    let presents: Vec<&str> = motifs_encastrement_trace()
        .iter()
        .copied()
        .filter(|motif| bas.contains(motif))
        .collect();
    assert!(
        presents.is_empty(),
        "{contexte} encastre une trace à la compilation : {presents:?}"
    );
}

/// Les sources d'outils ne peuvent ni encastrer une trace ni ouvrir un fichier
/// du dépôt à l'exécution (ADR-003).
fn assert_sans_encastrement(code: &str, contexte: &str) {
    assert_sans_trace_encastree(code, contexte);
    let bas = code.to_ascii_lowercase();
    let motif = motif_rom_versionnee();
    assert!(
        !bas.contains(motif.as_str()),
        "{contexte} ouvre un fichier versionné à l'exécution : chemin interdit"
    );
}

/// Source du harnais sans commentaires. Absent = chaîne vide = échec matériel.
fn source_harnais() -> String {
    sans_commentaires(&lire(HARNAIS))
}

/// Source du validateur sans commentaires. Absent = chaîne vide = échec
/// matériel.
fn source_validateur() -> String {
    sans_commentaires(&lire(VALIDATEUR))
}

/// RED 1 — le rapport doit localiser la première divergence sous forme de
/// champs nommés : rang et trois grandeurs matériels des deux côtés.
#[test]
fn rapport_structure_localise_la_premiere_divergence() {
    let rapport = lire(RAPPORT);
    assert!(
        !rapport.trim().is_empty(),
        "W18-03 : AUCUN RAPPORT ({RAPPORT}) — il doit consigner la première divergence \
         structurée (rang, PC, mnémonique, cycles des deux côtés). Cause matérielle : \
         fichier absent, aucune API inexistante appelée"
    );
    let divergence = corps_rubrique(&rapport, "Première divergence");
    assert!(
        !divergence.trim().is_empty(),
        "le rapport doit comporter la rubrique « Première divergence »"
    );
    for cle in [
        "rang",
        "observe.pc",
        "observe.mnemonic",
        "observe.cycles",
        "reference.pc",
        "reference.mnemonic",
        "reference.cycles",
    ] {
        assert!(
            !champ(divergence, cle).is_empty(),
            "la première divergence doit nommer « {cle} » des deux côtés ; aucun score ne remplace un champ"
        );
    }
}

/// RED 2 — la mesure n'est recevable que si sa trace est externe et si deux
/// passes indépendantes donnent exactement le même résultat structuré.
#[test]
fn rapport_declare_provenance_externe_et_reproductibilite_x2() {
    let rapport = lire(RAPPORT);
    assert!(
        !rapport.trim().is_empty(),
        "W18-03 : AUCUN RAPPORT ({RAPPORT}) — provenance et reproductibilité ×2 \
         ne peuvent pas être vérifiées ; cause matérielle, compilation intacte"
    );
    let provenance = corps_rubrique(&rapport, "Provenance");
    assert!(
        !provenance.trim().is_empty(),
        "le rapport doit déclarer la provenance de la trace externe"
    );
    assert!(
        !champ(provenance, "chemin").is_empty(),
        "la provenance doit nommer le chemin externe de la trace"
    );
    let origine = champ(provenance, "origine");
    assert!(
        origine.contains("GBA_SIO_TRACE"),
        "l'origine doit être l'entrée externe nommée GBA_SIO_TRACE, jamais un fichier du dépôt"
    );
    assert!(
        !champ(provenance, "empreinte").is_empty(),
        "la provenance doit porter l'empreinte de la trace mesurée"
    );
    let reproductibilite = corps_rubrique(&rapport, "Reproductibilité");
    assert!(
        !reproductibilite.trim().is_empty(),
        "le rapport doit comporter la rubrique « Reproductibilité »"
    );
    let passe_un = champ(reproductibilite, "passe 1");
    let passe_deux = champ(reproductibilite, "passe 2");
    assert!(
        !passe_un.is_empty() && !passe_deux.is_empty(),
        "deux passes indépendantes doivent être consignées, sans valeur attendue imposée"
    );
    assert_eq!(
        passe_un, passe_deux,
        "les deux passes doivent produire le même résultat structuré : la reproductibilité \
         est une égalité entre mesures, pas une conformité à une valeur figée"
    );
    assert_sans_trace_encastree(&rapport, "le rapport de mesure");
}

/// RED 3 — aucun score, oracle, colonne d'attendu, décalage plat, ancre ni
/// special-casing ne peut se glisser dans le rapport.
#[test]
fn rapport_exclut_oracle_score_et_cas_particuliers() {
    let rapport = lire(RAPPORT);
    assert!(
        !rapport.trim().is_empty(),
        "W18-03 : AUCUN RAPPORT ({RAPPORT}) — le verrou anti-oracle n'a rien à inspecter ; \
         cause matérielle, compilation intacte"
    );
    assert_sans_motifs(&rapport, &motifs_interdits(), "le rapport de mesure");
}

/// Garde verte — la table immuable `1S+nI` et les outils W16/W17 restent
/// présents : le rapport s'appuie sur eux sans les modifier.
#[test]
fn table_1s_ni_et_outils_w16_w17_intacts() {
    let table = sans_commentaires(TABLE);
    for marqueur in [
        "struct Etape",
        "mnemonique",
        "const C_FENETRE_SANS_HANDLER",
        "somme(&ENTREE)",
    ] {
        assert!(
            table.contains(marqueur),
            "la table 1S+nI de tests/cpu_halt_irq.rs n'est plus intacte : « {marqueur} » absent"
        );
    }
    let harnais = source_harnais();
    assert!(
        !harnais.trim().is_empty(),
        "le harnais de mesure W16-02 ({HARNAIS}) doit rester présent"
    );
    for identifiant in [
        "InstructionObservation",
        "DivergenceSio",
        "premiere_divergence",
        "GBA_SIO_TRACE",
    ] {
        assert!(
            a_identifiant(&harnais, identifiant),
            "le harnais W16-02 doit conserver « {identifiant} »"
        );
    }
    let validateur = source_validateur();
    assert!(
        !validateur.trim().is_empty(),
        "le validateur W17-03 ({VALIDATEUR}) doit rester présent"
    );
    for identifiant in [
        "ErreurFormatTrace",
        "ProvenanceTrace",
        "valider_ligne",
        "GBA_SIO_TRACE",
    ] {
        assert!(
            a_identifiant(&validateur, identifiant),
            "le validateur W17-03 doit conserver « {identifiant} »"
        );
    }
}

/// Garde verte — ni ce contrat, ni les deux outils W16/W17 n'encastrent une
/// trace ni n'ouvrent un fichier du dépôt à l'exécution (ADR-003).
#[test]
fn contrats_sans_oracle_ni_encastrement() {
    let contrat = sans_commentaires(&lire("tests/w18_sio_report.rs"));
    assert_sans_motifs(&contrat, &motifs_interdits(), "le contrat W18-03");
    for (chemin, source) in [
        (HARNAIS, source_harnais()),
        (VALIDATEUR, source_validateur()),
    ] {
        assert!(!source.trim().is_empty(), "outil absent : {chemin}");
        assert_sans_encastrement(&source, chemin);
    }
}
