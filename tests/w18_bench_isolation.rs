//! Contrats TDD W18-06 — isolation du coût de consignation audio (vague W18).
//!
//! Périmètre STRICT `@qa-reviewer` : ce seul fichier nouveau, sur la branche
//! `test/w18-bench-isolation-contracts` et dans le worktree dédié. Aucun
//! `crates/*`, aucun bench, aucun manifeste, aucun document, script, LEDGER ou
//! ROM n'est touché. Aucune assertion existante n'est modifiée.
//!
//! # Contexte matériel (audit W17, finding F1)
//!
//! État avant la passe d'isolation typée :
//! `benches/cpu_bus.rs::bench_consigner_audio_par_trame` mesurait alors le
//! coût hôte complet : `McpServer::consigner_audio_hote` y sérialisait le
//! récepteur avec `serde_json::to_value` puis copiait les écritures avec
//! `ecritures.to_vec()`. La formulation du banc était correcte, mais le coût de
//! la consignation elle-même n'était pas isolé : il dépendait du format JSON et
//! d'une allocation par appel, pas de l'état matériel consigné. La passe est
//! livrée et les contrats sont armés et verts.
//!
//! # Interface future documentée (implémentation différée, plan W18-10)
//!
//! - `gba-mcp` porte un état de récepteur **typé** `EtatRecepteurApu`,
//!   `#[derive(Clone, Serialize, Deserialize)]`, dont les champs sont des
//!   valeurs matérielles (miroirs de registres, compteurs d'échantillons),
//!   jamais un `serde_json::Value` ;
//! - `Session::etat_recepteur_apu` conserve ce type directement (avec
//!   `#[serde(default)]` pour les savestates antérieurs) ;
//! - `McpServer::consigner_audio_hote` affecte l'état typé tel quel dans la
//!   session et recopie les écritures dans un stockage pré-alloué : aucun
//!   `serde_json::to_value`, aucun `json!`, aucun `to_vec()` dans la fonction ;
//! - l'ordre ADR-007 reste inchangé : drain `bus.drain_audio_writes` après
//!   l'instruction, consignation unique en frontière de trame, puis avance
//!   APU par les seuls cycles déjà fournis. Aucun cycle propre, aucun
//!   `Instant`, aucun aléatoire, aucune valeur d'oracle ni de score.
//!
//! Le banc reste enregistré dans la cible criterion existante `cpu_bus` :
//! aucun `[[bench]]` supplémentaire, aucune dépendance de mesure ajoutée.
//!
//! # Nature des contrats
//!
//! Comme `tests/w17_audio_bench.rs` et `tests/w16_audio_trace.rs`, les contrats
//! sont **structurels** : ils inspectent le code source (commentaires retirés)
//! pour compiler sur l'état courant et échouer par assertion sur une cause
//! matérielle explicite. Aucune API inexistante n'est appelée, aucune ROM n'est
//! lue à l'exécution (ADR-003).
//!
//! # Journal RED historique (avant la passe d'isolation, non rejoué)
//!
//! `cargo test --test w18_bench_isolation -- --ignored --nocapture` → code 101,
//! compilation intacte, cause matérielle : `consigner_audio_hote` contenait
//! encore `serde_json::to_value` (blob JSON) et `ecritures.to_vec()`. Les deux
//! gardes (chemin ADR-007, cible `cpu_bus`) passaient, elles, sur la base.

const CHEMIN_SERVEUR: &str = "crates/gba-mcp/src/lib.rs";
const CHEMIN_HOTE: &str = "crates/gba-app/src/gui.rs";
const CHEMIN_BENCH: &str = "benches/cpu_bus.rs";
const CHEMIN_MANIFESTE: &str = "Cargo.toml";

const POINT_CONSIGNATION: &str = "pub fn consigner_audio_hote";
const NOM_ETAT: &str = "EtatRecepteurApu";
const CHAMP_ETAT: &str = "etat_recepteur_apu:";
const LIBELLE_BANC: &str = "bench_function(\"cpu_bus/consignation_audio_par_trame\"";

/// Assemblés à l'exécution : le harnais ne contient pas littéralement le
/// motif qu'il interdit, comme dans `tests/w17_observation_bench.rs`.
const BLOB_JSON: &str = concat!("serde_json", "::to_value");
const COPIE_VEC: &str = concat!("to_", "vec()");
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
/// déclaration absente donne une chaîne vide, jamais une tranche non bornée.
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

/// Première ligne contenant `marqueur`, ou chaîne vide sans panique.
fn ligne_avec<'a>(source: &'a str, marqueur: &str) -> &'a str {
    source
        .lines()
        .find(|ligne| ligne.contains(marqueur))
        .unwrap_or("")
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

/// Vrai si le `derive` précédant la structure annoncée porte `Serialize` et
/// `Deserialize` (sérialisation universelle, ADR-001).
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

/// C1 (RED) — API de consignation typée, sans blob JSON dans `gba-mcp` :
/// état du récepteur directement sérialisable, aucun `to_value`, aucun
/// `to_vec()` ni JSON dans la fonction, aucun cycle ajouté.
#[test]
fn consignation_typee_sans_blob_json_dans_gba_mcp() {
    let source = sans_commentaires(&lire(CHEMIN_SERVEUR));
    let fonction = section_apres(&source, POINT_CONSIGNATION, '{', '}');
    assert!(
        !fonction.is_empty(),
        "W18-06 : `{CHEMIN_SERVEUR}` doit définir `{POINT_CONSIGNATION}` \
         (absence : cause matérielle, aucune API inexistante appelée)"
    );

    assert!(
        !fonction.contains(BLOB_JSON),
        "W18-06 : cause matérielle — `{POINT_CONSIGNATION}` sérialise encore le \
         récepteur en blob JSON ; l'état typé doit être consigné directement"
    );
    assert!(
        !fonction.contains(COPIE_VEC),
        "W18-06 : `{POINT_CONSIGNATION}` ne doit pas allouer une copie des \
         écritures avec `{COPIE_VEC}` ; stockage pré-alloué attendu"
    );
    for interdit in ["json!(", "Value::Null", "serde_json"] {
        assert!(
            !fonction.contains(interdit),
            "W18-06 : aucun `{interdit}` dans la consignation typée"
        );
    }

    let declaration_etat = format!("struct {NOM_ETAT}");
    assert!(
        source.contains(&declaration_etat),
        "W18-06 : `{CHEMIN_SERVEUR}` doit définir `{declaration_etat}` \
         (état du récepteur directement sérialisable)"
    );
    assert!(
        derive_avant(&source, &declaration_etat),
        "W18-06 : `{NOM_ETAT}` doit dériver Serialize et Deserialize (ADR-001)"
    );

    let session = section_apres(&source, "struct Session", '{', '}');
    let champ = ligne_avec(session, CHAMP_ETAT);
    assert!(
        champ.contains(NOM_ETAT) && !champ.contains("Value"),
        "W18-06 : `Session::{CHAMP_ETAT}` doit conserver `{NOM_ETAT}` \
         directement, jamais un `Value` JSON ; ligne observée : `{champ}`"
    );
    assert!(
        fonction.contains("etat_recepteur_apu"),
        "W18-06 : la consignation doit affecter l'état typé dans la session \
         sans conversion intermédiaire"
    );
}

/// C2 (garde verte) — ordre ADR-007 conservé, une seule consignation par
/// trame, aucun JSON, cycle propre, horloge système ou aléatoire sur le
/// chemin hôte, et aucune avancée de cycles dans la consignation MCP.
#[test]
fn ordre_adr007_conserve_sans_cycle_ni_json_cote_hote() {
    let hote = sans_commentaires(&lire(CHEMIN_HOTE));
    assert_eq!(
        compte(&hote, "consigner_audio_hote("),
        1,
        "W18-06 : une seule consignation par frontière de trame dans l'hôte"
    );

    let position_drain = hote.find("drain_audio_writes(").unwrap_or(hote.len());
    let position_consignation = hote.find("consigner_audio_hote(").unwrap_or(hote.len());
    let position_step = hote.find("recepteur_apu.step(").unwrap_or(0);
    assert!(
        position_drain < position_consignation && position_consignation < position_step,
        "W18-06 / ADR-007 §3 : drain bus → consignation unique → `Apu::step(cycles)` \
         doit rester dans cet ordre"
    );

    for interdit in [BLOB_JSON, "json!(", "serde_json", "params"] {
        assert!(
            !hote.contains(interdit),
            "W18-06 : aucune injection `{interdit}` côté hôte (W16-04)"
        );
    }
    for horloge in HORLOGES_INTERDITES {
        assert!(
            !hote.contains(horloge),
            "W18-06 : aucune horloge système directe `{horloge}` dans l'hôte"
        );
    }
    assert!(
        !hote.contains("thread_rng") && !hote.contains("rand::"),
        "W18-06 : aucune génération aléatoire dans l'hôte"
    );

    let source = sans_commentaires(&lire(CHEMIN_SERVEUR));
    let fonction = section_apres(&source, POINT_CONSIGNATION, '{', '}');
    for interdit in [
        "Scheduler",
        "step_instruction",
        "advance_cycles",
        "bus.tick",
        "tick(",
    ] {
        assert!(
            !fonction.contains(interdit),
            "W18-06 : la consignation ne doit jamais avancer les cycles (`{interdit}`)"
        );
    }
}

/// C3 (garde verte) — le banc reste dans la cible criterion existante
/// `cpu_bus` : aucun `[[bench]]` supplémentaire, une seule consignation dans
/// la portion mesurée, ni score, ni oracle, ni lecture de ROM, ni horloge
/// système directe.
#[test]
fn banc_reste_dans_la_cible_cpu_bus_sans_score_ni_horloge() {
    let cargo = lire(CHEMIN_MANIFESTE);
    assert_eq!(
        noms_bench(&cargo),
        vec![String::from("cpu_bus"), String::from("scheduler")],
        "W18-06 : aucune nouvelle cible `[[bench]]` ne doit être enregistrée"
    );

    let bench = sans_commentaires(&lire(CHEMIN_BENCH));
    assert!(
        bench.contains("criterion_group!"),
        "W18-06 : le banc reste mesuré par le groupe criterion existant"
    );
    assert!(
        bench.contains("bench_consigner_audio_par_trame") && bench.contains(LIBELLE_BANC),
        "W18-06 : le libellé `cpu_bus/consignation_audio_par_trame` doit rester \
         enregistré dans le groupe criterion de `benches/cpu_bus.rs`"
    );

    let fonction = section_apres(&bench, "fn bench_consigner_audio_par_trame", '{', '}');
    assert!(
        !fonction.is_empty(),
        "W18-06 : le corps du banc de consignation doit rester présent"
    );
    let corps = section_apres(fonction, "b.iter", '(', ')');
    assert_eq!(
        compte(corps, "consigner_audio_hote("),
        1,
        "W18-06 : la portion mesurée doit contenir exactement une consignation"
    );

    for interdit in [
        concat!("include_", "bytes!"),
        concat!("roms", "/"),
        concat!("suite", ".gba"),
        concat!("mgba", "-suite"),
        "score",
        "oracle",
        "expected",
        "KEY_A",
        "0x0800",
        "serde_json",
    ] {
        assert!(
            !bench.contains(interdit),
            "W18-06 : motif interdit `{interdit}` dans le banc `cpu_bus`"
        );
    }
    for horloge in HORLOGES_INTERDITES {
        assert!(
            !bench.contains(horloge),
            "W18-06 : aucune horloge système directe `{horloge}` dans le banc"
        );
    }
    assert!(
        !bench.contains("thread_rng") && !bench.contains("rand::"),
        "W18-06 : aucune génération aléatoire dans le banc"
    );
}
