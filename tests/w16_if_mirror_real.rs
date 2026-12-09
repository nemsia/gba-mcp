//! Contrat TDD W16 — `session.irq_window.if_mirror` doit refléter l'**IF réel**
//! lu sur le bus (finding F1), pas le miroir logiciel du BIOS.
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, nouveau. Aucun `crates/*`,
//! aucun autre test, aucun document, aucun script, aucun manifeste, aucun LEDGER.
//!
//! # Différence matérielle sous test (GBATEK, source de vérité)
//!
//! | Adresse | Rôle | Valeur dans le scénario |
//! | :-- | :-- | :-- |
//! | `04000202h` (`IF`) | registre matériel des demandes d'IRQ | positionné par le front VCount |
//! | `03007FF8h` (`IrqWindow::GBATEK.flag`) | miroir logiciel `IntrCheckFlag`, rempli par le dispatcher applicatif | intact (nul) sans dispatcher |
//!
//! Le chemin MCP doit consigner la **première** valeur. Le contrat ci-dessous
//! lève une IRQ observable par une API publique (motif de `tests/mem_dispstat.rs`
//! : DISPSTAT → IE → IME → `MemoryMap::tick`), puis dérive l'attendu de
//! `bus.read16(0x0400_0202)` : aucune constante d'oracle, aucune ancre de score,
//! aucun cycle compté, aucune suite de référence lancée.
//!
//! Le contrat est `#[ignore = "WIP"]` : seul le retrait de l'attribut sera
//! autorisé après implémentation ; aucune assertion ne doit être modifiée.
//! Preuve RED attendue :
//! `cargo test --test w16_if_mirror_real -- --ignored --nocapture` (code 101).
//! La garde verte vérifie que le relais `params` W15 reste accepté quand aucun
//! machine n'est attachée au serveur.

use gba_core::{Bus, CYCLES_PER_SCANLINE, IrqWindow};
use gba_cpu::Cpu;
use gba_mcp::McpServer;
use gba_mem::MemoryMap;
use serde_json::{Value, json};

/// GBATEK `DISPSTAT` (`04000004h`) : bit 5 = autorisation de l'IRQ VCount.
const DISPSTAT: u32 = 0x0400_0004;
/// GBATEK `IE` (`04000200h`) et `IF` (`04000202h`) : registres 16 bits.
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
/// GBATEK `IME` (`04000208h`) : registre 32 bits.
const IME: u32 = 0x0400_0208;

/// Entrée de scénario (bit VCount de DISPSTAT/IE/IF), jamais une attente
/// d'assertion : l'attendu est relu sur le bus.
const MASQUE_VCOUNT: u16 = 0x0004;
const IRQ_VCOUNT_ENABLE: u16 = 0x0020;
/// VCount = 5 : simple point de lever d'IRQ, sans rapport avec un score.
const LIGNE_VCOUNT: u16 = 5;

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

/// Champ matériel tel qu'il est consigné dans la `Session` sérialisée.
fn if_mirror_consigne(serveur: &McpServer) -> Option<u64> {
    serde_json::to_value(serveur)
        .ok()?
        .get("session")?
        .get("irq_window")?
        .get("if_mirror")?
        .as_u64()
}

/// Relais W15 : même forme JSON que celle produite par un hôte qui a observé
/// le bus. Le descripteur vient de `gba-core`, la profondeur et le miroir sont
/// des entrées du scénario.
fn irq_window_relaye(miroir: u16) -> Value {
    let Ok(mut valeur) = serde_json::to_value(IrqWindow::GBATEK) else {
        return Value::Null;
    };
    if let Some(objet) = valeur.as_object_mut() {
        let _ = objet.insert(String::from("depth"), json!(1));
        let _ = objet.insert(String::from("if_mirror"), json!(miroir));
    }
    valeur
}

#[test]
#[ignore = "WIP"]
fn if_mirror_consigne_l_if_materiel_reel_apres_lever_d_irq() {
    let mut bus = MemoryMap::new();
    bus.write16(DISPSTAT, (LIGNE_VCOUNT << 8) | IRQ_VCOUNT_ENABLE);
    bus.write16(IE, MASQUE_VCOUNT);
    bus.write32(IME, 1);
    bus.tick(u64::from(LIGNE_VCOUNT) * CYCLES_PER_SCANLINE);

    // Attendu : valeur réellement présente dans le registre IF matériel.
    let if_reel = bus.read16(IF);
    // Témoin de non-ambiguité : le miroir BIOS n'a pas été écrit par le
    // scénario, donc les deux adresses doivent donner des valeurs distinctes.
    let miroir_bios = bus.read16(IrqWindow::GBATEK.flag);

    println!("IF matériel {IF:#010x} = {if_reel:#06x}");
    println!(
        "miroir BIOS {:#010x} = {miroir_bios:#06x}",
        IrqWindow::GBATEK.flag
    );

    assert_eq!(
        if_reel & MASQUE_VCOUNT,
        MASQUE_VCOUNT,
        "prérequis : le front VCount doit lever l'IRQ dans le registre IF ({IF:#010x})"
    );
    assert_ne!(
        miroir_bios, if_reel,
        "prérequis : le miroir BIOS et l'IF matériel doivent différer pour que le contrat \
         distingue les deux adresses"
    );

    let mut serveur = McpServer::new();
    serveur.attacher_machine(Cpu::new(bus));
    let reponse_step = reponse(&mut serveur, &requete(1, "step_instruction", json!({})));
    assert!(
        sans_erreur(&reponse_step),
        "step_instruction doit rester un outil reconnu avec une machine attachée \
         (obtenu : {reponse_step})"
    );

    let consigne = if_mirror_consigne(&serveur);
    assert_eq!(
        consigne,
        Some(u64::from(if_reel)),
        "F1 : session.irq_window.if_mirror doit être l'IF réel lu à {IF:#010x} \
         ({if_reel:#06x}), pas le miroir BIOS à {:#010x} ({miroir_bios:#06x}) ; \
         valeur consignée : {consigne:?}",
        IrqWindow::GBATEK.flag
    );
}

/// Garde verte : le canal `params` de W15 reste désérialisable quand aucun
/// machine n'est attachée — le producteur automatique ne le remplace pas.
#[test]
fn relais_params_w15_reste_deserialisable_sans_machine_attachee() {
    let mut bus = MemoryMap::new();
    let miroir_entree: u16 = 0x0008; // entrée de scénario, pas une attente
    bus.write16(IrqWindow::GBATEK.flag, miroir_entree);
    let miroir_relaye = bus.read16(IrqWindow::GBATEK.flag);
    assert_eq!(
        miroir_relaye, miroir_entree,
        "prérequis : le miroir du scénario doit être lisible sur le bus"
    );

    let mut serveur = McpServer::new();
    assert!(
        serveur.machine().is_none(),
        "prérequis : ce garde cible un serveur sans machine attachée"
    );
    let reponse_step = reponse(
        &mut serveur,
        &requete(
            2,
            "step_instruction",
            json!({"irq_window": irq_window_relaye(miroir_relaye)}),
        ),
    );
    assert!(
        sans_erreur(&reponse_step),
        "le relais params W15 doit rester accepté sans machine attachée \
         (obtenu : {reponse_step})"
    );
    assert_eq!(
        if_mirror_consigne(&serveur),
        Some(u64::from(miroir_relaye)),
        "le miroir relayé par params doit rester consigné dans la session \
         lorsqu'aucune machine n'est attachée"
    );
}
