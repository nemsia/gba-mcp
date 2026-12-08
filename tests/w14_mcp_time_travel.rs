//! Contrats TDD — cas Time-Travel MCP non couverts par `tests/mcp_rewind_state.rs`
//! ni par `tests/w13_mcp_extra.rs` (W14 #5, périmètre `@qa-reviewer`).
//!
//! ADR-001 impose qu'une frame consignée restaure **tout** l'état matériel, pas
//! seulement PC/mémoire/clavier/compteurs. Les trois angles morts ci-dessous
//! ajoutent au serveur MCP un état introduit par trois ADR déjà acceptés, puis
//! exigent que `rewind_frames` le restitue :
//!
//! | ADR | État attendu dans la session sérialisée | Clé de sérialisation |
//! | :-- | :-- | :-- |
//! | ADR-009 | descripteur `IrqWindow` de `gba-core` + profondeur/miroir IF d'une fenêtre **imbriquée** | `irq_window` |
//! | ADR-011 | dernière observation `Bus::raw_read16` d'une région vidéo (demi-mot aligné) | `video_raw_read` |
//! | ADR-007 | file des `AudioRegisterWrite` en attente d'un `drain_audio_writes` | `pending_audio_writes` |
//!
//! Le montage n'injecte **aucune valeur d'oracle** : les objets injectés
//! dérivent des types publics de `gba-core` (`IrqWindow::GBATEK`,
//! `AudioRegisterWrite`) et de la valeur réellement observée sur un
//! `gba_mem::MemoryMap`. L'attendu après rembobinage est toujours l'état
//! **observé avant la divergence**, capturé par sérialisation, jamais une
//! constante de score ni une ancre matérielle recopiée dans une assertion.
//!
//! Ces contrats sont `#[ignore = "WIP"]` : seul le retrait de l'attribut sera
//! autorisé après implémentation, aucune assertion ne doit être modifiée.

use gba_core::{AudioRegisterWrite, Bus, IrqWindow, TMNCNT_H_BASE};
use gba_mcp::{McpServer, Session};
use gba_mem::MemoryMap;
use serde_json::{Map, Value, json};

/// Fenêtre de 64 Ko exposée par la `Session` (adresse sans rapport avec un score).
const ADRESSE: u32 = 0x0000_0100;
const PC_DEPART: u32 = 0x0800_1000;
const OCTETS_INITIAUX: [u8; 4] = [0x11, 0x22, 0x33, 0x44];
const OCTETS_DIVERGENTS: [u8; 4] = [0xAA, 0xBB, 0xCC, 0xDD];

/// VRAM GBATEK `06010000h` : accès vidéo observé.
const ADRESSE_VRAM: u32 = 0x0601_0000;
/// Deux demi-mots distincts écrits dans la VRAM du bus, puis observés via
/// `raw_read16` : ce sont des entrées du scénario, jamais des attends d'assertion.
const MOT_VIDEO_OBSERVE: u16 = 0x1234;
const MOT_VIDEO_DIVERGENT: u16 = 0xABCD;

const CLE_IRQ: &str = "irq_window";
const CLE_VIDEO: &str = "video_raw_read";
const CLE_AUDIO: &str = "pending_audio_writes";

/// Historiques non destructifs : exclus de la comparaison d'état machine,
/// exactement comme `Snapshot::appliquer` les exclut de la restauration.
const CLES_HISTORIQUE: [&str; 4] = ["snapshots", "pc_history", "states", "derniere_instruction"];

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
    serde_json::from_value(session_de(serveur)).ok()
}

/// Attache une session au serveur exclusivement par le contrat de sérialisation.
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

/// Le serveur MCP n'expose pas d'écriture mémoire : on repasse par la `Session`
/// sérialisée, comme dans `tests/mcp_rewind_state.rs`.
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

/// Injecte un état matériel dans la session **par le contrat de sérialisation**
/// (aucun accès aux champs privés de `gba-mcp`). Une session qui ne porte pas
/// encore ce champ le perd silencieusement à la désérialisation : c'est
/// précisément le comportement que les contrats ci-dessous rendent visible.
fn injecter(serveur: &mut McpServer, cle: &str, valeur: Value) {
    let Ok(mut valeur_serveur) = serde_json::to_value(&*serveur) else {
        return;
    };
    let Some(objet) = valeur_serveur
        .get_mut("session")
        .and_then(|session| session.as_object_mut())
    else {
        return;
    };
    objet.insert(cle.to_owned(), valeur);
    if let Ok(remplace) = serde_json::from_value(valeur_serveur) {
        *serveur = remplace;
    }
}

fn champ(session: &Value, cle: &str) -> Value {
    session.get(cle).cloned().unwrap_or(Value::Null)
}

/// Projection de l'état machine : seuls les historiques sont écartés. Ainsi un
/// champ matériel ajouté plus tard est couvert sans réécrire cette assertion.
fn etat_machine(session: &Value) -> Value {
    let Some(objet) = session.as_object() else {
        return Value::Null;
    };
    let mut machine: Map<String, Value> = objet.clone();
    for cle in CLES_HISTORIQUE {
        let _ = machine.remove(cle);
    }
    Value::Object(machine)
}

fn session_initiale(id: u64) -> McpServer {
    let mut session = Session::new();
    session.set_pc(PC_DEPART);
    session.write_memory(ADRESSE, &OCTETS_INITIAUX);
    let mut serveur = serveur_avec(&session);
    let _ = reponse(&mut serveur, &requete(id, "step_instruction", json!({})));
    serveur
}

/// Laisse l'état courant exactement égal au prochain snapshot de frame :
/// `rewind_frames(1)` doit donc le restaurer intégralement.
fn consigner_reference(serveur: &mut McpServer, id: u64) {
    let _ = reponse(serveur, &requete(id, "step_frame", json!({})));
    let _ = reponse(serveur, &requete(id + 1, "step_instruction", json!({})));
}

/// Divergence après la consignation : mémoire et champ matériel changent,
/// deux frames puis une instruction avancent pour créer un snapshot postérieur.
fn diverger(serveur: &mut McpServer, id: u64, cle: &str, valeur: Value) {
    ecrire_memoire(serveur, &OCTETS_DIVERGENTS);
    injecter(serveur, cle, valeur);
    let _ = reponse(serveur, &requete(id, "step_frame", json!({})));
    let _ = reponse(serveur, &requete(id + 1, "step_frame", json!({})));
    let _ = reponse(serveur, &requete(id + 2, "step_instruction", json!({})));
}

fn verifier_rewind(
    serveur: &mut McpServer,
    id: u64,
    cle: &str,
    avant: &Value,
    courant: &Value,
    contexte: &str,
) {
    let rembobinage = reponse(serveur, &requete(id, "rewind_frames", json!({"frames": 1})));
    assert!(
        sans_erreur(&rembobinage),
        "{contexte} : rewind_frames doit rester un outil reconnu (obtenu : {rembobinage})"
    );
    assert!(
        rembobine(&rembobinage),
        "{contexte} : un snapshot postérieur doit être rembobinable (obtenu : {rembobinage})"
    );
    assert_eq!(
        octets_lus(serveur, id + 1),
        OCTETS_INITIAUX.to_vec(),
        "{contexte} : la mémoire consignée doit être restaurée"
    );

    let apres = session_de(serveur);
    assert_eq!(
        etat_machine(&apres),
        etat_machine(avant),
        "{contexte} : tout l'état machine observé avant la divergence doit être restauré (ADR-001)"
    );

    // Prérequis matériel : la session doit **exposer** l'état de l'ADR, sinon
    // l'égalité ci-dessus serait vacue. Contrôlé après le rembobinage pour que
    // le journal RED prouve d'abord que le mécanisme de rewind fonctionne.
    assert_ne!(
        champ(avant, cle),
        Value::Null,
        "{contexte} : la session sérialisée doit consigner l'état {cle}"
    );
    assert_ne!(
        champ(courant, cle),
        champ(avant, cle),
        "{contexte} : l'état {cle} doit avoir divergé avant le rembobinage"
    );
    assert_eq!(
        champ(&apres, cle),
        champ(avant, cle),
        "{contexte} : rewind_frames doit restaurer l'état {cle} observé avant la divergence"
    );
}

/// Descripteur ADR-009 de `gba-core`, enrichi de l'état d'exécution d'une
/// fenêtre **imbriquée** (profondeur et miroir `03007FF8h`). Les deux valeurs
/// d'entrée sont des paramètres du scénario, pas des attends d'assertion.
fn fenetre_irq(profondeur: u64, if_mirror: u16) -> Value {
    let Ok(mut valeur) = serde_json::to_value(IrqWindow::GBATEK) else {
        return Value::Null;
    };
    if let Some(objet) = valeur.as_object_mut() {
        objet.insert(String::from("depth"), json!(profondeur));
        objet.insert(String::from("if_mirror"), json!(if_mirror));
    }
    valeur
}

/// Observation ADR-011 : valeur réellement lue sur le bus, sans cycle propre.
fn observation_video(bus: &MemoryMap) -> Value {
    json!({"address": ADRESSE_VRAM, "value": bus.raw_read16(ADRESSE_VRAM)})
}

#[test]
#[ignore = "WIP"]
fn rewind_apres_fenetre_irq_imbriquee_restaure_l_etat_observe() {
    let mut serveur = session_initiale(1);
    // Deux niveaux de fenêtre (ADR-009 : `execution_imbriquee`), miroir IF
    // d'une IRQ imbriquée : l'état à restaurer est celui du niveau 2.
    injecter(&mut serveur, CLE_IRQ, fenetre_irq(2, 0x0010));
    consigner_reference(&mut serveur, 2);

    let avant = session_de(&serveur);
    // Sortie des deux fenêtres puis nouvelle divergence matérielle.
    diverger(&mut serveur, 4, CLE_IRQ, fenetre_irq(0, 0));
    let courant = session_de(&serveur);

    verifier_rewind(
        &mut serveur,
        7,
        CLE_IRQ,
        &avant,
        &courant,
        "après fenêtre IRQ imbriquée (ADR-009)",
    );
}

#[test]
#[ignore = "WIP"]
fn rewind_apres_lecture_video_brute_restaure_l_observation() {
    let mut bus = MemoryMap::new();
    bus.write16(ADRESSE_VRAM, MOT_VIDEO_OBSERVE);
    let observe = observation_video(&bus);
    bus.write16(ADRESSE_VRAM, MOT_VIDEO_DIVERGENT);
    let diverge = observation_video(&bus);
    assert_ne!(
        observe, diverge,
        "prérequis : les deux observations raw_read16 du bus diffèrent"
    );

    let mut serveur = session_initiale(1);
    injecter(&mut serveur, CLE_VIDEO, observe);
    consigner_reference(&mut serveur, 2);

    let avant = session_de(&serveur);
    diverger(&mut serveur, 4, CLE_VIDEO, diverge);
    let courant = session_de(&serveur);

    verifier_rewind(
        &mut serveur,
        7,
        CLE_VIDEO,
        &avant,
        &courant,
        "après observation vidéo raw_read16 (ADR-011)",
    );
}

#[test]
#[ignore = "WIP"]
fn rewind_apres_drain_audio_restaure_les_ecritures_en_attente() {
    let ecritures = vec![
        AudioRegisterWrite::new(TMNCNT_H_BASE, 0x0080),
        AudioRegisterWrite::new(
            AudioRegisterWrite::timer_reload_addr(1).unwrap_or_default(),
            0x0100,
        ),
    ];
    let en_attente = serde_json::to_value(&ecritures).unwrap_or_default();
    let drainees = json!([]);

    let mut serveur = session_initiale(1);
    injecter(&mut serveur, CLE_AUDIO, en_attente);
    consigner_reference(&mut serveur, 2);

    let avant = session_de(&serveur);
    // ADR-007 : le drain vide la file en la livrant à l'APU ; la file est
    // sérialisée avec le bus, donc le snapshot doit la retrouver non vide.
    diverger(&mut serveur, 4, CLE_AUDIO, drainees);
    let courant = session_de(&serveur);

    verifier_rewind(
        &mut serveur,
        7,
        CLE_AUDIO,
        &avant,
        &courant,
        "après drain audio (ADR-007)",
    );
}
