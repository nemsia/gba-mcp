//! Contrats TDD — banc de consignation audio par trame (vague W17-01).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier et `benches/cpu_bus.rs`,
//! sur la branche `test/w17-audio-bench-contracts`. Aucun manifeste, aucun
//! `crates/*`, aucun autre test, aucun document, script ni LEDGER n'est touché.
//! Aucune assertion existante n'est modifiée : les trois contrats ci-dessous
//! sont ajoutés `#[ignore = "WIP"]` avant l'implémentation du banc, la garde
//! de manifeste est verte immédiatement.
//!
//! # Objet de la mesure
//!
//! État avant le correctif de frontière de trame :
//! `McpServer::consigner_audio_hote` sérialisait l'état du récepteur APU de
//! l'hôte et copiait les écritures audio observées. Appelé dans la boucle
//! d'instruction (finding F2 de W16), il allouait à chaque pas tandis que le
//! budget de trame tournait. Le banc ajouté mesure **une seule** consignation
//! par trame, avec récepteur sérialisable et tranche d'`AudioRegisterWrite`
//! pré-alloués hors de `b.iter()` : aucune boucle d'instruction, aucune ROM,
//! aucune horloge système directe, aucune valeur d'oracle ni de score. Les
//! contrats sont armés et verts depuis la livraison.
//!
//! Les contrats sont **structurels** : ils inspectent le code source, comme
//! `tests/mem_bench.rs` et `tests/w16_audio_frame.rs`, pour compiler avant
//! l'implémentation et échouer par assertion sur une cause matérielle
//! explicite. ADR-003 : aucune lecture de `roms/` à l'exécution.
//!
//! # Journal RED historique (avant ajout du banc)
//!
//! `cargo test --test w17_audio_bench -- --ignored --nocapture` → code 101,
//! compilation intacte, cause : `bench_consigner_audio_par_trame` absent de
//! `benches/cpu_bus.rs` (fonction, enregistrement criterion et libellé).
//! La garde de manifeste, elle, passait déjà : aucune cible `[[bench]]`
//! supplémentaire et `criterion` restait l'unique dépendance de mesure.
//!
//! Aucun cycle propre, ancre de score, PC, touche, verdict ni allocation par
//! échantillon n'est introduit ici.

const CHEMIN_BENCH: &str = "benches/cpu_bus.rs";
const CHEMIN_MANIFESTE: &str = "Cargo.toml";
const FONCTION_BANC: &str = "fn bench_consigner_audio_par_trame";
const POINT_CONSIGNATION: &str = "consigner_audio_hote";
const LIBELLE_BANC: &str = "bench_function(\"cpu_bus/consignation_audio_par_trame\"";

/// Dépendances de mesure connues : toute apparition autre que `criterion`
/// dans `[dev-dependencies]` serait un nouvel outil non autorisé.
const DEPENDANCES_MESURE: [&str; 5] = ["criterion", "divan", "iai", "iai-callgrind", "bencher"];

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : seuls les
/// usages réels du code sont vérifiés (modèle `tests/w16_audio_trace.rs`).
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

/// Section délimitée qui suit `marqueur`, avec profondeur saturante : une
/// déclaration absente donne une chaîne vide, jamais une indexation non bornée.
fn section_apres<'a>(source: &'a str, marqueur: &str, ouverture: char, fermeture: char) -> &'a str {
    let Some(position) = source.find(marqueur) else {
        return "";
    };
    let apres = position + marqueur.len();
    let Some(relative) = source[apres..].find(ouverture) else {
        return "";
    };
    let debut = apres + relative;
    let mut profondeur = 0_usize;
    for (decalage, caractere) in source[debut..].char_indices() {
        if caractere == ouverture {
            profondeur = profondeur.saturating_add(1);
        } else if caractere == fermeture {
            profondeur = profondeur.saturating_sub(1);
            if profondeur == 0 {
                let fin = debut + decalage + fermeture.len_utf8();
                return &source[debut..fin];
            }
        }
    }
    &source[debut..]
}

/// Nombre d'occurrences d'un marqueur, sans `unwrap` ni tranche non bornée.
fn compte(source: &str, marqueur: &str) -> usize {
    let mut total = 0_usize;
    let mut reste = source;
    let mut decalage = 0_usize;
    while let Some(position) = reste.find(marqueur) {
        total = total.saturating_add(1);
        decalage = decalage
            .saturating_add(position + marqueur.len())
            .min(source.len());
        reste = &source[decalage..];
    }
    total
}

/// Vrai si l'attribut `derive` précédant la structure annoncée porte
/// `Serialize` et `Deserialize` (sérialisation universelle, ADR-001).
fn derive_avant(source: &str, marqueur: &str) -> bool {
    let lignes: Vec<&str> = source.lines().collect();
    let Some(indice) = lignes.iter().position(|ligne| ligne.contains(marqueur)) else {
        return false;
    };
    let fenetre = &lignes[indice.saturating_sub(3)..indice];
    fenetre.iter().any(|ligne| ligne.contains("Serialize"))
        && fenetre.iter().any(|ligne| ligne.contains("Deserialize"))
}

/// Noms des cibles `[[bench]]` du manifeste racine, triés.
fn noms_bench(cargo: &str) -> Vec<String> {
    let mut noms = Vec::new();
    let mut dans_bloc = false;
    for ligne_brute in cargo.lines() {
        let ligne = ligne_brute.split('#').next().unwrap_or("").trim();
        if ligne == "[[bench]]" {
            dans_bloc = true;
            continue;
        }
        if ligne.starts_with('[') {
            dans_bloc = false;
            continue;
        }
        if dans_bloc {
            if let Some((cle, valeur)) = ligne.split_once('=') {
                if cle.trim() == "name" {
                    noms.push(valeur.trim().trim_matches('"').to_string());
                }
            }
        }
    }
    noms.sort();
    noms
}

/// Dépendances de mesure déclarées dans `[dev-dependencies]`, triées.
fn dependances_mesure(cargo: &str) -> Vec<String> {
    let mut presents = Vec::new();
    let mut dans_dev = false;
    for ligne_brute in cargo.lines() {
        let ligne = ligne_brute.split('#').next().unwrap_or("").trim();
        if ligne.starts_with('[') {
            dans_dev = ligne == "[dev-dependencies]";
            continue;
        }
        if !dans_dev {
            continue;
        }
        if let Some((cle, _)) = ligne.split_once('=') {
            let cle = cle.trim().trim_matches('"');
            if DEPENDANCES_MESURE.contains(&cle) {
                presents.push(cle.to_string());
            }
        }
    }
    presents.sort();
    presents
}

/// C1 (RED) — la fonction de mesure doit exister, porter un libellé explicite
/// et être enregistrée dans le groupe criterion de `benches/cpu_bus.rs`.
#[test]
fn banc_audio_consignation_present_et_enregistre() {
    let source = sans_commentaires(&lire(CHEMIN_BENCH));
    assert!(
        source.contains(FONCTION_BANC),
        "W17-01 : `{CHEMIN_BENCH}` doit définir `bench_consigner_audio_par_trame`"
    );
    let groupe = section_apres(&source, "criterion_group!", '(', ')');
    assert!(
        groupe.contains("bench_consigner_audio_par_trame"),
        "W17-01 : la fonction doit être enregistrée dans le groupe criterion du même fichier"
    );
    assert!(
        source.contains(LIBELLE_BANC),
        "W17-01 : le libellé criterion doit annoncer la consignation audio par trame"
    );
}

/// C2 (RED) — une seule consignation par trame, récepteur et écritures
/// pré-alloués hors de la portion mesurée, aucune boucle d'instruction.
#[test]
fn banc_audio_mesure_une_consignation_hors_boucle_instruction() {
    let source = sans_commentaires(&lire(CHEMIN_BENCH));
    let fonction = section_apres(&source, FONCTION_BANC, '{', '}');
    assert!(
        !fonction.is_empty(),
        "W17-01 : le corps du banc audio doit être présent"
    );

    let position_iter = fonction.find("b.iter").unwrap_or(fonction.len());
    let avant = &fonction[..position_iter];
    assert!(
        avant.contains("McpServer::new()") && avant.contains("AudioRegisterWrite"),
        "W17-01 : le serveur, le récepteur sérialisable et la tranche d'écritures \
         doivent être pré-alloués avant `b.iter()`"
    );

    let corps = section_apres(fonction, "b.iter", '(', ')');
    assert_eq!(
        compte(corps, POINT_CONSIGNATION),
        1,
        "W17-01 : `b.iter()` doit mesurer exactement une consignation audio par trame"
    );
    for boucle in ["for ", "while ", "loop {"] {
        assert!(
            !corps.contains(boucle),
            "W17-01 : aucune boucle d'instruction ne doit entrer dans la mesure (`{boucle}`)"
        );
    }
}

/// C3 (RED) — récepteur sérialisable, aucune allocation, ROM, horloge
/// système ou valeur d'oracle dans le banc ajouté.
#[test]
fn banc_audio_sans_allocation_sans_rom_ni_oracle() {
    let source = sans_commentaires(&lire(CHEMIN_BENCH));
    let fonction = section_apres(&source, FONCTION_BANC, '{', '}');
    assert!(
        !fonction.is_empty(),
        "W17-01 : le corps du banc audio doit être présent"
    );
    assert!(
        derive_avant(&source, "struct RecepteurAudioBan"),
        "W17-01 : le récepteur pré-alloué doit dériver Serialize et Deserialize (ADR-001)"
    );

    let corps = section_apres(fonction, "b.iter", '(', ')');
    for interdit in [
        ".unwrap(",
        ".expect(",
        "panic!",
        "dbg!",
        "println!",
        "Vec::new",
        "vec!",
        "String::new",
        "format!",
        "std::time::Instant",
        "Instant::now",
        "SystemTime",
        "thread_rng",
        "rand::",
    ] {
        assert!(
            !corps.contains(interdit),
            "W17-01 : la portion mesurée ne doit pas contenir `{interdit}`"
        );
    }
    for interdit in [
        "roms/",
        ".gba",
        "suite.gba",
        "oracle",
        "score",
        "KEY_A",
        "0x0800",
        "read_to_string",
        "include_bytes!",
        "File::open",
    ] {
        assert!(
            !source.contains(interdit),
            "W17-01 : le banc ne doit pas contenir `{interdit}`"
        );
    }
}

/// G1 (verte) — le manifeste racine garde exactement ses deux cibles bench
/// enregistrées et `criterion` reste l'unique dépendance de mesure, sans
/// version locale (ADR-002 et règle W17 « aucun manifeste modifié »).
#[test]
fn manifeste_sans_nouvelle_cible_bench_et_criterion_unique() {
    let cargo = lire(CHEMIN_MANIFESTE);
    assert_eq!(
        noms_bench(&cargo),
        vec![String::from("cpu_bus"), String::from("scheduler")],
        "W17-01 : aucune nouvelle cible `[[bench]]` ne doit être enregistrée dans Cargo.toml"
    );
    assert_eq!(
        dependances_mesure(&cargo),
        vec![String::from("criterion")],
        "W17-01 : criterion doit rester la dépendance de mesure unique"
    );
    assert!(
        cargo.contains("criterion = { workspace = true }"),
        "W17-01 : criterion doit rester déclaré via l'espace de travail, sans version locale"
    );
}
