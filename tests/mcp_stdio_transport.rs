//! Contrats TDD — transport MCP stdio du poste de développement (note « Option B », lot T1).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/mcp-poste-dev-tdd`. Aucun crate, aucun manifeste, aucun script, aucun
//! document, aucun test existant et aucune zone LEDGER n'est touché.
//!
//! # Dette cadrée
//!
//! `McpServer::handle` est aujourd'hui un processeur JSON-RPC 2.0 pur : dix
//! outils, quatre codes d'erreur normaux (`-32700`, `-32600`, `-32601`,
//! `-32602`) et aucun effet de bord extérieur. Il n'existe ni binaire serveur,
//! ni protocole `initialize` / `notifications/initialized` / `ping` /
//! `tools/list` / `tools/call`, ni point d'E/S injectable. Les contrats ci-dessous
//! sont donc **rouges** sur la base `9525748` : c'est leur état exigé avant
//! toute implémentation. Seul le retrait des `#[ignore = "WIP"]` sera autorisé
//! après livraison, sans modification d'assertion.
//!
//! # Sources des attentes
//!
//! Protocole : JSON-RPC 2.0 et schéma MCP (`initialize`, `ping`, `tools/list`,
//! `tools/call`). Les formes de réponse sont vérifiées, jamais une valeur
//! d'émulation : aucun PC, cycle, score, ancre ni décompte de gate n'est recopié.
//! `initialize` ne doit pas réinitialiser la session : l'état observable par
//! `get_cpu_state` avant et après doit être identique.
//!
//! Les API absentes (`run_io`, enveloppes MCP) sont vérifiées par inspection du
//! texte source, exactement comme `tests/w15_tt_producers.rs` et
//! `tests/w16_audio_trace.rs` le font pour les points non encore livrés. Les
//! API existantes (`handle`) sont testées comportementalement.

use gba_mcp::McpServer;
use serde_json::{Value, json};

/// Outils déjà présents, énumérés un par un (pas de décompte recopié).
const OUTILS_ACTUELS: [&str; 10] = [
    "get_cpu_state",
    "read_memory",
    "disassemble_at",
    "inspect_oam_sprites",
    "step_instruction",
    "step_frame",
    "rewind_frames",
    "set_keypad_state",
    "save_snapshot",
    "load_snapshot",
];

/// Outils cibles du poste de développement, ajoutés par les lots T1/T2.
const OUTILS_CIBLES: [&str; 6] = [
    "write_memory",
    "capture_screen",
    "set_breakpoint",
    "clear_breakpoint",
    "list_breakpoints",
    "continue",
];

fn requete(id: u64, methode: &str, parametres: Value) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": methode,
        "params": parametres,
    })
    .to_string()
}

fn reponse(serveur: &mut McpServer, texte: &str) -> Value {
    serde_json::from_str(&serveur.handle(texte)).unwrap_or_default()
}

fn code_erreur(valeur: &Value) -> Option<i64> {
    valeur.get("error")?.get("code")?.as_i64()
}

/// PC rapporté par `get_cpu_state`, directement ou dans une enveloppe
/// `tools/call` : la forme de transport ne doit pas modifier la donnée.
fn pc_rapporte(valeur: &Value) -> Option<u64> {
    valeur
        .get("pc")
        .or_else(|| valeur.get("result")?.get("pc"))
        .and_then(Value::as_u64)
}

/// Tous les fichiers Rust d'un dossier, récursivement (aucune ROM ouverte).
fn sources_sous(relatif: &str) -> Vec<String> {
    fn visiter(chemin: &std::path::Path, sortie: &mut Vec<String>) {
        let Ok(entrees) = std::fs::read_dir(chemin) else {
            return;
        };
        for entree in entrees.flatten() {
            let chemin_enfant = entree.path();
            if chemin_enfant.is_dir() {
                visiter(&chemin_enfant, sortie);
            } else if chemin_enfant.extension().and_then(|e| e.to_str()) == Some("rs") {
                sortie.push(std::fs::read_to_string(&chemin_enfant).unwrap_or_default());
            }
        }
    }
    let mut sortie = Vec::new();
    visiter(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif),
        &mut sortie,
    );
    sortie
}

/// Signature d'une fonction : texte entre son en-tête et la première accolade.
fn signature(source: &str, marqueur: &str) -> String {
    let Some(debut) = source.find(marqueur) else {
        return String::new();
    };
    let suite = &source[debut..];
    let Some(fin) = suite.find('{') else {
        return suite.to_string();
    };
    suite[..fin].to_string()
}

/// `initialize` doit annoncer le protocole et les capacités **sans** toucher à
/// la session : l'état lu par `get_cpu_state` reste le même de part et d'autre.
fn verifie_initialize_annonce_le_protocole_sans_reinitialiser_la_session() {
    let mut serveur = McpServer::new();
    let initialisation = reponse(
        &mut serveur,
        &requete(1, "initialize", json!({"protocolVersion": "2024-11-05"})),
    );

    assert_eq!(
        initialisation.get("jsonrpc").and_then(Value::as_str),
        Some("2.0"),
        "initialize doit répondre en JSON-RPC 2.0"
    );
    assert_eq!(
        initialisation.get("id").and_then(Value::as_u64),
        Some(1),
        "initialize doit reconduire l'id de transport"
    );
    let resultat = initialisation.get("result").unwrap_or(&Value::Null);
    assert!(
        resultat
            .get("protocolVersion")
            .and_then(Value::as_str)
            .is_some_and(|version| !version.is_empty()),
        "initialize doit annoncer une version de protocole non vide"
    );
    assert!(
        resultat
            .get("capabilities")
            .and_then(|c| c.get("tools"))
            .is_some(),
        "initialize doit annoncer la capacité tools"
    );
    assert!(
        resultat
            .get("serverInfo")
            .and_then(Value::as_object)
            .is_some_and(|info| info.contains_key("name")),
        "initialize doit déclarer serverInfo avec un nom"
    );
    assert!(
        code_erreur(&initialisation).is_none(),
        "initialize ne doit pas renvoyer d'erreur JSON-RPC"
    );

    // Avance réellement la session par l'outil existant, puis compare l'état
    // observable avant/après une seconde initialisation (aucune valeur fixe).
    let pas = reponse(&mut serveur, &requete(2, "step_instruction", json!({})));
    assert!(
        code_erreur(&pas).is_none(),
        "le montage exige un pas d'instruction réussi"
    );
    let avant = pc_rapporte(&reponse(
        &mut serveur,
        &requete(3, "get_cpu_state", json!({})),
    ));
    let _ = reponse(
        &mut serveur,
        &requete(4, "initialize", json!({"protocolVersion": "2024-11-05"})),
    );
    let apres = pc_rapporte(&reponse(
        &mut serveur,
        &requete(5, "get_cpu_state", json!({})),
    ));
    assert!(
        avant.is_some() && avant == apres,
        "initialize ne doit jamais réinitialiser l'état de la session"
    );
}

/// Une notification ne reçoit jamais de réponse : le serveur renvoie une
/// chaîne vide et la requête suivante reste parfaitement cadrée.
fn verifie_notification_initialized_ne_produit_aucune_reponse() {
    let mut serveur = McpServer::new();
    let notification = json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized",
    })
    .to_string();

    let brut = serveur.handle(&notification);
    assert!(
        brut.is_empty(),
        "notifications/initialized est une notification : aucune réponse JSON-RPC ne doit être émise"
    );

    let ping = reponse(&mut serveur, &requete(9, "ping", json!({})));
    assert_eq!(
        ping.get("id").and_then(Value::as_u64),
        Some(9),
        "la notification ne doit pas désynchroniser l'id de transport suivant"
    );
}

/// `ping` est une méthode MCP sans paramètre : résultat exactement `{}`.
fn verifie_ping_repond_avec_un_objet_vide() {
    let mut serveur = McpServer::new();
    let valeur = reponse(&mut serveur, &requete(11, "ping", json!({})));
    assert_eq!(
        valeur.get("result"),
        Some(&json!({})),
        "ping doit répondre avec un résultat vide, sans erreur ni donnée annexe"
    );
    assert_eq!(valeur.get("jsonrpc").and_then(Value::as_str), Some("2.0"));
}

/// `tools/list` doit publier les dix outils existants et les six outils cibles,
/// chacun avec un nom, une description et un schéma d'entrée.
fn verifie_tools_list_publie_les_outils_avec_leur_schema() {
    let mut serveur = McpServer::new();
    let valeur = reponse(&mut serveur, &requete(12, "tools/list", json!({})));
    assert!(
        code_erreur(&valeur).is_none(),
        "tools/list doit être prise en charge par le serveur"
    );
    let outils = valeur
        .get("result")
        .and_then(|resultat| resultat.get("tools"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert!(
        !outils.is_empty(),
        "tools/list doit renvoyer une liste d'outils non vide"
    );

    for nom in OUTILS_ACTUELS.iter().chain(OUTILS_CIBLES.iter()) {
        let entree = outils
            .iter()
            .find(|outil| outil.get("name").and_then(Value::as_str) == Some(*nom));
        assert!(entree.is_some(), "tools/list doit exposer l'outil {nom}");
        let Some(entree) = entree else {
            continue;
        };
        assert!(
            entree
                .get("description")
                .and_then(Value::as_str)
                .is_some_and(|texte| !texte.is_empty()),
            "l'outil {nom} doit porter une description non vide"
        );
        assert!(
            entree
                .get("inputSchema")
                .and_then(Value::as_object)
                .is_some_and(|schema| {
                    schema.get("type").and_then(Value::as_str) == Some("object")
                }),
            "l'outil {nom} doit porter un inputSchema objet"
        );
    }
}

/// `tools/call` délègue à `handle` et enveloppe la donnée en contenu textuel
/// MCP ; le PC renvoyé doit être exactement celui de l'appel direct.
fn verifie_tools_call_delegue_et_enveloppe_le_resultat_en_text() {
    let mut serveur = McpServer::new();
    let direct = reponse(&mut serveur, &requete(20, "get_cpu_state", json!({})));
    let pc_direct = pc_rapporte(&direct);
    assert!(
        pc_direct.is_some(),
        "le montage exige un get_cpu_state direct lisible"
    );

    let appele = reponse(
        &mut serveur,
        &requete(
            21,
            "tools/call",
            json!({"name": "get_cpu_state", "arguments": {}}),
        ),
    );
    assert!(
        code_erreur(&appele).is_none(),
        "tools/call doit transmettre l'appel à l'outil demandé"
    );
    let contenu = appele
        .get("result")
        .and_then(|resultat| resultat.get("content"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        contenu.len(),
        1,
        "tools/call doit envelopper la donnée dans un unique bloc de contenu"
    );
    assert_eq!(
        contenu
            .first()
            .and_then(|bloc| bloc.get("type"))
            .and_then(Value::as_str),
        Some("text"),
        "le contenu renvoyé par tools/call doit être textuel"
    );
    let texte = contenu
        .first()
        .and_then(|bloc| bloc.get("text"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let donnee: Value = serde_json::from_str(texte).unwrap_or_default();
    assert_eq!(
        pc_rapporte(&donnee),
        pc_direct,
        "tools/call doit relayer exactement la donnée produite par handle"
    );
}

/// Les quatre erreurs JSON-RPC 2.0 déjà présentes restent intactes : le
/// transport ne doit pas les réécrire.
fn verifie_erreurs_jsonrpc_standards_sont_conservees() {
    let mut serveur = McpServer::new();
    let cas: [(String, i64); 4] = [
        (String::from("{ cette chaîne n'est pas du JSON"), -32700),
        (json!({"jsonrpc": "2.0", "id": 1}).to_string(), -32600),
        (requete(2, "methode/inexistante", json!({})), -32601),
        (requete(3, "read_memory", json!({"length": 4})), -32602),
    ];
    for (texte, attendu) in cas {
        let valeur = reponse(&mut serveur, &texte);
        assert_eq!(
            code_erreur(&valeur),
            Some(attendu),
            "code d'erreur JSON-RPC attendu pour la requête {texte}"
        );
        assert!(
            valeur.get("result").is_none(),
            "une erreur ne doit jamais être accompagnée d'un résultat"
        );
    }
}

/// Un objet JSON par ligne de stdin : la boucle doit être explicite dans la
/// bibliothèque testable, pas une lecture monolithique dans le binaire.
fn verifie_boucle_stdin_lit_un_objet_json_par_ligne() {
    let mut protocole = String::new();
    for (chemin, source) in [
        ("crates/gba-mcp/src/", sources_sous("crates/gba-mcp/src/")),
        ("crates/gba-app/src/", sources_sous("crates/gba-app/src/")),
    ] {
        for contenu in &source {
            protocole.push_str(contenu);
            protocole.push('\n');
        }
        assert!(
            !source.is_empty(),
            "{chemin} doit contenir le harnais stdio du serveur MCP"
        );
    }
    assert!(
        protocole.contains("stdin"),
        "le transport doit lire l'entrée standard"
    );
    assert!(
        protocole.contains("lines()"),
        "le transport doit itérer ligne par ligne : un objet JSON par ligne"
    );
    assert!(
        protocole.contains("from_str"),
        "chaque ligne doit être décodée comme un objet JSON indépendant"
    );
}

/// `stdout` est réservé au protocole ; les journaux vont sur `stderr`, et le
/// binaire n'est qu'une enveloppe autour de la bibliothèque.
fn verifie_binaire_hote_reserve_stdout_au_protocole() {
    let hote: Vec<String> = sources_sous("crates/gba-app/src/")
        .into_iter()
        .filter(|source| source.contains("fn main"))
        .collect();
    assert!(
        !hote.is_empty(),
        "le poste de développement doit fournir un binaire hôte dans crates/gba-app/src/"
    );
    let logs = hote
        .iter()
        .any(|source| source.contains("stderr") || source.contains("eprintln!"));
    assert!(
        logs,
        "les journaux du binaire hôte doivent aller sur stderr"
    );
    for source in &hote {
        assert!(
            !source.contains("println!"),
            "stdout est réservé aux objets JSON du protocole : aucun println! dans le binaire hôte"
        );
    }
}

/// Testabilité : `run_io` vit dans une bibliothèque et reçoit ses trois flux,
/// afin que les contrats puissent l'exercer sans lancer de processus.
fn verifie_run_io_expose_entree_sortie_et_erreur_injectees() {
    let mut bibliotheques = String::new();
    for dossier in ["crates/gba-mcp/src/", "crates/gba-app/src/"] {
        for source in sources_sous(dossier) {
            bibliotheques.push_str(&source);
            bibliotheques.push('\n');
        }
    }
    let signature = signature(&bibliotheques, "pub fn run_io(");
    assert!(
        !signature.is_empty(),
        "run_io doit être publique dans une bibliothèque testable, pas seulement dans main"
    );
    let compact: String = signature.split_whitespace().collect();
    for param in ["entree", "sortie", "err"] {
        assert!(
            compact.contains(param),
            "run_io doit recevoir le flux {param} injecté"
        );
    }
    assert!(
        compact.contains("Read") && compact.contains("Write"),
        "run_io doit typer ses flux avec std::io::Read / std::io::Write"
    );
    assert!(
        compact.matches("dyn").count() >= 3 && compact.matches("&mut").count() >= 3,
        "run_io doit accepter trois flux mutables dynamiques : entree, sortie et err"
    );
}

/// Point d’entrée unique des contrats TDD de ce fichier : il reste
/// `#[ignore = "WIP"]` jusqu’à la livraison des API attendues, puis le retrait
/// de cet attribut active l’ensemble des vérifications sans rien modifier.
#[test]
#[ignore = "WIP"]
fn contrats_transport_mcp_stdio() {
    verifie_initialize_annonce_le_protocole_sans_reinitialiser_la_session();
    verifie_notification_initialized_ne_produit_aucune_reponse();
    verifie_ping_repond_avec_un_objet_vide();
    verifie_tools_list_publie_les_outils_avec_leur_schema();
    verifie_tools_call_delegue_et_enveloppe_le_resultat_en_text();
    verifie_erreurs_jsonrpc_standards_sont_conservees();
    verifie_boucle_stdin_lit_un_objet_json_par_ligne();
    verifie_binaire_hote_reserve_stdout_au_protocole();
    verifie_run_io_expose_entree_sortie_et_erreur_injectees();
}
