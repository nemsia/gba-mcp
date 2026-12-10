//! Tests de fumée du workspace.
//!
//! Périmètre `@qa-reviewer` : ces tests valident les invariants de base de
//! `gba-core` et doivent passer **dès aujourd'hui** (Sprint 1).
//!
//! Les suites d'acceptation TDD (`armwrestler-gba`, `gba-tests` de Jsmolka,
//! démos TONC) ont leurs harnais dédiés dans `tests/`, avec des attributs
//! d'ignoration délibérés (`roms`, `probe`) — aucun ne relève du WIP
//! (voir `docs/workflow/git-workflow.md`).

use gba_core::{
    CycleCount, Event, MASTER_CLOCK_HZ, SCANLINES_PER_FRAME, SCREEN_HEIGHT, SCREEN_WIDTH, Scheduler,
};

#[test]
fn resolution_native_240x160() {
    assert_eq!(SCREEN_WIDTH, 240);
    assert_eq!(SCREEN_HEIGHT, 160);
}

#[test]
fn horloge_maitre_gbatek() {
    assert_eq!(MASTER_CLOCK_HZ, 16_777_216);
    assert_eq!(SCANLINES_PER_FRAME, 228);
}

#[test]
fn scheduler_deterministe_ordre_fifo() {
    let mut scheduler = Scheduler::new();
    scheduler.schedule(64, Event::HBlankStart);
    scheduler.schedule(32, Event::VBlankStart);

    assert_eq!(scheduler.now(), 0);
    assert_eq!(scheduler.pop_due(), None);
    assert_eq!(scheduler.next_cycle(), Some(32));

    scheduler.advance(32);
    assert_eq!(scheduler.pop_due(), Some((32, Event::VBlankStart)));

    scheduler.advance(32);
    assert_eq!(scheduler.pop_due(), Some((64, Event::HBlankStart)));
    assert_eq!(scheduler.next_cycle(), None);
}

#[test]
fn scheduler_survie_apres_serialisation() {
    // Contrainte « Sérialisation universelle » : tout état est sérialisable
    // pour le Ring-Buffer Time-Travel.
    let mut scheduler = Scheduler::new();
    scheduler.schedule(1_232, Event::HBlankStart);
    scheduler.schedule(2_464, Event::VBlankStart);
    scheduler.advance(1_000);

    let json = serde_json::to_string(&scheduler).unwrap_or_default();
    let restored = serde_json::from_str::<Scheduler>(&json).unwrap_or_default();

    let now: CycleCount = restored.now();
    assert_eq!(now, 1_000);
    assert_eq!(restored.next_cycle(), Some(1_232));
}
