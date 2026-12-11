//! Contrat TDD W34-A — reset des hooks de l'hôte après `load_rom` (`gba-app`).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier nouveau, sur la branche
//! `test/w34-app-suite-contracts` (base `origin/main` = `6370eaf`). Aucun test
//! existant, aucune assertion, aucun `#[ignore]` existant, aucun crate,
//! manifeste, script, document ni ROM n'est touché. Aucune valeur de verdict,
//! aucune ancre de score et aucune ROM ne sont employées.
//!
//! # Fait constaté (audit PR #204, point 🟡)
//!
//! `HoteMcpVideo` implémente `gba_mcp::HoteVideo` mais n'override pas
//! `reinitialiser(&mut self)`: la bibliothèque appelle bien le hook après un
//! `load_rom` réussi (`gba-mcp`, bras `load_rom`), mais l'implémentation par
//! défaut du trait est vide. L'`App` possédée par l'hôte — PPU et framebuffer
//! RGB555 pré-alloué, index de scanline, reste de cycles, compteur de frames,
//! miroir clavier et adaptateur APU — reste donc dans l'état de la session
//! précédente, contrairement au cadrage #194 §5.
//!
//! # Contrat par inspection du texte source
//!
//! Un contrat comportemental n'est pas compilable ici sans sortir du périmètre
//! QA : `gba-app` n'est pas une dépendance de test de la crate racine (ADR-002),
//! `hote_video.rs` utilise l'encodeur `png` absent de la racine, et l'état
//! possédé (`App`) est privé, sans accesseur public autre que l'encodeur PNG.
//! Le contrat inspecte donc le texte de `crates/gba-app/src/hote_video.rs`,
//! commentaires retirés : une documentation qui mentionne le hook ne le
//! remplace pas. Il exige :
//!
//! 1. une surcharge **effective** de `reinitialiser` dans le bloc
//!    `impl HoteVideo for HoteMcpVideo` (pas l'héritage du défaut vide) ;
//! 2. un corps non vide qui remplace l'`App` par un état neuf
//!    (`App::new()` / `App::default()`, ou l'équivalent via `Self::new()`) ;
//! 3. aucun cycle injecté, aucune horloge système et aucune E/S dans ce corps.
//!
//! Le test reste `#[ignore = "WIP"]` jusqu'à la livraison par `@dev-media` :
//! seul cet attribut sera retiré, sans modifier la moindre vérification.

use std::fs;
use std::path::Path;

/// Source inspectée : les commentaires ne satisfont pas le contrat.
const VIDEO_HOTE: &str = "crates/gba-app/src/hote_video.rs";

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide : le contrat
/// échoue par assertion, jamais par une erreur de compilation.
fn lire(relatif: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif)).unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : une
/// documentation qui cite `reinitialiser` ne peut pas satisfaire le contrat.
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

/// Corps délimité par les accolades d'une définition `fn`/`impl`. Une
/// définition absente donne une chaîne vide : le contrat échoue par assertion,
/// sans indexation non bornée ni panique.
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

/// W34-A : le hook `reinitialiser` doit remettre l'`App` de l'hôte à neuf.
#[test]
#[ignore = "WIP"]
fn w34_a_reinitialiser_remet_l_app_hote_a_neuf_sans_cycle_ni_es() {
    let source = sans_commentaires(&lire(VIDEO_HOTE));
    let impl_hote = corps(&source, "impl HoteVideo for HoteMcpVideo");
    let surcharge = impl_hote.contains("fn reinitialiser");
    let reset = corps(impl_hote, "fn reinitialiser");
    let mut messages = Vec::new();

    exige(
        &mut messages,
        !impl_hote.is_empty(),
        "W34-A : `impl HoteVideo for HoteMcpVideo` introuvable dans hote_video.rs",
    );
    exige(
        &mut messages,
        surcharge,
        "W34-A : HoteMcpVideo hérite de l'implémentation vide par défaut ; \
         aucune surcharge de `fn reinitialiser(&mut self)` dans le bloc `impl HoteVideo`",
    );
    exige(
        &mut messages,
        surcharge && !reset.is_empty(),
        "W34-A : la surcharge de `reinitialiser` a un corps vide",
    );

    let neuf = reset.contains("self.app =")
        && (reset.contains("App::new(")
            || reset.contains("App::default(")
            || reset.contains("Self::new("));
    exige(
        &mut messages,
        neuf,
        "W34-A : `reinitialiser` doit remplacer l'App possédée par un état neuf \
         (`self.app = App::new()` ou équivalent), sinon PPU/framebuffer, index de \
         scanline, reste de cycles, compteur de frames et miroir clavier survivent \
         au chargement d'une nouvelle ROM",
    );

    if surcharge {
        for interdit in [
            "advance_cycles(",
            "Instant",
            "SystemTime",
            "std::time",
            "std::fs",
            "std::io",
            "println!(",
            "dbg!(",
            "unwrap(",
            "expect(",
            "panic!(",
        ] {
            exige(
                &mut messages,
                !reset.contains(interdit),
                &format!("W34-A : le hook de reset ne doit pas employer `{interdit}`"),
            );
        }
    }

    assert!(messages.is_empty(), "{}", messages.join(" | "));
}
