//! Harnais de la suite **`mgba-emu/suite`** (MIT — ticket S2-10, ADR-003).
//!
//! Périmètre `@qa-reviewer`. `roms/suite.gba` est **construite** par
//! `scripts/fetch-roms.sh --suite` (DEVKITARM ou Docker) et vérifiée par
//! SHA-256 ; elle embarque les catégories de la DoD Sprint 2 : DMA (1256),
//! Timer count-up (936), Timer IRQ (90), BIOS math (625), Timing (1560),
//! I/O read (123).
//!
//! # État connu de l'exécution (bilan d'investigation)
//!
//! - l'en-tête et l'initialisation s'exécutent (smoke `gba-cli` : 2 trames
//!   à 280 896 cycles, code de retour 0) ;
//! - l'exécution **diverge ensuite** : la ROM se retrouve dans une boucle
//!   `LSL/SUBS/BNE` avec `r0`/`r1` corrompus (adresses ROM, compteur en
//!   négatif) — jamais stable en 80 M d'instructions.
//!
//! **Dépendances au verdict, à lever dans l'ordre :**
//! 1. **S2-08** — `VCOUNT`/`DISPSTAT` réels : la suite est un banc de timing
//!    qui *sonde* les registres d'I/O ; nos fenêtres retournent encore des
//!    valeurs statiques (hack DISPSTAT bit0 seul) ;
//! 2. **S2-10** — reprise de l'investigation avec la méthode des traces
//!    (`pc + décodage` sur les 8 dernières instructions, cf. commentaires du
//!    bilan) pour localiser la première divergence, puis instruction du
//!    mécanisme de verdict (registres ou mémoire — à établir sur exécution
//!    conforme).
//!
//! Les invariants d'exécution (démarrage, cycles, absence de panique) sont
//! déjà verrouillés ci-dessous.

mod common;

use std::path::Path;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::Cpu;

/// Plancher d'instructions par défaut (compatible debug) — surchargeable :
/// `GBA_REF_MAX_STEPS=80000000` pour une trace longue en release.
const DEFAULT_MAX_STEPS: u64 = 2_000_000;
/// PC identique pendant N instructions = boucle finale.
const STABLE_THRESHOLD: u64 = 64;

fn max_steps() -> u64 {
    std::env::var("GBA_REF_MAX_STEPS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(DEFAULT_MAX_STEPS)
}

#[test]
#[ignore = "roms"]
fn ref_mgba_suite_demarre_et_avance_sans_panic() {
    let enabled = std::env::var("GBA_REF_ROMS")
        .map(|value| value == "1")
        .unwrap_or(false);
    if !enabled {
        eprintln!("ignoré : posez GBA_REF_ROMS=1 (ADR-003) pour exécuter suite.gba");
        return;
    }

    let path = Path::new("roms/suite.gba");
    assert!(
        path.exists(),
        "roms/suite.gba absente — construire avec : ./scripts/fetch-roms.sh --suite"
    );
    let rom = std::fs::read(path).unwrap_or_default();
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()), "chargement de suite.gba");

    let base = 0x0800_0000_u32;
    let end = base + u32::try_from(rom.len()).unwrap_or(0);
    let limit = max_steps();
    let mut previous_pc = 0_u32;
    let mut stable = 0_u64;
    let mut settled = false;
    let mut diverged = false;

    for _ in 0..limit {
        let before = cpu.registers().pc();
        let cycles = cpu.step_instruction();
        assert!(
            cycles > 0,
            "exécution bloquée (0 cycle) au PC 0x{before:08X}"
        );

        let after = cpu.registers().pc();
        if after < base || after >= end {
            diverged = true;
            break;
        }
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

    // Invariants d'exécution (verrouillés aujourd'hui).
    assert!(
        !diverged,
        "suite.gba est sortie de la ROM (PC = 0x{:08X}) — \
         première divergence à instruire (bilan du ticket S2-10)",
        cpu.registers().pc()
    );
    assert_eq!(cpu.registers().pc() % 2, 0, "PC Thumb aligné");

    // Connu et documenté (bilan S2-10) : la suite attend des registres
    // d'I/O réels (VCOUNT/DISPSTAT — ticket S2-08) ou dérive en boucle.
    // Échec NET et explicite — jamais de faux vert.
    assert!(
        settled,
        "suite.gba non stabilisée après {limit} instructions (PC = 0x{:08X}). \
         Attendu jusqu'à S2-08 (VCOUNT/DISPSTAT réels) puis investigation S2-10 \
         — GBA_REF_MAX_STEPS=80000000 avec --release pour une trace longue.",
        cpu.registers().pc()
    );

    // Stabilisée : laisser une trace exploitable pour l'instruction du verdict.
    eprintln!(
        "suite.gba stabilisée après {} cycles, CPSR = 0x{:08X}",
        cpu.cycle(),
        cpu.registers().cpsr()
    );
    let bus = cpu.bus_mut();
    let iword: Vec<u32> = (0..8).map(|i| bus.read32(0x0300_0000 + i * 4)).collect();
    eprintln!("IWRAM[0..0x20] = {iword:08X?}");
}
