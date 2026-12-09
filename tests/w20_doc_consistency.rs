//! Contrat de cohérence documentaire de la vague W20 — périmètre `@qa-reviewer`.
//!
//! Ce fichier est le seul livrable de W20-06. Il verrouille, une fois les
//! documents intégrés, la cohérence structurelle des trois surfaces normatives
//! de la vague : le backlog W20 (W20-01), l'ADR-017 de qualification d'une
//! cause matérielle sourcée (W20-02) et le croisement de l'ADR-016 vers
//! l'ADR-017 (W20-03).
//!
//! # État : contrats armés, journal RED de phase A conservé
//!
//! Sur la base `8592557`, les deux documents W20 n'existaient pas et l'ADR-016
//! ne croisait pas encore l'ADR-017. Les trois contrats étaient alors
//! `#[ignore = "WIP"]` et **RED par cause matérielle** : journal historique
//! `cargo test --test w20_doc_consistency -- --ignored --nocapture` → code 101,
//! compilation intacte. La PR A a intégré le backlog W20, l'ADR-017 et le
//! croisement ADR-016 → ADR-017 sur `main = c1e97b9` : les trois `#[ignore]`
//! sont retirés et les contrats sont désormais verts. Le journal RED ci-dessus
//! reste la trace de la phase A. Les documents sont lus à l'exécution, en
//! lecture seule, avec un échec doux (chaîne vide) : un `include_str!` sur un
//! document absent casserait la compilation au lieu de produire un diagnostic
//! de cause matérielle.
//!
//! # Ce que le contrôle ne fait pas
//!
//! Contrôle structurel uniquement : aucun compteur de gate, aucune valeur de
//! verdict, aucun PC, score, ancre, offset, gain ni décalage n'est attendu ni
//! recopié. Aucune ROM n'est ouverte à l'exécution (ADR-003), aucune commande
//! n'est lancée, aucun document n'est écrit. Le verdict reste mesuré et
//! consigné par l'orchestrateur seul. Aucune assertion existante n'est
//! modifiée : ce fichier est nouveau.

use std::fs;
use std::path::PathBuf;

const BACKLOG_W20: &str = "docs/roadmap/backlog-vague-w20.md";
const ADR_017: &str = "docs/architecture/adr/017-qualification-cause-materielle.md";
const ADR_016: &str = "docs/architecture/adr/016-modele-bios-hle.md";

/// Racine du dépôt : la crate racine ne contient aucune logique d'émulation
/// (ADR-002) mais bien les cibles transverses inspectées ici.
fn racine() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Lecture sans panique : un document absent donne une chaîne vide, ce qui
/// fait échouer l'assertion concernée avec un diagnostic de cause matérielle,
/// jamais une erreur de compilation.
fn lire(relatif: &str) -> String {
    fs::read_to_string(racine().join(relatif)).unwrap_or_default()
}

/// Échoue explicitement sur un document absent ou vide, avant tout contrôle
/// de contenu : la cause matérielle est nommée, pas masquée par un motif manquant.
fn assert_document_present(document: &str, relatif: &str) {
    assert!(
        !document.trim().is_empty(),
        "document W20 absent ou vide : {relatif} — cause matérielle : livraison documentaire non intégrée"
    );
}

/// Normalise les espaces d'une prose Markdown repliée sur plusieurs lignes :
/// une recherche littérale donnerait un faux négatif sur une consignation
/// pourtant présente.
fn normalise(texte: &str) -> String {
    texte.split_whitespace().collect::<Vec<_>>().join(" ")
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

/// Identifiants `W20-NN` cités dans le document, dédupliqués et triés. Un
/// identifiant à trois chiffres n'est pas compté comme un ticket de la vague.
fn tickets_w20(document: &str) -> Vec<String> {
    let octets = document.as_bytes();
    let motif = b"W20-";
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
        let id = format!("W20-{}", &document[debut..debut + 2]);
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids.sort();
    ids
}

/// W20-01 — le backlog est normatif : dix tickets numérotés, un et un seul
/// écrivain par fichier, **zéro ticket de cycles** et NO-GO maintenu.
#[test]
fn backlog_w20_dix_tickets_zero_cycles_et_no_go() {
    let backlog = lire(BACKLOG_W20);
    assert_document_present(&backlog, BACKLOG_W20);

    let ids = tickets_w20(&backlog);
    let attendus = [
        "W20-01", "W20-02", "W20-03", "W20-04", "W20-05", "W20-06", "W20-07", "W20-08", "W20-09",
        "W20-10",
    ];
    let constates: Vec<&str> = ids.iter().map(String::as_str).collect();
    assert_eq!(
        constates, attendus,
        "le backlog W20 doit citer exactement les dix tickets W20-01…W20-10, sans numéro manquant ni surnuméraire"
    );

    let prose = normalise(&backlog);
    assert!(
        prose.contains("zéro ticket de cycles"),
        "le backlog W20 doit énoncer l'invariant « zéro ticket de cycles dans W20 »"
    );
    assert!(
        prose.contains("NO-GO"),
        "le backlog W20 doit consigner le NO-GO maintenu tant que les preuves et la porte humaine manquent"
    );
}

/// W20-02 — l'ADR-017 codifie comment qualifier une cause matérielle sourcée :
/// critères cumulatifs, contrat QA RED et porte humaine dédiée, sans annoncer
/// de cause ni ouvrir de ticket de cycles.
#[test]
fn adr017_criteres_cause_sourcee_contrat_red_et_porte_humaine() {
    let adr = lire(ADR_017);
    assert_document_present(&adr, ADR_017);
    let prose = normalise(&adr);

    for marqueur in [
        "rubrique GBATEK précise",
        "source épinglée",
        "chemin exécuté",
        "appariement instruction par instruction",
        "reproductible",
    ] {
        assert!(
            prose.contains(marqueur),
            "ADR-017 : critère de cause sourcée absent : « {marqueur} »"
        );
    }

    for marqueur in [
        "contrat QA RED",
        "#[ignore = \"WIP\"]",
        "--ignored --nocapture",
        "journal",
    ] {
        assert!(
            adr.contains(marqueur),
            "ADR-017 : le contrat RED et son journal doivent être exigés : « {marqueur} » absent"
        );
    }

    assert!(
        prose.contains("porte humaine dédiée"),
        "ADR-017 : une porte humaine dédiée, distincte des portes de fusion, est requise"
    );
    assert!(
        prose.contains("avant tout ticket") || prose.contains("avant tout code"),
        "ADR-017 : la porte humaine doit précéder tout ticket et tout code"
    );
}

/// W20-03 — l'ADR-016 doit croiser l'ADR-017 sans déplacer sa décision, son
/// statut ni le NO-GO : le croisement est vérifié dans la rubrique « Croisements ».
#[test]
fn adr016_croise_ladr017() {
    let adr = lire(ADR_016);
    assert_document_present(&adr, ADR_016);

    let croisements = section(&adr, "Croisements");
    assert!(
        !croisements.trim().is_empty(),
        "ADR-016 : la rubrique « Croisements » est absente"
    );
    assert!(
        croisements.contains("./017-qualification-cause-materielle.md"),
        "ADR-016 : le croisement vers l'ADR-017 doit figurer dans « Croisements »"
    );
    assert!(
        croisements.contains("ADR-017"),
        "ADR-016 : le croisement doit nommer l'ADR-017 comme qualification de la cause"
    );
}
