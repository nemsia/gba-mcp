//! Pilotage fonctionnel d'une ROM GBA au travers des outils MCP.
//!
//! L'exemple lit les octets de la ROM côté hôte, les confie à
//! [`gba_mcp::McpServer::charger_rom`], puis n'exerce plus que des appels
//! `tools/call` via [`gba_mcp::McpServer::handle`] : aucune lecture directe du
//! bus, aucun accès à la machine, aucune horloge système ni valeur d'oracle.
//!
//! Chaque ligne écrite sur la sortie standard est une observation JSON
//! compacte : libellé d'étape, compteurs de l'outil quand il en fournit,
//! `bg_hofs[0]`, `DISPCNT`, premier sprite OAM non masqué et état de
//! `detect_panic`. Les échantillonnages d'instruction sont bornés pour ne
//! jamais boucler indéfiniment et ne produisent que quelques lignes.
//!
//! Usage : `cargo run -p gba-mcp --example mcp_play_rom -- roms/mon-jeu.gba`
//! (ou `GBA_ROM=/chemin/vers/mon-jeu.gba`). La ROM n'est pas versionnée.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

use gba_mcp::McpServer;
use serde_json::{Map, Value, json};

/// `KEYINPUT` bit 0 (GBATEK) : touche A, active à haut.
const TOUCHE_A: u64 = 1;
/// `KEYINPUT` bit 3 (GBATEK) : touche START.
const TOUCHE_START: u64 = 8;
/// `KEYINPUT` bit 4 (GBATEK) : flèche droite.
const TOUCHE_DROITE: u64 = 16;

/// Budget d'instructions du saut, borne anti-boucle explicite : une itération
/// du jeu consomme ~1200 instructions, ce budget couvre une dizaine de frames.
const BUDGET_SAUT: u32 = 12_000;
/// Intervalle entre deux observations de la boucle d'instructions.
const ECHANTILLON: u32 = 1500;
/// Frames exécutées par lot de traversée (borne propre à `step_frames`).
const FRAMES_PAR_BLOC: u64 = 10;
/// Nombre maximum de lots : borne explicite du total d'instructions de la
/// traversée, chaque lot étant lui-même borné par `MAX_FRAMES` côté serveur.
const BLOCS_MAX: u32 = 40;
/// Fréquence d'émission des observations de traversée, en lots.
const CADENCE_OBSERVATION: u32 = 4;
/// Haut de l'écran (160 lignes) : seuil d'observation générique d'un sprite.
const HAUT_ECRAN: u64 = 64;

fn main() -> ExitCode {
    let Some(chemin) = chemin_rom() else {
        let _ = writeln!(
            io::stderr(),
            "Usage : cargo run -p gba-mcp --example mcp_play_rom -- <rom.gba> (ou GBA_ROM)"
        );
        return ExitCode::FAILURE;
    };
    let octets = match fs::read(&chemin) {
        Ok(octets) => octets,
        Err(cause) => {
            let _ = writeln!(io::stderr(), "Lecture ROM impossible ({chemin}) : {cause}");
            return ExitCode::FAILURE;
        }
    };
    let mut serveur = McpServer::new();
    if let Err(cause) = serveur.charger_rom(&octets) {
        let _ = writeln!(
            io::stderr(),
            "Chargement ROM impossible ({chemin}) : {cause}"
        );
        return ExitCode::FAILURE;
    }
    scenario(&mut serveur);
    ExitCode::SUCCESS
}

/// Chemin de la ROM : argument de ligne de commande, puis variable d'environnement.
fn chemin_rom() -> Option<String> {
    let argument = env::args().nth(1).filter(|texte| !texte.is_empty());
    argument.or_else(|| env::var("GBA_ROM").ok().filter(|texte| !texte.is_empty()))
}

/// Appelle un outil par une requête JSON-RPC `tools/call` et en extrait la donnée.
///
/// Toute étape de parsing est explicite : une réponse absente ou mal formée
/// devient `Value::Null`, jamais une panique ni une valeur fabriquée.
fn appel(serveur: &mut McpServer, id: &mut u64, nom: &str, arguments: Value) -> Value {
    *id = id.wrapping_add(1);
    let Some(requete) = serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": *id,
        "method": "tools/call",
        "params": {"name": nom, "arguments": arguments},
    }))
    .ok() else {
        return Value::Null;
    };
    let Some(enveloppe) = serde_json::from_str::<Value>(&serveur.handle(&requete)).ok() else {
        return Value::Null;
    };
    let Some(texte) = enveloppe
        .get("result")
        .and_then(|resultat| resultat.get("content"))
        .and_then(Value::as_array)
        .and_then(|contenu| contenu.first())
        .and_then(|bloc| bloc.get("text"))
        .and_then(Value::as_str)
    else {
        return Value::Null;
    };
    serde_json::from_str::<Value>(texte).unwrap_or(Value::Null)
}

/// Champ numérique d'un résultat d'outil, avec zéro pour un champ absent.
fn nombre(valeur: &Value, cle: &str) -> u64 {
    valeur.get(cle).and_then(Value::as_u64).unwrap_or_default()
}

/// Entrées OAM non masquées, dans l'ordre des index GBATEK.
fn sprites_non_masques(video: &Value) -> Vec<&Value> {
    video
        .get("sprites")
        .and_then(Value::as_array)
        .map(|sprites| {
            sprites
                .iter()
                .filter(|sprite| sprite.get("masque").and_then(Value::as_bool) == Some(false))
                .collect()
        })
        .unwrap_or_default()
}

/// Premier sprite non masqué de l'OAM, sous forme `(x, y)`.
fn joueur(video: &Value) -> Option<(u64, u64)> {
    let sprite = sprites_non_masques(video).first().copied()?;
    Some((nombre(sprite, "x"), nombre(sprite, "y")))
}

/// Premier sprite non masqué situé dans le haut de l'écran, `(index, x, y)`.
fn sprite_en_haut(video: &Value) -> Option<(u64, u64, u64)> {
    let sprite = sprites_non_masques(video)
        .into_iter()
        .find(|sprite| nombre(sprite, "y") <= HAUT_ECRAN)?;
    Some((
        nombre(sprite, "index"),
        nombre(sprite, "x"),
        nombre(sprite, "y"),
    ))
}

/// Prélève les deux observations pures utilisées dans chaque ligne.
fn prelever(serveur: &mut McpServer, id: &mut u64) -> (Value, Value) {
    let video = appel(serveur, id, "get_video_state", json!({}));
    let diagnostic = appel(serveur, id, "detect_panic", json!({}));
    (video, diagnostic)
}

/// Construit une observation concise, sans tableau de palette ni réponse brute.
fn observation(
    libelle: &str,
    mouvement: Option<&Value>,
    video: &Value,
    diagnostic: &Value,
) -> Value {
    let mut ligne = Map::new();
    ligne.insert(String::from("etape"), Value::from(libelle));
    if let Some(pas) = mouvement {
        for cle in ["frames", "cycles", "reason"] {
            if let Some(valeur) = pas.get(cle) {
                ligne.insert(String::from(cle), valeur.clone());
            }
        }
    }
    let hofs = video
        .get("bg_hofs")
        .and_then(Value::as_array)
        .and_then(|valeurs| valeurs.first())
        .map(|valeur| valeur.as_u64().unwrap_or_default())
        .unwrap_or_default();
    ligne.insert(String::from("bg_hofs0"), Value::from(hofs));
    ligne.insert(
        String::from("dispcnt"),
        Value::from(nombre(video, "dispcnt")),
    );
    let sprite = match joueur(video) {
        Some((x, y)) => json!({"x": x, "y": y}),
        None => Value::Null,
    };
    ligne.insert(String::from("sprite"), sprite);
    ligne.insert(
        String::from("panic"),
        diagnostic.get("etat").cloned().unwrap_or(Value::Null),
    );
    Value::Object(ligne)
}

/// Ajoute des champs à une observation puis l'écrit sur une seule ligne.
fn ecrire(mut ligne: Value, extra: Option<&Value>) {
    if let (Some(champs), Some(Value::Object(extra))) = (ligne.as_object_mut(), extra) {
        for (cle, valeur) in extra {
            let _ = champs.insert(cle.clone(), valeur.clone());
        }
    }
    if let Ok(texte) = serde_json::to_string(&ligne) {
        let _ = writeln!(io::stdout(), "{texte}");
    }
}

/// Scénario fonctionnel : départ, déplacement, saut, traversée, redémarrage.
fn scenario(serveur: &mut McpServer) {
    let mut id = 0_u64;

    let pas = appel(
        serveur,
        &mut id,
        "step_frames",
        json!({"frames": 10, "keys": 0}),
    );
    let (video, diagnostic) = prelever(serveur, &mut id);
    ecrire(
        observation("depart-10f", Some(&pas), &video, &diagnostic),
        None,
    );

    let pas = appel(
        serveur,
        &mut id,
        "step_frames",
        json!({"frames": 60, "keys": TOUCHE_DROITE}),
    );
    let (video, diagnostic) = prelever(serveur, &mut id);
    ecrire(
        observation("droite-60f", Some(&pas), &video, &diagnostic),
        None,
    );

    // Saut : A est maintenu via l'outil officiel, puis l'exécution est
    // échantillonnée instruction par instruction (une frame de `step_frames`
    // contient plusieurs dizaines d'itérations du jeu).
    let _ = appel(
        serveur,
        &mut id,
        "set_keypad_state",
        json!({"buttons": TOUCHE_A, "frames": 0}),
    );
    let mut executees = 0_u32;
    let mut arret = "budget";
    let mut min_y: Option<u64> = None;
    let mut badge: Option<(u64, u64, u64)> = None;
    for index in 0..BUDGET_SAUT {
        let pas = appel(serveur, &mut id, "step_instruction", json!({}));
        if pas.get("reason").and_then(Value::as_str) != Some("executed") {
            arret = "arret";
            break;
        }
        executees = executees.saturating_add(1);
        if index % ECHANTILLON != 0 && index + 1 != BUDGET_SAUT {
            continue;
        }
        let (video, diagnostic) = prelever(serveur, &mut id);
        if let Some((_, y)) = joueur(&video) {
            min_y = Some(min_y.map_or(y, |courant| courant.min(y)));
        }
        let nouveau_badge = badge.is_none();
        badge = badge.or_else(|| sprite_en_haut(&video));
        let ligne = observation("saut-echantillon", Some(&pas), &video, &diagnostic);
        let extra = json!({"instruction": index + 1, "min_y": min_y});
        ecrire(ligne, Some(&extra));
        if nouveau_badge {
            if let Some((sprite, x, y)) = badge {
                let ligne = observation("badge-saut", Some(&pas), &video, &diagnostic);
                let extra =
                    json!({"instruction": index + 1, "badge": {"index": sprite, "x": x, "y": y}});
                ecrire(ligne, Some(&extra));
            }
        }
    }
    let resume = json!({
        "etape": "saut-resume",
        "instructions": executees,
        "arret": arret,
        "min_y_joueur": min_y,
        "badge": badge.map(|(sprite, x, y)| json!({"index": sprite, "x": x, "y": y})),
    });
    ecrire(resume, None);

    // Traversée : `step_frames` exécute ~60 itérations du jeu par frame. Les
    // lots bornent le nombre total d'instructions ; A est appuyé un lot sur
    // deux pour provoquer des sauts périodiques.
    let mut cycles_totaux = 0_u64;
    let mut frames_totales = 0_u64;
    let mut arret = "complete";
    let mut min_y: Option<u64> = None;
    let mut badge: Option<(u64, u64, u64)> = None;
    for bloc in 0..BLOCS_MAX {
        let touches = if bloc % 2 == 0 {
            TOUCHE_DROITE | TOUCHE_A
        } else {
            TOUCHE_DROITE
        };
        let pas = appel(
            serveur,
            &mut id,
            "step_frames",
            json!({"frames": FRAMES_PAR_BLOC, "keys": touches}),
        );
        if pas.get("reason").and_then(Value::as_str) != Some("complete") {
            arret = "arret";
        }
        frames_totales = frames_totales.saturating_add(nombre(&pas, "frames"));
        cycles_totaux = cycles_totaux.saturating_add(nombre(&pas, "cycles"));
        let (video, diagnostic) = prelever(serveur, &mut id);
        if let Some((_, y)) = joueur(&video) {
            min_y = Some(min_y.map_or(y, |courant| courant.min(y)));
        }
        let nouveau_badge = badge.is_none();
        badge = badge.or_else(|| sprite_en_haut(&video));
        if nouveau_badge || bloc % CADENCE_OBSERVATION == 0 || bloc + 1 == BLOCS_MAX {
            let ligne = observation("traversee-echantillon", Some(&pas), &video, &diagnostic);
            let extra = json!({"bloc": bloc + 1, "min_y": min_y});
            ecrire(ligne, Some(&extra));
            if nouveau_badge {
                if let Some((sprite, x, y)) = badge {
                    let ligne = observation("badge-traversee", Some(&pas), &video, &diagnostic);
                    let extra =
                        json!({"bloc": bloc + 1, "badge": {"index": sprite, "x": x, "y": y}});
                    ecrire(ligne, Some(&extra));
                }
            }
        }
        if badge.is_some() || arret != "complete" {
            break;
        }
    }
    let resume = json!({
        "etape": "traversee-resume",
        "frames": frames_totales,
        "cycles": cycles_totaux,
        "arret": arret,
        "min_y_joueur": min_y,
        "badge": badge.map(|(sprite, x, y)| json!({"index": sprite, "x": x, "y": y})),
    });
    ecrire(resume, None);

    // Redémarrage : START quelques frames, puis relâchement des touches.
    let _ = appel(
        serveur,
        &mut id,
        "set_keypad_state",
        json!({"buttons": 0, "frames": 0}),
    );
    let pas = appel(
        serveur,
        &mut id,
        "step_frames",
        json!({"frames": 3, "keys": TOUCHE_START}),
    );
    let (video, diagnostic) = prelever(serveur, &mut id);
    ecrire(
        observation("restart-start-3f", Some(&pas), &video, &diagnostic),
        None,
    );

    let pas = appel(
        serveur,
        &mut id,
        "step_frames",
        json!({"frames": 5, "keys": 0}),
    );
    let (video, diagnostic) = prelever(serveur, &mut id);
    ecrire(
        observation("restart-5f", Some(&pas), &video, &diagnostic),
        None,
    );
}
