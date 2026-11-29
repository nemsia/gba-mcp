//! Harnais de la suite **`mgba-emu/suite`** (MIT — ticket S2-10, ADR-003).
//!
//! Périmètre `@qa-reviewer`. `roms/suite.gba` est **construite** par
//! `scripts/fetch-roms.sh --suite` (DEVKITARM ou Docker) et vérifiée par
//! SHA-256 ; elle embarque les catégories de la DoD Sprint 2 : DMA (1256),
//! Timer count-up (936), Timer IRQ (90), BIOS math (625), Timing (1560),
//! I/O read (123).
//!
//! # Bilan S2-10 — instruction du verdict
//!
//! L'exécution est **stable** (20 M d'instructions sans divergence, 5 IRQ
//! dispatchés par le stub BIOS GBATEK, PC final dans `updateTextGrid`).
//! Quatre bugs CPU/bus ont dû être corrigés pour y arriver (chaque branche
//! porte sa régression) :
//!
//! 1. `fix/cpu-bl-lr` — LR du BL Thumb = fin de la paire | 1 (le crt0
//!    effaçait 16,5 Mo au lieu du BSS) ;
//! 2. `fix/cpu-irq-lr` — LR d'entrée IRQ = instruction non exécutée + 4
//!    (TRM DDI 0029 Table 2-3) ;
//! 3. `feat/mem-bios-irq` — les 7 opcodes du dispatch IRQ documentés par
//!    GBATEK, installés dans la région `bios` (sinon vecteur `0x18` vide) ;
//! 4. `fix/cpu-thumb-addsp` — `AddAdjustSp::imm` u8 → u16 (l'encodage va
//!    jusqu'à 508 ; `add sp, #476` était tronqué à 0 et l'épilogue lisait
//!    les variables locales).
//!
//! ## Mécanisme de verdict (établi)
//!
//! La suite est un **menu interactif** : elle ne « se stabilise » jamais
//! (PC circule dans `updateTextGrid`), le critère d'ancien harnais
//! « PC identique 64× » n'était donc jamais atteignable. Deux canaux :
//!
//! | Canal | Adresse | Contenu |
//! |---|---|---|
//! | **SRAM** (`savprintf`) | `0x0E000000` | en-tête + chaque échec `« <test>: Got 0x.. vs 0x..: FAIL »` — **cumulatif** |
//! | **`activeTestInfo`** | IWRAM `0x030000AC` (symbole `suite.elf`) | magic `Info` + `testId`/`suiteId` — moteur vivant |
//!
//! Les compteurs `passes`/`totalResults` (symboles locaux par suite) sont
//! remis à zéro à chaque exécution : seul le journal SRAM est exploitable
//! en l'état.
//!
//! **Note d'exécution** : `KEYINPUT` (0x04000130) n'est pas encore implémenté
//! et lit 0 = « toutes touches pressées » → le menu auto-lance les suites
//! (A + DOWN en continu). C'est ce qui rend le verdict accessible sans
//! injection de touches ; une fois `KEYINPUT` au comportement matériel
//! (`0x03FF` = aucune touche), l'harnais devra injecter les touches.
//!
//! Les invariants d'exécution (démarrage, zones exécutables, absence de
//! panique) restent verrouillés ci-dessous.
//!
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
    // Zones d'exécution légitimes : la ROM, le BIOS (vecteur IRQ du dispatch
    // GBATEK, S2-10), l'EWRAM et l'IWRAM (code copié). Toute autre zone =
    // divergence réelle.
    let executable = |pc: u32| -> bool {
        pc < 0x0000_4000
            || (0x0200_0000..0x0204_0000).contains(&pc)
            || (0x0300_0000..0x0300_8000).contains(&pc)
            || (base..end).contains(&pc)
    };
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
        if !executable(after) {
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
        "suite.gba est sortie de toute zone exécutable (PC = 0x{:08X}) — \
         première divergence à instruire (bilan du ticket S2-10)",
        cpu.registers().pc()
    );
    assert_eq!(cpu.registers().pc() % 2, 0, "PC Thumb aligné");

    // ---- Instruction du verdict (S2-10) ------------------------------------
    // La suite est un menu INTERACTIF : elle ne « se stabilise » jamais (PC
    // circule en boucle dans updateTextGrid/VBlankIntrWait). Le verdict se
    // lit donc sur deux canaux complémentaires :
    //
    //   1. **SRAM** (0x0E000000) : `savprintf` y journalise l'en-tête puis
    //      chaque échec au format « <test>: Got 0x.. vs 0x..: FAIL » ;
    //   2. **activeTestInfo** (IWRAM 0x030000AC, symbole `suite.elf`) :
    //      magic « Info » + testId/suiteId — prouve que le moteur de tests
    //      est vivant.
    //
    // Les compteurs `passes`/`totalResults` sont remis à zéro à chaque
    // exécution de suite : on lit le journal SRAM, lui, est cumulatif.
    let sram: String = (0..768)
        .map(|i| cpu.bus_mut().read8(0x0E00_0000 + i))
        .map(|b| if b == 0 { '\0' } else { char::from(b) })
        .collect();
    let journal = sram.replace('\0', "\n");
    eprintln!("=== verdict SRAM (journal savprintf) ===\n{journal}");

    assert!(
        journal.contains("Game Boy Advance Test Suite"),
        "SRAM vide : savprintf n'a jamais écrit (en-tête attendu) — \
         le menu n'a pas tourné après {limit} instructions"
    );

    let magic: Vec<u8> = (0..4)
        .map(|i| cpu.bus_mut().read8(0x0300_00AC + i))
        .collect();
    assert_eq!(
        magic, b"Info",
        "activeTestInfo (IWRAM 0x030000AC) : le moteur de tests de suite.gba \
         n'a jamais tourné"
    );

    // Trace de bilan pour l'investigation (vert = on l'imprime, on n'asserte
    // pas dessus : les échecs DMA/timing dépendent de SWI non encore HLE).
    eprintln!(
        "suite.gba exécutée : {} cycles, PC = 0x{:08X}, CPSR = 0x{:08X}, \
         PC le plus visité en boucle (settled = {settled})",
        cpu.cycle(),
        cpu.registers().pc(),
        cpu.registers().cpsr(),
    );
    let fails = journal.matches("FAIL").count();
    eprintln!("journal : {fails} échec(s) enregistré(s) — voir le bilan S2-10");
}
