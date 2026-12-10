//! Contrats TDD W16-01 — producteur machine → MCP bout en bout (Time-Travel).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, nouveau et disjoint de
//! tous les autres tests. Aucun `crates/*`, aucun autre test, aucun document,
//! aucun script, aucun manifeste, aucun LEDGER.
//!
//! # Dette couverte
//!
//! W15-01 livre un **relais hôte** : la machine est observée par l'appelant,
//! puis les valeurs sont passées dans les `params` de `step_instruction`.
//! Finding F2 de l'audit W15, depuis corrigé : aucun chemin **automatique**
//! n'existait alors : `McpServer` ne possédait ni `Cpu` ni `MemoryMap`, et
//! `consigner_observations` ne faisait que désérialiser des valeurs déjà
//! produites. Le présent contrat a exigé le producteur machine → MCP, désormais
//! livré et couvert par des contrats armés et verts.
//!
//! # Interface attendue (documentée, jamais appelée ici)
//!
//! 1. `gba-mcp` détient ou reçoit une machine réelle (`Cpu<B: Bus>`,
//!    `&mut impl Bus` ou `MemoryMap`) — sans qu'aucune observation ne soit
//!    injectée par l'appelant ;
//! 2. une fonction de production lit `Cpu::last_observation()`,
//!    `Bus::irq_window()`, `Bus::raw_read16()` et `drain_audio_writes()` ;
//! 3. elle renseigne les champs `irq_window`, `video_raw_read` et
//!    `pending_audio_writes` de `Session` **avant** la capture du snapshot
//!    de `step_instruction`, pour que `rewind_frames` restitue l'état observé ;
//! 4. le relais `params` de W15 reste accepté, mais il ne doit plus être le
//!    seul chemin de production.
//!
//! # Nature des contrats
//!
//! Ils sont **structurels** : ils lisent les sources de `gba-mcp` et
//! n'appellent aucune méthode inexistante, donc la compilation reste verte.
//! Si une lacune réelle existe, ils échouent sur une assertion (cause
//! matérielle), jamais sur une fixture absente ni sur une erreur de
//! compilation. Aucune valeur d'oracle, aucun cycle compté, aucune suite de
//! référence lancée, aucune assertion existante modifiée.
//!
//! Journal RED historique (non rejoué) :
//! `cargo test --test w16_tt_end_to_end -- --ignored --nocapture`
//! (code 101 : trois échecs sur l'absence de chemin machine → MCP).

use std::fs;
use std::path::PathBuf;

/// Dossier des sources de la crate MCP. Le harnais parcourt toutes les
/// sources `.rs` pour rester indifférent à l'organisation interne choisie par
/// l'implémentation.
const SOURCES_MCP: &str = "crates/gba-mcp/src";

fn racine() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Lecture sans panique : un fichier absent donne une chaîne vide.
fn lire(relatif: &str) -> String {
    fs::read_to_string(racine().join(relatif)).unwrap_or_default()
}

/// Sources `.rs` de `gba-mcp`, triées pour un diagnostic déterministe.
fn sources_mcp() -> Vec<(String, String)> {
    let Ok(entrees) = fs::read_dir(racine().join(SOURCES_MCP)) else {
        return Vec::new();
    };
    let mut sources: Vec<(String, String)> = entrees
        .filter_map(|entree| {
            let entree = entree.ok()?;
            let chemin = entree.path();
            if chemin.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                return None;
            }
            let nom = chemin.file_name()?.to_str()?.to_string();
            Some((nom, fs::read_to_string(chemin).unwrap_or_default()))
        })
        .collect();
    sources.sort_by(|gauche, droite| gauche.0.cmp(&droite.0));
    sources
}

/// Retire les commentaires : seule la présence réelle du chemin de production
/// dans le code est vérifiée, pas une prose qui le décrirait.
fn sans_commentaires(source: &str) -> String {
    let mut sortie = String::new();
    let mut en_bloc = false;
    for ligne in source.lines() {
        let mut code = String::new();
        let mut caracteres = ligne.chars().peekable();
        while let Some(caractere) = caracteres.next() {
            if en_bloc {
                if caractere == '*' && caracteres.peek() == Some(&'/') {
                    let _ = caracteres.next();
                    en_bloc = false;
                }
                continue;
            }
            if caractere == '/' && caracteres.peek() == Some(&'/') {
                break;
            }
            if caractere == '/' && caracteres.peek() == Some(&'*') {
                let _ = caracteres.next();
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

/// Identifiant entier suivant une position (découpage sur les
/// non-alphanumériques), sans expression régulière.
fn a_mot(texte: &str, mot: &str) -> bool {
    texte
        .split(|caractere: char| !caractere.is_ascii_alphanumeric() && caractere != '_')
        .any(|fragment| fragment == mot)
}

fn identifiant_apres(source: &str, position: usize) -> &str {
    let reste = &source[position..];
    let mut fin = 0_usize;
    for (index, caractere) in reste.char_indices() {
        if caractere.is_ascii_alphanumeric() || caractere == '_' {
            fin = index + caractere.len_utf8();
        } else {
            break;
        }
    }
    &reste[..fin]
}

/// Corps délimité à partir d'une position, borné par la fin de la source si la
/// déclaration est incomplète ; aucune panique.
fn corps_depuis(source: &str, position: usize, ouvrant: char, fermant: char) -> &str {
    let Some(decalage) = source[position..].find(ouvrant) else {
        return "";
    };
    let ouverture = position + decalage;
    let mut profondeur = 0_i32;
    for (index, caractere) in source[ouverture..].char_indices() {
        if caractere == ouvrant {
            profondeur += 1;
        } else if caractere == fermant {
            profondeur -= 1;
            if profondeur == 0 {
                return &source[ouverture..ouverture + index + 1];
            }
        }
    }
    &source[ouverture..]
}

/// Toutes les fonctions d'une source : `(identifiant, signature, corps)`.
fn fonctions(source: &str) -> Vec<(&str, &str, &str)> {
    let mut resultat = Vec::new();
    let mut reste = source;
    while let Some(position) = reste.find("fn ") {
        let depart = position + 3;
        let identifiant = identifiant_apres(reste, depart);
        if identifiant.is_empty() {
            reste = &reste[depart..];
            continue;
        }
        let Some(decalage) = reste[depart..].find('{') else {
            break;
        };
        let ouverture = depart + decalage;
        let signature = &reste[depart..ouverture];
        let corps = corps_depuis(reste, ouverture, '{', '}');
        resultat.push((identifiant, signature, corps));
        reste = &reste[ouverture.saturating_add(corps.len())..];
    }
    resultat
}

fn code_mcp() -> Vec<(String, String)> {
    sources_mcp()
        .into_iter()
        .map(|(nom, source)| (nom, sans_commentaires(&source)))
        .collect()
}

/// Fonction de production recherchée : sa signature porte un type machine,
/// son corps lit les quatre points d'observation GBATEK et renseigne les
/// trois champs matériels de `Session`.
fn capture_machine(sources: &[(String, String)]) -> Option<(String, String)> {
    let types_machine = ["Cpu", "Bus", "MemoryMap"];
    let observations = [
        "last_observation(",
        "irq_window(",
        "raw_read16(",
        "drain_audio_writes(",
    ];
    let champs = ["irq_window", "video_raw_read", "pending_audio_writes"];
    for (fichier, code) in sources {
        for (identifiant, signature, corps) in fonctions(code) {
            let machine = types_machine
                .iter()
                .any(|type_machine| a_mot(signature, type_machine));
            let lit_machine = observations.iter().all(|appel| corps.contains(appel));
            let renseigne_session = champs.iter().all(|champ| corps.contains(champ));
            if machine && lit_machine && renseigne_session {
                return Some((identifiant.to_string(), fichier.clone()));
            }
        }
    }
    None
}

/// Corps des bras `step_instruction` présents dans les sources MCP.
fn bras_step_instruction(sources: &[(String, String)]) -> Vec<&str> {
    let marqueur = "\"step_instruction\"";
    let mut branches = Vec::new();
    for (_, code) in sources {
        let mut reste = code.as_str();
        while let Some(position) = reste.find(marqueur) {
            let apres = &reste[position + marqueur.len()..];
            let corps = corps_depuis(apres, 0, '{', '}');
            if !corps.is_empty() {
                branches.push(corps);
            }
            reste = apres;
        }
    }
    branches
}

/// RED 1 (à la rédaction) — la racine du finding F2 : `gba-mcp` ne possédait ni
/// ne recevait de machine, donc aucune observation réelle ne pouvait atteindre
/// `Session`. Le producteur est depuis livré et le contrat est armé et vert.
#[test]
fn producteur_machine_vers_session_sans_params_existe_dans_gba_mcp() {
    let sources = code_mcp();
    assert!(
        !sources.is_empty(),
        "AUCUN CHEMIN machine → MCP : aucune source de gba-mcp n'est lisible"
    );
    assert!(
        capture_machine(&sources).is_some(),
        "AUCUN CHEMIN machine → MCP : gba-mcp ne lit ni Cpu::last_observation(), ni Bus::irq_window()/raw_read16(), ni drain_audio_writes() pour renseigner Session ; les seules observations viennent encore des params du relais W15"
    );
}

/// RED 2 (à la rédaction) — même avec un producteur, le chemin devait être
/// câblé dans `step_instruction` **avant** la capture du snapshot ; sinon le
/// rembobinage restituait l'état antérieur à la divergence. Le câblage est livré.
#[test]
fn step_instruction_capture_la_machine_avant_le_snapshot() {
    let sources = code_mcp();
    let producteur = capture_machine(&sources);
    assert!(
        producteur.is_some(),
        "AUCUN CHEMIN machine → MCP : RED 1, aucun producteur ne lit la machine réelle"
    );
    let Some((fonction, _fichier)) = producteur else {
        return;
    };
    let branches = bras_step_instruction(&sources);
    assert!(
        !branches.is_empty(),
        "AUCUN CHEMIN machine → MCP : bras « step_instruction » introuvable dans gba-mcp"
    );
    let appel = format!("{fonction}(");
    let capte_avant = branches.iter().any(|branche| {
        let Some(appel_position) = branche.find(appel.as_str()) else {
            return false;
        };
        let Some(snapshot_position) = branche.find("session.step_instruction()") else {
            return false;
        };
        appel_position < snapshot_position
    });
    assert!(
        capte_avant,
        "AUCUN CHEMIN machine → MCP : step_instruction doit appeler {fonction} avant la capture du snapshot de Session, sans injection par params"
    );
}

/// RED 3 (à la rédaction) — le producteur devait être atteignable sans aucun
/// `params` : un relais de valeurs fournies par l'appelant ne constituait pas un
/// chemin automatique. Le chemin sans relais est livré.
#[test]
fn serveur_mcp_peut_capturer_sans_injection_par_params() {
    let sources = code_mcp();
    let observations = [
        "last_observation(",
        "irq_window(",
        "raw_read16(",
        "drain_audio_writes(",
    ];
    let sans_params = sources.iter().any(|(_, code)| {
        fonctions(code).iter().any(|(_, signature, corps)| {
            ["Cpu", "Bus", "MemoryMap"]
                .iter()
                .any(|type_machine| a_mot(signature, type_machine))
                && !a_mot(signature, "parametres")
                && observations.iter().any(|appel| corps.contains(appel))
                && corps.contains("session")
        })
    });
    assert!(
        sans_params,
        "AUCUN CHEMIN machine → MCP : aucune fonction de gba-mcp ne lit la machine réelle pour renseigner Session sans recevoir les observations dans ses params"
    );
}

/// Garde verte — le relais W15 reste opérationnel, aucun fichier de ROM n'est
/// lu au test, et ce harnais ne recopie aucune valeur d'oracle ni ancre de
/// verdict (les motifs sont assemblés pour ne pas se matcher eux-mêmes).
#[test]
fn relais_w15_reste_compatible_sans_lecture_de_rom() {
    let sources = code_mcp();
    assert!(
        !sources.is_empty(),
        "garde verte : sources gba-mcp introuvables"
    );
    let relais = sources.iter().any(|(_, code)| {
        fonctions(code).iter().any(|(nom, signature, corps)| {
            *nom == "consigner_observations"
                && a_mot(signature, "parametres")
                && ["irq_window", "video_raw_read", "pending_audio_writes"]
                    .iter()
                    .all(|cle| corps.contains(cle))
        })
    });
    assert!(
        relais,
        "le relais W15 par params doit rester compatible avec la Session"
    );
    for (_, code) in &sources {
        for interdit in [
            concat!("std::", "fs"),
            concat!("File::", "open"),
            concat!("GBA_REF", "_ROMS"),
            concat!("un", "wrap("),
            concat!("ex", "pect("),
            concat!("pan", "ic!"),
        ] {
            assert!(
                !code.contains(interdit),
                "gba-mcp ne doit pas introduire « {interdit} » dans le chemin de production"
            );
        }
    }
    let propre = sans_commentaires(&lire("tests/w16_tt_end_to_end.rs"));
    for interdit in [
        concat!("roms", "/"),
        concat!("GBA_REF", "_ROMS"),
        concat!("CYCLES_PER", "_FRAME"),
    ] {
        assert!(
            !propre.contains(interdit),
            "ce harnais ne doit pas contenir « {interdit} » : aucun oracle, aucun cycle, aucune lecture de ROM"
        );
    }
}
