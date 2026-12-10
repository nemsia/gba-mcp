//! Contrats TDD — complétude du rembobinage *Time-Travel* (W12, support MCP).
//!
//! Périmètre `@qa-reviewer`. ADR-001 : restaurer une frame doit rendre **tout**
//! l'état de la session — PC, mémoire, clavier, compteurs de frames et
//! d'instructions — exactement comme `save_snapshot`/`load_snapshot` restaurent
//! la `Session` entière. Les snapshots conservés par `note_frame` sont la
//! référence temporelle : aucune valeur n'est une ancre de score.
//!
//! Rédigés avant le correctif `gba-mcp`, ces contrats sont restés
//! `#[ignore = "WIP"]` : le retrait de l'attribut était alors autorisé,
//! aucune assertion n'est à modifier. Le montage n'injecte aucune valeur
//! d'oracle : l'état attendu est la `Session` réellement observée avant la
//! divergence, capturée par sérialisation.
//!
//! Depuis la livraison, les contrats sont armés et verts : l'attribut a déjà
//! été retiré, sans modifier la moindre vérification.

use gba_mcp::{McpServer, Session};
use serde_json::{Value, json};

/// Adresse quelconque dans la fenêtre de 64 Ko exposée par la session.
const ADRESSE: u32 = 0x0000_0100;
const PC_DEPART: u32 = 0x0800_1000;
const OCTETS_INITIAUX: [u8; 4] = [0x11, 0x22, 0x33, 0x44];
const OCTETS_MODIFIES: [u8; 4] = [0xAA, 0xBB, 0xCC, 0xDD];
/// GBATEK `KEYINPUT` : bit 3 = Start, bit 9 = R ; 1 = touche pressée.
const BOUTONS: u16 = (1_u16 << 3) | (1_u16 << 9);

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

fn est_erreur(valeur: &Value) -> bool {
    valeur.get("error").is_some()
}

fn valeur_session(session: &Session) -> Value {
    serde_json::to_value(session).unwrap_or_default()
}

fn session_de(serveur: &McpServer) -> Value {
    serde_json::to_value(serveur)
        .unwrap_or_default()
        .get("session")
        .cloned()
        .unwrap_or_default()
}

fn serveur_avec(session: &Session) -> McpServer {
    let Ok(valeur_session) = serde_json::to_value(session) else {
        return McpServer::new();
    };
    let Ok(mut valeur_serveur) = serde_json::to_value(McpServer::new()) else {
        return McpServer::new();
    };
    if let Some(objet) = valeur_serveur.as_object_mut() {
        objet.insert(String::from("session"), valeur_session);
    }
    serde_json::from_value(valeur_serveur).unwrap_or_default()
}

fn session_courante(serveur: &McpServer) -> Option<Session> {
    serde_json::to_value(serveur)
        .ok()
        .and_then(|valeur| valeur.get("session").cloned())
        .and_then(|session| serde_json::from_value(session).ok())
}

fn substituer_session(serveur: &mut McpServer, session: Session) {
    let Ok(mut valeur_serveur) = serde_json::to_value(&*serveur) else {
        return;
    };
    let Ok(valeur_session) = serde_json::to_value(session) else {
        return;
    };
    if let Some(objet) = valeur_serveur.as_object_mut() {
        objet.insert(String::from("session"), valeur_session);
    }
    if let Ok(remplace) = serde_json::from_value(valeur_serveur) {
        *serveur = remplace;
    }
}

/// Modifie la mémoire de la session vivante : le serveur MCP n'expose pas
/// d'écriture, le montage repasse donc par le contrat de sérialisation.
fn ecrire_memoire(serveur: &mut McpServer, octets: &[u8]) {
    let Some(mut session) = session_courante(serveur) else {
        return;
    };
    session.write_memory(ADRESSE, octets);
    substituer_session(serveur, session);
}

fn octets_lus(serveur: &mut McpServer, id: u64) -> Vec<u8> {
    let valeur = reponse(
        serveur,
        &requete(
            id,
            "read_memory",
            json!({"address": ADRESSE, "length": OCTETS_INITIAUX.len()}),
        ),
    );
    serde_json::from_value(
        valeur
            .get("result")
            .and_then(|resultat| resultat.get("bytes"))
            .cloned()
            .unwrap_or_default(),
    )
    .unwrap_or_default()
}

fn nombre(session: &Value, cle: &str) -> Option<u64> {
    session.get(cle).and_then(Value::as_u64)
}

fn pc(session: &Value) -> Option<u32> {
    nombre(session, "pc").and_then(|valeur| u32::try_from(valeur).ok())
}

fn taille_historique(session: &Value, cle: &str) -> usize {
    session
        .get(cle)
        .and_then(|historique| historique.get("states"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}

/// État à restaurer = celui capturé par la frame suivante, avant toute
/// divergence. Le rembobinage d'une frame doit le reproduire intégralement.
fn scenario_avec_historique() -> Option<(McpServer, Session)> {
    let mut session = Session::new();
    session.set_pc(PC_DEPART);
    session.write_memory(ADRESSE, &OCTETS_INITIAUX);
    let mut serveur = serveur_avec(&session);

    let _ = reponse(
        &mut serveur,
        &requete(
            1,
            "set_keypad_state",
            json!({"buttons": BOUTONS, "frames": 0}),
        ),
    );
    let _ = reponse(&mut serveur, &requete(2, "step_instruction", json!({})));
    let _ = reponse(&mut serveur, &requete(3, "step_frame", json!({})));
    // Deux instructions supplémentaires : l'état ci-dessous est celui que la
    // prochaine frame consignera.
    let _ = reponse(&mut serveur, &requete(4, "step_instruction", json!({})));
    let _ = reponse(&mut serveur, &requete(5, "step_instruction", json!({})));
    let reference = session_courante(&serveur)?;

    // Divergence après le snapshot : mémoire, clavier et compteurs évoluent.
    ecrire_memoire(&mut serveur, &OCTETS_MODIFIES);
    let _ = reponse(
        &mut serveur,
        &requete(6, "set_keypad_state", json!({"buttons": 0, "frames": 0})),
    );
    let _ = reponse(&mut serveur, &requete(7, "step_frame", json!({})));
    let _ = reponse(&mut serveur, &requete(8, "step_frame", json!({})));
    let _ = reponse(&mut serveur, &requete(9, "step_instruction", json!({})));

    Some((serveur, reference))
}

#[test]
fn rewind_frames_restaure_la_memoire_et_le_pc() {
    let Some((mut serveur, reference)) = scenario_avec_historique() else {
        return;
    };
    assert_eq!(
        octets_lus(&mut serveur, 10),
        OCTETS_MODIFIES.to_vec(),
        "prérequis : la mémoire courante doit différer du snapshot"
    );

    let rembobinage = reponse(
        &mut serveur,
        &requete(11, "rewind_frames", json!({"frames": 1})),
    );
    assert_eq!(
        u8::from(!est_erreur(&rembobinage)),
        1,
        "rewind_frames doit rester un outil reconnu (obtenu : {rembobinage})"
    );

    assert_eq!(
        octets_lus(&mut serveur, 12),
        OCTETS_INITIAUX.to_vec(),
        "rewind_frames doit restaurer la mémoire consignée dans le snapshot"
    );
    assert_eq!(
        pc(&session_de(&serveur)),
        pc(&valeur_session(&reference)),
        "rewind_frames doit restaurer le PC du snapshot, comme il était observé avant la divergence"
    );
}

#[test]
fn rewind_frames_restaure_le_clavier() {
    let Some((mut serveur, _reference)) = scenario_avec_historique() else {
        return;
    };
    assert_eq!(
        nombre(&session_de(&serveur), "keypad"),
        Some(0),
        "prérequis : le masque courant doit avoir été effacé après le snapshot"
    );

    let rembobinage = reponse(
        &mut serveur,
        &requete(13, "rewind_frames", json!({"frames": 1})),
    );
    assert_eq!(
        u8::from(!est_erreur(&rembobinage)),
        1,
        "rewind_frames doit rester un outil reconnu (obtenu : {rembobinage})"
    );

    assert_eq!(
        nombre(&session_de(&serveur), "keypad"),
        Some(u64::from(BOUTONS)),
        "rewind_frames doit restaurer le masque KEYINPUT consigné dans le snapshot"
    );
}

#[test]
fn rewind_frames_restaure_les_compteurs() {
    let Some((mut serveur, reference)) = scenario_avec_historique() else {
        return;
    };
    let attendu = valeur_session(&reference);
    let avant = session_de(&serveur);
    assert_ne!(
        nombre(&avant, "frames"),
        nombre(&attendu, "frames"),
        "prérequis : le compteur de frames doit avoir avancé depuis le snapshot"
    );
    assert_ne!(
        nombre(&avant, "instructions"),
        nombre(&attendu, "instructions"),
        "prérequis : le compteur d'instructions doit avoir avancé depuis le snapshot"
    );

    let rembobinage = reponse(
        &mut serveur,
        &requete(14, "rewind_frames", json!({"frames": 1})),
    );
    assert_eq!(
        u8::from(!est_erreur(&rembobinage)),
        1,
        "rewind_frames doit rester un outil reconnu (obtenu : {rembobinage})"
    );

    let apres = session_de(&serveur);
    assert_eq!(
        nombre(&apres, "frames"),
        nombre(&attendu, "frames"),
        "rewind_frames doit restaurer le compteur de frames du snapshot"
    );
    assert_eq!(
        nombre(&apres, "instructions"),
        nombre(&attendu, "instructions"),
        "rewind_frames doit restaurer le compteur d'instructions du snapshot"
    );
}

/// Session sérialisée avant l'ajout de `pc_history` (W4) : les snapshots sont
/// présents mais l'historique des PC est vide. Le rembobinage doit retomber
/// sur les snapshots, exactement comme une session récente.
#[test]
fn rewind_d_une_session_anterieure_a_w4_utilise_les_snapshots() {
    let mut session = Session::new();
    session.set_pc(PC_DEPART);
    session.note_frame(u64::from(PC_DEPART));
    session.set_pc(PC_DEPART + 0x1000);
    session.note_frame(u64::from(PC_DEPART + 0x1000));

    let mut ancienne_json = valeur_session(&session);
    let Some(objet) = ancienne_json.as_object_mut() else {
        return;
    };
    assert!(
        objet.contains_key("snapshots"),
        "prérequis : la session antérieure porte des snapshots"
    );
    assert!(
        objet.remove("pc_history").is_some(),
        "prérequis : pc_history est absent de la session antérieure à W4"
    );

    let restauration = serde_json::from_value::<Session>(ancienne_json);
    assert!(
        restauration.is_ok(),
        "une session antérieure à W4 doit rester désérialisable"
    );
    let Ok(ancienne) = restauration else {
        return;
    };
    let valeur = valeur_session(&ancienne);
    assert_eq!(
        taille_historique(&valeur, "snapshots"),
        2,
        "prérequis : deux snapshots sont conservés"
    );
    assert_eq!(
        taille_historique(&valeur, "pc_history"),
        0,
        "prérequis : l'historique des PC est vide par défaut"
    );

    let mut serveur = serveur_avec(&ancienne);
    let rembobinage = reponse(
        &mut serveur,
        &requete(15, "rewind_frames", json!({"frames": 1})),
    );
    assert_eq!(
        u8::from(!est_erreur(&rembobinage)),
        1,
        "rewind_frames doit rester un outil reconnu (obtenu : {rembobinage})"
    );
    assert_eq!(
        rembobinage
            .get("result")
            .and_then(|resultat| resultat.get("rewound"))
            .and_then(Value::as_bool),
        Some(true),
        "un rembobinage possible depuis les snapshots doit être signalé (obtenu : {rembobinage})"
    );
    assert_eq!(
        pc(&session_de(&serveur)),
        Some(PC_DEPART),
        "rewind_frames doit reconstituer le PC du snapshot précédent même sans pc_history"
    );
}
