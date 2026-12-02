//! Tests d'acceptation de la contrainte « Sérialisation universelle » (Sprint 1).
//!
//! Périmètre `@qa-reviewer`. Le mode *Time-Travel* impose que **toute**
//! structure représentant l'état d'un composant soit `Serialize + Deserialize`
//! : ces tests prouvent que les contrats de `gba-core` le garantissent et
//! verrouillent le comportement d'un aller-retour d'état.

use gba_core::{Bus, Event, Savestate, Scheduler};
use gba_mem::MemoryMap;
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

/// **S2-18 lot A** — les deux champs de latence de dispatch IRQ
/// (`irq_deadline`, `irq_wake`) survivent à un aller-retour *Time-Travel*,
/// et un instantané **antérieur** au lot A (champs absents) désérialise
/// grâce à `#[serde(default)]` (échéance `None`, réveil `false`).
#[test]
fn savestate_memorymap_preserve_la_latence_irq_et_accepte_les_anciens_snapshots() {
    const DISPSTAT: u32 = 0x0400_0004;
    const IE: u32 = 0x0400_0200;
    const IME: u32 = 0x0400_0208;
    const ENABLE_VBLANK: u16 = 0x0008;
    // Premier VBlank : 160 × 1232 = 197 120 (mêmes ancres que
    // `tests/mem_irq_delay.rs`).
    const CYCLE_VBLANK: u64 = 160 * 1_232;

    let mut map = MemoryMap::new();
    map.write16(DISPSTAT, ENABLE_VBLANK);
    map.write16(IE, 0x0001);
    map.write32(IME, 1);
    map.tick(CYCLE_VBLANK); // échéance armée à 197 127, pas encore due
    assert!(
        !map.irq_dispatchable(),
        "prérequis : échéance de dispatch en cours"
    );

    // Aller-retour : l'échéance absolue et l'état du scheduler sont
    // sérialisés ensemble — le dispatch reste faux jusqu'au même cycle.
    let json = serde_json::to_string(&map).expect("MemoryMap sérialisable");
    let mut restaure: MemoryMap = serde_json::from_str(&json).expect("MemoryMap désérialisable");
    assert!(
        !restaure.irq_dispatchable(),
        "échéance restaurée : dispatch toujours différé après rechargement"
    );
    restaure.tick(6); // 197 126
    assert!(
        !restaure.irq_dispatchable(),
        "pas dû à +6 après restauration"
    );
    restaure.tick(1); // 197 127
    assert!(
        restaure.irq_dispatchable(),
        "échéance restaurée à +7 : le dispatch différé survit au savestate"
    );

    // Instantané antérieur au lot A : les deux champs sont absents du JSON
    // et `#[serde(default)]` doit les ramener à `None`/`false`.
    let mut ancien = serde_json::to_value(&map).expect("MemoryMap sérialisable");
    let objet = ancien
        .as_object_mut()
        .expect("la carte est sérialisée en objet JSON");
    assert!(
        objet.remove("irq_deadline").is_some() && objet.remove("irq_wake").is_some(),
        "prérequis : les deux champs du lot A sont présents dans le JSON"
    );
    let legacy: MemoryMap =
        serde_json::from_value(ancien).expect("instantané antérieur désérialisable");
    // Sans échéance ni réveil restaurés, le prédicat retombe sur la ligne
    // (comportement antérieur au lot A : dispatch immédiat).
    assert!(
        legacy.irq_dispatchable(),
        "instantané antérieur : fallback sur la ligne, aucune échéance héritée"
    );
}
