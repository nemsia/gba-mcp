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
//! | `1` | échec d'exécution (ROM absente/invalide) |
//! | `2` | erreur d'arguments (`--rom` manquant, valeur invalide) |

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
                options.rom = Some(value.clone());
            }
            "--frames" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| "valeur manquante pour --frames".to_string())?;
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

/// Exécute la CLI et retourne le code de sortie (0/1/2).
///
/// `out` reçoit le rapport, `err` les messages d'erreur — testable sans
/// processus (voir `tests/cli_headless.rs`).
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => {
            let _ = writeln!(err, "ERREUR : {message}");
            let _ = writeln!(err, "{USAGE}");
            return 2;
        }
    };

    if options.help {
        let _ = writeln!(out, "{USAGE}");
        return 0;
    }

    let rom_path = match options.rom.as_deref() {
        Some(path) => path.to_string(),
        None => {
            let _ = writeln!(err, "ERREUR : --rom est requis");
            let _ = writeln!(err, "{USAGE}");
            return 2;
        }
    };

    if !Path::new(&rom_path).is_file() {
        let _ = writeln!(err, "ERREUR : ROM introuvable : {rom_path}");
        return 1;
    }

    let rom = match fs::read(&rom_path) {
        Ok(bytes) => bytes,
        Err(cause) => {
            let _ = writeln!(err, "ERREUR : lecture impossible de {rom_path} : {cause}");
            return 1;
        }
    };

    let mut machine = Cpu::new(FlatBus::new());
    if let Err(cause) = machine.load_rom(&rom) {
        let _ = writeln!(err, "ERREUR : image invalide ({rom_path}) : {cause}");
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

    let _ = writeln!(
        out,
        "rom={} frames={} cycles={} pc=0x{:08X} cpsr=0x{:08X}",
        rom_path,
        options.frames,
        machine.cycle(),
        machine.registers().pc(),
        machine.registers().cpsr(),
    );

    if options.trace {
        for index in 0..16_u8 {
            let _ = write!(
                out,
                " r{index}=0x{:08X}",
                machine.registers().get(usize::from(index)).unwrap_or(0)
            );
        }
        let _ = writeln!(out);
    }

    0
}
