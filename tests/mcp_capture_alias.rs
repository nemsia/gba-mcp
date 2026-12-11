//! Contrat TDD — alias strict de l'outil historique `dump_framebuffer` vers la
//! capture d'écran hébergée par l'hôte `gba-app` (confort MCP, périmètre réduit).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/mcp-capture-alias` (base `main = 079c022`). Aucun contrat existant,
//! aucun `#[ignore]` existant, aucun crate, aucun manifeste, aucun script,
//! aucune documentation, aucune ROM, aucun LEDGER et aucune sonde temporaire
//! ne sont touchés.
//!
//! # Dette cadrée
//!
//! `dump_framebuffer` renvoie aujourd'hui `-32601` : l'outil historique ne
//! produit aucune image alors que `screenshot` / `capture_screen` disposent
//! déjà du hook `HoteVideo::capture_png`. Le correctif demandé est un **alias
//! strict** : aucun nouveau format, aucun chemin par défaut, aucune E/S dans la
//! bibliothèque. Le bras `"dump_framebuffer"` du processeur d'outils doit
//! appeler le **même** hook hôte que les deux noms déjà exposés.
//!
//! Comme dans `tests/mcp_capture_hote.rs`, le contrat d'implémentation est rédigé
//! **avant** le code, par inspection du texte source (commentaires retirés) :
//! la compilation reste intacte et aucun appel à une API absente n'est écrit.
//! Aucune valeur de verdict, d'oracle, de score, aucune ancre et aucune
//! calibration ne sont recopiées ; aucun chemin n'est fabriqué.
//!
//! Le seul test vert est la garde de repli : sans hôte vidéo attaché,
//! `dump_framebuffer` doit continuer à renvoyer `-32601`, sans capture fantôme
//! ni effet de bord, y compris après une seconde invocation. La sonde
//! d'implémentation reste `#[ignore = "WIP"]` jusqu'à la livraison ; seul cet
//! attribut sera retiré. Le décompte des sondes WIP passe de six à sept.

use gba_mcp::McpServer;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide : le contrat
/// échoue par assertion, jamais par une erreur de compilation.
fn lire(relatif: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif)).unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : une
/// documentation qui mentionne un outil ne satisfait pas le contrat à sa place.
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
    compacte(texte).contains(&compacte(motif))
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

/// Corps d'un bras de `match` commençant à la position exacte d'un motif.
/// Les bras combinés (`"a" | "b" => …`) sont acceptés : la flèche est cherchée
/// après le motif, sans traverser de virgule, de point-virgule ni d'accolade
/// de premier niveau. Les chaînes sont ignorées dans le comptage des
/// délimiteurs ; aucun indexage non borné ni panique.
fn corps_bras(source: &str, position: usize) -> String {
    let apres = &source[position..];
    let Some(fleche) = apres.find("=>") else {
        return String::new();
    };
    let avant = &apres[..fleche];
    if avant.len() > 256
        || avant
            .chars()
            .any(|caractere| matches!(caractere, ',' | ';' | '{' | '}'))
    {
        return String::new();
    }
    let depart = position + fleche + 2;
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

/// Première occurrence de `motif` dans `source` qui ouvre réellement un bras
/// de `match` ; chaîne vide si le motif n'est qu'une donnée ou un commentaire.
fn bras_apres(source: &str, motif: &str) -> String {
    let mut debut = 0_usize;
    while let Some(relatif) = source[debut..].find(motif) {
        let position = debut + relatif;
        let corps = corps_bras(source, position);
        if !corps.is_empty() {
            return corps;
        }
        debut = position + motif.len();
    }
    String::new()
}

/// Le bras de `dump_framebuffer` doit appeler exactement le hook utilisé par
/// `screenshot` / `capture_screen`, dans le processeur d'outils lui-même :
/// un `-32601` inconditionnel ou un simple renvoi ailleurs dans le fichier ne
/// satisfont pas le contrat.
fn verifie_bras_dump_aliase_la_capture() {
    let code = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let dispatch = corps_apres(&code, "fn outil(");
    assert!(
        !dispatch.is_empty(),
        "le dispatch des outils du serveur doit être identifiable"
    );
    let motif = "\"dump_framebuffer\"";
    assert!(
        dispatch.contains(motif),
        "l'outil dump_framebuffer doit rester exposé par McpServer::outil"
    );
    let bras = bras_apres(&dispatch, motif);
    assert!(
        !bras.is_empty(),
        "le bras dump_framebuffer doit être identifiable dans le dispatch"
    );
    assert!(
        contient(&bras, "hote.capture_png("),
        "le bras dump_framebuffer doit appeler hote.capture_png( ; obtenu : {bras}"
    );
}

/// Les trois noms — l'historique et les deux noms de capture déjà livrés —
/// doivent rester publiés par `tools/list`, sans qu'aucun ne soit retiré.
fn verifie_catalogue_expose_les_trois_noms() {
    let code = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let catalogue = corps_apres(&code, "fn catalogue_outils()");
    assert!(
        !catalogue.is_empty(),
        "le catalogue des outils doit être identifiable"
    );
    for outil in ["screenshot", "capture_screen", "dump_framebuffer"] {
        let motif = format!("\"{outil}\"");
        assert!(
            contient(&catalogue, &motif),
            "catalogue_outils() doit exposer {outil}"
        );
    }
}

/// Contrat d'implémentation : rouge tant que le bras historique n'appelle pas
/// le hook hôte. Seul l'attribut `#[ignore = "WIP"]` sera retiré à la livraison.
#[test]
#[ignore = "WIP"]
fn dump_framebuffer_alias_la_capture_hote() {
    verifie_bras_dump_aliase_la_capture();
    verifie_catalogue_expose_les_trois_noms();
}

/// Garde de repli, verte dès la rédaction : sans hôte vidéo attaché,
/// `dump_framebuffer` doit rester une méthode non implémentée (`-32601`), sans
/// capture fantôme ni effet de bord — y compris sur une seconde invocation.
#[test]
fn dump_framebuffer_sans_hote_reste_non_implementee() {
    let mut serveur = McpServer::new();
    let requete = json!({
        "jsonrpc": "2.0",
        "id": 84_u64,
        "method": "tools/call",
        "params": {"name": "dump_framebuffer", "arguments": {}},
    })
    .to_string();

    for rangement in 1..=2_u8 {
        let valeur: Value = serde_json::from_str(&serveur.handle(&requete)).unwrap_or_default();
        let code = valeur
            .get("error")
            .and_then(|erreur| erreur.get("code"))
            .and_then(Value::as_i64);
        assert_eq!(
            code,
            Some(-32601),
            "sans hôte vidéo, le repli -32601 de dump_framebuffer doit être conservé à l'appel {rangement} (obtenu : {valeur})"
        );
        assert!(
            valeur.get("result").is_none(),
            "aucune capture fantôme ne doit être renvoyée sans hôte (appel {rangement})"
        );
    }
}
