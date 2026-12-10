//! Contrats TDD — exécution réelle et observation avant snapshot (lot T2).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/mcp-poste-dev-tdd`. Aucun autre fichier n'est touché, aucune assertion
//! existante n'est modifiée, aucune valeur d'émulation n'est recopiée.
//!
//! # Dette cadrée
//!
//! Sur la base `9525748`, `Session::step_instruction()` fait `pc += 4`,
//! incrémente `instructions` et capture un snapshot : aucune instruction n'est
//! exécutée. L'outil MCP `step_instruction` consigne la machine attachée mais
//! ne la cadence pas. Les contrats comportementaux ci-dessous comparent la
//! machine attachée à un `Cpu` témoin avancé du même pas, **sans ROM** :
//! l'état initial identique suffit, aucun PC ni cycle n'est attendu en dur.
//!
//! Le repli sans machine est conservé et documenté : un serveur nu répond
//! toujours, sans panique, avec le `pc += 4` historique.
//!
//! L'ordre « observation avant snapshot » est vérifié par inspection du texte
//! source, comme dans `tests/w16_audio_trace.rs` : `consigner_machine` doit
//! précéder la capture dans le chemin `step_instruction`.
//!
//! Tous les contrats en attente sont `#[ignore = "WIP"]` : seuls ces attributs
//! pourront être retirés après implémentation.

use gba_cpu::Cpu;
use gba_mcp::McpServer;
use gba_mem::MemoryMap;
use serde_json::{Value, json};

/// Requête JSON-RPC minimale ; aucun identifiant applicatif n'est mêlé au
/// transport.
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

fn donnees(valeur: &Value) -> Value {
    valeur.get("result").cloned().unwrap_or_default()
}

fn pc_rapporte(valeur: &Value) -> Option<u64> {
    donnees(valeur).get("pc").and_then(Value::as_u64)
}

fn code_erreur(valeur: &Value) -> Option<i64> {
    valeur.get("error")?.get("code")?.as_i64()
}

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide, ce qui fait
/// échouer l'assertion concernée sans panique. ADR-003 : aucune ROM lue.
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Corps délimité par accolades qui suit un marqueur ; chaîne vide si absent
/// ou déséquilibré, jamais d'indexation non bornée.
fn corps_apres(source: &str, marqueur: &str) -> String {
    let Some(debut) = source.find(marqueur) else {
        return String::new();
    };
    let suite = &source[debut..];
    let Some(relatif) = suite.find('{') else {
        return String::new();
    };
    let ouverture = debut + relatif;
    let mut profondeur = 0_usize;
    for (decalage, caractere) in source[ouverture..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return source[ouverture..ouverture + decalage + 1].to_string();
                }
            }
            _ => {}
        }
    }
    source[ouverture..].to_string()
}

/// Une machine attachée doit réellement exécuter l'instruction : le cycle
/// avance et le PC observé rejoint celui d'un témoin avancé du même pas.
fn verifie_step_instruction_execute_la_machine_attachee() {
    let mut temoin = Cpu::new(MemoryMap::new());
    let pc_temoin_avant = temoin.registers().pc();
    let machine = Cpu::new(MemoryMap::new());
    let cycle_avant = machine.cycle();
    let mut serveur = McpServer::new();
    serveur.attacher_machine(machine);

    let _ = temoin.step_instruction();
    let valeur = reponse(&mut serveur, &requete(1, "step_instruction", json!({})));
    assert!(
        code_erreur(&valeur).is_none(),
        "step_instruction doit réussir sur une machine attachée"
    );

    let cycle_apres = serveur.machine().map_or(u64::MAX, |m| m.cycle());
    let pc_machine = serveur
        .machine()
        .map(|m| m.registers().pc())
        .unwrap_or(u32::MAX);
    assert_ne!(
        cycle_avant,
        u64::MAX,
        "le montage exige une machine attachée lisible"
    );
    assert!(
        cycle_apres > cycle_avant,
        "une instruction réellement exécutée doit consommer des cycles sur la machine attachée"
    );
    assert_ne!(
        pc_machine,
        u32::MAX,
        "la machine attachée doit rester observable après le pas"
    );
    assert_eq!(
        pc_machine,
        temoin.registers().pc(),
        "le PC de la machine attachée doit être celui de l'instruction réellement exécutée"
    );
    assert_ne!(
        pc_machine, pc_temoin_avant,
        "un pas d'exécution doit déplacer le PC de la machine, pas le laisser figé"
    );
}

/// Les compteurs rapportés par l'outil viennent de la machine attachée :
/// PC et `instructions` suivent le témoin à chaque pas, sans valeur attendue
/// en dur.
fn verifie_compteurs_de_l_outil_refletent_la_machine_attachee() {
    let mut temoin = Cpu::new(MemoryMap::new());
    let mut serveur = McpServer::new();
    serveur.attacher_machine(Cpu::new(MemoryMap::new()));

    for id in 1_u64..=3 {
        let _ = temoin.step_instruction();
        let valeur = reponse(&mut serveur, &requete(id, "step_instruction", json!({})));
        assert!(
            code_erreur(&valeur).is_none(),
            "chaque pas doit réussir sur la machine attachée"
        );
        let rapporte = pc_rapporte(&valeur);
        assert_eq!(
            rapporte,
            Some(u64::from(temoin.registers().pc())),
            "le PC rapporté doit suivre l'exécution réelle du pas {id}"
        );
        let pc_machine = serveur
            .machine()
            .map(|m| m.registers().pc())
            .unwrap_or(u32::MAX);
        assert_eq!(
            rapporte,
            Some(u64::from(pc_machine)),
            "le PC rapporté doit être celui de la machine attachée, pas un PC simulé"
        );
        let instructions = donnees(&valeur).get("instructions").and_then(Value::as_u64);
        assert_eq!(
            instructions,
            Some(id),
            "le compteur d'instructions doit croître d'une unité par instruction réellement exécutée"
        );
        let session = serde_json::to_value(&serveur).unwrap_or_default();
        let instructions_session = session
            .get("session")
            .and_then(|s| s.get("instructions"))
            .and_then(Value::as_u64);
        assert_eq!(
            instructions_session,
            Some(id),
            "le compteur sérialisé de la session doit refléter les pas exécutés"
        );
    }
}

/// Repli sans machine : le comportement historique `pc += 4` est conservé et
/// reste sans panique. L'attendu est dérivé du PC lu avant le pas, jamais
/// recopié.
fn verifie_repli_sans_machine_repond_sans_panique() {
    let mut serveur = McpServer::new();
    let initial = pc_rapporte(&reponse(
        &mut serveur,
        &requete(1, "get_cpu_state", json!({})),
    ));
    assert!(initial.is_some(), "le PC initial doit être lisible");
    let Some(pc_initial) = initial else {
        return;
    };

    let premier = reponse(&mut serveur, &requete(2, "step_instruction", json!({})));
    assert!(
        code_erreur(&premier).is_none(),
        "sans machine attachée, step_instruction doit tout de même répondre"
    );
    assert_eq!(
        pc_rapporte(&premier),
        Some(pc_initial.wrapping_add(4)),
        "le repli historique avance le PC d'une largeur ARM"
    );
    assert_eq!(
        donnees(&premier)
            .get("instructions")
            .and_then(Value::as_u64),
        Some(1),
        "le repli conserve le compteur d'instructions"
    );

    let second = reponse(&mut serveur, &requete(3, "step_instruction", json!({})));
    assert_eq!(
        pc_rapporte(&second),
        Some(pc_initial.wrapping_add(8)),
        "le repli reste déterministe sur plusieurs pas"
    );
    assert!(
        serveur.machine().is_none(),
        "le repli ne doit pas fabriquer de machine"
    );
}

/// L'observation typée doit être consignée **avant** la capture du snapshot :
/// sinon le point de restauration porterait un état antérieur à la divergence.
fn verifie_consigner_machine_precede_la_capture_du_snapshot() {
    let source = lire("crates/gba-mcp/src/lib.rs");
    let bras = corps_apres(&source, "\"step_instruction\" =>");
    assert!(
        !bras.is_empty(),
        "le chemin step_instruction de l'outil doit être identifiable"
    );
    assert!(
        bras.contains("consigner_machine"),
        "le chemin step_instruction doit consigner l'observation de la machine"
    );

    let session = corps_apres(&source, "fn step_instruction(&mut self)");
    assert!(
        !session.is_empty(),
        "le chemin Session::step_instruction doit être identifiable"
    );
    let chemin = format!("{bras}\n{session}");
    let capture = ["Snapshot::capturer", "note_frame", "capturer("]
        .iter()
        .find(|marqueur| chemin.contains(**marqueur));
    assert!(
        capture.is_some(),
        "le chemin step_instruction doit capturer un snapshot de frontière"
    );
    let Some(marqueur) = capture else {
        return;
    };
    let observation = chemin.find("consigner_machine").unwrap_or(usize::MAX);
    let snapshot = chemin.find(*marqueur).unwrap_or(0);
    assert!(
        observation < snapshot,
        "consigner_machine doit précéder la capture du snapshot dans le texte source"
    );
}

/// Point d’entrée unique des contrats TDD de ce fichier : il reste
/// `#[ignore = "WIP"]` jusqu’à la livraison des API attendues, puis le retrait
/// de cet attribut active l’ensemble des vérifications sans rien modifier.
#[test]
#[ignore = "WIP"]
fn contrats_execution_reelle_et_observation() {
    verifie_step_instruction_execute_la_machine_attachee();
    verifie_compteurs_de_l_outil_refletent_la_machine_attachee();
    verifie_repli_sans_machine_repond_sans_panique();
    verifie_consigner_machine_precede_la_capture_du_snapshot();
}
