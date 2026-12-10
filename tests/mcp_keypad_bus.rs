//! Contrat TDD — `set_keypad_state` doit injecter le masque sur le bus attaché.
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/mcp-hote-video-tdd`. Aucun contrat existant, aucun crate, aucun
//! manifeste, aucun script, aucun document, aucun `#[ignore]` existant et
//! aucune ROM ne sont touchés (ADR-003 : aucun fichier de `roms/` n'est ouvert).
//!
//! # Dette cadrée
//!
//! Le complément de note d'usage (limitation n°1) constate que
//! `set_keypad_state(buttons, frames)` ne modifie que le miroir `Session` :
//! avec une machine attachée, le bus réel (`MemoryMap::set_keys`) n'est pas
//! touché. L'outil doit devenir le chemin d'injection officiel : le registre
//! matériel `KEYINPUT` (GBATEK `04000130h`) doit refléter le masque demandé,
//! tandis que le miroir de session conserve son comportement historique pour
//! les appels sans machine.
//!
//! `KEYINPUT` est actif à **0** (0 = touche pressée) ; le masque `buttons`
//! transmis à l'outil est actif à **haut**, bit 0 = touche A (GBATEK).
//! Le masque `1` doit donc rendre `0x03FE` au lieu de `0x03FF`. Ce sont des
//! valeurs de registre GBATEK, aucune valeur d'oracle de verdict, de score
//! ou de PC.
//!
//! Journal rouge attendu : `cargo test --test mcp_keypad_bus -- --ignored`
//! → 1 échec sur le demi-mot lu dans `KEYINPUT` (`left: 1023 / right: 1022`).

use gba_core::Bus;
use gba_cpu::Cpu;
use gba_mcp::McpServer;
use gba_mem::MemoryMap;
use serde_json::{Value, json};

/// `KEYINPUT` — registre lecture seule, 10 bits actifs à 0 (GBATEK).
const KEYINPUT: u32 = 0x0400_0130;
/// Aucune touche pressée : les 10 bits sont à 1.
const AUCUNE_TOUCHE: u16 = 0x03FF;
/// Bit 0 = touche A dans le masque actif à haut.
const TOUCHE_A: u16 = 0x0001;

/// Identifiant de transport quelconque : aucune signification de score.
const ID_REQUETE: u64 = 71;

/// Enveloppe `tools/call` JSON-RPC 2.0 : l'outil est désigné par `name` et ses
/// paramètres par `arguments`.
fn requete_clavier(id: u64, boutons: u16, frames: u32) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": {
            "name": "set_keypad_state",
            "arguments": {"buttons": boutons, "frames": frames},
        },
    })
    .to_string()
}

/// Réponse JSON ; une réponse invalide devient un objet vide, jamais une
/// panique : les assertions échouent alors avec un diagnostic explicite.
fn reponse(serveur: &mut McpServer, texte: &str) -> Value {
    serde_json::from_str(&serveur.handle(texte)).unwrap_or_default()
}

/// Lit `KEYINPUT` sur le **bus de la machine attachée**. `Bus::read16` prend
/// `&mut self` : l'accès passe donc par `machine_mut()`, sans ROM ni cycle
/// fabriqué. En l'absence de machine, la valeur sentinelle est `0xFFFF` :
/// l'assertion d'attachement échoue avant toute autre vérification.
fn keyinput_attache(serveur: &mut McpServer) -> u16 {
    let Some(machine) = serveur.machine_mut() else {
        return u16::MAX;
    };
    Bus::read16(machine.bus_mut(), KEYINPUT)
}

/// Miroir de session conservé par l'outil, lu par le contrat de sérialisation
/// (ADR Time-Travel) : `None` si le champ n'est pas exposé.
fn boutons_miroir(serveur: &McpServer) -> Option<u16> {
    let valeur = serde_json::to_value(serveur).ok()?;
    let nombre = valeur.get("session")?.get("keypad")?.as_u64()?;
    u16::try_from(nombre).ok()
}

/// L'outil doit écrire sur le bus réel de la machine attachée et conserver le
/// miroir de session : les deux faces du contrat sont vérifiées ensemble.
#[test]
#[ignore = "WIP"]
fn set_keypad_state_injecte_le_masque_sur_le_bus_attache() {
    let mut serveur = McpServer::new();
    serveur.attacher_machine(Cpu::new(MemoryMap::new()));

    let avant = keyinput_attache(&mut serveur);
    assert_eq!(
        avant, AUCUNE_TOUCHE,
        "KEYINPUT doit valoir {AUCUNE_TOUCHE:#06x} avant injection : 10 bits actifs à 0, aucune touche pressée (obtenu : {avant:#06x})"
    );
    assert_eq!(
        boutons_miroir(&serveur),
        Some(0),
        "le miroir de session doit être vierge avant l'appel"
    );

    let valeur = reponse(&mut serveur, &requete_clavier(ID_REQUETE, TOUCHE_A, 0));
    assert_eq!(
        valeur.get("id").cloned(),
        Some(json!(ID_REQUETE)),
        "la réponse doit reprendre l'id de transport {ID_REQUETE} (obtenu : {valeur})"
    );
    assert_eq!(
        valeur.get("error"),
        None,
        "set_keypad_state doit rester un outil reconnu avec une machine attachée (obtenu : {valeur})"
    );

    let apres = keyinput_attache(&mut serveur);
    assert_eq!(
        apres,
        AUCUNE_TOUCHE ^ TOUCHE_A,
        "set_keypad_state(buttons=1) doit appliquer le masque actif à haut sur le bus attaché : le bit 0 de KEYINPUT doit passer à 0 ({:#06x}), pas rester à 1 ({:#06x})",
        AUCUNE_TOUCHE ^ TOUCHE_A,
        AUCUNE_TOUCHE
    );

    assert_eq!(
        boutons_miroir(&serveur),
        Some(TOUCHE_A),
        "le miroir de session doit conserver le masque {TOUCHE_A:#06x} : le comportement historique sans machine reste intact"
    );
}
