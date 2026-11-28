//! Harnais des **suites de référence** (ticket S1-07, ADR-003).
//!
//! Politique (ADR-003) :
//! - tests `#[ignore = "roms"]` : exécutés uniquement via
//!   `GBA_REF_ROMS=1 cargo test --workspace -- --include-ignored ref_` ;
//! - la CI quotidienne ne télécharge ni ne lit aucune ROM ;
//! - `roms/` n'est jamais versionné (seul `roms/checksums.txt` l'est),
//!   l'intégrité est vérifiée par `scripts/fetch-roms.sh` (SHA-256).
//!
//! # Verdict
//!
//! D'après `lib/macros.inc`, `arm/arm.asm` et `thumb/thumb.asm` de
//! jsmolka/gba-tests (MIT) : **le registre de verdict vaut 0 si tout passe**,
//! sinon il porte le numéro du premier test en échec — `r12` pour la suite
//! ARM (`m_exit` écrit r12) et `r7` pour la suite Thumb (`m_exit` écrit r7),
//! car `m_test_eval` sauve puis restaure r0-r12. La ROM finit dans la boucle
//! `idle` ; l'affichage passe par `m_vsync`, débloqué ici par le DISPSTAT de
//! test de [`common::FlatBus`].

mod common;

use std::path::Path;

use common::FlatBus;
use gba_core::Machine;
use gba_cpu::Cpu;

/// Garde-fou : instructions maximales avant d'abandonner.
const MAX_STEPS: u64 = 2_000_000;
/// PC identique pendant N instructions consécutives = boucle finale (`idle`).
const STABLE_THRESHOLD: u64 = 64;

/// Exécute une suite jusqu'à sa boucle finale et retourne son verdict (`r12`),
/// ou `None` si les suites de référence ne sont pas activées.
fn run_reference_suite(rom_path: &str, verdict_register: u8) -> Option<u32> {
    let enabled = std::env::var("GBA_REF_ROMS")
        .map(|value| value == "1")
        .unwrap_or(false);
    if !enabled {
        eprintln!("ignoré : posez GBA_REF_ROMS=1 (ADR-003) pour exécuter {rom_path}");
        return None;
    }

    let path = Path::new(rom_path);
    assert!(
        path.exists(),
        "ROM manquante : {} — lancer ./scripts/fetch-roms.sh --yes",
        path.display()
    );
    let rom = std::fs::read(path).unwrap_or_default();
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()), "chargement de {rom_path}");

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
        "{rom_path} n'a pas atteint sa boucle finale en {MAX_STEPS} instructions (PC = 0x{:08X})",
        cpu.registers().pc()
    );

    // `m_test_eval` sauve-restaure r0-r12 : le verdict tient dans r12 pour
    // les suites ARM (m_exit écrit r12) et dans r7 pour Thumb (m_exit écrit r7).
    let verdict = cpu
        .registers()
        .get(usize::from(verdict_register))
        .unwrap_or(u32::MAX);
    eprintln!(
        "{rom_path} : verdict r{verdict_register} = {verdict} après {} cycles",
        cpu.cycle()
    );
    Some(verdict)
}

#[test]
#[ignore = "roms"]
fn ref_arm_suite_renvoie_un_verdict() {
    if let Some(verdict) = run_reference_suite("roms/arm.gba", 12) {
        assert_eq!(
            verdict, 0,
            "premier test ARM en échec : n°{verdict} (sources : arm/*.asm, jsmolka/gba-tests)"
        );
    }
}

#[test]
#[ignore = "roms"]
fn ref_thumb_suite_renvoie_un_verdict() {
    if let Some(verdict) = run_reference_suite("roms/thumb.gba", 7) {
        assert_eq!(
            verdict, 0,
            "premier test Thumb en échec : n°{verdict} (sources : thumb/*.asm, jsmolka/gba-tests)"
        );
    }
}
