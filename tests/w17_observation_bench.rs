//! Contrats TDD W17-02 — banc du point d'observation (vague W17).
//!
//! Périmètre `@qa-reviewer`, fichier nouveau et disjoint de tous les autres
//! tests : `benches/scheduler.rs` (cible criterion déjà enregistrée) et ce
//! harnais. Aucun manifeste, aucun `crates/*`, aucun autre bench/test, aucun
//! document, aucun script, aucun LEDGER, aucune lecture de ROM à l'exécution.
//!
//! # Ce qui est verrouillé
//!
//! Le coût de `Cpu::last_observation()` et d'une copie de
//! `InstructionObservation` doit être mesurable sur un CPU **pré-alloué**,
//! sans ROM, sans horloge système, sans cycle modifié et sans allocation
//! dans la portion mesurée (`b.iter`). Le point d'observation reste le point
//! passif verrouillé par `tests/w16_observation_guard.rs` : ce banc ne fait
//! que le lire, il ne le réimplémente pas.
//!
//! # Ce que ce fichier ne fait pas
//!
//! - aucun gain de score, aucune valeur d'oracle, aucune ancre, aucun offset,
//!   aucune colonne `expected`, aucun verdict rejoué ni recopié ;
//! - la table `1S+nI` de `tests/cpu_halt_irq.rs` et toutes les assertions
//!   existantes sont immuables ;
//! - aucune lecture de `roms/` (ADR-003).
//!
//! # Journal RED historique (avant ajout du banc, non rejoué)
//!
//! `cargo test --test w17_observation_bench -- --ignored --nocapture`
//! (code 101 était attendu sur la base : la fonction de banc était absente,
//! puis l'enregistrement criterion manquait — cause matérielle, compilation
//! intacte).

const BENCH: &str = include_str!("../benches/scheduler.rs");
const MANIFESTE: &str = include_str!("../Cargo.toml");
const TABLE: &str = include_str!("cpu_halt_irq.rs");

/// Motifs d'horloge système assemblés à l'exécution pour que la garde
/// s'applique aussi à son propre code source.
const HORLOGES_INTERDITES: [&str; 3] = [
    concat!("std::time", "::Instant"),
    concat!("System", "Time"),
    concat!("Instant", "::now"),
];

/// Lecture sans panique : un fichier absent donne une chaîne vide, ce qui
/// fait échouer l'assertion concernée avec un diagnostic explicite.
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust : seuls les usages réels du code sont vérifiés.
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

/// Corps délimité par `ouvrant`/`fermant` à partir d'une position, borné par
/// la fin de la source si la déclaration est incomplète ; aucune panique.
fn corps_apres(source: &str, position: usize, ouvrant: char, fermant: char) -> &str {
    let some = match source[position..].find(ouvrant) {
        Some(decalage) => position + decalage,
        None => return "",
    };
    let mut profondeur = 0_i32;
    for (decalage, caractere) in source[some..].char_indices() {
        if caractere == ouvrant {
            profondeur += 1;
        } else if caractere == fermant {
            profondeur -= 1;
            if profondeur == 0 {
                return &source[some..some + decalage + 1];
            }
        }
    }
    &source[some..]
}

/// Corps d'une fonction ou d'une macro à partir de son amorce, sans panique.
fn corps_apres_amorce<'a>(source: &'a str, amorce: &str, ouvrant: char, fermant: char) -> &'a str {
    match source.find(amorce) {
        Some(position) => corps_apres(source, position, ouvrant, fermant),
        None => "",
    }
}

/// Identifiant entier dans une portion de code (découpage sur les
/// non-alphanumériques), sans expression régulière.
fn a_identifiant(code: &str, identifiant: &str) -> bool {
    code.split(|caractere: char| !caractere.is_ascii_alphanumeric() && caractere != '_')
        .any(|mot| mot == identifiant)
}

/// Déclarations `[[bench]]` du manifeste : nom et drapeau `harness = false`,
/// sans panique.
fn declarations_benches(manifeste: &str) -> Vec<(String, bool)> {
    let mut resultats = Vec::new();
    let mut dans_bloc = false;
    let mut nom = String::new();
    let mut sans_harness = false;
    for ligne_brute in manifeste.lines() {
        let ligne = ligne_brute.split('#').next().unwrap_or("").trim();
        if ligne == "[[bench]]" {
            if dans_bloc && !nom.is_empty() {
                resultats.push((std::mem::take(&mut nom), sans_harness));
            }
            dans_bloc = true;
            nom = String::new();
            sans_harness = false;
            continue;
        }
        if ligne.starts_with('[') {
            if dans_bloc && !nom.is_empty() {
                resultats.push((std::mem::take(&mut nom), sans_harness));
            }
            dans_bloc = false;
            continue;
        }
        if !dans_bloc {
            continue;
        }
        if let Some((cle, valeur)) = ligne.split_once('=') {
            let valeur = valeur.trim().trim_matches('"');
            match cle.trim() {
                "name" => nom = valeur.to_string(),
                "harness" if valeur == "false" => sans_harness = true,
                _ => {}
            }
        }
    }
    if dans_bloc && !nom.is_empty() {
        resultats.push((std::mem::take(&mut nom), sans_harness));
    }
    resultats
}

/// RED — la fonction de banc nommée doit exister, lire `last_observation()`
/// et faire une copie `Copy` dans `b.iter()` sans aucune allocation. Les
/// motifs interdits sont testés dans la portion mesurée, pas dans les
/// commentaires ni dans la pré-allocation (autorisée, hors mesure).
#[test]
fn banc_observation_present_et_sans_allocation_dans_iter() {
    let source = sans_commentaires(BENCH);
    let fonction = corps_apres_amorce(&source, "fn bench_observation_par_instruction", '{', '}');
    assert!(
        !fonction.is_empty(),
        "benches/scheduler.rs doit définir bench_observation_par_instruction \
         (absence de la fonction : cause matérielle, aucune API inexistante appelée)"
    );

    let corps = corps_apres_amorce(fonction, "b.iter(", '(', ')');
    assert!(
        !corps.is_empty(),
        "le banc d'observation doit comporter une boucle b.iter() mesurée"
    );
    assert!(
        a_identifiant(corps, "last_observation"),
        "la portion mesurée doit appeler Cpu::last_observation()"
    );
    assert!(
        a_identifiant(corps, "black_box"),
        "la copie de l'observation doit être consommée par black_box"
    );

    let position = fonction.find("b.iter(").unwrap_or(0);
    let avant = &fonction[..position];
    assert!(
        avant.contains("Cpu::new("),
        "le CPU doit être pré-alloué avant b.iter(), pas construit dans la boucle"
    );
    assert!(
        avant.contains("InstructionObservation::default()"),
        "la copie d'observation doit être pré-allouée avant b.iter()"
    );

    for interdit in [
        "String",
        "Vec<",
        "Vec::",
        "vec!",
        "format!",
        "to_string",
        "to_owned",
        "Box::",
        "alloc::",
        "step_instruction(",
        "scheduler.advance",
        "bus.tick",
    ] {
        assert!(
            !corps.contains(interdit),
            "« {interdit} » interdit dans la portion mesurée du banc d'observation"
        );
    }
    for interdit in HORLOGES_INTERDITES {
        assert!(
            !corps.contains(interdit),
            "« {interdit} » interdit dans la portion mesurée du banc d'observation"
        );
    }
}

/// RED — la fonction doit être enregistrée dans le groupe criterion existant,
/// sans créer de nouvelle cible `[[bench]]` dans le manifeste.
#[test]
fn banc_observation_enregistre_dans_le_groupe_criterion() {
    let source = sans_commentaires(BENCH);
    let groupe = corps_apres_amorce(&source, "criterion_group!", '(', ')');
    assert!(
        a_identifiant(groupe, "bench_observation_par_instruction"),
        "bench_observation_par_instruction doit être enregistré dans criterion_group! \
         de benches/scheduler.rs (cible déjà déclarée, aucun manifeste à modifier)"
    );
}

/// Garde verte — le manifeste ne gagne aucune cible de bench : seules les
/// deux cibles historiques `scheduler` et `cpu_bus` restent enregistrées,
/// avec `harness = false`.
#[test]
fn manifeste_sans_nouvelle_cible_bench() {
    let mut declarations = declarations_benches(MANIFESTE);
    declarations.sort();
    assert_eq!(
        declarations,
        vec![
            ("cpu_bus".to_string(), true),
            ("scheduler".to_string(), true),
        ],
        "aucune nouvelle cible [[bench]] ne doit être ajoutée au manifeste"
    );
}

/// Garde verte — ni ROM, ni oracle, ni horloge système, ni cycle modifié
/// dans le banc ; les motifs sont assemblés à l'exécution pour que la garde
/// s'applique aussi à son propre code source.
#[test]
fn banc_et_harnais_sans_rom_ni_oracle() {
    let motifs = [
        concat!("include_", "bytes!"),
        concat!("roms", "/"),
        concat!("suite", ".gba"),
        concat!("mgba", "-suite"),
        concat!("+", "22"),
        concat!("OFFSET", "_PLAT"),
    ];
    for source in [
        sans_commentaires(BENCH),
        sans_commentaires(&lire(concat!("tests/", "w17_observation_bench.rs"))),
    ] {
        for motif in motifs {
            assert!(
                !source.contains(motif),
                "motif interdit « {motif} » dans le banc ou le harnais d'observation"
            );
        }
        for interdit in HORLOGES_INTERDITES {
            assert!(
                !source.contains(interdit),
                "aucune horloge système directe dans le banc ou le harnais"
            );
        }
    }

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
}
