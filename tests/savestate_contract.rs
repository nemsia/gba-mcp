//! Tests d'acceptation de la contrainte « Sérialisation universelle » (Sprint 1).
//!
//! Périmètre `@qa-reviewer`. Le mode *Time-Travel* impose que **toute**
//! structure représentant l'état d'un composant soit `Serialize + Deserialize`
//! : ces tests prouvent que les contrats de `gba-core` le garantissent et
//! verrouillent le comportement d'un aller-retour d'état.

use gba_core::{Event, Savestate, Scheduler};
use serde::{Deserialize, Serialize};

/// État minimal d'un composant matériel (échantillon représentatif).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct TestTimerState {
    counter: u16,
    reload: u16,
    enabled: bool,
}

/// État composite : la console entière doit rester sérialisable.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct TestConsoleState {
    timers: [TestTimerState; 4],
    scheduler: Scheduler,
}

/// Contrainte vérifiée à la compilation : le type satisfait le contrat `Savestate`.
fn assert_savestate<S: Savestate>() {}

fn an_initial_state() -> TestConsoleState {
    TestConsoleState {
        timers: std::array::from_fn(|_| TestTimerState {
            counter: 0,
            reload: 65_535,
            enabled: false,
        }),
        scheduler: Scheduler::new(),
    }
}

#[test]
fn les_etats_matériels_satisfont_le_contrat_savestate() {
    assert_savestate::<TestTimerState>();
    assert_savestate::<TestConsoleState>();
    assert_savestate::<Scheduler>();
}

#[test]
fn aller_retour_etat_preserve_l_integralite_des_registres() {
    let mut state = an_initial_state();
    state.timers[0] = TestTimerState {
        counter: 4_660,
        reload: 65_535,
        enabled: true,
    };
    state.scheduler.schedule(1_232, Event::HBlankStart);
    state.scheduler.advance(960);

    let json = serde_json::to_string(&state).unwrap_or_default();
    let restored: TestConsoleState = serde_json::from_str(&json).unwrap_or_default();

    // Échec si la sérialisation est buggée : l'état par défaut diffère de `state`.
    assert_eq!(restored.timers, state.timers);
    assert_eq!(restored.scheduler.now(), state.scheduler.now());
    assert_eq!(
        restored.scheduler.next_cycle(),
        state.scheduler.next_cycle()
    );
}

#[test]
fn l_etat_restaure_reprend_exactement_où_il_s_etait_arrete() {
    // Axiome du Ring-Buffer : restaurer un snapshot doit reproduire la
    // progression de l'ordonnanceur à l'identique (rembobinage déterministe).
    let mut live = an_initial_state();
    live.scheduler.schedule(64, Event::VBlankStart);
    live.scheduler.advance(64);

    let snapshot = serde_json::to_string(&live.scheduler).unwrap_or_default();

    // « Oubli » de l'état courant : l'émulation continue puis on restaure.
    live.scheduler.advance(1_000_000);
    let mut restored: Scheduler = serde_json::from_str(&snapshot).unwrap_or_default();

    assert_eq!(restored.now(), 64);
    assert_eq!(restored.next_cycle(), Some(64));
    assert_eq!(restored.pop_due(), Some((64, Event::VBlankStart)));

    // La restauration et l'état live divergent désormais : preuve que le
    // snapshot était bien un état indépendant.
    live.scheduler = restored;
    assert_eq!(live.scheduler.now(), 64);
    assert_eq!(live.scheduler.next_cycle(), None);
}
