//! Contrat de cohérence documentaire de la vague W21 — périmètre `@qa-reviewer`.
//!
//! Ce fichier est le seul livrable de W21-06. Il verrouille, une fois les
//! documents intégrés, la cohérence structurelle des trois surfaces normatives
//! de la vague : le backlog W21 (W21-01), l'ADR-018 d'appariement par événements
//! matériels datés (W21-02) et le croisement de l'ADR-017 vers l'ADR-018
//! (W21-03).
//!
//! # État : contrats armés, journal RED de phase A conservé
//!
//! Sur la base `5fbb71f`, `docs/roadmap/backlog-vague-w21.md` et
//! `docs/architecture/adr/018-appariement-evenements-materiels.md` n'existaient
//! pas encore et l'ADR-017 ne croisait pas l'ADR-018. Les trois contrats
//! ci-dessous étaient alors `#[ignore = "WIP"]` et **RED par cause matérielle**
//! (journal `cargo test --test w21_doc_consistency -- --ignored --nocapture`
//! → code 101, compilation intacte, détail consigné plus bas). Après intégration
//! des trois documents, les `#[ignore]` ont été retirés en phase B : aucune
//! assertion n'est modifiée, supprimée ni reformulée. Le journal RED ci-dessous
//! reste la trace historique de la phase A.
//!
//! # Journal RED (base `5fbb71f`, documents W21 non intégrés)
//!
//! ```text
//! cargo test --test w21_doc_consistency -- --ignored --nocapture
//! running 3 tests
//! backlog_w21_dix_tickets_zero_cycles_et_no_go ... FAILED
//!   document W21 absent ou vide : docs/roadmap/backlog-vague-w21.md
//!   — cause matérielle : livraison documentaire non intégrée
//! adr017_croise_ladr018 ... FAILED
//!   ADR-017 : le croisement vers l'ADR-018 doit figurer dans « Croisements »
//! adr018_appariement_evenements_materiels_rejeu_qualification_et_porte ... FAILED
//!   document W21 absent ou vide :
//!   docs/architecture/adr/018-appariement-evenements-materiels.md
//!   — cause matérielle : livraison documentaire non intégrée
//! test result: FAILED. 0 passed; 3 failed; 0 ignored
//! code de sortie : 101 — compilation intacte.
//! ```
//!
//! # Source et périmètre
//!
//! Les trois documents sont lus à l'exécution, en lecture seule, avec échec
//! doux (chaîne vide) : aucun `include_str!`, qui casserait la compilation sur
//! un document encore absent et masquerait la cause matérielle. Aucun fichier
//! n'est écrit, aucune commande n'est lancée, aucune ROM n'est ouverte
//! (ADR-003), aucune assertion existante n'est touchée : ce fichier est nouveau.
//!
//! # Ce que le contrôle ne fait pas
//!
//! Contrôle structurel uniquement : aucun compteur de gate, aucune valeur de
//! verdict, aucun PC, score, ancre, décalage, gain ni lecture de ROM n'est
//! attendu ni recopié. Le verdict reste mesuré et consigné par l'orchestrateur
//! seul. GBATEK reste la source de vérité matérielle.

use std::fs;
use std::path::PathBuf;

const BACKLOG_W21: &str = "docs/roadmap/backlog-vague-w21.md";
const ADR_018: &str = "docs/architecture/adr/018-appariement-evenements-materiels.md";
const ADR_017: &str = "docs/architecture/adr/017-qualification-cause-materielle.md";

/// Racine du dépôt : la crate racine ne contient aucune logique d'émulation
/// (ADR-002) mais bien les cibles transverses inspectées ici.
fn racine() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Lecture sans panique : un document absent donne une chaîne vide, ce qui fait
/// échouer l'assertion concernée avec un diagnostic de cause matérielle, jamais
/// une erreur de compilation.
fn lire(relatif: &str) -> String {
    fs::read_to_string(racine().join(relatif)).unwrap_or_default()
}

/// Échoue explicitement sur un document absent ou vide, avant tout contrôle de
/// contenu : la cause matérielle est nommée, pas masquée par un motif manquant.
fn assert_document_present(document: &str, relatif: &str) {
    assert!(
        !document.trim().is_empty(),
        "document W21 absent ou vide : {relatif} — cause matérielle : livraison documentaire non intégrée"
    );
}

/// Normalise les espaces d'une prose Markdown repliée sur plusieurs lignes :
/// une recherche littérale donnerait un faux négatif sur une formulation
/// pourtant présente.
fn normalise(texte: &str) -> String {
    texte.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Tolère les deux typographies du rejeu (« ×2 » et « × 2 ») : la
/// normalisation des espaces ne supprime pas l'espace autour du signe.
fn sans_espace_multiplication(texte: &str) -> String {
    texte.replace("× ", "×").replace(" ×", "×")
}

/// Corps d'une rubrique Markdown `##`/`### titre`, jusqu'à la rubrique de
/// niveau identique ou supérieur suivante. Vide sans panique si elle manque.
fn section<'a>(document: &'a str, titre: &str) -> &'a str {
    let mut curseur = 0_usize;
    while curseur < document.len() {
        let reste = &document[curseur..];
        let Some(decalage) = reste.find("## ") else {
            return "";
        };
        let position = curseur + decalage;
        let debut_titre = position + 3;
        let fin_ligne = document[debut_titre..]
            .find('\n')
            .map(|delta| debut_titre + delta)
            .unwrap_or(document.len());
        let titre_ligne = document[debut_titre..fin_ligne]
            .trim()
            .trim_matches('#')
            .trim();
        let suivant = document[fin_ligne..]
            .find("\n## ")
            .map(|delta| fin_ligne + delta + 1)
            .unwrap_or(document.len());
        if titre_ligne.eq_ignore_ascii_case(titre) {
            return &document[debut_titre..suivant];
        }
        curseur = fin_ligne;
    }
    ""
}

/// Identifiants `W21-NN` cités dans le document, dédupliqués et triés. Un
/// identifiant à trois chiffres n'est pas compté comme un ticket de la vague.
fn tickets_w21(document: &str) -> Vec<String> {
    let octets = document.as_bytes();
    let motif = b"W21-";
    let mut ids: Vec<String> = Vec::new();
    for position in 0..octets.len().saturating_sub(motif.len()) {
        if &octets[position..position + motif.len()] != motif {
            continue;
        }
        let debut = position + motif.len();
        let Some(deux) = octets.get(debut..debut + 2) else {
            continue;
        };
        if !deux.iter().all(u8::is_ascii_digit)
            || octets.get(debut + 2).is_some_and(u8::is_ascii_digit)
        {
            continue;
        }
        let id = format!("W21-{}", &document[debut..debut + 2]);
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids.sort();
    ids
}

/// W21-01 — le backlog est normatif : dix tickets numérotés, un et un seul
/// écrivain par fichier, **zéro ticket de cycles** et NO-GO maintenu.
#[test]
fn backlog_w21_dix_tickets_zero_cycles_et_no_go() {
    let backlog = lire(BACKLOG_W21);
    assert_document_present(&backlog, BACKLOG_W21);

    let ids = tickets_w21(&backlog);
    let attendus = [
        "W21-01", "W21-02", "W21-03", "W21-04", "W21-05", "W21-06", "W21-07", "W21-08", "W21-09",
        "W21-10",
    ];
    let constates: Vec<&str> = ids.iter().map(String::as_str).collect();
    assert_eq!(
        constates, attendus,
        "le backlog W21 doit citer exactement les dix tickets W21-01…W21-10, sans numéro manquant ni surnuméraire"
    );

    let prose = normalise(&backlog);
    assert!(
        prose.contains("zéro ticket de cycles"),
        "le backlog W21 doit énoncer l'invariant « zéro ticket de cycles dans W21 »"
    );
    assert!(
        prose.contains("NO-GO"),
        "le backlog W21 doit consigner le NO-GO maintenu tant que les preuves et la porte humaine manquent"
    );
}

/// W21-02 — l'ADR-018 codifie l'appariement L3 par événements matériels datés
/// identiques des deux côtés : rubriques normatives, rejeu ×2, qualification
/// régie par l'ADR-017 et porte humaine dédiée. Aucune cause n'est annoncée.
#[test]
fn adr018_appariement_evenements_materiels_rejeu_qualification_et_porte() {
    let adr = lire(ADR_018);
    assert_document_present(&adr, ADR_018);

    for titre in ["Contexte", "Décision", "Conséquences", "Croisements"] {
        assert!(
            !section(&adr, titre).trim().is_empty(),
            "ADR-018 : rubrique normative absente : « {titre} »"
        );
    }

    let croisements = section(&adr, "Croisements");
    assert!(
        croisements.contains("./017-qualification-cause-materielle.md")
            && croisements.contains("ADR-017"),
        "ADR-018 : la qualification d'une cause doit être régie par l'ADR-017 dans « Croisements »"
    );

    let prose = sans_espace_multiplication(&normalise(&adr));
    for marqueur in [
        "événement matériel daté",
        "identité d'événement",
        "appariement par identité d'événement",
        "temps relatif reconstruit",
        "rejeu ×2",
        "mesure invalide",
        "rubrique GBATEK précise",
        "source épinglée",
        "chemin exécuté",
        "reproductible",
    ] {
        assert!(
            prose.contains(&sans_espace_multiplication(marqueur)),
            "ADR-018 : marqueur d'appariement par événements matériels datés absent : « {marqueur} »"
        );
    }

    assert!(
        prose.contains("qualification") && prose.contains("ADR-017"),
        "ADR-018 : la qualification d'une cause doit rester régie par l'ADR-017"
    );
    assert!(
        prose.contains("NO-GO"),
        "ADR-018 : la mesure L3 ne lève pas le NO-GO tant que les preuves manquent"
    );
    assert!(
        prose.contains("porte humaine dédiée"),
        "ADR-018 : la porte humaine dédiée, distincte des portes de fusion, est requise"
    );
}

/// W21-03 — l'ADR-017 doit croiser l'ADR-018 sans déplacer sa décision, ses
/// critères ni le NO-GO : le croisement est vérifié dans « Croisements » et la
/// portée de la mesure L3 dans « Conséquences ».
#[test]
fn adr017_croise_ladr018() {
    let adr = lire(ADR_017);
    assert_document_present(&adr, ADR_017);

    let croisements = section(&adr, "Croisements");
    assert!(
        !croisements.trim().is_empty(),
        "ADR-017 : la rubrique « Croisements » est absente"
    );
    assert!(
        croisements.contains("./018-appariement-evenements-materiels.md"),
        "ADR-017 : le croisement vers l'ADR-018 doit figurer dans « Croisements »"
    );
    assert!(
        croisements.contains("ADR-018"),
        "ADR-017 : le croisement doit nommer l'ADR-018 comme appariement par événements"
    );

    let consequences = section(&adr, "Conséquences");
    assert!(
        !consequences.trim().is_empty(),
        "ADR-017 : la rubrique « Conséquences » est absente"
    );
    assert!(
        consequences.contains("ADR-018"),
        "ADR-017 : « Conséquences » doit indiquer que la mesure L3 relève de l'ADR-018"
    );
}
