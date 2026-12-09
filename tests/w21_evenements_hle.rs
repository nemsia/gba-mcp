//! Contrats TDD W21-04 — contrat RED d'événements matériels appariés (HLE).
//!
//! Périmètre `@qa-reviewer` : ce fichier et le répertoire de son rapport sont
//! les seuls livrables. Le rapport `tests/w21_evenements_hle/report.txt` est
//! volontairement absent de ce commit : les trois contrats ci-dessous doivent
//! échouer sur cette cause matérielle, jamais sur une erreur de compilation,
//! une API inexistante ou un document encastré. Aucune assertion existante
//! n'est modifiée, aucun autre fichier n'est touché.
//!
//! # Pourquoi un contrat d'événements appariés
//!
//! L'ADR-015 subordonne tout ticket de cycles à quatre preuves cumulatives.
//! W20-04 a fixé la forme du contrat RED portant une cause localisée ; W21-04
//! porte sur les événements matériels mis en correspondance entre le côté
//! émulateur et le côté référence : chaque événement doit être consigné des
//! deux côtés avec une frontière partagée, sans invention de valeur. Ce
//! fichier n'invente aucun événement, aucune valeur de cycles, de PC ni de
//! verdict : il fixe la forme que prendra la preuve lorsqu'une investigation
//! consignera réellement ces événements, et il reste rouge jusque-là.
//!
//! # Interface attendue (documentaire — le rapport est hors de ce commit)
//!
//! ```text
//! // tests/w21_evenements_hle/report.txt — produit par l'investigation.
//! Statut : <qualification des événements appariés>
//!
//! ## Evenements
//! - evenement : <événement matériel observé>
//! - cote.emulateur : <grandeur mesurée côté émulateur>
//! - cote.reference : <grandeur mesurée côté référence>
//! - frontiere.partagee : <frontière commune aux deux côtés>
//!
//! ## Reproductibilite
//! - rejeu.1 : <résultat structuré de la première mesure>
//! - rejeu.2 : <résultat structuré du second rejeu, identique au premier>
//!
//! ## Contrat
//! - contrat.red : tests/w21_evenements_hle.rs::<nom du contrat RED portant les événements>
//! - etat : WIP
//! ```
//!
//! Aucune valeur de cycles, de PC, de score ni de verdict n'est imposée ni
//! recopiée : les deux côtés portent une mesure sans valeur attendue figée,
//! les deux rejeux sont comparés l'un à l'autre, jamais à une constante.
//! Le verdict des suites de référence n'est ni relancé ni lu ici ; GBATEK
//! reste la source de vérité matérielle.
//!
//! # Journal RED attendu
//!
//! `cargo test --test w21_evenements_hle -- --ignored --nocapture` : code 101,
//! trois échecs sur l'absence de `tests/w21_evenements_hle/report.txt` (cause
//! matérielle), compilation intacte. La garde anti-oracle n'est pas ignorée
//! et reste verte sous `gate.sh`.

const RAPPORT: &str = "tests/w21_evenements_hle/report.txt";
const CONTRAT: &str = "tests/w21_evenements_hle.rs";
const NOM_CONTRAT_RED: &str = "evenements_materiels_apparies_sans_invention";

/// Lecture sans panique : un fichier absent donne une chaîne vide, ce qui fait
/// échouer l'assertion concernée avec un diagnostic explicite (cause matérielle,
/// jamais une erreur de compilation).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : la garde
/// d'auto-vérification ne teste que le code réel, pas sa documentation.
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

/// Un côté n'est recevable que s'il porte une mesure (au moins un chiffre) :
/// une mention « inconnu » ne satisfait pas l'exigence d'appariement, chaque
/// côté devant consigner une grandeur observée et non une valeur inventée.
fn porte_mesure(valeur: &str) -> bool {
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
/// d'oracle, ancre de score, décalage plat, ajout de cycles, calage empirique,
/// spécialisation de suite/PC/touche et chemin du dossier des ROMs. Aucune
/// valeur de cycles, de PC ni de verdict n'est écrite en dur ici.
fn motifs_interdits() -> Vec<String> {
    [
        assembler("expect", "ed"),
        assembler("ora", "cle:"),
        assembler("ancre", ":score"),
        assembler("+", "22"),
        assembler("OFFSET", "_PLAT"),
        assembler("calibr", "er"),
        assembler("suite", ".gba"),
        assembler("KEY_", "A"),
        assembler("PC fin", "al"),
        assembler("TOTA", "L"),
        assembler("rom", "s/"),
    ]
    .to_vec()
}

/// Motifs d'encastrement d'un document à la compilation, assemblés à
/// l'exécution pour que l'auto-vérification s'applique à leur propre source.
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

/// RED 1 — chaque événement doit être apparié : nommé, portant une grandeur
/// mesurée des deux côtés et une frontière partagée, sans valeur imposée.
#[test]
#[ignore = "WIP"]
fn evenements_materiels_apparies_sans_invention() {
    let rapport = lire(RAPPORT);
    assert!(
        !rapport.trim().is_empty(),
        "W21-04 : AUCUN RAPPORT ({RAPPORT}) — il doit apparier les événements matériels \
         (événement, côté émulateur, côté référence, frontière partagée) ; \
         échec sur cause matérielle : document absent, compilation intacte, aucune \
         API inexistante appelée"
    );

    let evenements = corps_rubrique(&rapport, "Evenements");
    assert!(
        !evenements.trim().is_empty(),
        "le rapport doit comporter la rubrique « Evenements »"
    );
    for cle in [
        "evenement",
        "cote.emulateur",
        "cote.reference",
        "frontiere.partagee",
    ] {
        assert!(
            !champ(evenements, cle).is_empty(),
            "l'appariement doit nommer « {cle} » ; aucun score ni verdict ne remplace cette grandeur"
        );
    }
    for cle in ["cote.emulateur", "cote.reference"] {
        assert!(
            porte_mesure(champ(evenements, cle)),
            "le côté « {cle} » doit porter une mesure observée, jamais une valeur \
             inventée ni une mention d'absence de mesure"
        );
    }
}

/// RED 2 — la mesure n'est recevable que si deux rejeux indépendants donnent
/// exactement le même résultat structuré, sans valeur attendue figée.
#[test]
#[ignore = "WIP"]
fn reproductibilite_deux_rejeux_sans_valeur_attendue() {
    let rapport = lire(RAPPORT);
    assert!(
        !rapport.trim().is_empty(),
        "W21-04 : AUCUN RAPPORT ({RAPPORT}) — la reproductibilité ne peut pas être \
         vérifiée ; échec sur cause matérielle, compilation intacte"
    );

    let reproductibilite = corps_rubrique(&rapport, "Reproductibilite");
    assert!(
        !reproductibilite.trim().is_empty(),
        "le rapport doit comporter la rubrique « Reproductibilite »"
    );
    let premier = champ(reproductibilite, "rejeu.1");
    let second = champ(reproductibilite, "rejeu.2");
    assert!(
        !premier.is_empty() && !second.is_empty(),
        "deux rejeux indépendants doivent être consignés, sans valeur attendue imposée"
    );
    assert_eq!(
        premier, second,
        "les deux rejeux doivent produire le même résultat structuré : la \
         reproductibilité est une égalité entre mesures, pas une conformité à une valeur figée"
    );
}

/// RED 3 — le rapport doit nommer le contrat RED qui porte ces événements et
/// consigner son état avant armement, sans annoncer de gain ni de correctif.
#[test]
#[ignore = "WIP"]
fn contrat_red_porte_la_cause_avant_armement() {
    let rapport = lire(RAPPORT);
    assert!(
        !rapport.trim().is_empty(),
        "W21-04 : AUCUN RAPPORT ({RAPPORT}) — le nom du contrat RED portant les \
         événements ne peut pas être vérifié ; échec sur cause matérielle, compilation intacte"
    );

    let contrat = corps_rubrique(&rapport, "Contrat");
    assert!(
        !contrat.trim().is_empty(),
        "le rapport doit comporter la rubrique « Contrat »"
    );
    assert!(
        champ(contrat, "contrat.red").contains(NOM_CONTRAT_RED),
        "le rapport doit nommer le contrat RED qui porte les événements : {NOM_CONTRAT_RED}"
    );
    assert_eq!(
        champ(contrat, "etat").to_ascii_lowercase(),
        "wip",
        "l'état du contrat doit rester WIP avant armement ; aucun ticket de cycles \
         n'est ouvert par ce contrat"
    );

    let source = lire(CONTRAT);
    assert!(
        source.contains(&format!("fn {NOM_CONTRAT_RED}()")),
        "le contrat RED nommé par le rapport doit exister dans {CONTRAT}"
    );
}

/// Garde verte — ni ce contrat, ni le rapport une fois livré, ne recopient un
/// marqueur d'oracle, une ancre de score, un décalage plat, un ajout de cycles,
/// un special-casing ou un chemin du dossier des ROMs. Les motifs sont
/// assemblés à l'exécution.
#[test]
fn contrat_sans_oracle_score_offset_ni_lecture_de_rom() {
    let source = sans_commentaires(&lire(CONTRAT));
    assert!(
        !source.trim().is_empty(),
        "contrat illisible : autovérification impossible"
    );
    let motifs = motifs_interdits();
    assert_sans_motifs(&source, &motifs, "le contrat W21-04");
    for encastrement in motifs_encastrement() {
        assert!(
            !source.contains(encastrement.as_str()),
            "le contrat W21-04 ne doit pas encastrer de document à la compilation"
        );
    }

    let rapport = lire(RAPPORT);
    if !rapport.trim().is_empty() {
        assert_sans_motifs(&rapport, &motifs, "le rapport W21-04");
        for encastrement in motifs_encastrement() {
            assert!(
                !rapport.contains(encastrement.as_str()),
                "le rapport W21-04 ne doit pas encastrer de mesure à la compilation"
            );
        }
    }
}
