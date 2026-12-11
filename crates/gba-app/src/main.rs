//! `gba-mcp-server` — binaire hôte du serveur MCP sur stdio (lot T1-b).
//!
//! Enveloppe mince, calquée sur `gba-cli` : cette enveloppe parse les
//! arguments, lit l'image ROM puis délègue **tout** le protocole et
//! l'émulation à `gba_mcp::run_io_avec_video`, avec un hôte vidéo qui possède
//! le PPU et l'encodeur PNG. Il n'y a ici ni logique d'émulation ni gestion
//! de requêtes JSON-RPC.
//!
//! `stdout` est réservé aux seules réponses du protocole émises par la boucle.
//! L'aide explicite est écrite sur `stdout` en dehors d'une session MCP, et
//! tous les diagnostics (arguments invalides, ROM illisible) vont sur
//! `stderr`. Aucune macro d'affichage sur `stdout` n'est utilisée ici.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// Aide en français, alignée sur celle de `gba-cli`.
const USAGE: &str = "Usage : gba-mcp-server --rom <fichier.gba>\n\n  --rom <fichier>   image Game Boy Advance à charger pour la session MCP\n  -h, --help        cette aide\n";

/// Action retenue après l'analyse des arguments.
#[derive(Debug)]
enum Action {
    /// Afficher l'aide et terminer.
    Aide,
    /// Lancer la session MCP avec cette image ROM.
    Servir(String),
}

/// Un argument commençant par `-` est une option, jamais une valeur de ROM.
fn est_drapeau(valeur: &str) -> bool {
    valeur.starts_with('-')
}

/// Analyse `--rom <chemin>` et `-h/--help` ; `Err` est un message d'erreur.
fn parse(args: &[String]) -> Result<Action, String> {
    let mut rom: Option<String> = None;
    let mut aide = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => aide = true,
            "--rom" => {
                index += 1;
                let valeur = args
                    .get(index)
                    .ok_or_else(|| "valeur manquante pour --rom".to_string())?;
                if est_drapeau(valeur) {
                    return Err(format!(
                        "valeur manquante pour --rom : {valeur} est une option"
                    ));
                }
                rom = Some(valeur.clone());
            }
            autre => return Err(format!("argument inconnu : {autre}")),
        }
        index += 1;
    }
    if aide {
        return Ok(Action::Aide);
    }
    match rom {
        Some(chemin) => Ok(Action::Servir(chemin)),
        None => Err("--rom est requis".to_string()),
    }
}

/// Diagnostic sur le flux d'erreur : jamais sur le flux du protocole.
fn signaler(message: &str) {
    let err = io::stderr();
    let mut err = err.lock();
    let _ = writeln!(err, "{message}");
}

/// Écrit l'aide sur `stdout` ; un échec d'écriture reste un code non nul.
fn ecrire_aide() -> i32 {
    let out = io::stdout();
    let mut out = out.lock();
    if let Err(cause) = out.write_all(USAGE.as_bytes()) {
        signaler(&format!("ERREUR : écriture de l'aide impossible : {cause}"));
        return 1;
    }
    0
}

/// Prépare les trois flux puis délègue intégralement à la bibliothèque.
fn servir(chemin: &str) -> i32 {
    if !Path::new(chemin).is_file() {
        signaler(&format!("ERREUR : ROM introuvable : {chemin}"));
        return 1;
    }
    let rom = match fs::read(chemin) {
        Ok(octets) => octets,
        Err(cause) => {
            signaler(&format!(
                "ERREUR : lecture impossible de {chemin} : {cause}"
            ));
            return 1;
        }
    };

    let entree_stdin = io::stdin();
    let mut entree = entree_stdin.lock();
    let sortie_stdout = io::stdout();
    let mut sortie = sortie_stdout.lock();
    let err_stderr = io::stderr();
    let mut err = err_stderr.lock();

    let mut hote = gba_app::HoteMcpVideo::new();
    let code = gba_mcp::run_io_avec_video(&mut entree, &mut sortie, &mut err, &rom, &mut hote);
    if let Err(cause) = sortie.flush() {
        signaler(&format!(
            "ERREUR : écriture de la réponse impossible : {cause}"
        ));
        return 1;
    }
    code
}

/// Code de sortie : 0 succès, 1 échec d'exécution, 2 erreur d'arguments.
fn run(args: &[String]) -> i32 {
    let action = match parse(args) {
        Ok(action) => action,
        Err(message) => {
            signaler(&format!("ERREUR : {message}"));
            signaler(USAGE);
            return 2;
        }
    };
    match action {
        Action::Aide => ecrire_aide(),
        Action::Servir(chemin) => servir(&chemin),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = run(&args);
    std::process::exit(code);
}
