//! Contrat TDD W34-B — durcissement de la politique de chemin du chargeur ROM
//! hôte (`crates/gba-app/src/main.rs`, audit PR #204 point 🟡).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier nouveau, sur la branche
//! `test/w34-app-suite-contracts` (base `origin/main` = `6370eaf`). Aucun test
//! existant, aucune assertion, aucun `#[ignore]` existant, aucun crate,
//! manifeste, script, document ni ROM n'est touché. Aucune valeur de verdict,
//! aucune ancre de score et aucune ROM ne sont employées.
//!
//! # Fait constaté
//!
//! `ChargeurRomHote::lire_rom` refuse aujourd'hui un chemin vide de façon
//! **indirecte**, par l'échec de `canonicalize("")`, dont le diagnostic parle
//! d'un chemin inaccessible. Il vérifie `metadata.len()` avant `fs::read(&resolu)`
//! (fenêtre TOCTOU entre la borne et la lecture) : un fichier qui grandit entre
//! les deux appels est lu sans borne.
//!
//! # Contrat livré
//!
//! 1. refus **explicite** du chemin vide (`chemin.is_empty()`) avant toute
//!    résolution de chemin, avec un refus typé (`refuser(...)` / `Err(...)`) ;
//! 2. lecture **bornée** par la taille maximale déclarée : `File::open` puis
//!    `.take(self.max_octets)` et `read_to_end`, sans `fs::read` non borné ;
//! 3. propagation d'erreur, sans repli silencieux (`unwrap_or*`, `default`,
//!    etc.) qui masquerait une ouverture ou une lecture échouée ;
//! 4. toutes les autres règles de validation inchangées (racines canoniques,
//!    fichier régulier, extension déclarée, borne de taille).
//!
//! `ChargeurRomHote` est privé au binaire `gba-mcp-server` : il n'est pas
//! importable depuis une suite d'intégration de la crate racine. Le contrat
//! inspecte donc le texte source de `main.rs`, commentaires retirés, comme le
//! fait `tests/mcp_load_rom.rs`. Il reste `#[ignore = "WIP"]` jusqu'à la
//! livraison par `@dev-media` : seul cet attribut sera retiré, sans modifier
//! la moindre vérification.

use std::fs;
use std::path::Path;

/// Source inspectée : les commentaires ne satisfont pas le contrat.
const SERVEUR: &str = "crates/gba-app/src/main.rs";

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide : le contrat
/// échoue par assertion, jamais par une erreur de compilation.
fn lire(relatif: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif)).unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : une
/// documentation qui cite un marqueur ne satisfait pas le contrat à sa place.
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

/// Corps délimité par les accolades de `lire_rom`. Une définition absente donne
/// une chaîne vide : le contrat échoue par assertion, sans indexation non bornée.
fn corps<'a>(source: &'a str, entete: &str) -> &'a str {
    let Some(debut) = source.find(entete) else {
        return "";
    };
    let Some(relative_ouvrante) = source[debut..].find('{') else {
        return "";
    };
    let debut_corps = debut + relative_ouvrante + 1;
    let mut profondeur = 1_usize;
    for (decalage, caractere) in source[debut_corps..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return &source[debut_corps..debut_corps + decalage];
                }
            }
            _ => {}
        }
    }
    &source[debut_corps..]
}

/// Accumule les manquements pour que le RED expose tous les symptômes à la fois.
fn exige(messages: &mut Vec<String>, condition: bool, message: &str) {
    if !condition {
        messages.push(message.to_string());
    }
}

/// W34-B : refus explicite du chemin vide et lecture ROM bornée.
#[test]
#[ignore = "WIP"]
fn w34_b_chemin_vide_refuse_et_lecture_rom_bornee() {
    let code = sans_commentaires(&lire(SERVEUR));
    let lecture = corps(&code, "fn lire_rom(&self, chemin: &str)");
    let mut messages = Vec::new();

    exige(
        &mut messages,
        !lecture.is_empty(),
        "W34-B : `fn lire_rom(&self, chemin: &str)` introuvable dans main.rs",
    );

    // 1. Refus explicite du chemin vide, avant la première résolution.
    let vide = lecture.find("chemin.is_empty()");
    let canonicalise = lecture.find("canonicalize(");
    exige(
        &mut messages,
        vide.is_some(),
        "W34-B : le chemin vide doit être refusé explicitement (`chemin.is_empty()`), \
         et non par l'échec indirect de `canonicalize(\"\")`",
    );
    exige(
        &mut messages,
        canonicalise.is_some(),
        "W34-B : la résolution canonique des racines doit rester en place",
    );
    let avant_resolution = match (vide, canonicalise) {
        (Some(debut), Some(fin)) if debut < fin => &lecture[debut..fin],
        _ => "",
    };
    exige(
        &mut messages,
        vide.is_some() && !avant_resolution.is_empty(),
        "W34-B : `chemin.is_empty()` doit précéder `canonicalize(` dans `lire_rom`",
    );
    exige(
        &mut messages,
        !avant_resolution.is_empty()
            && (avant_resolution.contains("refuser(") || avant_resolution.contains("Err(")),
        "W34-B : le refus du chemin vide doit être typé (`refuser(...)` ou `Err(...)`), \
         avant toute résolution de chemin",
    );

    // 2. Lecture bornée : File::open + take(max_octets) + read_to_end.
    let borne = lecture.contains("File::open")
        && lecture.contains(".take(")
        && lecture.contains("max_octets")
        && lecture.contains("read_to_end");
    exige(
        &mut messages,
        borne,
        "W34-B : `lire_rom` doit ouvrir le fichier puis lire au plus `self.max_octets` \
         octets (`File::open` + `.take(self.max_octets)` + `read_to_end`)",
    );
    exige(
        &mut messages,
        !lecture.contains("fs::read("),
        "W34-B : `fs::read(&resolu)` non borné doit être retiré de `lire_rom` \
         (fenêtre TOCTOU entre `metadata.len()` et la lecture)",
    );

    // 3. Aucun repli silencieux sur une ouverture/lecture en échec.
    for repli in [
        "unwrap_or",
        "unwrap_or_default",
        "or_default(",
        "default()",
        "unwrap()",
        "expect(",
        "panic!(",
    ] {
        exige(
            &mut messages,
            !lecture.contains(repli),
            &format!(
                "W34-B : aucun repli silencieux `{repli}` ne doit masquer un échec de lecture"
            ),
        );
    }
    exige(
        &mut messages,
        lecture.contains("refuser(")
            && (lecture.contains("map_err(") || lecture.contains("match ")),
        "W34-B : les erreurs d'ouverture/lecture doivent être propagées à l'appelant \
         via un refus typé",
    );

    // 4. Les autres règles de validation restent intactes.
    for marqueur in [
        "starts_with(racine)",
        "is_file()",
        "extension(",
        "autorisee",
        "taille > self.max_octets",
    ] {
        exige(
            &mut messages,
            lecture.contains(marqueur),
            &format!("W34-B : la règle de validation `{marqueur}` doit rester inchangée"),
        );
    }

    assert!(messages.is_empty(), "{}", messages.join(" | "));
}
