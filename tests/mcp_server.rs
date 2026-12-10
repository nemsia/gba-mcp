//! Contrats TDD — serveur MCP JSON-RPC (S4-04, vague W4).
//!
//! Périmètre `@qa-reviewer`. Le serveur doit rester une **fonction pure** de la
//! requête JSON-RPC 2.0 et de la [`Session`] : ni socket, ni fichier, ni
//! horloge système, ni aléa. Les outils vérifiés sont ceux du cadrage W4 :
//! `get_cpu_state`, `read_memory`, `disassemble_at`, `step_instruction`,
//! `step_frame`, `rewind_frames`, `set_keypad_state`, `save_snapshot` et
//! `load_snapshot`.
//!
//! Les valeurs choisies (adresse ROM arbitraire, opcode `MOV r0, #0x42`,
//! demi-mot `BX lr`) servent uniquement à rendre l'observation discriminante :
//! elles ne sont des ancres d'aucune suite de référence. Le masque clavier
//! utilise les bits GBATEK `KEYINPUT` 3 (Start) et 9 (R), jamais une touche
//! particulière privilégiée.
//!
//! Rédigés avant toute implémentation, ces contrats sont restés
//! `#[ignore = "WIP"]` jusqu'à la branche `feat/mcp-server` : seul le retrait
//! de l'attribut est alors autorisé, aucune assertion n'est à modifier.
//!
//! Depuis la livraison, les contrats sont armés et verts : l'attribut a déjà
//! été retiré, sans modifier la moindre vérification.
//!
//! ## Révision F1 (PR A de la vague W5, décision du Chef de Projet)
//!
//! `rpc_save_et_load_snapshot_deterministes` comparait l'enveloppe entière de
//! deux sauvegardes dont les ids de transport diffèrent (20 puis 21). Cela
//! contraignait `save_snapshot`/`load_snapshot` à répondre avec `params.id`
//! (`"depart"`) au lieu de l'id de transport, en entorse à JSON-RPC 2.0 §4.2.
//! La comparaison porte désormais sur le seul champ `result` ; un contrat
//! additionnel vérifie explicitement l'écho de l'id de transport pour les deux
//! outils, comme le font déjà les autres outils du serveur. Aucune autre
//! assertion de ce fichier n'est touchée.

use gba_mcp::{McpServer, Session};
use serde_json::{Map, Value, json};

/// Adresse ROM quelconque dans la fenêtre cartouche (aucune signification de
/// score) : le PC injecté doit être restitué tel quel.
const PC_INJECTE: u32 = 0x0800_1234;
/// Adresse dans la fenêtre de 64 Ko exposée par la `Session`.
const ADRESSE_MEMOIRE: u32 = 0x0000_0100;
const OCTETS_ECRITS: [u8; 4] = [0x11, 0x22, 0x33, 0x44];
/// `MOV r0, #0x42` (ARM, déjà vérifié par `tests/mcp_disassembler.rs`).
const MOT_ARM: u32 = 0xE3A0_0042;
/// `BX lr` (Thumb, déjà vérifié par `tests/mcp_disassembler.rs`).
const DEMI_MOT_THUMB: u16 = 0x4770;
const ADRESSE_ARM: u32 = 0x0000_0200;
const ADRESSE_THUMB: u32 = 0x0000_0210;
/// GBATEK `KEYINPUT` : bit 3 = Start, bit 9 = R ; 1 = touche pressée dans la
/// convention de la `Session`.
const BOUTONS: u16 = (1_u16 << 3) | (1_u16 << 9);

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires : les interdits sont cités en commentaire pour être
/// documentés, seuls les usages réels doivent être vérifiés.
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

/// Compare les mnémoniques indépendamment de la casse, des espaces et des
/// virgules : la ponctuation n'est pas une spécification matérielle, le
/// mnémonique, les registres et l'immédiat le sont.
fn compacte(texte: &str) -> String {
    texte
        .to_lowercase()
        .chars()
        .filter(|caractere| !caractere.is_whitespace() && *caractere != ',')
        .collect()
}

fn contient(texte: &str, motif: &str) -> bool {
    compacte(texte).contains(&compacte(motif))
}

/// Session de référence : PC, mémoire et deux snapshots distincts.
fn session_avec_etat() -> Session {
    let mut session = Session::new();
    session.set_pc(PC_INJECTE);
    session.write_memory(ADRESSE_MEMOIRE, &OCTETS_ECRITS);
    session.note_frame(11);
    session.set_pc(PC_INJECTE + 0x1000);
    session.note_frame(22);
    session.set_pc(PC_INJECTE);
    session
}

/// Attache une session au serveur par le contrat de sérialisation (le serveur
/// est une structure d'état sérialisable, ADR Time-Travel). Un échec de
/// sérialisation renvoie un serveur vierge : les assertions échouent alors
/// naturellement, sans aucune panique.
fn serveur_avec(session: &Session) -> McpServer {
    let Ok(valeur_session) = serde_json::to_value(session) else {
        return McpServer::new();
    };
    let mut objet = Map::new();
    objet.insert(String::from("session"), valeur_session);
    serde_json::from_value(Value::Object(objet)).unwrap_or_default()
}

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

fn resultat(serveur: &mut McpServer, texte: &str) -> Value {
    reponse(serveur, texte)
        .get("result")
        .cloned()
        .unwrap_or_default()
}

fn valeur_serveur(serveur: &McpServer) -> Value {
    serde_json::to_value(serveur).unwrap_or_default()
}

fn valeur_session(serveur: &McpServer) -> Value {
    valeur_serveur(serveur)
        .get("session")
        .cloned()
        .unwrap_or_default()
}

/// PC observé, quelle que soit la forme choisie par l'implémentation : nombre
/// nu, champ `pc`, ou état CPU imbriqué.
fn pc_de(valeur: &Value) -> Option<u64> {
    if let Some(nombre) = valeur.as_u64() {
        return Some(nombre);
    }
    for cle in ["pc", "PC", "program_counter"] {
        if let Some(nombre) = valeur.get(cle).and_then(Value::as_u64) {
            return Some(nombre);
        }
    }
    for cle in ["result", "cpu_state", "state", "cpu"] {
        if let Some(interne) = valeur.get(cle) {
            if let Some(nombre) = pc_de(interne) {
                return Some(nombre);
            }
        }
    }
    None
}

/// Octets observés, sous forme de tableau JSON ou de chaîne hexadécimale.
fn octets_de(valeur: &Value) -> Vec<u8> {
    if let Some(tableau) = valeur.as_array() {
        return serde_json::from_value(Value::Array(tableau.clone())).unwrap_or_default();
    }
    if let Some(texte) = valeur.as_str() {
        let brut = texte.strip_prefix("0x").unwrap_or(texte);
        let mut octets = Vec::new();
        for paire in brut.as_bytes().chunks(2) {
            let chaine = std::str::from_utf8(paire).unwrap_or_default();
            if let Ok(octet) = u8::from_str_radix(chaine, 16) {
                octets.push(octet);
            }
        }
        return octets;
    }
    Vec::new()
}

fn donnees_de(resultat: &Value) -> Value {
    for cle in ["memory", "bytes", "data", "value", "result"] {
        if let Some(interne) = resultat.get(cle) {
            return interne.clone();
        }
    }
    resultat.clone()
}

fn texte_de(valeur: &Value) -> String {
    if let Some(texte) = valeur.as_str() {
        return String::from(texte);
    }
    for cle in ["mnemonic", "disassembly", "text", "instruction", "result"] {
        if let Some(interne) = valeur.get(cle) {
            let texte = texte_de(interne);
            if !texte.is_empty() {
                return texte;
            }
        }
    }
    String::new()
}

fn boutons_de(valeur: &Value) -> Option<u64> {
    for cle in ["keypad", "keyinput", "KEYINPUT", "input"] {
        if let Some(interne) = valeur.get(cle) {
            if let Some(nombre) = interne.as_u64() {
                return Some(nombre);
            }
            if let Some(texte) = interne.as_str() {
                let brut = texte.strip_prefix("0x").unwrap_or(texte);
                if let Ok(nombre) = u64::from_str_radix(brut, 16) {
                    return Some(nombre);
                }
            }
        }
    }
    for cle in ["session", "cpu_state", "state"] {
        if let Some(interne) = valeur.get(cle) {
            if let Some(nombre) = boutons_de(interne) {
                return Some(nombre);
            }
        }
    }
    None
}

fn est_erreur(reponse: &Value) -> bool {
    reponse.get("error").is_some()
}

#[test]
fn rpc_enveloppe_json_rpc_2_0_et_id_conserve() {
    let mut serveur = McpServer::new();
    for id in [1_u64, 42, 9001] {
        let brut = serveur.handle(&requete(id, "get_cpu_state", json!({})));
        let valeur: Value = serde_json::from_str(&brut).unwrap_or_default();

        assert_eq!(
            valeur.get("jsonrpc").and_then(Value::as_str),
            Some("2.0"),
            "toute réponse doit annoncer jsonrpc = 2.0 (id {id}, obtenu : {brut})"
        );
        assert_eq!(
            valeur.get("id").cloned(),
            Some(json!(id)),
            "la réponse doit reprendre exactement l'id de la requête {id} (obtenu : {brut})"
        );
        assert_eq!(
            u8::from(valeur.get("result").is_some() ^ est_erreur(&valeur)),
            1,
            "une réponse porte result ou error, mais jamais les deux (id {id})"
        );
    }
}

#[test]
fn rpc_get_cpu_state_restitue_le_pc_injecte() {
    let mut serveur = serveur_avec(&session_avec_etat());
    let valeur = resultat(&mut serveur, &requete(7, "get_cpu_state", json!({})));
    assert_eq!(
        pc_de(&valeur),
        Some(u64::from(PC_INJECTE)),
        "get_cpu_state doit restituer le PC injecté {PC_INJECTE:#010x} (obtenu : {valeur})"
    );
}

#[test]
fn rpc_read_memory_restitue_les_octets_ecrits() {
    let mut serveur = serveur_avec(&session_avec_etat());
    let valeur = resultat(
        &mut serveur,
        &requete(
            8,
            "read_memory",
            json!({"address": ADRESSE_MEMOIRE, "length": OCTETS_ECRITS.len()}),
        ),
    );
    assert_eq!(
        octets_de(&donnees_de(&valeur)),
        OCTETS_ECRITS.to_vec(),
        "read_memory doit restituer les octets écrits à {ADRESSE_MEMOIRE:#010x} (obtenu : {valeur})"
    );
}

#[test]
fn rpc_disassemble_at_utilise_le_desassembleur_de_reference() {
    let mut session = Session::new();
    session.write_memory(ADRESSE_ARM, &MOT_ARM.to_le_bytes());
    session.write_memory(ADRESSE_THUMB, &DEMI_MOT_THUMB.to_le_bytes());
    let mut serveur = serveur_avec(&session);

    let arm = texte_de(&resultat(
        &mut serveur,
        &requete(
            9,
            "disassemble_at",
            json!({"address": ADRESSE_ARM, "thumb": false}),
        ),
    ));
    let attendu_arm = gba_mcp::disassemble_arm(MOT_ARM);
    assert_eq!(
        u8::from(contient(&arm, &attendu_arm)),
        1,
        "disassemble_at ARM doit renvoyer la mnémonique de disassemble_arm (attendu : {attendu_arm}, obtenu : {arm})"
    );

    let thumb = texte_de(&resultat(
        &mut serveur,
        &requete(
            10,
            "disassemble_at",
            json!({"address": ADRESSE_THUMB, "thumb": true}),
        ),
    ));
    let attendu_thumb = gba_mcp::disassemble_thumb(DEMI_MOT_THUMB);
    assert_eq!(
        u8::from(contient(&thumb, &attendu_thumb)),
        1,
        "disassemble_at Thumb doit renvoyer la mnémonique de disassemble_thumb (attendu : {attendu_thumb}, obtenu : {thumb})"
    );
}

#[test]
fn rpc_step_instruction_et_step_frame_avancent_la_session() {
    let mut serveur = serveur_avec(&session_avec_etat());

    let avant = resultat(&mut serveur, &requete(11, "get_cpu_state", json!({})));
    let pc_avant = pc_de(&avant);
    let reponse_pas = reponse(&mut serveur, &requete(12, "step_instruction", json!({})));
    assert_eq!(
        u8::from(!est_erreur(&reponse_pas)),
        1,
        "step_instruction doit être un outil reconnu (obtenu : {reponse_pas})"
    );
    let apres = resultat(&mut serveur, &requete(13, "get_cpu_state", json!({})));
    assert_ne!(
        pc_de(&apres),
        pc_avant,
        "step_instruction doit faire progresser le PC de la session"
    );
    assert_ne!(
        valeur_session(&serveur),
        serde_json::to_value(session_avec_etat()).unwrap_or_default(),
        "l'état sérialisé de la session doit différer après un pas d'instruction"
    );

    let etat_avant = valeur_session(&serveur);
    let reponse_frame = reponse(&mut serveur, &requete(14, "step_frame", json!({})));
    assert_eq!(
        u8::from(!est_erreur(&reponse_frame)),
        1,
        "step_frame doit être un outil reconnu (obtenu : {reponse_frame})"
    );
    assert_ne!(
        valeur_session(&serveur),
        etat_avant,
        "step_frame doit faire progresser l'état de la session d'une frame"
    );
}

#[test]
fn rpc_rewind_frames_restaure_le_snapshot_attendu() {
    let mut session = Session::new();
    session.set_pc(0x0800_4000);
    session.note_frame(1);
    session.set_pc(0x0800_8000);
    session.note_frame(2);
    let mut serveur = serveur_avec(&session);

    let avant = resultat(&mut serveur, &requete(15, "get_cpu_state", json!({})));
    let reponse_rewind = reponse(
        &mut serveur,
        &requete(16, "rewind_frames", json!({"frames": 1})),
    );
    assert_eq!(
        u8::from(!est_erreur(&reponse_rewind)),
        1,
        "rewind_frames doit être un outil reconnu (obtenu : {reponse_rewind})"
    );
    let apres = resultat(&mut serveur, &requete(17, "get_cpu_state", json!({})));
    assert_eq!(
        pc_de(&apres),
        Some(0x0800_4000),
        "rewind_frames(1) doit restaurer le PC du snapshot précédent (obtenu : {apres})"
    );
    assert_ne!(
        pc_de(&apres),
        pc_de(&avant),
        "le rembobinage doit modifier l'état courant observé"
    );
}

#[test]
fn rpc_set_keypad_state_conserve_les_boutons() {
    let mut serveur = serveur_avec(&Session::new());
    let reponse_clavier = reponse(
        &mut serveur,
        &requete(
            18,
            "set_keypad_state",
            json!({"buttons": BOUTONS, "frames": 3}),
        ),
    );
    assert_eq!(
        u8::from(!est_erreur(&reponse_clavier)),
        1,
        "set_keypad_state doit être un outil reconnu (obtenu : {reponse_clavier})"
    );
    assert_eq!(
        boutons_de(&valeur_serveur(&serveur)),
        Some(u64::from(BOUTONS)),
        "le masque KEYINPUT {BOUTONS:#06x} doit être conservé dans l'état sérialisé"
    );

    let _ = reponse(&mut serveur, &requete(19, "step_frame", json!({})));
    assert_eq!(
        boutons_de(&valeur_serveur(&serveur)),
        Some(u64::from(BOUTONS)),
        "le masque clavier doit survivre à une frame supplémentaire"
    );
}

#[test]
fn rpc_save_et_load_snapshot_deterministes() {
    let session = session_avec_etat();
    let mut serveur = serveur_avec(&session);
    let avant = valeur_session(&serveur);
    let parametres = json!({"id": "depart", "label": "depart"});

    let premier = reponse(
        &mut serveur,
        &requete(20, "save_snapshot", parametres.clone()),
    );
    let second = reponse(
        &mut serveur,
        &requete(21, "save_snapshot", parametres.clone()),
    );
    assert_eq!(
        u8::from(!est_erreur(&premier)),
        1,
        "save_snapshot doit être un outil reconnu (obtenu : {premier})"
    );
    // Correction F1 : JSON-RPC 2.0 §4.2 impose l'id de transport en réponse.
    // Les ids 20 et 21 diffèrent : comparer les enveloppes entières forcerait
    // `save_snapshot` à échoer `params.id` ("depart"). Seul `result` est
    // déterministe et doit être comparé ici ; l'écho de l'id est vérifié par le
    // contrat dédié ci-dessous.
    assert_eq!(
        second.get("result").cloned().unwrap_or_default(),
        premier.get("result").cloned().unwrap_or_default(),
        "deux sauvegardes du même état doivent renvoyer le même result (les ids de transport diffèrent)"
    );
    assert_eq!(
        valeur_session(&serveur),
        avant,
        "save_snapshot ne doit pas modifier l'état courant"
    );

    let charge = reponse(&mut serveur, &requete(22, "load_snapshot", parametres));
    assert_eq!(
        u8::from(!est_erreur(&charge)),
        1,
        "load_snapshot doit être un outil reconnu (obtenu : {charge})"
    );
    assert_eq!(
        valeur_session(&serveur),
        avant,
        "load_snapshot doit restaurer exactement l'état sauvegardé"
    );
}

/// Contrat additionnel de la révision F1 (vague W5) : `save_snapshot` et
/// `load_snapshot` doivent échoer l'id de transport, exactement comme les autres
/// outils déjà couverts par `rpc_enveloppe_json_rpc_2_0_et_id_conserve`.
#[test]
fn rpc_save_et_load_snapshot_echouent_l_id_de_transport() {
    let session = session_avec_etat();
    let mut serveur = serveur_avec(&session);
    // `params.id` est une chaîne : aucun risque de confondre la valeur de
    // paramètre avec l'id numérique transporté par l'enveloppe (§4.2).
    let parametres = json!({"id": "depart", "label": "depart"});
    for (id, outil) in [(23_u64, "save_snapshot"), (24_u64, "load_snapshot")] {
        let valeur = reponse(&mut serveur, &requete(id, outil, parametres.clone()));
        assert_eq!(
            valeur.get("id").cloned(),
            Some(json!(id)),
            "JSON-RPC 2.0 §4.2 : {outil} doit reprendre l'id de transport {id}, pas params.id (obtenu : {valeur})"
        );
        assert_eq!(
            u8::from(!est_erreur(&valeur)),
            1,
            "{outil} doit rester un outil reconnu (obtenu : {valeur})"
        );
    }
}

#[test]
fn mcp_garde_serde_et_serveur_sans_effet_de_bord() {
    let session = session_avec_etat();
    let serialisation = serde_json::to_string(&session);
    assert!(
        serialisation.is_ok(),
        "la Session doit rester sérialisable en JSON (Time-Travel)"
    );
    let Ok(texte) = serialisation else {
        return;
    };
    let restauration = serde_json::from_str::<Session>(&texte);
    assert!(
        restauration.is_ok(),
        "la Session doit rester désérialisable en JSON"
    );
    let Ok(restauree) = restauration else {
        return;
    };
    assert_eq!(
        serde_json::to_value(&restauree).unwrap_or_default(),
        serde_json::to_value(&session).unwrap_or_default(),
        "l'aller-retour serde doit conserver PC, mémoire, snapshots et clavier"
    );

    let code = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    for interdit in [
        ".unwrap(",
        ".expect(",
        "panic!",
        "std::time::Instant",
        "Instant::now",
        "SystemTime",
        "rand::",
        "std::net",
        "TcpStream",
        "UdpSocket",
        "reqwest",
        "std::fs",
        "File::open",
        "unsafe",
        "suite.gba",
        "KEY_A",
    ] {
        assert_eq!(
            u8::from(code.contains(interdit)),
            0,
            "gba-mcp ne doit pas introduire {interdit} dans le serveur MCP"
        );
    }
    assert_eq!(
        u8::from(code.contains("serde::Serialize") && code.contains("serde::Deserialize")),
        1,
        "l'état du serveur et de la session doit dériver Serialize et Deserialize"
    );
}
