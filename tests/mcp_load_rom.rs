//! Contrat TDD — chargement d'une ROM en cours de session MCP (`load_rom(path)`),
//! issue `#193` point 3, cadrage fusionné `docs/proposition/load-rom-hote.md`,
//! **Design A** (capacité hôte injectée, jamais d'E/S dans la bibliothèque).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/mcp-load-rom-tdd` (base `main = 7a4a823`). Aucun contrat existant,
//! aucun `#[ignore]` existant, aucun crate, aucun manifeste, aucun script,
//! aucune documentation, aucun LEDGER et aucune ROM ne sont touchés.
//!
//! # API verrouillée mot pour mot
//!
//! - `pub trait ChargeurRom { fn lire_rom(&self, chemin: &str) -> Result<Vec<u8>, String>; }`
//!   dans `gba-mcp` : la bibliothèque ne fait aucune E/S fichier et ne résout
//!   aucun chemin ;
//! - `pub fn run_io_avec_chargement(entree: &mut dyn Read, sortie: &mut dyn Write,
//!   err: &mut dyn Write, rom: &[u8], hote: &mut impl HoteVideo,
//!   chargeur: &impl ChargeurRom) -> i32`, point d'entrée additionnel ;
//!   `run_io` et `run_io_avec_video` gardent leur signature et délèguent avec
//!   un chargeur nul ;
//! - `McpServer::handle_avec_chargement(&mut self, requete: &str,
//!   hote: &mut impl HoteVideo, chargeur: &impl ChargeurRom) -> String` ;
//!   `handle` / `handle_avec_video` délèguent avec le chargeur nul ;
//! - `catalogue_outils_avec(chargeur_present: bool)` conditionne `load_rom` :
//!   sans capacité, `tools/list` ne l'annonce pas et `tools/call` répond
//!   `-32601` sans effet de bord ;
//! - `HoteVideo::reinitialiser(&mut self)` a une implémentation par défaut
//!   **vide** et n'est appelée qu'après succès de `charger_rom` ;
//! - `McpServer::charger_rom` remet aussi à zéro la table des snapshots
//!   nommés (angle mort du cadrage), en plus de la session et de la machine.
//!
//! # Hypothèses documentées (aucune API inventée)
//!
//! - les contrats statiques inspectent le texte source, commentaires retirés :
//!   une documentation qui mentionne un outil ne satisfait pas le contrat à sa
//!   place. Les corps sont délimités par accolades, sans indexage non borné ;
//! - le nom du chargeur nul n'est pas imposé par le cadrage : seule la
//!   délégation vers le nouveau point d'entrée, avec une capacité refusante
//!   (nul / vide / aucun / refus), est vérifiée ;
//! - le bras `load_rom` du processeur d'outils doit demander les octets au
//!   chargeur, appeler `charger_rom`, puis réinitialiser l'hôte : c'est l'ordre
//!   « validation → reset serveur → reset hôte → réponse » du cadrage ;
//! - la sérialisation de `McpServer` expose `session` et `snapshots` : le
//!   contrat runtime lit ces champs par `serde_json::to_value`, sans API
//!   nouvelle, et dérive PC/cycle d'une machine neuve amorcée avec la seconde
//!   image — aucune valeur matérielle n'est recopiée ;
//! - la garde anti-calage vérifie la nouvelle surface **et** sa propre source :
//!   aucun résultat, score, ancre, gain ni colonne d'attendu n'y est écrit.
//!   Les motifs interdits sont assemblés à l'exécution pour que
//!   l'auto-vérification ne se satisfasse pas elle-même.
//!
//! Deux sondes WIP indépendantes (`#[ignore = "WIP"]`) : le décompte de
//! l'orchestrateur passe de six à huit. Seuls ces deux attributs seront retirés
//! à la livraison ; aucune assertion n'est modifiée ailleurs.

use gba_core::{Bus, Machine};
use gba_cpu::Cpu;
use gba_mcp::McpServer;
use gba_mem::MemoryMap;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// Sources inspectées : les commentaires ne satisfont pas un contrat.
const SERVEUR: &str = "crates/gba-mcp/src/lib.rs";
const HOTE: &str = "crates/gba-app/src/main.rs";
const CONTRAT: &str = "tests/mcp_load_rom.rs";

/// Identifiants de transport quelconques : aucune signification de résultat.
const ID_LISTE: u64 = 61;
const ID_APPEL: u64 = 62;
const ID_CLAVIER: u64 = 63;
const ID_POINT: u64 = 64;
const ID_PAS: u64 = 65;
const ID_SNAPSHOT: u64 = 66;
const ID_ROM: u64 = 67;
const ID_ETAT: u64 = 68;

const CLE_SNAPSHOT: &str = "avant-rechargement";
/// Masque actif à haut, bit 0 = touche A (GBATEK).
const TOUCHE_A: u16 = 0x0001;
/// `KEYINPUT` (GBATEK `04000130h`) : 10 bits actifs à 0.
const KEYINPUT: u32 = 0x0400_0130;

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide : le contrat
/// échoue par assertion, jamais par une erreur de compilation.
fn lire(relatif: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif)).unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne.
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

/// Corps d'un bras de `match` commençant à la position exacte d'un motif.
/// Les chaînes sont ignorées dans le comptage des délimiteurs ; aucun indexage
/// non borné ni panique.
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

/// Position du premier motif présent, pour vérifier un ordre d'exécution.
fn position_un(texte: &str, motifs: &[&str]) -> Option<usize> {
    let compact = compacte(texte);
    motifs
        .iter()
        .filter_map(|motif| compact.find(&compacte(motif)))
        .min()
}

/// Accumule les causes d'échec : le journal rouge les affiche toutes.
fn exige(messages: &mut Vec<String>, condition: bool, diagnostic: &str) {
    if !condition {
        messages.push(String::from(diagnostic));
    }
}

/// Enveloppe `tools/call` JSON-RPC 2.0.
fn appel(id: u64, outil: &str, arguments: Value) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": {"name": outil, "arguments": arguments},
    })
    .to_string()
}

/// Enveloppe `tools/list` JSON-RPC 2.0.
fn liste(id: u64) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/list", "params": {}}).to_string()
}

/// Réponse JSON ; une réponse invalide devient un objet vide, jamais une
/// panique : les assertions échouent alors avec un diagnostic explicite.
fn reponse(serveur: &mut McpServer, texte: &str) -> Value {
    serde_json::from_str(&serveur.handle(texte)).unwrap_or_default()
}

fn code_erreur(valeur: &Value) -> Option<i64> {
    valeur.get("error")?.get("code")?.as_i64()
}

/// `tools/call` envelope les données de l'outil dans `content[0].text` : on
/// déplie cette couche protocolaire avant de lire un champ matériel.
fn donnees_outil(valeur: &Value) -> Value {
    let Some(resultat) = valeur.get("result") else {
        return Value::Null;
    };
    let Some(texte) = resultat
        .get("content")
        .and_then(Value::as_array)
        .and_then(|parties| parties.first())
        .and_then(|partie| partie.get("text"))
        .and_then(Value::as_str)
    else {
        return resultat.clone();
    };
    serde_json::from_str(texte).unwrap_or_else(|_| resultat.clone())
}

/// Garde anti-calage : les motifs sont assemblés à l'exécution, donc la
/// présente source ne contient aucun des littéraux qu'elle interdit.
fn verifie_anti_calage(code: &str, messages: &mut Vec<String>, prefixe: &str) {
    let compact = compacte(code);
    let marqueurs = [
        format!("ver{}", "dict"),
        format!("sc{}", "ore"),
        format!("anc{}", "re"),
        format!("exp{}", "ected"),
        format!("ga{}", "in"),
        format!("cali{}", "brer"),
        format!("{}{}", "5", "28"),
        format!("{}{}", "59", "51"),
        format!("{}{}", "59", "07"),
        format!("0x{}{}", "0800", "298a"),
    ];
    for marqueur in marqueurs {
        exige(
            messages,
            !compact.contains(&compacte(&marqueur)),
            &format!("{prefixe} : aucune valeur de résultat recopiée ({marqueur})"),
        );
    }
}

/// Sonde RED 1 — surface statique (bibliothèque + politique de l'hôte).
#[test]
#[ignore = "WIP"]
fn surface_chargement_rom_est_contractuelle_sans_es_dans_la_bibliotheque() {
    let code = sans_commentaires(&lire(SERVEUR));
    let hote = sans_commentaires(&lire(HOTE));
    let mut messages = Vec::new();

    let signature_boucle = concat!(
        "pub fn run_io_avec_chargement(",
        "entree: &mut dyn Read, sortie: &mut dyn Write, err: &mut dyn Write, ",
        "rom: &[u8], hote: &mut impl HoteVideo, chargeur: &impl ChargeurRom",
        ") -> i32",
    );
    for (nom, signature) in [
        ("le trait ChargeurRom", "pub trait ChargeurRom"),
        (
            "ChargeurRom::lire_rom",
            "fn lire_rom(&self, chemin: &str) -> Result<Vec<u8>, String>;",
        ),
        ("run_io_avec_chargement", signature_boucle),
        (
            "run_io inchangé",
            "pub fn run_io(entree: &mut dyn Read, sortie: &mut dyn Write, err: &mut dyn Write, rom: &[u8]) -> i32",
        ),
        (
            "run_io_avec_video inchangé",
            "pub fn run_io_avec_video(entree: &mut dyn Read, sortie: &mut dyn Write, err: &mut dyn Write, rom: &[u8], hote: &mut impl HoteVideo) -> i32",
        ),
        (
            "handle_avec_chargement",
            "handle_avec_chargement(&mut self, requete: &str, hote: &mut impl HoteVideo, chargeur: &impl ChargeurRom) -> String",
        ),
        (
            "handle inchangé",
            "pub fn handle(&mut self, request: &str) -> String",
        ),
        (
            "handle_avec_video inchangé",
            "pub fn handle_avec_video(&mut self, request: &str, hote: &mut impl HoteVideo) -> String",
        ),
        (
            "catalogue_outils_avec",
            "catalogue_outils_avec(chargeur_present: bool)",
        ),
        (
            "charger_rom inchangé",
            "fn charger_rom(&mut self, rom: &[u8]) -> Result<(), RomError>",
        ),
    ] {
        exige(
            &mut messages,
            contient(&code, signature),
            &format!("gba-mcp doit porter mot pour mot la signature de {nom}"),
        );
    }

    // Le repli sans capacité passe par un chargeur refusant, jamais par une
    // autre boucle ni par un court-circuit du processeur d'outils.
    for (nom, marqueur, delegation) in [
        ("run_io", "pub fn run_io(", "run_io_avec_chargement("),
        (
            "run_io_avec_video",
            "pub fn run_io_avec_video(",
            "run_io_avec_chargement(",
        ),
        ("handle", "pub fn handle(", "handle_avec_chargement("),
        (
            "handle_avec_video",
            "pub fn handle_avec_video(",
            "handle_avec_chargement(",
        ),
    ] {
        let corps = corps_apres(&code, marqueur);
        exige(
            &mut messages,
            contient(&corps, delegation),
            &format!("{nom} doit déléguer à {delegation} avec un chargeur nul"),
        );
        exige(
            &mut messages,
            contient_un(&corps, &["nul", "vide", "aucun", "refus", "null"]),
            &format!("{nom} doit fournir un chargeur nul, sans capacité de lecture"),
        );
    }
    let boucle = corps_apres(&code, "pub fn run_io_avec_chargement(");
    exige(
        &mut messages,
        contient(&boucle, "handle_avec_chargement("),
        "run_io_avec_chargement doit distribuer les requêtes à handle_avec_chargement",
    );

    let trait_video = corps_apres(&code, "pub trait HoteVideo");
    exige(
        &mut messages,
        contient(&trait_video, "fn reinitialiser(&mut self) {}")
            && contient_un(&trait_video, &["on_events", "capture_png"]),
        "HoteVideo::reinitialiser doit exister avec une implémentation par défaut vide, sans casser les hôtes existants",
    );

    // Catalogue conditionné : `load_rom` absent du catalogue nu, présent
    // seulement quand la capacité est fournie, et utilisé par le dispatch.
    let catalogue_nu = corps_apres(&code, "fn catalogue_outils()");
    exige(
        &mut messages,
        !catalogue_nu.is_empty() && !contient(&catalogue_nu, "\"load_rom\""),
        "catalogue_outils() nu ne doit pas annoncer load_rom",
    );
    let catalogue_avec = corps_apres(&code, "fn catalogue_outils_avec(");
    exige(
        &mut messages,
        contient(&catalogue_avec, "\"load_rom\"") && contient(&catalogue_avec, "chargeur_present"),
        "catalogue_outils_avec(true) doit annoncer load_rom et conditionner sa présence",
    );
    exige(
        &mut messages,
        contient_un(
            &catalogue_avec,
            &[
                "if chargeur_present",
                "if !chargeur_present",
                "match chargeur_present",
            ],
        ),
        "le catalogue conditionné doit tester explicitement chargeur_present",
    );

    let distribution = corps_apres(&code, "pub fn handle_avec_chargement(");
    exige(
        &mut messages,
        contient(&distribution, "tools/list") && contient(&distribution, "catalogue_outils_avec("),
        "handle_avec_chargement doit publier le catalogue conditionné dans tools/list",
    );
    exige(
        &mut messages,
        !contient(&distribution, "catalogue_outils()"),
        "handle_avec_chargement ne doit pas retomber sur le catalogue nu",
    );
    exige(
        &mut messages,
        !contient(&distribution, "handle_avec_video("),
        "handle_avec_chargement ne doit pas revenir par handle_avec_video (court-circuit)",
    );

    // Ordre matériel : octets demandés à l'hôte, reset serveur, reset hôte.
    let dispatch = corps_apres(&code, "fn outil(");
    exige(
        &mut messages,
        !dispatch.is_empty(),
        "le dispatch des outils du serveur doit être identifiable",
    );
    let bras = bras_apres(&dispatch, "\"load_rom\"");
    exige(
        &mut messages,
        !bras.is_empty(),
        "fn outil( doit contenir un bras load_rom exécutable (aucun alias de documentation)",
    );
    let lecture = position_un(&bras, &["chargeur.lire_rom("]);
    let chargement = position_un(&bras, &["self.charger_rom(", "charger_rom("]);
    let reset = position_un(&bras, &["hote.reinitialiser("]);
    let ordre = matches!(
        (lecture, chargement, reset),
        (Some(l), Some(c), Some(r)) if l < c && c < r
    );
    exige(
        &mut messages,
        ordre,
        &format!(
            "load_rom doit lire via le chargeur, puis charger_rom, puis hote.reinitialiser() après succès (positions : {lecture:?}, {chargement:?}, {reset:?})"
        ),
    );

    // Reset serveur : la table des snapshots nommés est comprise dans le
    // périmètre, en plus de la session et de la machine.
    let reset_serveur = corps_apres(&code, "pub fn charger_rom(");
    exige(
        &mut messages,
        contient_un(
            &reset_serveur,
            &[
                "self.snapshots.clear()",
                "self.snapshots = BTreeMap::new()",
                "self.snapshots = Default::default()",
            ],
        ),
        "charger_rom doit remettre à zéro la table des snapshots nommés",
    );
    exige(
        &mut messages,
        contient(&reset_serveur, "Session::new()")
            && contient(&reset_serveur, "self.machine = Some(machine)"),
        "charger_rom doit conserver la remise à zéro de la session et de la machine",
    );
    exige(
        &mut messages,
        !contient(&reset_serveur, "reinitialiser"),
        "le serveur ne doit pas réinitialiser l'hôte : seul le bras load_rom le fait, après succès",
    );

    // Aucune E/S ni racine implicite dans la bibliothèque (ADR-003).
    for motif in [
        "std::fs",
        "File::open",
        "fs::read",
        "fs::write",
        "fs::canonicalize",
        "include_bytes!",
        "roms/",
    ] {
        exige(
            &mut messages,
            !contient(&code, motif),
            &format!(
                "gba-mcp ne doit contenir aucun accès fichier ni chemin de ROM en dur ({motif})"
            ),
        );
    }

    // Politique de l'hôte : capacité explicite, racines déclarées, validation
    // canonique, fichier régulier, extension, borne de taille, stderr.
    for option in ["--allow-rom-load", "--rom-dir", "--rom-ext"] {
        exige(
            &mut messages,
            hote.contains(option),
            &format!("le binaire hôte doit analyser l'option {option}"),
        );
    }
    exige(
        &mut messages,
        hote.matches("--allow-rom-load").count() >= 2
            || (contient(&hote, "allow_rom_load")
                && contient_un(&hote, &["==", "match ", "contains("])),
        "--allow-rom-load doit être analysé, pas seulement cité dans l'aide : refus par défaut",
    );
    exige(
        &mut messages,
        contient(&hote, "canonicalize") && contient_un(&hote, &["starts_with(", "strip_prefix("]),
        "la validation doit résoudre canoniquement le chemin (liens symboliques inclus) puis vérifier l'appartenance à une racine",
    );
    exige(
        &mut messages,
        contient_un(&hote, &["is_file()", "file_type(", "metadata("]),
        "l'hôte doit refuser tout fichier non régulier avant lecture",
    );
    exige(
        &mut messages,
        contient_un(&hote, &["extension(", "rom_ext", "ends_with("]),
        "l'hôte doit vérifier l'extension autorisée",
    );
    let hote_compact = compacte(&hote);
    exige(
        &mut messages,
        contient_un(&hote_compact, &["max", "limite", "borne"])
            && contient_un(&hote_compact, &["taille", "octets", "bytes", "size"]),
        "l'hôte doit imposer une borne de taille d'image",
    );
    exige(
        &mut messages,
        contient(&hote, "eprintln!") || contient(&hote, "stderr()"),
        "les diagnostics de refus doivent aller sur stderr",
    );
    for ligne in hote.lines().filter(|ligne| ligne.contains("println!")) {
        exige(
            &mut messages,
            ligne.contains("USAGE") || ligne.contains("aide") || ligne.contains("help"),
            &format!("stdout est réservé au protocole : {ligne}"),
        );
    }
    exige(
        &mut messages,
        !hote.contains("roms/") && !hote.contains("roms\\"),
        "aucun chemin de ROM du dépôt ne doit être codé en dur dans l'hôte",
    );

    // Garde anti-calage, sur la nouvelle surface et sur la présente source.
    let mut nouveau = String::new();
    for marqueur in [
        "pub trait ChargeurRom",
        "pub fn run_io_avec_chargement(",
        "pub fn handle_avec_chargement(",
        "fn catalogue_outils_avec(",
        "pub fn charger_rom(",
    ] {
        nouveau.push_str(&corps_apres(&code, marqueur));
    }
    nouveau.push_str(&bras);
    verifie_anti_calage(&nouveau, &mut messages, "surface de chargement");
    verifie_anti_calage(
        &sans_commentaires(&lire(CONTRAT)),
        &mut messages,
        "source du contrat",
    );

    // Non-régression exécutable avec l'API existante : sans capacité, aucun
    // outil load_rom n'est annoncé et tout appel répond -32601 sans effet.
    let mut serveur = McpServer::new();
    let avant = serde_json::to_value(&serveur).unwrap_or_default();
    let annonce = reponse(&mut serveur, &liste(ID_LISTE));
    let outils = annonce
        .get("result")
        .and_then(|resultat| resultat.get("tools"))
        .and_then(Value::as_array);
    exige(
        &mut messages,
        outils.is_some(),
        "tools/list doit rester une réponse structurée, même sans capacité",
    );
    if let Some(outils) = outils {
        exige(
            &mut messages,
            !outils
                .iter()
                .any(|outil| outil.get("name").and_then(Value::as_str) == Some("load_rom")),
            "sans capacité, tools/list ne doit pas annoncer load_rom",
        );
    }
    let refus = reponse(
        &mut serveur,
        &appel(ID_APPEL, "load_rom", json!({"path": "chemin arbitraire"})),
    );
    exige(
        &mut messages,
        code_erreur(&refus) == Some(-32601) && refus.get("result").is_none(),
        "sans capacité, tools/call load_rom doit répondre -32601 sans résultat ni effet de bord",
    );
    exige(
        &mut messages,
        serde_json::to_value(&serveur).unwrap_or_default() == avant,
        "un appel load_rom sans capacité ne doit modifier aucun état du serveur",
    );

    assert!(
        messages.is_empty(),
        "contrat de surface non livré :\n- {}",
        messages.join("\n- ")
    );
}

/// Image minimale valide, motif distinct selon la ROM : aucun fichier ouvert.
fn image(motif: u8) -> Vec<u8> {
    vec![motif; gba_core::GBA_HEADER_SIZE + 16]
}

/// PC et cycle d'amorçage matériels, dérivés d'une machine neuve : aucune
/// valeur n'est fabriquée ni recopiée.
fn amorcage(rom: &[u8]) -> (u32, u64) {
    let mut machine = Cpu::new(MemoryMap::new());
    let _ = machine.load_rom(rom);
    (machine.registers().pc(), machine.cycle())
}

/// Registre `KEYINPUT` sur le bus de la machine attachée (GBATEK).
fn keyinput(serveur: &mut McpServer) -> u16 {
    let Some(machine) = serveur.machine_mut() else {
        return 0;
    };
    Bus::read16(machine.bus_mut(), KEYINPUT)
}

/// Sonde RED 2 — comportement runtime du reset après changement d'image.
#[test]
#[ignore = "WIP"]
fn charger_rom_reinitialise_session_machine_et_snapshots_nommes() {
    let mut messages = Vec::new();
    let premiere = image(0xC3);
    let seconde = image(0x5A);
    let (pc_amorcage, cycle_amorcage) = amorcage(&seconde);

    let mut serveur = McpServer::new();
    exige(
        &mut messages,
        serveur.charger_rom(&premiere).is_ok(),
        "le scénario doit démarrer sur une image ROM valide",
    );

    let clavier = reponse(
        &mut serveur,
        &appel(
            ID_CLAVIER,
            "set_keypad_state",
            json!({"buttons": TOUCHE_A, "frames": 0}),
        ),
    );
    exige(
        &mut messages,
        clavier.get("error").is_none(),
        "le scénario doit poser un masque clavier avant le rechargement",
    );
    let point = reponse(
        &mut serveur,
        &appel(
            ID_POINT,
            "set_breakpoint",
            json!({"address": gba_cpu::ROM_BASE + 4}),
        ),
    );
    exige(
        &mut messages,
        point.get("error").is_none(),
        "le scénario doit poser un point d'arrêt avant le rechargement",
    );
    let pas = reponse(&mut serveur, &appel(ID_PAS, "step_frame", json!({})));
    exige(
        &mut messages,
        pas.get("error").is_none(),
        "le scénario doit faire avancer la session avant le rechargement",
    );
    let sauvegarde = reponse(
        &mut serveur,
        &appel(
            ID_SNAPSHOT,
            "save_snapshot",
            json!({"id": CLE_SNAPSHOT, "label": "ancienne image"}),
        ),
    );
    exige(
        &mut messages,
        sauvegarde.get("error").is_none(),
        "le scénario doit enregistrer un snapshot nommé avant le rechargement",
    );
    exige(
        &mut messages,
        serveur.machine().is_some(),
        "le scénario exige une machine attachée pour observer KEYINPUT",
    );

    let avant = serde_json::to_value(&serveur).unwrap_or_default();
    exige(
        &mut messages,
        avant
            .get("session")
            .and_then(|session| session.get("keypad"))
            .and_then(Value::as_u64)
            == Some(u64::from(TOUCHE_A)),
        "le scénario doit laisser un masque clavier non nul dans la session",
    );
    exige(
        &mut messages,
        avant
            .get("snapshots")
            .and_then(Value::as_object)
            .is_some_and(|table| table.contains_key(CLE_SNAPSHOT)),
        "le scénario doit laisser un snapshot nommé dans la table du serveur",
    );
    exige(
        &mut messages,
        keyinput(&mut serveur) & TOUCHE_A == 0,
        "le scénario doit laisser la touche pressée sur le bus attaché",
    );

    exige(
        &mut messages,
        serveur.charger_rom(&seconde).is_ok(),
        "le chargement de la seconde image valide doit réussir",
    );

    let apres = serde_json::to_value(&serveur).unwrap_or_default();
    let session = apres.get("session");
    exige(
        &mut messages,
        session
            .and_then(|etat| etat.get("keypad"))
            .and_then(Value::as_u64)
            == Some(0),
        "le masque KEYINPUT de la session doit revenir à zéro après rechargement",
    );
    exige(
        &mut messages,
        session
            .and_then(|etat| etat.get("pc"))
            .and_then(Value::as_u64)
            == Some(u64::from(pc_amorcage)),
        "le PC de la session doit venir de l'amorçage de la nouvelle image, jamais de l'ancienne",
    );
    exige(
        &mut messages,
        session
            .and_then(|etat| etat.get("cycles"))
            .and_then(Value::as_u64)
            == Some(cycle_amorcage),
        "le cycle de la session doit venir de l'amorçage de la nouvelle machine",
    );
    exige(
        &mut messages,
        session
            .and_then(|etat| etat.get("instructions"))
            .and_then(Value::as_u64)
            == Some(0),
        "les compteurs de l'ancienne session ne doivent pas être réinjectés",
    );
    exige(
        &mut messages,
        session
            .and_then(|etat| etat.get("breakpoints"))
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty),
        "les points d'arrêt de l'ancienne session ne doivent pas survivre au rechargement",
    );
    exige(
        &mut messages,
        apres
            .get("snapshots")
            .and_then(Value::as_object)
            .is_some_and(|table| table.is_empty()),
        "la table des snapshots nommés doit être vidée : un snapshot d'une autre ROM ne doit pas être restaurable",
    );
    if let Some(machine) = serveur.machine() {
        exige(
            &mut messages,
            machine.registers().pc() == pc_amorcage && machine.cycle() == cycle_amorcage,
            "la machine attachée doit être remplacée par une machine amorcée sur la nouvelle image",
        );
    } else {
        exige(
            &mut messages,
            false,
            "la machine attachée ne doit pas disparaître après un chargement réussi",
        );
    }
    exige(
        &mut messages,
        keyinput(&mut serveur) & TOUCHE_A == TOUCHE_A,
        "KEYINPUT doit être relâché sur le bus de la nouvelle machine",
    );

    let lecture = donnees_outil(&reponse(
        &mut serveur,
        &appel(
            ID_ROM,
            "read_memory",
            json!({"address": gba_cpu::ROM_BASE, "length": 1, "width": 8}),
        ),
    ));
    let octet = lecture
        .get("bytes")
        .and_then(Value::as_array)
        .and_then(|octets| octets.first())
        .and_then(Value::as_u64);
    exige(
        &mut messages,
        octet == Some(u64::from(0x5A_u8)),
        &format!(
            "le bus doit lire la seconde image, pas l'image de démarrage (obtenu : {lecture})"
        ),
    );

    let restauration = reponse(
        &mut serveur,
        &appel(ID_SNAPSHOT, "load_snapshot", json!({"id": CLE_SNAPSHOT})),
    );
    exige(
        &mut messages,
        code_erreur(&restauration) == Some(-32602) && restauration.get("result").is_none(),
        "load_snapshot doit répondre -32602 après rechargement : la table des snapshots nommés est vidée",
    );
    exige(
        &mut messages,
        serde_json::to_value(&serveur).unwrap_or_default() == apres,
        "un load_snapshot refusé ne doit modifier aucun état après le rechargement",
    );
    let etat = donnees_outil(&reponse(
        &mut serveur,
        &appel(ID_ETAT, "get_cpu_state", json!({})),
    ));
    exige(
        &mut messages,
        etat.get("pc").and_then(Value::as_u64) == Some(u64::from(pc_amorcage)),
        "aucune valeur de l'ancienne session ne doit être réinjectée par un snapshot obsolète",
    );

    verifie_anti_calage(
        &sans_commentaires(&lire(CONTRAT)),
        &mut messages,
        "source du contrat",
    );

    assert!(
        messages.is_empty(),
        "contrat de reset non livré :\n- {}",
        messages.join("\n- ")
    );
}
