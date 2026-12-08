//! `gba-cli` — exécution **headless** de la console (ADR-002, ticket S1-08).
//!
//! Bibliothèque d'orchestration testable : le binaire `main.rs` n'est qu'une
//! enveloppe autour de [`run`]. **Aucune logique d'émulation** ici : la CLI
//! parse, construit la machine via [`gba_core::Machine`], exécute et rapporte.
//!
//! # Contrat de sortie
//!
//! | Code | Signification |
//! | :--- | :--- |
//! | `0` | succès (ou `--help`) |
//! | `1` | échec d'exécution (ROM absente/invalide, rapport non écrit) |
//! | `2` | erreur d'arguments (`--rom` manquant, drapeau pris pour une valeur, valeur invalide) |

use std::fs;
use std::io::Write;
use std::path::Path;

use gba_apu::Apu;
use gba_core::{Bus, Machine};
use gba_cpu::{CYCLES_PER_FRAME, Cpu};

use gba_mem::MemoryMap as FlatBus;

/// Aide à l'utilisation.
pub const USAGE: &str = "Usage : gba-cli --rom <fichier.gba> [--frames <n>] [--trace]

  --rom <fichier>   image Game Boy Advance à exécuter (requis)
  --frames <n>      nombre de trames à exécuter (défaut : 1)
  --trace           imprime les registres à la fin de l'exécution
  -h, --help        cette aide";

/// Options parsées.
#[derive(Debug, Default)]
struct Options {
    rom: Option<String>,
    frames: u32,
    trace: bool,
    help: bool,
}

/// Un argument commençant par `-` est une option, jamais une valeur.
/// Cela inclut `-h`, `--help`, `--rom`, `--frames` et `--trace`.
fn est_drapeau(valeur: &str) -> bool {
    valeur.starts_with('-')
}

/// Analyse les arguments ; `Err` = message d'erreur (code 2).
fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        frames: 1,
        ..Options::default()
    };
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => options.help = true,
            "--rom" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| "valeur manquante pour --rom".to_string())?;
                if est_drapeau(value) {
                    return Err(format!(
                        "valeur manquante pour --rom : {value} est une option"
                    ));
                }
                options.rom = Some(value.clone());
            }
            "--frames" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| "valeur manquante pour --frames".to_string())?;
                if est_drapeau(value) {
                    return Err(format!(
                        "valeur manquante pour --frames : {value} est une option"
                    ));
                }
                options.frames = value
                    .parse::<u32>()
                    .map_err(|_| format!("valeur invalide pour --frames : {value}"))?;
            }
            "--trace" => options.trace = true,
            autre => return Err(format!("argument inconnu : {autre}")),
        }
        index += 1;
    }
    Ok(options)
}

/// Signalement sur le flux d'erreur. Un échec d'écriture sur `err` est déjà
/// un chemin d'erreur : le code non nul est décidé par l'appelant, il n'y a
/// aucun autre flux sur lequel le signaler.
fn signaler(err: &mut dyn Write, message: &str) {
    let _ = writeln!(err, "{message}");
}

/// Écrit une ligne sur `out`. Une panne d'écriture est un échec d'exécution
/// (ADR-002) : diagnostic sur `err` et `false` pour l'appelant, qui retourne
/// alors un code non nul.
fn ecrire_ligne(out: &mut dyn Write, err: &mut dyn Write, ligne: &str) -> bool {
    if let Err(cause) = writeln!(out, "{ligne}") {
        signaler(
            err,
            &format!("ERREUR : écriture impossible sur la sortie : {cause}"),
        );
        return false;
    }
    true
}

/// Exécute la CLI et retourne le code de sortie (0/1/2).
///
/// `out` reçoit le rapport, `err` les messages d'erreur — testable sans
/// processus (voir `tests/cli_headless.rs`).
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => {
            signaler(err, &format!("ERREUR : {message}"));
            signaler(err, USAGE);
            return 2;
        }
    };

    if options.help {
        return if ecrire_ligne(out, err, USAGE) { 0 } else { 1 };
    }

    let rom_path = match options.rom.as_deref() {
        Some(path) => path.to_string(),
        None => {
            signaler(err, "ERREUR : --rom est requis");
            signaler(err, USAGE);
            return 2;
        }
    };

    if !Path::new(&rom_path).is_file() {
        signaler(err, &format!("ERREUR : ROM introuvable : {rom_path}"));
        return 1;
    }

    let rom = match fs::read(&rom_path) {
        Ok(bytes) => bytes,
        Err(cause) => {
            signaler(
                err,
                &format!("ERREUR : lecture impossible de {rom_path} : {cause}"),
            );
            return 1;
        }
    };

    let mut machine = Cpu::new(FlatBus::new());
    if let Err(cause) = machine.load_rom(&rom) {
        signaler(
            err,
            &format!("ERREUR : image invalide ({rom_path}) : {cause}"),
        );
        return 1;
    }

    // ADR-007 §3 : l'hôte possède l'APU et livre les miroirs d'écriture
    // émis par le bus à un point déterministe — après les écritures I/O de
    // l'instruction, avant que l'APU ne consomme les cycles de cette même
    // instruction. Le budget de trame est celui de `run_frame` : aucun cycle
    // n'est ajouté ni déplacé, le compteur de la machine reste identique.
    let mut apu = Apu::new();
    for _ in 0..options.frames {
        let mut cadre_consomme = 0_u64;
        while cadre_consomme < CYCLES_PER_FRAME {
            let cycles = machine.step_instruction();
            if cycles == 0 {
                break;
            }
            machine.bus_mut().drain_audio_writes(&mut apu);
            apu.step(cycles);
            cadre_consomme = cadre_consomme.saturating_add(cycles);
        }
    }

    let rapport = format!(
        "rom={} frames={} cycles={} pc=0x{:08X} cpsr=0x{:08X}",
        rom_path,
        options.frames,
        machine.cycle(),
        machine.registers().pc(),
        machine.registers().cpsr(),
    );
    if !ecrire_ligne(out, err, &rapport) {
        return 1;
    }

    if options.trace {
        let mut trace = String::new();
        for index in 0..16_u8 {
            trace.push_str(&format!(
                " r{index}=0x{:08X}",
                machine.registers().get(usize::from(index)).unwrap_or(0)
            ));
        }
        if !ecrire_ligne(out, err, &trace) {
            return 1;
        }
    }

    0
}

#[cfg(test)]
mod tests {
    use super::{est_drapeau, parse};

    #[test]
    fn drapeaux_jamais_valeurs_d_option() {
        assert!(est_drapeau("--trace"));
        assert!(est_drapeau("-h"));
        assert!(!est_drapeau("rom.gba"));

        let arguments = ["--rom".to_string(), "--trace".to_string()];
        let accepte = match parse(&arguments) {
            Ok(_) => true,
            Err(message) => {
                assert!(message.contains("--rom"), "{message}");
                assert!(!message.contains("introuvable"), "{message}");
                false
            }
        };
        assert!(!accepte, "un drapeau ne doit pas être accepté comme ROM");
    }

    #[test]
    fn valeurs_legitimes_toujours_acceptees() {
        let arguments = [
            "--rom".to_string(),
            "jeu.gba".to_string(),
            "--frames".to_string(),
            "2".to_string(),
            "--trace".to_string(),
        ];
        let valide = matches!(
            parse(&arguments),
            Ok(options)
                if options.rom.as_deref() == Some("jeu.gba")
                    && options.frames == 2
                    && options.trace
        );
        assert!(valide, "arguments valides rejetés");
    }
}
