//! Tests d'acceptation du contrat `Machine` (ADR-001, Sprint 1).
//!
//! Périmètre `@qa-reviewer`. L'implémentation réelle (`gba_cpu::Cpu<B: Bus>`,
//! ticket S1-02) est désormais livrée. Ces tests valident le **contrat** livré
//! par `@architect` en l'implémentant sur une doublure à mémoire plate, qui
//! reste le montage de test — exactement comme le harnais `armwrestler-gba`.

use gba_core::{GBA_HEADER_SIZE, Machine, RomError};
use serde::{Deserialize, Serialize};

/// Doublure de machine : mémoire plate, aucun matériel réel.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct FlatMachine {
    rom: Vec<u8>,
    cycle: u64,
    steps: u64,
}

impl Machine for FlatMachine {
    fn load_rom(&mut self, rom: &[u8]) -> Result<(), RomError> {
        if rom.len() < GBA_HEADER_SIZE {
            return Err(RomError::TooSmall { len: rom.len() });
        }
        self.rom = rom.to_vec();
        Ok(())
    }

    fn step_instruction(&mut self) -> u64 {
        self.cycle = self.cycle.saturating_add(1);
        self.steps = self.steps.saturating_add(1);
        1
    }

    fn run_frame(&mut self) -> u64 {
        // 228 scanlines × 1232 cycles (voir gba_core::constants).
        self.cycle = self.cycle.saturating_add(280_896);
        280_896
    }

    fn cycle(&self) -> u64 {
        self.cycle
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Le contrat est consommable en générique statique, sans `dyn` (ADR-001).
fn assert_machine<M: Machine>() {}

fn une_image_valide() -> Vec<u8> {
    vec![0; GBA_HEADER_SIZE]
}

#[test]
fn le_contrat_impose_la_serialisation_complete_de_l_etat() {
    // Supertrait `Savestate` : garantit le mode Time-Travel.
    assert_machine::<FlatMachine>();
}

#[test]
fn un_header_trop_court_est_rejete_sans_panic() {
    let mut machine = FlatMachine::default();
    let resultat = machine.load_rom(&[0; GBA_HEADER_SIZE - 1]);

    assert_eq!(
        resultat,
        Err(RomError::TooSmall {
            len: GBA_HEADER_SIZE - 1
        })
    );
    assert_eq!(machine.cycle(), 0);
}

#[test]
fn une_image_valide_est_acceptee() {
    let mut machine = FlatMachine::default();
    let image = une_image_valide();

    assert_eq!(machine.load_rom(&image), Ok(()));
    assert_eq!(machine.cycle(), 0);
}

#[test]
fn les_erreurs_rom_sont_explicites_et_affichables() {
    let erreur = RomError::InvalidHeader.to_string();
    assert!(!erreur.is_empty());

    let trop_courte = RomError::TooSmall { len: 12 }.to_string();
    assert!(trop_courte.contains("12"));
}

#[test]
fn le_pilotage_generique_fait_progresser_le_cycle() {
    let mut machine = FlatMachine::default();

    let cycles_step = {
        let before = machine.cycle();
        let consumed = machine.step_instruction();
        assert_eq!(machine.cycle(), before + consumed);
        consumed
    };
    assert_eq!(cycles_step, 1);

    let consumed_frame = machine.run_frame();
    assert_eq!(consumed_frame, 280_896);
    assert_eq!(machine.cycle(), 1 + 280_896);
}

#[test]
fn le_reset_reinitialise_l_entier_etat() {
    let mut machine = FlatMachine::default();
    let _ = machine.load_rom(&une_image_valide());
    machine.run_frame();

    machine.reset();

    assert_eq!(machine.cycle(), 0);
    assert_eq!(machine, FlatMachine::default());
}
