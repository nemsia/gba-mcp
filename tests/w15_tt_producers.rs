//! Contrats TDD — producteurs automatiques des états *Time-Travel* (W15-01).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier. W14 avait rendu `Session`
//! et `Snapshot` capables de **conserver** trois états matériels, mais aucun
//! chemin d'exécution ne les **alimentait** : les trois contrats W14 les
//! injectaient directement par sérialisation JSON. La dette ouverte par
//! l'audit W14 (finding 4), depuis comblée, a été formulée ici comme un contrat
//! de production ; les contrats sont armés et verts depuis la livraison.
//!
//! Le montage observe une machine réelle — `gba_mem::MemoryMap` et les traits
//! publics de `gba-core` — puis remonte cette observation à l'outil MCP
//! **existant** `step_instruction` via ses `params`, exactement comme un hôte
//! remonte `buttons` à `set_keypad_state`. Les clés sont celles de la
//! `Session` sérialisée (`irq_window`, `video_raw_read`,
//! `pending_audio_writes`) : aucun appel à une méthode inexistante, aucun
//! accès aux champs privés de `gba-mcp`. Le producteur à écrire doit consigner
//! ces observations dans la `Session` avant la capture du snapshot, puis
//! `rewind_frames` doit les restituer.
//!
//! | ADR | Observation réellement prélevée sur le bus |
//! | :-- | :-- |
//! | ADR-009 | `Bus::irq_window()` + profondeur des `enter_nested_execution()` du scénario + miroir `03007FF8h` lu sur le bus |
//! | ADR-011 | `Bus::raw_read16()` sur la VRAM après écriture réelle du demi-mot |
//! | ADR-007 | `Bus::drain_audio_writes()` dans un sink d'observation, après écriture réelle d'un registre `TMnCNT_H` |
//!
//! Aucune valeur d'oracle ni ancre de score : les valeurs écrites dans le bus
//! sont des **entrées de scénario**, jamais des attends d'assertion. L'attendu
//! est toujours l'état observé sur la machine avant divergence, capturé par
//! sérialisation. Aucun cycle n'est compté, aucune suite de référence n'est
//! lancée, aucune assertion existante n'est modifiée.
//!
//! Ces contrats sont `#[ignore = "WIP"]` : seul le retrait de l'attribut sera
//! autorisé après implémentation du producteur.

use gba_core::{AudioRegisterWrite, AudioWriteSink, Bus, IrqWindow, TMNCNT_H_BASE};
use gba_mcp::McpServer;
use gba_mem::MemoryMap;
use serde_json::{Map, Value, json};

/// VRAM GBATEK `06010000h` : région vidéo observée via `raw_read16`.
const ADRESSE_VRAM: u32 = 0x0601_0000;
/// Deux demi-mots distincts écrits dans la VRAM du bus : entrées du scénario,
/// pas attends d'assertion (l'attendu est relu sur le bus).
const MOT_VRAM_OBSERVE: u16 = 0x1234;
const MOT_VRAM_DIVERGENT: u16 = 0xABCD;
/// Miroir `*Interrupt Check Flag` (GBATEK `03007FF8h`) : entrée du scénario.
const MASQUE_IF_OBSERVE: u16 = 0x0001;
/// Deux `enter_nested_execution()` sont réellement effectués sur le bus : la
/// profondeur observée est celle de la pile d'exécution du scénario.
const PROFONDEUR_OBSERVEE: u64 = 2;
/// GBATEK `TMnCNT_H` bit 7 = validation du timer : entrée du scénario, le miroir
/// attendu est relu par `drain_audio_writes`.
const VALEUR_TIMER_OBSERVEE: u16 = 0x0080;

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

fn session_de(serveur: &McpServer) -> Value {
    serde_json::to_value(serveur)
        .unwrap_or_default()
        .get("session")
        .cloned()
        .unwrap_or_default()
}

fn champ(session: &Value, cle: &str) -> Value {
    session.get(cle).cloned().unwrap_or(Value::Null)
}

/// Projection de l'état machine : seuls les historiques sont écartés, pour que
/// tout futur champ matériel soit couvert sans réécrire cette assertion.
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

/// Fenêtre IRQ réellement déclarée par le bus, enrichie de la profondeur
/// d'imbrication du scénario et du miroir IF **lu dans la mémoire du bus**.
/// Le descripteur vient de `gba-core`, aucune adresse n'est inventée.
fn fenetre_irq_observee(bus: &mut MemoryMap, profondeur: u64) -> Value {
    let Ok(mut valeur) = serde_json::to_value(bus.irq_window()) else {
        return Value::Null;
    };
    let if_mirror = bus.read16(IrqWindow::GBATEK.flag);
    if let Some(objet) = valeur.as_object_mut() {
        let _ = objet.insert(String::from("depth"), json!(profondeur));
        let _ = objet.insert(String::from("if_mirror"), json!(if_mirror));
    }
    valeur
}

/// Observation ADR-011 : valeur réellement renvoyée par le bus, sans cycle.
fn observation_video(bus: &MemoryMap) -> Value {
    json!({"address": ADRESSE_VRAM, "value": bus.raw_read16(ADRESSE_VRAM)})
}

/// Sink d'observation : reçoit les miroirs d'écriture **en attente** dans le
/// bus, exactement comme l'APU les recevrait, sans toucher aux cycles.
#[derive(Debug, Default)]
struct RecepteurAudio(Vec<AudioRegisterWrite>);

impl AudioWriteSink for RecepteurAudio {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        self.0.push(write);
    }
}

fn ecritures_audio_observees(bus: &mut MemoryMap) -> Value {
    let mut recepteur = RecepteurAudio::default();
    bus.drain_audio_writes(&mut recepteur);
    serde_json::to_value(&recepteur.0).unwrap_or_default()
}

/// Observations prélevées sur la machine à un instant donné.
#[derive(Debug)]
struct Observations {
    irq: Value,
    video: Value,
    audio: Value,
}

/// Deux états réellement observés sur le même bus : `avant` (fenêtre IRQ
/// imbriquée, VRAM lue, écritures audio en attente) et `diverge` (fenêtres
/// fermées, miroir nul, VRAM modifiée, file drainée).
fn observations_machine() -> (Observations, Observations) {
    let mut bus = MemoryMap::new();
    bus.write16(IrqWindow::GBATEK.flag, MASQUE_IF_OBSERVE);
    bus.enter_nested_execution();
    bus.enter_nested_execution();
    bus.write16(ADRESSE_VRAM, MOT_VRAM_OBSERVE);
    bus.write16(TMNCNT_H_BASE, VALEUR_TIMER_OBSERVEE);

    let avant = Observations {
        irq: fenetre_irq_observee(&mut bus, PROFONDEUR_OBSERVEE),
        video: observation_video(&bus),
        audio: ecritures_audio_observees(&mut bus),
    };

    bus.exit_nested_execution();
    bus.exit_nested_execution();
    bus.write16(IrqWindow::GBATEK.flag, 0);
    bus.write16(ADRESSE_VRAM, MOT_VRAM_DIVERGENT);
    let diverge = Observations {
        irq: fenetre_irq_observee(&mut bus, 0),
        video: observation_video(&bus),
        audio: ecritures_audio_observees(&mut bus),
    };

    (avant, diverge)
}

/// Params transmis à l'outil MCP existant `step_instruction` : c'est le point
/// de production où l'hôte remonte l'observation matérielle, comme il remonte
/// déjà `buttons` à `set_keypad_state`.
fn parametres_observation(observations: &Observations) -> Value {
    let mut objet = Map::new();
    let _ = objet.insert(String::from(CLE_IRQ), observations.irq.clone());
    let _ = objet.insert(String::from(CLE_VIDEO), observations.video.clone());
    let _ = objet.insert(String::from(CLE_AUDIO), observations.audio.clone());
    Value::Object(objet)
}

fn rapporter(id: u64, serveur: &mut McpServer, observations: &Observations) {
    let _ = reponse(
        serveur,
        &requete(id, "step_instruction", parametres_observation(observations)),
    );
}

/// État du serveur avant le rembobinage. La séquence de frames est celle des
/// contrats W14 : le snapshot restauré par `rewind_frames(1)` est précisément
/// celui qui a capturé l'observation initiale.
#[derive(Debug)]
struct Scenario {
    serveur: McpServer,
    avant: Value,
    courant: Value,
    observe: Observations,
    diverge: Observations,
}

fn scenario_avant_rewind() -> Scenario {
    let (observe, diverge) = observations_machine();
    let mut serveur = McpServer::new();
    // Le mécanisme de rewind est vert avant le producteur : on le vérifie
    // d'abord dans le journal RED, pour isoler la dette de production.
    let _ = reponse(&mut serveur, &requete(1, "step_instruction", json!({})));
    let _ = reponse(&mut serveur, &requete(2, "step_frame", json!({})));

    rapporter(3, &mut serveur, &observe);
    let avant = session_de(&serveur);

    let _ = reponse(&mut serveur, &requete(4, "step_frame", json!({})));
    let _ = reponse(&mut serveur, &requete(5, "step_frame", json!({})));
    rapporter(6, &mut serveur, &diverge);
    let courant = session_de(&serveur);

    Scenario {
        serveur,
        avant,
        courant,
        observe,
        diverge,
    }
}

#[derive(Debug)]
struct Valeurs<'a> {
    observe: &'a Value,
    diverge: &'a Value,
    avant: &'a Value,
    courant: &'a Value,
}

fn verifier_production(
    serveur: &mut McpServer,
    id: u64,
    cle: &str,
    valeurs: &Valeurs<'_>,
    contexte: &str,
) {
    assert_ne!(
        valeurs.observe, valeurs.diverge,
        "{contexte} : prérequis : les deux observations prélevées sur le bus doivent différer"
    );

    // 1. Le rembobinage, seul, est déjà opérationnel aujourd'hui.
    let rembobinage = reponse(serveur, &requete(id, "rewind_frames", json!({"frames": 1})));
    assert!(
        sans_erreur(&rembobinage),
        "{contexte} : rewind_frames doit rester un outil reconnu (obtenu : {rembobinage})"
    );
    assert!(
        rembobine(&rembobinage),
        "{contexte} : un snapshot postérieur doit être rembobinable (obtenu : {rembobinage})"
    );
    let apres = session_de(serveur);
    assert_eq!(
        etat_machine(&apres),
        etat_machine(valeurs.avant),
        "{contexte} : rewind_frames doit restituer tout l'état machine observé avant la divergence (ADR-001)"
    );

    // 2. Dette W14 finding 4 : l'observation remontée par l'hôte n'atteint
    // jamais la Session — c'est l'absence de producteur, pas un défaut de rewind.
    assert_eq!(
        champ(valeurs.courant, cle),
        valeurs.diverge.clone(),
        "{contexte} : AUCUN PRODUCTEUR — step_instruction doit consigner l'observation matérielle divergente remontée dans ses params ({cle})"
    );
    assert_eq!(
        champ(valeurs.avant, cle),
        valeurs.observe.clone(),
        "{contexte} : AUCUN PRODUCTEUR — step_instruction doit consigner l'observation matérielle initiale remontée dans ses params ({cle})"
    );
    assert_eq!(
        champ(&apres, cle),
        valeurs.observe.clone(),
        "{contexte} : rewind_frames doit restituer l'observation produite avant la divergence ({cle})"
    );
}

#[test]
fn producteur_irq_window_alimente_la_session_depuis_la_fenetre_imbriquee() {
    let Scenario {
        mut serveur,
        avant,
        courant,
        observe,
        diverge,
    } = scenario_avant_rewind();
    let valeurs = Valeurs {
        observe: &observe.irq,
        diverge: &diverge.irq,
        avant: &avant,
        courant: &courant,
    };
    verifier_production(
        &mut serveur,
        7,
        CLE_IRQ,
        &valeurs,
        "fenêtre IRQ imbriquée (ADR-009)",
    );
}

#[test]
fn producteur_video_raw_read_alimente_la_session_depuis_le_bus() {
    let Scenario {
        mut serveur,
        avant,
        courant,
        observe,
        diverge,
    } = scenario_avant_rewind();
    let valeurs = Valeurs {
        observe: &observe.video,
        diverge: &diverge.video,
        avant: &avant,
        courant: &courant,
    };
    verifier_production(
        &mut serveur,
        8,
        CLE_VIDEO,
        &valeurs,
        "observation vidéo raw_read16 (ADR-011)",
    );
}

#[test]
fn producteur_pending_audio_writes_alimente_la_session_depuis_le_bus() {
    let Scenario {
        mut serveur,
        avant,
        courant,
        observe,
        diverge,
    } = scenario_avant_rewind();
    let valeurs = Valeurs {
        observe: &observe.audio,
        diverge: &diverge.audio,
        avant: &avant,
        courant: &courant,
    };
    verifier_production(
        &mut serveur,
        9,
        CLE_AUDIO,
        &valeurs,
        "écritures audio en attente (ADR-007)",
    );
}
