//! `gba-mcp-server` — binaire hôte du serveur MCP sur stdio (lot T1-b).
//!
//! Enveloppe mince, calquée sur `gba-cli` : cette enveloppe parse les
//! arguments, lit l'image ROM puis délègue **tout** le protocole et
//! l'émulation à la bibliothèque `gba_mcp`. Sans `--allow-rom-load`, elle
//! appelle `run_io_avec_video` (chargeur nul) : `load_rom` n'existe pas.
//! Avec ce drapeau explicite, elle construit un chargeur hôte — seule entité
//! autorisée à résoudre un chemin — et appelle `run_io_avec_chargement`.
//! Il n'y a ici ni logique d'émulation ni gestion de requêtes JSON-RPC.
//!
//! `stdout` est réservé aux seules réponses du protocole émises par la boucle.
//! L'aide explicite est écrite sur `stdout` en dehors d'une session MCP, et
//! tous les diagnostics (arguments invalides, refus de lecture, ROM illisible)
//! vont sur `stderr`. Aucune macro d'affichage sur `stdout` n'est utilisée ici.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// Aide en français, alignée sur celle de `gba-cli`.
const USAGE: &str = "Usage : gba-mcp-server --rom <fichier.gba> [options]\n\n  --rom <fichier>         image Game Boy Advance à charger pour la session MCP\n  --allow-rom-load        autorise l'outil load_rom (refusé par défaut)\n  --rom-dir <dossier>     racine autorisée pour load_rom (option répétable)\n  --rom-ext <ext>         extension autorisée pour load_rom (répétable, sans point)\n  --rom-max-bytes <n>     borne de taille d'une image, en octets (défaut 33554432)\n  -h, --help              cette aide\n";

/// Borne de taille par défaut : 32 Mioctets, au-delà de la plus grande image
/// GBA usuelle. Aucune racine ni extension n'a de valeur implicite.
const ROM_MAX_BYTES_PAR_DEFAUT: u64 = 32 * 1024 * 1024;

/// Action retenue après l'analyse des arguments.
#[derive(Debug)]
enum Action {
    /// Afficher l'aide et terminer.
    Aide,
    /// Lancer la session MCP avec cette configuration.
    Servir(Configuration),
}

/// Configuration d'une session : image d'amorçage et politique de chargement.
#[derive(Debug)]
struct Configuration {
    /// Image fournie au démarrage par le lanceur.
    rom: String,
    /// Capacité `load_rom` : absente sauf accord explicite du lanceur.
    allow_rom_load: bool,
    /// Racines déclarées, aucune racine implicite.
    rom_dirs: Vec<String>,
    /// Extensions déclarées, aucune extension implicite.
    rom_ext: Vec<String>,
    /// Borne de taille d'une image demandée en cours de session.
    rom_max_bytes: u64,
}

/// Un argument commençant par `-` est une option, jamais une valeur.
fn est_drapeau(valeur: &str) -> bool {
    valeur.starts_with('-')
}

/// Consomme la valeur qui suit une option ; `Err` est un message d'erreur.
fn valeur_requise(args: &[String], index: &mut usize, option: &str) -> Result<String, String> {
    *index += 1;
    let valeur = args
        .get(*index)
        .ok_or_else(|| format!("valeur manquante pour {option}"))?;
    if est_drapeau(valeur) {
        return Err(format!(
            "valeur manquante pour {option} : {valeur} est une option"
        ));
    }
    Ok(valeur.clone())
}

/// Analyse les options ; `Err` est un message d'erreur astreint à `stderr`.
fn parse(args: &[String]) -> Result<Action, String> {
    let mut rom: Option<String> = None;
    let mut aide = false;
    let mut allow_rom_load = false;
    let mut rom_dirs = Vec::new();
    let mut rom_ext = Vec::new();
    let mut rom_max_bytes = ROM_MAX_BYTES_PAR_DEFAUT;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => aide = true,
            "--rom" => rom = Some(valeur_requise(args, &mut index, "--rom")?),
            "--allow-rom-load" => allow_rom_load = true,
            "--rom-dir" => {
                let valeur = valeur_requise(args, &mut index, "--rom-dir")?;
                rom_dirs.push(valeur);
            }
            "--rom-ext" => {
                let valeur = valeur_requise(args, &mut index, "--rom-ext")?;
                let extension = valeur.trim_start_matches('.').to_ascii_lowercase();
                if extension.is_empty() {
                    return Err("extension vide pour --rom-ext".to_string());
                }
                rom_ext.push(extension);
            }
            "--rom-max-bytes" => {
                let valeur = valeur_requise(args, &mut index, "--rom-max-bytes")?;
                rom_max_bytes = valeur.parse::<u64>().map_err(|_| {
                    format!("borne de taille invalide pour --rom-max-bytes : {valeur}")
                })?;
                if rom_max_bytes == 0 {
                    return Err("la borne de taille doit être strictement positive".to_string());
                }
            }
            autre => return Err(format!("argument inconnu : {autre}")),
        }
        index += 1;
    }
    if aide {
        return Ok(Action::Aide);
    }
    let rom = rom.ok_or_else(|| "--rom est requis".to_string())?;
    Ok(Action::Servir(Configuration {
        rom,
        allow_rom_load,
        rom_dirs,
        rom_ext,
        rom_max_bytes,
    }))
}

/// Diagnostic sur le flux d'erreur : jamais sur le flux du protocole.
fn signaler(message: &str) {
    let err = io::stderr();
    let mut err = err.lock();
    let _ = writeln!(err, "{message}");
}

/// Refus typé : le diagnostic va sur `stderr`, la bibliothèque reçoit `Err`.
fn refuser(raison: String) -> Result<Vec<u8>, String> {
    signaler(&format!("REFUS ROM : {raison}"));
    Err(raison)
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

/// Politique de lecture détenue par le seul binaire hôte : racines canoniques,
/// extension déclarée, borne d'octets. Aucun chemin ni répertoire implicite.
#[derive(Debug)]
struct ChargeurRomHote {
    /// Racines résolues à la construction : un lien sortant ne peut pas y échapper.
    racines: Vec<PathBuf>,
    /// Extensions declarées par le lanceur, en minuscules ASCII.
    extensions: Vec<String>,
    /// Borne haute de taille d'image.
    max_octets: u64,
}

impl ChargeurRomHote {
    /// Construit la politique depuis les options explicites du lanceur.
    fn new(configuration: &Configuration) -> Self {
        let mut racines = Vec::new();
        for dossier in &configuration.rom_dirs {
            match fs::canonicalize(dossier) {
                Ok(racine) => racines.push(racine),
                Err(cause) => signaler(&format!(
                    "ROM : racine {dossier} ignorée (canonicalisation impossible) : {cause}"
                )),
            }
        }
        if racines.is_empty() {
            signaler("ROM : aucune racine autorisée, load_rom refusera toute demande");
        }
        if configuration.rom_ext.is_empty() {
            signaler("ROM : aucune extension autorisée, load_rom refusera toute demande");
        }
        Self {
            racines,
            extensions: configuration.rom_ext.clone(),
            max_octets: configuration.rom_max_bytes,
        }
    }
}

impl gba_mcp::ChargeurRom for ChargeurRomHote {
    /// Valide puis lit une image : résolution canonique, appartenance à une
    /// racine, fichier régulier, extension, taille, et seulement alors lecture.
    fn lire_rom(&self, chemin: &str) -> Result<Vec<u8>, String> {
        if chemin.is_empty() {
            return refuser("chemin ROM vide : aucun fichier à charger".to_string());
        }
        let resolu = match fs::canonicalize(chemin) {
            Ok(chemin_canonique) => chemin_canonique,
            Err(cause) => return refuser(format!("chemin ROM inaccessible : {chemin} : {cause}")),
        };
        if !self.racines.iter().any(|racine| resolu.starts_with(racine)) {
            return refuser(format!("chemin ROM hors des racines autorisées : {chemin}"));
        }
        let metadata = match fs::metadata(&resolu) {
            Ok(metadonnees) => metadonnees,
            Err(cause) => {
                return refuser(format!("métadonnées ROM impossibles : {chemin} : {cause}"));
            }
        };
        if !metadata.is_file() {
            return refuser(format!(
                "la cible ROM n'est pas un fichier régulier : {chemin}"
            ));
        }
        let extension = resolu
            .extension()
            .and_then(OsStr::to_str)
            .map(str::to_ascii_lowercase);
        let autorisee = match extension {
            Some(ext) => self.extensions.iter().any(|valide| valide == &ext),
            None => false,
        };
        if !autorisee {
            return refuser(format!("extension ROM non autorisée : {chemin}"));
        }
        let taille = metadata.len();
        if taille > self.max_octets {
            return refuser(format!(
                "image ROM trop volumineuse : {taille} octets > borne {} octets",
                self.max_octets
            ));
        }
        let fichier = match File::open(&resolu) {
            Ok(fichier) => fichier,
            Err(cause) => {
                return refuser(format!("ouverture ROM impossible : {chemin} : {cause}"));
            }
        };
        let mut octets = Vec::new();
        match fichier.take(self.max_octets).read_to_end(&mut octets) {
            Ok(_) => Ok(octets),
            Err(cause) => refuser(format!("lecture ROM impossible : {chemin} : {cause}")),
        }
    }
}

/// Prépare les trois flux puis délègue intégralement à la bibliothèque.
fn servir(configuration: &Configuration) -> i32 {
    if !Path::new(&configuration.rom).is_file() {
        signaler(&format!("ERREUR : ROM introuvable : {}", configuration.rom));
        return 1;
    }
    let rom = match fs::read(&configuration.rom) {
        Ok(octets) => octets,
        Err(cause) => {
            signaler(&format!(
                "ERREUR : lecture impossible de {} : {cause}",
                configuration.rom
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
    let code = if configuration.allow_rom_load {
        let chargeur = ChargeurRomHote::new(configuration);
        gba_mcp::run_io_avec_chargement(
            &mut entree,
            &mut sortie,
            &mut err,
            &rom,
            &mut hote,
            &chargeur,
        )
    } else {
        gba_mcp::run_io_avec_video(&mut entree, &mut sortie, &mut err, &rom, &mut hote)
    };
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
        Action::Servir(configuration) => servir(&configuration),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = run(&args);
    std::process::exit(code);
}
