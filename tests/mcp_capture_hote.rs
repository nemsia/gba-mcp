//! Contrats TDD — capture d'écran hébergée par l'hôte `gba-app` (limitation n°2).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/mcp-hote-video-tdd`. Aucun contrat existant, aucun crate, aucun
//! manifeste, aucun script, aucun document, aucune ROM et aucun `#[ignore]`
//! existant ne sont touchés. Aucune valeur d'oracle de verdict, de score ou de
//! PC n'est recopiée : seules des marqueurs de surface et une valeur de repli
//! JSON-RPC sont vérifiés.
//!
//! # Dette cadrée
//!
//! `capture_screen` / `screenshot` renvoient aujourd'hui toujours `-32601` :
//! aucune image ne peut être vérifiée. Les API d'hôte vidéo n'existent pas
//! encore ; le contrat est donc rédigé par **inspection du texte source**, dans
//! le style de `tests/mcp_frame_execution.rs` et
//! `tests/mcp_memory_and_rom.rs` : la compilation doit rester intacte et aucun
//! appel à une API absente n'est écrit. Les commentaires sont retirés avant
//! recherche : une documentation qui mentionne un outil ne satisfait pas le
//! contrat à sa place.
//!
//! Surface attendue dans `crates/gba-mcp/src/lib.rs` :
//!
//! - `pub trait HoteVideo` portant `fn on_events(&mut self, evenements: &[Event], bus: &MemoryMap)`
//!   et `fn capture_png(&self, chemin: &str) -> Result<CapturePng, String>` ;
//! - `pub fn run_io_avec_video(` et `handle_avec_video(` ;
//! - les bras `"screenshot"` et `"capture_screen"` appellent `hote.capture_png(` ;
//! - le corps de `step_frames` draine les événements matériels puis appelle
//!   `hote.on_events(`.
//!
//! Surface attendue dans `crates/gba-app/src/` : une implémentation
//! `impl HoteVideo for HoteMcpVideo` (les noms `HoteMcp` et `HoteVideoApp`
//! sont également acceptés comme équivalents documentés), un encodage PNG réel
//! via `png::` à partir du framebuffer RGB555 natif, sans ajouter `gba-ppu` à
//! `gba-mcp`, et un appel à `gba_mcp::run_io_avec_video(` dans `main.rs`.
//!
//! Le seul test vert est le repli : sans hôte vidéo, `capture_screen` doit
//! continuer à renvoyer `-32601`, sans capture fantôme. Le contrat d'implémentation
//! reste `#[ignore = "WIP"]` jusqu'à la livraison ; seul cet attribut sera retiré.

use gba_mcp::McpServer;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide : le contrat
/// échoue par assertion, jamais par une erreur de compilation.
fn lire(relatif: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif)).unwrap_or_default()
}

/// Tous les fichiers Rust d'un dossier, récursivement.
fn sources_sous(relatif: &str) -> Vec<String> {
    fn visiter(chemin: &Path, sortie: &mut Vec<String>) {
        let Ok(entrees) = fs::read_dir(chemin) else {
            return;
        };
        for entree in entrees.flatten() {
            let chemin_enfant = entree.path();
            if chemin_enfant.is_dir() {
                visiter(&chemin_enfant, sortie);
            } else if chemin_enfant.extension().and_then(|e| e.to_str()) == Some("rs") {
                sortie.push(fs::read_to_string(&chemin_enfant).unwrap_or_default());
            }
        }
    }
    let mut sortie = Vec::new();
    visiter(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif),
        &mut sortie,
    );
    sortie
}

/// Retire les commentaires Rust en conservant les sauts de ligne : une
/// documentation qui mentionne un outil ne doit pas satisfaire un contrat.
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

/// Compare les marqueurs indépendamment de la mise en forme : la ponctuation
/// des paramètres n'est pas une spécification, les types et les noms le sont.
fn compacte(texte: &str) -> String {
    texte
        .to_lowercase()
        .chars()
        .filter(|caractere| !caractere.is_whitespace() && *caractere != ',')
        .collect()
}

fn contient(texte: &str, motif: &str) -> bool {
    let a = compacte(texte);
    let b = compacte(motif);
    a.contains(&b)
}

fn contient_un(texte: &str, motifs: &[&str]) -> bool {
    motifs.iter().any(|motif| contient(texte, motif))
}

/// Corps délimité par accolades qui suit un marqueur ; chaîne vide si absent.
fn corps_apres(source: &str, marqueur: &str) -> String {
    let Some(debut) = source.find(marqueur) else {
        return String::new();
    };
    let Some(relatif) = source[debut..].find('{') else {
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

/// Corps d'un bras de `match` commençant à `marqueur`, arrêté à la virgule ou
/// à l'accolade fermante de premier niveau. Les chaînes sont ignorées dans le
/// comptage des délimiteurs ; aucun indexage non borné ni panique.
fn bras_apres(source: &str, marqueur: &str) -> String {
    let Some(debut) = source.find(marqueur) else {
        return String::new();
    };
    let Some(fleche) = source[debut..].find("=>") else {
        return String::new();
    };
    let depart = debut + fleche + 2;
    let octets = source.as_bytes();
    let (mut accolades, mut parentheses, mut crochets) = (0_i32, 0_i32, 0_i32);
    let (mut chaine, mut echappement) = (false, false);
    let mut index = depart;
    while index < octets.len() {
        let octet = octets[index];
        if chaine {
            if echappement {
                echappement = false;
            } else if octet == b'\\' {
                echappement = true;
            } else if octet == b'"' {
                chaine = false;
            }
            index += 1;
            continue;
        }
        match octet {
            b'"' => chaine = true,
            b'{' => accolades += 1,
            b'}' => {
                if accolades == 0 && parentheses == 0 && crochets == 0 {
                    return source[depart..index].to_string();
                }
                accolades -= 1;
            }
            b'(' => parentheses += 1,
            b')' => parentheses -= 1,
            b'[' => crochets += 1,
            b']' => crochets -= 1,
            b',' if accolades == 0 && parentheses == 0 && crochets == 0 => {
                return source[depart..index].to_string();
            }
            _ => {}
        }
        index += 1;
    }
    source[depart..].to_string()
}

/// La bibliothèque doit définir le trait d'hôte vidéo, avec les deux signatures
/// exactes : l'hôte fournit les événements et le framebuffer, `gba-mcp` ne
/// possède ni PPU ni encodeur.
fn verifie_trait_hote_video() {
    let code = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    assert!(
        contient(&code, "pub trait HoteVideo"),
        "gba-mcp doit définir pub trait HoteVideo"
    );
    let trait_code = corps_apres(&code, "pub trait HoteVideo");
    assert!(
        !trait_code.is_empty(),
        "le corps de HoteVideo doit être identifiable"
    );
    assert!(
        contient(&trait_code, "fn on_events(&mut self"),
        "HoteVideo::on_events doit recevoir &mut self"
    );
    assert!(
        contient_un(&trait_code, &["&[Event]", "&[gba_core::Event]"]),
        "HoteVideo::on_events doit recevoir la tranche d'événements matériels"
    );
    assert!(
        contient_un(&trait_code, &["&MemoryMap", "&gba_mem::MemoryMap"]),
        "HoteVideo::on_events doit recevoir le bus possédé par l'hôte"
    );
    assert!(
        contient(&trait_code, "fn capture_png(&self"),
        "HoteVideo::capture_png doit être une observation immuable"
    );
    assert!(
        contient(&trait_code, "Result<CapturePng, String>"),
        "HoteVideo::capture_png doit renvoyer Result<CapturePng, String>"
    );
}

/// Les deux points d'entrée de la boucle stdio avec hôte vidéo doivent exister.
fn verifie_points_entree_video() {
    let code = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    assert!(
        contient(&code, "pub fn run_io_avec_video("),
        "gba-mcp doit exposer pub fn run_io_avec_video("
    );
    assert!(
        contient(&code, "handle_avec_video("),
        "le dispatch JSON-RPC doit proposer handle_avec_video("
    );
}

/// Les deux noms d'outils doivent appeler l'hôte : un `-32601` inconditionnel
/// dans ces bras serait une régression de la surface MCP.
fn verifie_bras_capture_appellent_l_hote() {
    let code = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let dispatch = corps_apres(&code, "fn outil(");
    assert!(
        !dispatch.is_empty(),
        "le dispatch des outils du serveur doit être identifiable"
    );
    for outil in ["screenshot", "capture_screen"] {
        let motif = format!("\"{outil}\"");
        assert!(
            dispatch.contains(motif.as_str()),
            "l'outil {outil} doit rester exposé par McpServer::outil"
        );
        let bras = bras_apres(&dispatch, &motif);
        assert!(
            contient(&bras, "hote.capture_png("),
            "le bras {outil} doit appeler hote.capture_png( ; obtenu : {bras}"
        );
    }
}

/// `step_frames` doit drainer les événements matériels puis les transmettre à
/// l'hôte vidéo, exactement comme le fait la boucle de l'hôte GUI.
fn verifie_step_frames_transmet_les_evenements() {
    let code = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let dispatch = corps_apres(&code, "fn outil(");
    let bras = corps_apres(&dispatch, "\"step_frames\" =>");
    assert!(
        !bras.is_empty(),
        "le corps de step_frames doit être identifiable"
    );
    let drain = [
        "pour_chaque_evenement(",
        "drain_evenements(",
        "drain_evenement(",
        "evenements_a_drain(",
    ]
    .iter()
    .filter_map(|marqueur| bras.find(marqueur))
    .min()
    .unwrap_or(usize::MAX);
    let appel = bras.find("hote.on_events(").unwrap_or(usize::MAX);
    assert_ne!(
        drain,
        usize::MAX,
        "step_frames doit drainer les événements du bus matériel"
    );
    assert_ne!(
        appel,
        usize::MAX,
        "step_frames doit transmettre les événements à hote.on_events("
    );
    assert!(
        drain < appel,
        "le drain des événements doit précéder hote.on_events("
    );
}

/// L'hôte `gba-app` implémente le trait, encode réellement un PNG depuis le
/// framebuffer RGB555 natif, et le binary stdio appelle le nouveau point
/// d'entrée. `gba-mcp` ne gagne aucune dépendance vers `gba-ppu`.
fn verifie_hote_app_et_frontiere_video() {
    let app: String = sources_sous("crates/gba-app/src/").into_iter().collect();
    let app = sans_commentaires(&app);
    assert!(
        contient_un(
            &app,
            &[
                "impl HoteVideo for HoteMcpVideo",
                "impl HoteVideo for HoteMcp",
                "impl HoteVideo for HoteVideoApp",
            ]
        ),
        "gba-app doit implémenter HoteVideo pour un hôte vidéo nommé (HoteMcpVideo, HoteMcp ou HoteVideoApp)"
    );
    assert!(
        contient(&app, "png::Encoder") || contient(&app, "png::"),
        "la capture doit utiliser un vrai encodeur PNG (png::Encoder / png::), pas un faux tampon"
    );
    assert!(
        contient_un(&app, &["framebuffer_rgb555(", "framebuffer("]),
        "l'encodage doit partir du framebuffer natif exposé par l'hôte"
    );
    assert!(
        contient(&app, "rgb555"),
        "les demi-mots du framebuffer doivent être traités comme du RGB555 natif"
    );

    let main = sans_commentaires(&lire("crates/gba-app/src/main.rs"));
    assert!(
        contient(&main, "gba_mcp::run_io_avec_video("),
        "le binaire hôte doit appeler gba_mcp::run_io_avec_video("
    );

    let bibliotheque = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    assert!(
        !contient_un(&bibliotheque, &["gba_ppu", "gba-ppu", "Ppu::"]),
        "gba-mcp ne doit pas instancier ni dépendre de gba-ppu : le rendu reste chez l'hôte"
    );
}

/// Contrat d'implémentation : rouge tant que la surface vidéo n'existe pas.
/// Seul l'attribut `#[ignore = "WIP"]` sera retiré à la livraison.
#[test]
#[ignore = "WIP"]
fn contrats_capture_video_hote() {
    verifie_trait_hote_video();
    verifie_points_entree_video();
    verifie_bras_capture_appellent_l_hote();
    verifie_step_frames_transmet_les_evenements();
    verifie_hote_app_et_frontiere_video();
}

/// Repli conservé : sans hôte vidéo attaché, `capture_screen` doit rester une
/// méthode non implémentée (`-32601`), sans capture fantôme ni effet de bord.
/// Ce test est vert dès la rédaction des contrats.
#[test]
fn capture_screen_sans_hote_reste_non_implementee() {
    let mut serveur = McpServer::new();
    let requete = json!({
        "jsonrpc": "2.0",
        "id": 83_u64,
        "method": "tools/call",
        "params": {"name": "capture_screen", "arguments": {}},
    })
    .to_string();

    let valeur: Value = serde_json::from_str(&serveur.handle(&requete)).unwrap_or_default();
    let code = valeur
        .get("error")
        .and_then(|erreur| erreur.get("code"))
        .and_then(Value::as_i64);
    assert_eq!(
        code,
        Some(-32601),
        "sans hôte vidéo, capture_screen doit conserver le repli -32601 (obtenu : {valeur})"
    );
}
