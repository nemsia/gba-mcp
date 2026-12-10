//! Contrats de structure du banc mémoire (ticket S2-11, vague W2).
//!
//! Périmètre `@qa-reviewer`. Aucune assertion sur un temps mur : le projet
//! interdit l'horloge système dans les crates d'émulation et exige le
//! déterminisme. Les contrats suivent le style de `tests/vague_workflow.rs` :
//! lecture des sources à l'exécution via `std::fs::read_to_string`, pour que
//! les tests compilent avant l'implémentation et échouent (RED) à la phase de
//! cadrage. L'activation a eu lieu : la suite est armée et verte depuis la
//! livraison.
//!
//! La métrique annoncée est le **coût par appel mémoire**, mesuré sur un
//! nombre fixe d'appels à une API publique de `gba-mem`, sans ROM externe et
//! sans allocation dans `b.iter()` (buffers pré-alloués avant la boucle).

/// Extrait `corps` d'un appel `b.iter(` (parenthèses équilibrées).
fn corps_iter(source: &str) -> &str {
    let debut = match source.find("b.iter(") {
        Some(position) => position + "b.iter(".len() - 1,
        None => return "",
    };
    let mut profondeur = 0_i32;
    for (decalage, caractere) in source[debut..].char_indices() {
        match caractere {
            '(' => profondeur += 1,
            ')' => {
                profondeur -= 1;
                if profondeur == 0 {
                    return &source[debut..=debut + decalage];
                }
            }
            _ => {}
        }
    }
    &source[debut..]
}

fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Lit la déclaration `[[bench]] name = "cpu_bus"` et son `harness`.
fn declaration_cpu_bus(cargo: &str) -> (bool, bool) {
    let mut dans_bloc = false;
    let mut nom_trouve = false;
    let mut sans_harness = false;
    for ligne_brute in cargo.lines() {
        let ligne = ligne_brute.split('#').next().unwrap_or("").trim();
        if ligne == "[[bench]]" {
            if dans_bloc && nom_trouve {
                return (nom_trouve, sans_harness);
            }
            dans_bloc = true;
            nom_trouve = false;
            sans_harness = false;
            continue;
        }
        if ligne.starts_with('[') {
            if dans_bloc && nom_trouve {
                return (nom_trouve, sans_harness);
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
                "name" if valeur == "cpu_bus" => nom_trouve = true,
                "harness" if valeur == "false" => sans_harness = true,
                _ => {}
            }
        }
    }
    (dans_bloc && nom_trouve, sans_harness)
}

/// B1 — le banc est enregistré dans la crate racine avec `harness = false`
/// (ADR-002 : `benches/` est porté par `gba-emu`).
#[test]
fn banc_cpu_bus_enregistre_sans_harness() {
    let cargo = lire("Cargo.toml");
    let (nom_trouve, sans_harness) = declaration_cpu_bus(&cargo);
    assert_eq!(
        u8::from(nom_trouve),
        1,
        "Cargo.toml doit déclarer [[bench]] name = \"cpu_bus\""
    );
    assert_eq!(
        u8::from(sans_harness),
        1,
        "le banc cpu_bus doit être déclaré avec harness = false"
    );
}

/// B2 — le banc mesure un nombre fixe d'appels à une API publique de
/// `gba-mem`, avec un bus pré-alloué hors de `b.iter()`, sans ROM, sans
/// horloge système et sans allocation dans la boucle mesurée.
#[test]
fn banc_cpu_bus_deterministe_sans_allocation_dans_iter() {
    let source = lire("benches/cpu_bus.rs");
    assert_eq!(
        u8::from(source.contains("criterion")),
        1,
        "benches/cpu_bus.rs doit utiliser criterion"
    );
    assert_eq!(
        u8::from(source.contains("gba_mem")),
        1,
        "le banc doit mesurer une API publique de gba-mem"
    );
    assert_eq!(
        u8::from(source.contains("b.iter(")),
        1,
        "le banc doit comporter une boucle b.iter"
    );
    let corps = corps_iter(&source);
    assert_eq!(
        u8::from(corps.contains("for ")),
        1,
        "la boucle mesurée doit exécuter un nombre fixe d'appels"
    );
    assert_eq!(
        u8::from(
            source.contains("read16(")
                || source.contains("read32(")
                || source.contains("fetch_cycles(")
        ),
        1,
        "un appel mémoire de gba-mem doit être mesuré"
    );

    let position = source.find("b.iter(").unwrap_or(0);
    let avant = &source[..position];
    assert_eq!(
        u8::from(avant.contains("MemoryMap::new()") || avant.contains("MemoryMap::default()")),
        1,
        "le bus doit être construit avant b.iter(), pas alloué dans la boucle"
    );
    for interdit in [
        "std::time::Instant",
        "SystemTime",
        "Instant::now",
        "suite.gba",
        "roms/",
        ".unwrap(",
        ".expect(",
        "Vec::new",
        "String::new",
        "format!(",
        "vec!",
    ] {
        assert_eq!(
            u8::from(corps.contains(interdit)),
            0,
            "b.iter() ne doit pas contenir {interdit}"
        );
    }
}

/// B3 — le banc porte un libellé explicite de coût par appel mémoire et le
/// `README.md` de `benches/` référence le nouveau fichier et sa commande.
#[test]
fn readme_bench_annonce_cpu_bus_et_le_cout_par_appel() {
    let source = lire("benches/cpu_bus.rs");
    assert_eq!(
        u8::from(source.contains("bench_function(")),
        1,
        "le banc doit déclarer un libellé criterion"
    );
    assert_eq!(
        u8::from(source.contains("appel")),
        1,
        "le libellé doit annoncer le coût par appel mémoire"
    );

    let readme = lire("benches/README.md");
    assert_eq!(
        u8::from(readme.contains("cpu_bus.rs")),
        1,
        "benches/README.md doit référencer cpu_bus.rs"
    );
    assert_eq!(
        u8::from(readme.contains("cargo bench --bench cpu_bus")),
        1,
        "benches/README.md doit documenter la commande du nouveau banc"
    );
}
