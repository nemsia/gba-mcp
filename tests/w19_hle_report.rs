//! Contrats TDD W19-01 — rapport d'investigation du BIOS HLE (`swi 0x20000`).
//!
//! Périmètre `@qa-reviewer` : ce fichier est le **seul** livrable. Aucune
//! source de `crates/*`, aucun autre test, aucun document, script, manifeste,
//! banc ni LEDGER n'est touché. Aucune ROM n'est lue à l'exécution (ADR-003) :
//! les contrats inspectent uniquement un document texte et leur propre source.
//!
//! # Pourquoi un rapport d'investigation
//!
//! La mesure différentielle a relevé une première divergence au rang 14 : le
//! `swi` à `0x03000264` (immédiat `0x20000`, SWI 0x02 = `Halt` d'après GBATEK)
//! coûte davantage côté émulateur que côté mGBA. Cette observation est classée
//! `unclassified` : elle signale une différence structurelle entre le BIOS HLE
//! de `gba-cpu` et le BIOS interprété de référence, pas une cause matérielle
//! localisée. Aucun ticket de cycles n'est ouvert ni autorisé ici : la cause
//! GBATEK et le contrat RED qui la porterait font encore défaut (ADR-015).
//!
//! Le rapport doit donc consigner, sans résultat de verdict, sans score, sans
//! ancre de cycles et sans colonne d'oracle :
//!
//! 1. la qualification de la divergence (rang, adresse et immédiat du `swi`,
//!    coût des deux côtés, classification `unclassified`) ;
//! 2. la rubrique GBATEK explicitant la différence entre l'HLE (`Halt`) et le
//!    BIOS interprété, et la conclusion « aucune cause matérielle localisée »
//!    aussi longtemps que la preuve n'existe pas ;
//! 3. l'absence de tout marqueur de score, de décalage plat, d'ancre, de
//!    special-casing et de lecture du dossier des ROMs à l'exécution.
//!
//! # Interface attendue (documentaire — le rapport est hors de ce commit)
//!
//! ```text
//! // tests/w19_hle_report/report.txt — produit par l'investigation, jamais encastré.
//! Statut : investigation consignée
//!
//! ## Divergence
//! - rang : <indice de la première divergence>
//! - swi.adresse : 0x03000264
//! - swi.immediat : 0x20000
//! - cout.emulateur : <coût observé côté émulateur>
//! - cout.mgba : <coût observé côté mGBA>
//! - classification : unclassified
//!
//! ## Source GBATEK
//! - rubrique : <entrée GBATEK citée>
//! - explication : <HLE (Halt) contre BIOS interprété>
//!
//! ## Conclusion
//! - etat : aucune cause matérielle localisée
//! - condition : tant que la preuve n'existe pas
//! - ticket : aucun ticket de cycles
//! ```
//!
//! Aucune valeur numérique de coût n'est imposée par ces contrats : seules la
//! présence des deux grandeurs et leur nature mesurée sont exigées. Les trois
//! contrats sont armés et verts depuis la livraison du rapport : aucun
//! `#[ignore]` ne subsiste dans ce fichier. Leur état initial est consigné
//! ci-dessous à titre historique seulement.
//!
//! # Journal RED historique (phase A — non rejoué ici)
//!
//! En phase A, avant la livraison du rapport, `cargo test --test w19_hle_report
//! -- --ignored --nocapture` avait donné un code 101 : deux échecs sur
//! l'absence de `tests/w19_hle_report/report.txt` (cause matérielle), garde
//! verte intacte, compilation inchangée. Ce journal est une trace datée de la
//! phase A, non rejoué ici. Le verdict des suites de référence n'est ni relancé
//! ni recopié : il appartient à l'orchestrateur seul.

const RAPPORT: &str = "tests/w19_hle_report/report.txt";
const CONTRAT: &str = "tests/w19_hle_report.rs";

/// Lecture sans panique : un fichier absent donne une chaîne vide, ce qui fait
/// échouer l'assertion concernée avec un diagnostic explicite (cause matérielle,
/// jamais une erreur de compilation).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Corps d'une rubrique `## titre`, jusqu'à la rubrique suivante. Retourne une
/// chaîne vide si la rubrique est absente, sans panique ni horloge système.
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
/// cause explicite, jamais sur une indexation.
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

/// Un coût n'est recevable que s'il porte une mesure (au moins un chiffre) :
/// une mention « inconnu » ne satisfait pas l'exigence de coût consigné.
fn coute_mesure(valeur: &str) -> bool {
    valeur.bytes().any(|octet| octet.is_ascii_digit())
}

/// Assemble un motif interdit à partir de deux fragments : le motif complet
/// n'existe jamais dans le texte source, seulement en mémoire à l'exécution.
fn assembler(prefixe: &str, suffixe: &str) -> String {
    let mut motif = String::with_capacity(prefixe.len() + suffixe.len());
    motif.push_str(prefixe);
    motif.push_str(suffixe);
    motif
}

/// Marqueurs proscrits dans le rapport comme dans ce contrat : colonne
/// d'oracle, décalage plat, ajout de cycles, ancres de score ou de coût,
/// spécialisation de suite/PC/touche et lecture du dossier des ROMs.
fn motifs_interdits() -> Vec<String> {
    [
        assembler("expect", "ed"),
        assembler("+", "22"),
        assembler("OFFSET", "_PLAT"),
        assembler("suite", ".gba"),
        assembler("KEY_", "A"),
        assembler("0x0800", "298A"),
        assembler("602", "8"),
        assembler("699", "8"),
        assembler("131", "206"),
        assembler("TOTA", "L"),
        assembler("PC fin", "al"),
        assembler("rom", "s/"),
    ]
    .to_vec()
}

/// Motifs d'encastrement d'un document à la compilation, assemblés à
/// l'exécution pour que l'auto-vérification puisse s'appliquer à sa source.
fn motifs_encastrement() -> [String; 2] {
    [
        assembler("include_", "str!"),
        assembler("include_", "bytes!"),
    ]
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

/// RED 1 — le rapport doit qualifier la divergence du rang 14 sous forme de
/// champs nommés : adresse et immédiat du `swi`, coût des deux côtés et
/// classification `unclassified`. Aucune valeur de coût n'est figée ici.
#[test]
fn rapport_hle_qualifie_la_divergence_du_rang_14_sans_oracle() {
    let rapport = lire(RAPPORT);
    assert!(
        !rapport.trim().is_empty(),
        "W19-01 : AUCUN RAPPORT ({RAPPORT}) — il doit qualifier la divergence du rang 14 \
         (adresse et immédiat du swi, coût émulateur et mGBA, classification) ; échec sur \
         cause matérielle : document absent, compilation intacte, aucune API inexistante appelée"
    );

    let divergence = corps_rubrique(&rapport, "Divergence");
    assert!(
        !divergence.trim().is_empty(),
        "le rapport doit comporter la rubrique « Divergence »"
    );
    assert!(
        champ(divergence, "rang").contains("14"),
        "la divergence documentée doit être celle du rang 14, pas un écart agrégé"
    );
    assert!(
        champ(divergence, "swi.adresse")
            .to_ascii_lowercase()
            .contains("0x03000264"),
        "l'adresse du swi doit être consignée telle que mesurée (0x03000264)"
    );
    assert!(
        champ(divergence, "swi.immediat")
            .to_ascii_lowercase()
            .contains("0x20000"),
        "l'immédiat du swi doit être consigné (0x20000 = Halt, SWI 0x02)"
    );
    for cle in ["cout.emulateur", "cout.mgba"] {
        assert!(
            coute_mesure(champ(divergence, cle)),
            "la divergence doit porter le coût « {cle} » sous forme mesurée ; \
             aucun score ni valeur attendue ne remplace cette grandeur"
        );
    }
    assert!(
        champ(divergence, "classification")
            .to_ascii_lowercase()
            .contains("unclassified"),
        "la divergence reste classée unclassified : aucune cause matérielle n'est revendiquée"
    );
}

/// RED 2 — l'investigation n'est recevable que si elle cite GBATEK en
/// explicitant l'écart entre le BIOS HLE (`Halt`) et le BIOS interprété, et si
/// elle conclut à l'absence de cause matérielle localisée tant que la preuve
/// n'existe pas, sans ouvrir de ticket de cycles.
#[test]
fn rapport_hle_cite_gbatek_et_conclut_sans_cause_materielle() {
    let rapport = lire(RAPPORT);
    assert!(
        !rapport.trim().is_empty(),
        "W19-01 : AUCUN RAPPORT ({RAPPORT}) — la source GBATEK et la conclusion \
         d'absence de cause ne peuvent pas être vérifiées ; échec sur cause matérielle, \
         compilation intacte"
    );

    let gbatek = corps_rubrique(&rapport, "Source GBATEK");
    assert!(
        !gbatek.trim().is_empty(),
        "le rapport doit comporter une rubrique « Source GBATEK »"
    );
    assert!(
        !champ(gbatek, "rubrique").is_empty(),
        "la rubrique GBATEK doit nommer l'entrée de spécification invoquée"
    );
    let bas = gbatek.to_ascii_lowercase();
    assert!(
        bas.contains("gbatek") && bas.contains("hle") && bas.contains("halt"),
        "la source doit expliciter l'HLE et son entrée `Halt` (SWI 0x02) d'après GBATEK"
    );
    assert!(
        bas.contains("bios") && bas.contains("interpr"),
        "la source doit expliciter la différence avec le BIOS interprété de référence"
    );

    let conclusion = corps_rubrique(&rapport, "Conclusion").to_ascii_lowercase();
    assert!(
        !conclusion.trim().is_empty(),
        "le rapport doit comporter une rubrique « Conclusion »"
    );
    assert!(
        conclusion.contains("aucune cause matérielle localisée"),
        "la conclusion doit constater l'absence de cause matérielle localisée, \
         sans inventer de correctif ni de cycle"
    );
    assert!(
        conclusion.contains("tant que") && conclusion.contains("preuve"),
        "la conclusion doit rester conditionnelle : aucune cause tant que la preuve n'existe pas"
    );
    assert!(
        conclusion.contains("aucun ticket"),
        "la conclusion doit consigner l'absence de ticket de cycles ouvert"
    );
}

/// Garde verte — ni ce contrat, ni le rapport une fois livré, ne recopient un
/// résultat de verdict, une ancre, un décalage plat, un special-casing ou un
/// chemin du dossier des ROMs. Les motifs sont assemblés à l'exécution.
#[test]
fn contrat_sans_verdict_score_ni_lecture_de_rom() {
    let contrat = lire(CONTRAT);
    assert!(
        !contrat.trim().is_empty(),
        "contrat illisible : autovérification impossible"
    );
    let motifs = motifs_interdits();
    assert_sans_motifs(&contrat, &motifs, "le contrat W19-01");
    for encastrement in motifs_encastrement() {
        assert!(
            !contrat.contains(encastrement.as_str()),
            "le contrat W19-01 ne doit pas encastrer de document à la compilation"
        );
    }

    let rapport = lire(RAPPORT);
    if !rapport.trim().is_empty() {
        assert_sans_motifs(&rapport, &motifs, "le rapport d'investigation");
        for encastrement in motifs_encastrement() {
            assert!(
                !rapport.contains(encastrement.as_str()),
                "le rapport d'investigation ne doit pas encastrer de mesure à la compilation"
            );
        }
    }
}
