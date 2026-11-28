//! Harnais de la suite **armwrestler-gba** (ticket S1-07, ADR-003).
//!
//! Périmètre `@qa-reviewer`.
//!
//! # Licence
//!
//! `armwrestler-gba` est un homebrew **sans licence explicite** : la ROM n'est
//! ni versionnée, ni téléchargée par `scripts/fetch-roms.sh`. Déposez-la
//! **manuellement** en `roms/armwrestler.gba` puis lancez :
//!
//! ```text
//! GBA_REF_ROMS=1 cargo test --workspace -- --include-ignored ref_
//! ```
//!
//! # Verdict — à instruire à la première exécution
//!
//! Contrairement à `jsmolka/gba-tests` (verdict dans r12/r7, convention
//! vérifiée), le mécanisme d'armwrestler n'est pas encore établi : l'affichage
//! se fait en VRAM et notre PPU n'existe pas encore (Sprint 3). Le harnais
//! exécute donc la ROM jusqu'à sa boucle finale, **rapporte** l'état complet
//! (registres, CPSR, en-tête VRAM) pour analyse, et verrouille pour l'instant
//! deux invariants d'exécution. Le critère de verdict sera ajouté ici dès la
//! première exécution documentée.

mod common;

use std::path::Path;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::Cpu;

/// Instructions maximales avant abandon.
const MAX_STEPS: u64 = 4_000_000;
/// PC identique pendant N instructions = boucle finale.
const STABLE_THRESHOLD: u64 = 64;

#[test]
#[ignore = "roms"]
fn ref_armwrestler_se_rend_dans_une_boucle_stable() {
    let enabled = std::env::var("GBA_REF_ROMS")
        .map(|value| value == "1")
        .unwrap_or(false);
    if !enabled {
        eprintln!("ignoré : posez GBA_REF_ROMS=1 (ADR-003) pour exécuter armwrestler");
        return;
    }

    let path = Path::new("roms/armwrestler.gba");
    assert!(
        path.exists(),
        "ROM manquante : roms/armwrestler.gba — homebrew SANS licence explicite :\
         \n  téléchargement MANUEL uniquement (ADR-003), jamais automatisé."
    );
    let rom = std::fs::read(path).unwrap_or_default();
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()), "chargement de armwrestler.gba");

    let mut previous_pc = 0_u32;
    let mut stable = 0_u64;
    let mut settled = false;
    for _ in 0..MAX_STEPS {
        let before = cpu.registers().pc();
        let cycles = cpu.step_instruction();
        assert!(
            cycles > 0,
            "exécution bloquée (0 cycle) au PC 0x{before:08X}"
        );

        let after = cpu.registers().pc();
        if after == previous_pc {
            stable += 1;
            if stable >= STABLE_THRESHOLD {
                settled = true;
                break;
            }
        } else {
            stable = 0;
        }
        previous_pc = after;
    }

    assert!(
        settled,
        "armwrestler n'a pas atteint sa boucle finale en {MAX_STEPS} instructions\
         \n  (PC = 0x{:08X}) — exécution divergente à instruire",
        cpu.registers().pc()
    );

    // Rapport d'analyse (verdict à verrouiller — voir l'en-tête du fichier).
    // La VRAM (0x0600_0000) n'est pas encore mappée : le PPU arrive au
    // Sprint 3 ; l'en-tête IWRAM est reporté au cas où la ROM y déposerait
    // un résultat.
    eprintln!(
        "armwrestler : settled après {} cycles, CPSR = 0x{:08X}",
        cpu.cycle(),
        cpu.registers().cpsr()
    );
    for index in 0..16_u8 {
        eprint!(
            " r{index}=0x{:08X}",
            cpu.registers().get(usize::from(index)).unwrap_or(0)
        );
    }
    eprintln!();
    eprintln!(
        " IWRAM[0..8] = {:02X?}",
        (0..8)
            .map(|word| cpu.bus_mut().read32(0x0300_0000 + word * 4))
            .collect::<Vec<u32>>()
    );
}
