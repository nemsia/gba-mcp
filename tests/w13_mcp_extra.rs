//! Contrats TDD — cas MCP non couverts par `tests/mcp_rewind_state.rs` (W13 #6).
//!
//! Périmètre `@qa-reviewer`. ADR-001 impose un point d'entrée unique dont
//! l'état est intégralement sérialisable (supertrait `Savestate`) : restaurer
//! une frame doit rendre **tout** l'état machine observé, pas seulement le PC.
//! Les trois scénarios ci-dessous ciblent des angles morts distincts :
//!
//! 1. débordement du `RingBuffer` (plus de frames que sa capacité) ;
//! 2. désassemblage MCP d'encodages **indéfinis** ARM/Thumb ;
//! 3. aller-retour `serde` d'une session riche (historique plein, compteurs,
//!    clavier et snapshots nommés) puis rembobinage sur la session restaurée.
//!
//! Aucune valeur d'oracle : les états attendus sont ceux **observés** avant la
//! divergence (capturés par sérialisation) et les mnémoniques attendus sont
//! ceux produits par les fonctions pures `disassemble_arm`/`disassemble_thumb`,
//! elles-mêmes adossées au décodeur de `gba-cpu`. Les encodages indéfinis sont
//! vérifiés par `decode_arm`/`decode_thumb`, source de vérité GBATEK. À la
//! rédaction, aucune
//! assertion existante n'est modifiée ; ces contrats restent `#[ignore = "WIP"]`
//! (état à la rédaction).
//!
//! Depuis la livraison, les contrats sont armés et verts : le retrait de
//! l'attribut a depuis été effectué, sans modifier la moindre vérification.

use gba_cpu::{Instruction, decode_arm, decode_thumb};
use gba_mcp::{McpServer, Session, disassemble_arm, disassemble_thumb};
use serde_json::{Value, json};

/// Fenêtre de 64 Ko exposée par la `Session` (adresses sans signification de score).
const ADRESSE: u32 = 0x0000_0100;
const ADRESSE_ARM: u32 = 0x0000_0200;
const ADRESSE_THUMB: u32 = 0x0000_0210;
const PC_DEPART: u32 = 0x0800_1000;
const OCTETS_INITIAUX: [u8; 4] = [0x11, 0x22, 0x33, 0x44];
const OCTETS_DIVERGENTS: [u8; 4] = [0xAA, 0xBB, 0xCC, 0xDD];
/// GBATEK `KEYINPUT` : bits 3 (Start) et 9 (R) ; 1 = touche pressée.
const BOUTONS: u16 = (1_u16 << 3) | (1_u16 << 9);

/// Nombre de frames consignées : supérieur à toute capacité raisonnable de
/// l'historique, pour que le débordement soit observé et non supposé.
const REMPLISSAGE: usize = 96;
/// Frames consignées après la capture de référence. `rewind_frames(n - 1)`
/// doit retomber sur la première de ces frames, dont l'état est celui capturé.
const FRAMES_DIVERGENCE: u64 = 2;
const PAS_INSTRUCTIONS: u64 = 2;

/// Encodages reconnus comme indéfinis par `gba-cpu` (prérequis vérifié).
const MOT_INDEFINI: u32 = 0x012F_FF30;
const MOT_INDEFINI_APRES: u32 = 0x012F_FF34;
const DEMI_MOT_INDEFINI: u16 = 0xDE00;
const DEMI_MOT_INDEFINI_APRES: u16 = 0xDE01;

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

fn valeur_serveur(serveur: &McpServer) -> Value {
    serde_json::to_value(serveur).unwrap_or_default()
}

fn session_de(serveur: &McpServer) -> Value {
    valeur_serveur(serveur)
        .get("session")
        .cloned()
        .unwrap_or_default()
}

fn session_courante(serveur: &McpServer) -> Option<Session> {
    Some(session_de(serveur)).and_then(|valeur| serde_json::from_value(valeur).ok())
}

/// Attache une session au serveur exclusivement par le contrat de sérialisation
/// (ADR-001 : aucun accès direct aux champs des crates).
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

/// Le serveur MCP n'expose pas d'écriture mémoire : on passe par la `Session`
/// sérialisée, exactement comme dans `tests/mcp_rewind_state.rs`.
fn ecrire_memoire(serveur: &mut McpServer, adresse: u32, octets: &[u8]) {
    let Some(mut session) = session_courante(serveur) else {
        return;
    };
    session.write_memory(adresse, octets);
    substituer_session(serveur, session);
}

fn octets_lus(serveur: &mut McpServer, id: u64, adresse: u32, longueur: usize) -> Vec<u8> {
    let valeur = reponse(
        serveur,
        &requete(
            id,
            "read_memory",
            json!({"address": adresse, "length": longueur}),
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

/// Octets d'une session sérialisée : l'état attendu est lu sur l'état observé,
/// jamais recopié dans une constante d'assertion.
fn octets_de_session(session: &Value, adresse: u32, longueur: usize) -> Vec<u8> {
    let Some(tableau) = session.get("memory").and_then(Value::as_array) else {
        return Vec::new();
    };
    if tableau.is_empty() {
        return Vec::new();
    }
    let debut = usize::try_from(adresse).unwrap_or_default() % tableau.len();
    (0..longueur)
        .filter_map(|decalage| tableau.get(debut.wrapping_add(decalage) % tableau.len()))
        .filter_map(|valeur| valeur.as_u64().and_then(|nombre| u8::try_from(nombre).ok()))
        .collect()
}

fn mnemonic(serveur: &mut McpServer, id: u64, adresse: u32, thumb: bool) -> String {
    let valeur = reponse(
        serveur,
        &requete(
            id,
            "disassemble_at",
            json!({"address": adresse, "thumb": thumb}),
        ),
    );
    valeur
        .get("result")
        .and_then(|resultat| resultat.get("mnemonic"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn nombre(session: &Value, cle: &str) -> Option<u64> {
    session.get(cle).and_then(Value::as_u64)
}

fn taille_historique(session: &Value, cle: &str) -> usize {
    session
        .get(cle)
        .and_then(|historique| historique.get("states"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}

fn sans_erreur(valeur: &Value) -> bool {
    valeur.get("error").is_none()
}

fn rembobine(valeur: &Value) -> bool {
    valeur
        .get("result")
        .and_then(|resultat| resultat.get("rewound"))
        .and_then(Value::as_bool)
        == Some(true)
}

fn rempli_historique(serveur: &mut McpServer) {
    for id in 1..=u64::try_from(REMPLISSAGE).unwrap_or_default() {
        let _ = reponse(serveur, &requete(id, "step_frame", json!({})));
    }
}

fn diverge(serveur: &mut McpServer, id: u64, octets: &[u8], boutons: u16) {
    ecrire_memoire(serveur, ADRESSE, octets);
    let _ = reponse(
        serveur,
        &requete(
            id,
            "set_keypad_state",
            json!({"buttons": boutons, "frames": 0}),
        ),
    );
    for pas in 0..FRAMES_DIVERGENCE {
        let _ = reponse(serveur, &requete(id + 1 + pas, "step_frame", json!({})));
    }
    // Un pas d'instruction après les frames : le compteur doit lui aussi
    // revenir à la valeur consignée, comme dans `tests/mcp_rewind_state.rs`.
    let _ = reponse(
        serveur,
        &requete(id + 1 + FRAMES_DIVERGENCE, "step_instruction", json!({})),
    );
}

fn compare_etat_capture(apres: &Value, avant: &Value, octets_avant: &[u8], contexte: &str) {
    assert_eq!(
        octets_de_session(apres, ADRESSE, octets_avant.len()),
        octets_avant,
        "{contexte} : la mémoire consignée dans le snapshot doit être restaurée"
    );
    for cle in ["pc", "keypad", "frames", "instructions"] {
        assert_eq!(
            nombre(apres, cle),
            nombre(avant, cle),
            "{contexte} : le champ {cle} du snapshot doit être restauré intégralement (ADR-001)"
        );
    }
}

/// Angle mort 1 — le rembobinage reste correct **après** débordement du tampon :
/// les états les plus anciens sont écartés, mais l'état capturé juste avant la
/// divergence est encore dans la fenêtre conservée et doit être restauré.
#[test]
fn rewind_apres_debordement_restaure_l_etat_consigne() {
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
    rempli_historique(&mut serveur);
    for id in 2..=PAS_INSTRUCTIONS + 1 {
        let _ = reponse(&mut serveur, &requete(id, "step_instruction", json!({})));
    }

    let avant = session_de(&serveur);
    let capacite = taille_historique(&avant, "snapshots");
    assert!(
        capacite > 0 && capacite < REMPLISSAGE,
        "prérequis : {REMPLISSAGE} frames consignées doivent déborder le tampon (conservé : {capacite})"
    );
    assert_eq!(
        taille_historique(&avant, "pc_history"),
        capacite,
        "prérequis : snapshots et pc_history conservent le même nombre d'états après débordement"
    );
    let octets_avant = octets_de_session(&avant, ADRESSE, OCTETS_INITIAUX.len());
    assert_eq!(
        octets_avant,
        OCTETS_INITIAUX.to_vec(),
        "prérequis : l'état capturé porte les octets initiaux"
    );
    assert_eq!(
        nombre(&avant, "keypad"),
        Some(u64::from(BOUTONS)),
        "prérequis : l'état capturé porte le masque clavier"
    );

    diverge(&mut serveur, 10, &OCTETS_DIVERGENTS, 0);
    assert_eq!(
        octets_lus(&mut serveur, 20, ADRESSE, OCTETS_INITIAUX.len()),
        OCTETS_DIVERGENTS.to_vec(),
        "prérequis : la mémoire courante diffère de l'état capturé"
    );
    let courant = session_de(&serveur);
    assert_ne!(
        nombre(&courant, "keypad"),
        nombre(&avant, "keypad"),
        "prérequis : le masque clavier courant diffère de l'état capturé"
    );

    let rembobinage = reponse(
        &mut serveur,
        &requete(
            21,
            "rewind_frames",
            json!({"frames": FRAMES_DIVERGENCE - 1}),
        ),
    );
    assert!(
        sans_erreur(&rembobinage),
        "rewind_frames doit rester reconnu (obtenu : {rembobinage})"
    );
    assert!(
        rembobine(&rembobinage),
        "un état conservé après débordement doit être rembobinable (obtenu : {rembobinage})"
    );

    let apres = session_de(&serveur);
    compare_etat_capture(&apres, &avant, &octets_avant, "après débordement");
    assert_eq!(
        octets_lus(&mut serveur, 22, ADRESSE, OCTETS_INITIAUX.len()),
        octets_avant,
        "read_memory doit confirmer la mémoire restaurée après débordement"
    );
}

/// Angle mort 2 — `disassemble_at` doit rester une projection fidèle du
/// décodeur pur sur des encodages **indéfinis**, y compris après un rembobinage
/// qui doit retrouver l'octet anciennement consigné en mémoire.
#[test]
fn rewind_retrouve_les_opcodes_indefinis_via_mcp() {
    assert!(
        matches!(decode_arm(MOT_INDEFINI), Instruction::Undecoded(_))
            && matches!(decode_arm(MOT_INDEFINI_APRES), Instruction::Undecoded(_)),
        "prérequis : les deux mots ARM sont indéfinis selon gba-cpu"
    );
    assert!(
        matches!(decode_thumb(DEMI_MOT_INDEFINI), Instruction::Undecoded(_))
            && matches!(
                decode_thumb(DEMI_MOT_INDEFINI_APRES),
                Instruction::Undecoded(_)
            ),
        "prérequis : les deux demi-mots Thumb sont indéfinis selon gba-cpu"
    );

    let mut session = Session::new();
    session.set_pc(PC_DEPART);
    session.write_memory(ADRESSE_ARM, &MOT_INDEFINI.to_le_bytes());
    session.write_memory(ADRESSE_THUMB, &DEMI_MOT_INDEFINI.to_le_bytes());
    let mut serveur = serveur_avec(&session);

    let arm_avant = mnemonic(&mut serveur, 1, ADRESSE_ARM, false);
    let thumb_avant = mnemonic(&mut serveur, 2, ADRESSE_THUMB, true);
    assert_eq!(
        arm_avant,
        disassemble_arm(MOT_INDEFINI),
        "prérequis : un mot indéfini doit être désassemblé par la fonction pure de référence"
    );
    assert_eq!(
        thumb_avant,
        disassemble_thumb(DEMI_MOT_INDEFINI),
        "prérequis : un demi-mot indéfini doit être désassemblé par la fonction pure de référence"
    );

    rempli_historique(&mut serveur);
    let mut session = session_courante(&serveur).unwrap_or_default();
    session.write_memory(ADRESSE_ARM, &MOT_INDEFINI_APRES.to_le_bytes());
    session.write_memory(ADRESSE_THUMB, &DEMI_MOT_INDEFINI_APRES.to_le_bytes());
    substituer_session(&mut serveur, session);
    for id in 3..=1 + FRAMES_DIVERGENCE {
        let _ = reponse(&mut serveur, &requete(id, "step_frame", json!({})));
    }

    let arm_divergent = mnemonic(&mut serveur, 30, ADRESSE_ARM, false);
    let thumb_divergent = mnemonic(&mut serveur, 31, ADRESSE_THUMB, true);
    assert_eq!(
        arm_divergent,
        disassemble_arm(MOT_INDEFINI_APRES),
        "prérequis : la mémoire courante porte le second encodage indéfini"
    );
    assert_eq!(
        thumb_divergent,
        disassemble_thumb(DEMI_MOT_INDEFINI_APRES),
        "prérequis : la mémoire courante porte le second demi-mot indéfini"
    );

    let rembobinage = reponse(
        &mut serveur,
        &requete(
            32,
            "rewind_frames",
            json!({"frames": FRAMES_DIVERGENCE - 1}),
        ),
    );
    assert!(
        sans_erreur(&rembobinage),
        "rewind_frames doit rester reconnu (obtenu : {rembobinage})"
    );
    assert!(
        rembobine(&rembobinage),
        "le snapshot avant divergence doit être rembobinable (obtenu : {rembobinage})"
    );

    assert_eq!(
        mnemonic(&mut serveur, 33, ADRESSE_ARM, false),
        disassemble_arm(MOT_INDEFINI),
        "après rembobinage, disassemble_at doit retrouver le mot indéfini consigné"
    );
    assert_eq!(
        mnemonic(&mut serveur, 34, ADRESSE_THUMB, true),
        disassemble_thumb(DEMI_MOT_INDEFINI),
        "après rembobinage, disassemble_at doit retrouver le demi-mot indéfini consigné"
    );
}

/// Angle mort 3 — une session riche (historique débordé, compteurs, clavier,
/// snapshots nommés) doit survivre à un aller-retour `serde` **et** rester
/// rembobinable sur la session restaurée. L'aller-retour seul n'est pas une
/// preuve : c'est le comportement après restauration qui est contracté.
#[test]
fn aller_retour_serde_session_riche_preserve_le_rewind_complet() {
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
    rempli_historique(&mut serveur);
    let dernier = u64::try_from(REMPLISSAGE).unwrap_or_default() + 2;
    for id in 2..=dernier {
        let _ = reponse(&mut serveur, &requete(id, "step_frame", json!({})));
    }
    for id in dernier + 1..=dernier + PAS_INSTRUCTIONS {
        let _ = reponse(&mut serveur, &requete(id, "step_instruction", json!({})));
    }
    let _ = reponse(
        &mut serveur,
        &requete(
            dernier + 10,
            "save_snapshot",
            json!({"id": "depart", "label": "depart"}),
        ),
    );

    let serialise = valeur_serveur(&serveur);
    let restauration = serde_json::from_value::<McpServer>(serialise.clone());
    assert!(
        restauration.is_ok(),
        "le serveur et sa session riche doivent être désérialisables (Time-Travel)"
    );
    let Ok(mut restaure) = restauration else {
        return;
    };
    assert_eq!(
        valeur_serveur(&restaure),
        serialise,
        "prérequis : l'aller-retour serde conserve PC, mémoire, historiques, compteurs, clavier et snapshots nommés"
    );

    let charge = reponse(
        &mut restaure,
        &requete(
            dernier + 11,
            "load_snapshot",
            json!({"id": "depart", "label": "depart"}),
        ),
    );
    assert!(
        sans_erreur(&charge),
        "prérequis : le snapshot nommé de la session riche reste chargeable (obtenu : {charge})"
    );

    let avant = session_de(&restaure);
    let octets_avant = octets_de_session(&avant, ADRESSE, OCTETS_INITIAUX.len());
    assert_eq!(
        octets_avant,
        OCTETS_INITIAUX.to_vec(),
        "prérequis : la session restaurée porte les octets de la session riche"
    );
    assert!(
        taille_historique(&avant, "snapshots") > 0,
        "prérequis : la session restaurée conserve son historique de frames"
    );
    assert!(
        nombre(&avant, "instructions").is_some_and(|valeur| valeur >= PAS_INSTRUCTIONS),
        "prérequis : la session restaurée conserve ses compteurs d'instructions"
    );

    diverge(&mut restaure, 40, &OCTETS_DIVERGENTS, 0);
    let courant = session_de(&restaure);
    assert_ne!(
        nombre(&courant, "frames"),
        nombre(&avant, "frames"),
        "prérequis : des frames ont été consignées depuis la capture"
    );
    assert_ne!(
        octets_de_session(&courant, ADRESSE, OCTETS_INITIAUX.len()),
        octets_avant,
        "prérequis : la mémoire de la session restaurée a divergé"
    );

    let rembobinage = reponse(
        &mut restaure,
        &requete(
            50,
            "rewind_frames",
            json!({"frames": FRAMES_DIVERGENCE - 1}),
        ),
    );
    assert!(
        sans_erreur(&rembobinage),
        "rewind_frames doit rester reconnu sur une session restaurée (obtenu : {rembobinage})"
    );
    assert!(
        rembobine(&rembobinage),
        "le snapshot de la session restaurée doit être rembobinable (obtenu : {rembobinage})"
    );

    let apres = session_de(&restaure);
    compare_etat_capture(&apres, &avant, &octets_avant, "après aller-retour serde");
}
