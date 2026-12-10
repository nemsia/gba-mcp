//! Verrou de non-dérivabilité **Multiply long** (W15-04) — périmètre `@qa-reviewer`.
//!
//! Ce fichier est nouveau : aucun `crates/*`, aucun autre test, aucun cycle,
//! aucune valeur d'oracle de score n'est modifié. Il n'exécute aucune ROM et ne
//! lance aucune commande : les quatre contrats lisent les sources comme preuve
//! de traçabilité.
//!
//! # Règle verrouillée (GBATEK § Multiply, « Execution Time: 1S+mI »)
//!
//! `m` est fonction des bits de poids fort de **Rs** : `1` si 31:8 sont tous
//! à zéros (ou tous à uns pour une opération **signée**), `2` pour 31:16,
//! `3` pour 31:24, `4` sinon. Les cycles propres à l'instruction s'ajoutent
//! sous forme de `base` : `0` (MUL), `1` (MLA, UMULL, SMULL), `2` (UMLAL,
//! SMLAL). Le temps mort passe ensuite par le buffer de prefetch puis par la
//! pénalité `N − S` de la région d'exécution, la somme signée étant bornée
//! à zéro.
//!
//! # Ce que les contrats interdisent
//!
//! - toute constante issue du verdict, toute ancre de score et tout calage
//!   empirique dans les quatre chemins `multiply_wait`, `multiply_cycles`,
//!   `exec_multiply` et `exec_multiply_long` ;
//! - tout special-casing `suite.gba`, `KEY_*`, PC (`gprs[15]`), `if fetch` et
//!   tout accès conditionné à une adresse de ROM ;
//! - tout offset plat : dans `multiply_wait`, la seule arithmétique autorisée
//!   est `index + 1` (rang du masque → `m`) puis `base + m` ;
//! - toute re-dérivation sans **contrat nominatif** portant les cas GBATEK
//!   `Rs = 0`, `Rs = 1` et les deux signes (`Rs = 0xFFFFFFFF`).
//!
//! Le contrat nominatif `gbatek…mull` est désormais porté par
//! `tests/gbatek_multiply_cases.rs`. Les quatre contrats sont verts :
//! `cargo test --test w15_multiply_lock --test gbatek_multiply_cases`.

const EXEC: &str = include_str!("../crates/gba-cpu/src/exec.rs");

/// Retire les commentaires Rust en conservant les sauts de ligne : seuls les
/// usages réels du code sont vérifiés (modèle `tests/w12_sio_rederive.rs`).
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

/// Corps d'une fonction (`fn nom(…)` … accolade fermante), sans panique.
/// Une fonction introuvable donne une chaîne vide : l'assertion échoue alors
/// sur une cause explicite, pas sur une erreur d'indexation.
fn corps_fonction<'a>(source: &'a str, nom: &str) -> &'a str {
    let marqueur = format!("fn {nom}(");
    let debut = match source.find(&marqueur) {
        Some(position) => position,
        None => return "",
    };
    let reste = &source[debut..];
    let accolade = match reste.find('{') {
        Some(position) => position,
        None => return "",
    };
    let debut_corps = accolade + 1;
    let mut profondeur = 1_usize;
    for (decalage, caractere) in reste[debut_corps..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return &reste[debut_corps..debut_corps + decalage];
                }
            }
            _ => {}
        }
    }
    &reste[debut_corps..]
}

/// Compare sans sensibilité aux espaces, aux soulignements et à la casse :
/// `0xFFFF_FFFF`, `0xffffffff` et `Rs=FFFFFFFF` désignent le même cas nommé.
fn compact(source: &str) -> String {
    source
        .chars()
        .filter(|caractere| !caractere.is_whitespace() && *caractere != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

/// motifs interdits présents, pour un diagnostic imprimé sans valeur recopiée.
fn assert_sans_drive(corps: &str, nom: &str, motifs: &[&str]) {
    let presents: Vec<&str> = motifs
        .iter()
        .copied()
        .filter(|motif| corps.contains(motif))
        .collect();
    assert!(
        presents.is_empty(),
        "{nom} contient des motifs interdits : {presents:?}"
    );
}

/// `Rs=<valeur>` avec une borne (un préfixe plus long n'est pas le cas demandé).
fn a_cas(corps_compact: &str, valeurs: &[&str]) -> bool {
    for valeur in valeurs {
        let motif = format!("rs={valeur}");
        let mut reste = corps_compact;
        while let Some(position) = reste.find(&motif) {
            let apres = &reste[position + motif.len()..];
            let borne = match apres.chars().next() {
                None => true,
                Some(caractere) => !caractere.is_ascii_hexdigit() && caractere != 'x',
            };
            if borne {
                return true;
            }
            reste = apres;
        }
    }
    false
}

/// Fonctions de test d'un fichier, avec le nom et le corps de chacune.
fn tests_nommes(source: &str) -> Vec<(String, String)> {
    let lignes: Vec<&str> = source.lines().collect();
    let mut resultats = Vec::new();
    for (index, ligne) in lignes.iter().enumerate() {
        let debut = match ligne.find("fn ") {
            Some(position) => position,
            None => continue,
        };
        let nom: String = ligne[debut + 3..]
            .chars()
            .take_while(|caractere| caractere.is_ascii_alphanumeric() || *caractere == '_')
            .collect();
        if nom.is_empty() {
            continue;
        }
        let est_test = lignes[..index]
            .iter()
            .rev()
            .take(4)
            .any(|precedente| precedente.contains("#[test]"));
        if est_test {
            resultats.push((nom.clone(), corps_fonction(source, &nom).to_owned()));
        }
    }
    resultats
}

/// Garde verte : la table de masques et le rang `m` sont exactement la règle
/// GBATEK. Aucun offset plat : deux additions seulement, `index + 1` puis
/// `base + m`, et aucune soustraction dans le corps de `multiply_wait`.
#[test]
fn multiply_wait_est_la_regle_gbatek_sans_offset_plat() {
    let source = sans_commentaires(EXEC);
    let corps = corps_fonction(&source, "multiply_wait");
    assert!(!corps.is_empty(), "multiply_wait introuvable dans exec.rs");

    for masque in ["0xFFFF_FF00", "0xFFFF_0000", "0xFF00_0000"] {
        assert!(corps.contains(masque), "masque GBATEK {masque} absent");
    }
    assert!(
        corps.contains("high == 0 || (signed && high == ones)"),
        "m doit être signé pour les bits 31:8 tous à uns, non signé sinon"
    );
    assert!(
        corps.contains("map_or(4, |index| index + 1)"),
        "le rang du masque doit donner m = 1, 2, 3, 4"
    );
    assert!(
        corps.contains("base + m as u64"),
        "base ne porte que les cycles propres à l'instruction"
    );

    let operations: String = corps.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(
        operations.matches('+').count(),
        2,
        "aucun offset plat : seulement index + 1 et base + m"
    );
    assert_eq!(
        operations.matches('-').count(),
        0,
        "aucune soustraction dans la dérivation de m"
    );
    assert_sans_drive(
        corps,
        "multiply_wait",
        &[
            "suite", "KEY_", "0x0800", "pc", "score", "verdict", "calibr", "empir",
        ],
    );
}

/// Garde verte : le temps mort reste `multiply_wait` → prefetch → pénalité
/// `N − S`, borné à zéro. Les `base` des appelants portent bien `+0/+1` (MUL,
/// MLA) et `+1/+2` (UMULL/SMULL, UMLAL/SMLAL) — jamais une valeur de verdict.
#[test]
fn multiply_cycles_reste_prefetch_plus_penalite_sans_special_casing() {
    let source = sans_commentaires(EXEC);
    let corps = corps_fonction(&source, "multiply_cycles");
    assert!(
        !corps.is_empty(),
        "multiply_cycles introuvable dans exec.rs"
    );

    assert!(
        corps.contains("multiply_wait(multiplier, signed, base)"),
        "m doit être dérivé de Rs, jamais du PC"
    );
    assert!(
        corps.contains("self.bus.prefetch_stall(wait)"),
        "le buffer de prefetch doit payer l'attente interne"
    );
    assert!(
        corps.contains("self.region_penalty(fetch)"),
        "la pénalité N - S de la région reste ajoutée après le prefetch"
    );
    assert!(
        corps.contains("stalled.saturating_add(penalty).max(0)"),
        "la somme signée doit rester bornée à zéro"
    );
    assert_sans_drive(
        corps,
        "multiply_cycles",
        &[
            "suite",
            "KEY_",
            "0x0800",
            "gprs[15]",
            "if fetch",
            "match fetch",
            "score",
            "verdict",
            "calibr",
            "empir",
        ],
    );

    let mul = corps_fonction(&source, "exec_multiply");
    let long = corps_fonction(&source, "exec_multiply_long");
    assert!(
        !mul.is_empty() && !long.is_empty(),
        "appelants multiply absents"
    );
    assert!(
        mul.contains("self.multiply_cycles(multiplier, true, u64::from(accumulate), fetch)"),
        "MUL = +0I, MLA = +1I"
    );
    assert!(
        long.contains("let base = u64::from(accumulate) + 1;"),
        "UMULL/SMULL = +1I, UMLAL/SMLAL = +2I"
    );
    assert!(
        long.contains("self.multiply_cycles(right, signed, base, fetch)"),
        "MULL doit dériver m du multiplicateur Rs avec le signe de l'opération"
    );
}

/// Garde verte : aucun des quatre chemins multiply ne contient d'ancre de
/// verdict, de calage empirique, de special-casing ROM/touche/PC ni de
/// panique brute.
#[test]
fn chemins_multiply_sans_ancre_de_verdict_ni_special_casing() {
    let source = sans_commentaires(EXEC);
    for nom in [
        "multiply_wait",
        "multiply_cycles",
        "exec_multiply",
        "exec_multiply_long",
    ] {
        let corps = corps_fonction(&source, nom);
        assert!(!corps.is_empty(), "fonction {nom} introuvable dans exec.rs");
        assert_sans_drive(
            corps,
            nom,
            &[
                "suite.gba",
                "KEY_A",
                "KEY_B",
                "KEY_DOWN",
                "0x0800",
                "gprs[15]",
                "if fetch",
                "match fetch",
                "score",
                "verdict",
                "calibr",
                "empir",
                "unwrap()",
                "expect(",
            ],
        );
    }
}

/// Spécification initiale (contrat RED à la rédaction) : la non-dérivabilité
/// devait être nommée. Un jeu de cas GBATEK
/// (`Rs = 0`, `Rs = 1`, signé/non signé sur `Rs = 0xFFFFFFFF`) devait exister
/// dans un contrat dont le nom cite GBATEK et Multiply/MULL avant toute
/// re-dérivation. Le contrat nominatif est désormais porté par
/// `tests/gbatek_multiply_cases.rs`, armé et vert. Ce fichier s'exclut lui-même
/// du balayage : il ne peut pas satisfaire son propre contrat. Aucune valeur
/// d'oracle de score n'est lue.
#[test]
fn cas_gbatek_multiply_long_est_verrouille_par_un_contrat_nomme() {
    let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let entrees: Vec<_> = match std::fs::read_dir(&dossier) {
        Ok(entrees) => entrees.flatten().collect(),
        Err(erreur) => {
            println!("lecture de {} impossible : {erreur}", dossier.display());
            Vec::new()
        }
    };

    let mut candidats: Vec<(String, String)> = Vec::new();
    for entree in entrees {
        let fichier = entree.file_name().to_string_lossy().into_owned();
        if !fichier.ends_with(".rs") || fichier == "w15_multiply_lock.rs" {
            continue;
        }
        let contenu = match std::fs::read_to_string(entree.path()) {
            Ok(contenu) => contenu,
            Err(_) => continue,
        };
        for (nom, corps) in tests_nommes(&contenu) {
            let nom_compact = compact(&nom);
            if nom_compact.contains("gbatek")
                && (nom_compact.contains("multiply") || nom_compact.contains("mull"))
            {
                candidats.push((format!("{fichier}::{nom}"), corps));
            }
        }
    }

    println!(
        "contrats nominatifs GBATEK Multiply trouvés : {:?}",
        candidats
            .iter()
            .map(|(nom, _)| nom.as_str())
            .collect::<Vec<_>>()
    );
    assert!(
        !candidats.is_empty(),
        "aucun contrat nommé `gbatek…multiply/mull` ne verrouille la règle 1S+mI : \
         un jeu de cas Rs=0, Rs=1 et des signes doit être nommé avant toute re-dérivation"
    );

    let complet = candidats.iter().any(|(_, corps)| {
        let cas = compact(corps);
        a_cas(&cas, &["0", "0x0", "0x00000000"])
            && a_cas(&cas, &["1", "0x1", "0x00000001"])
            && a_cas(&cas, &["ffffffff", "0xffffffff"])
            && (cas.contains("signed") || cas.contains("signé"))
            && (cas.contains("unsigned") || cas.contains("nonsigné"))
    });
    assert!(
        complet,
        "le contrat nominatif doit porter Rs=0, Rs=1, le cas signé Rs=0xFFFFFFFF \
         et son équivalent non signé, sans valeur d'oracle de score"
    );
}
