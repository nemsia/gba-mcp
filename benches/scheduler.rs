//! Benchmark `criterion` de l'ordonnanceur central.
//!
//! Vérifie le coût des primitives les plus utilisées par le CPU, le PPU, les
//! Timers et le DMA (périmètre `@qa-reviewer`).
//!
//! Mesure également le coût de la lecture du point d'observation passif
//! (`Cpu::last_observation()` et copie de `InstructionObservation`) sur un
//! CPU pré-alloué : aucune ROM, aucun cycle avancé, aucune allocation dans
//! la boucle mesurée.
//!
//! Exécution : `cargo bench --bench scheduler`

use criterion::{Criterion, black_box, criterion_group, criterion_main};
use gba_core::{Bus, Event, Scheduler};
use gba_cpu::{Cpu, InstructionObservation};
use serde::{Deserialize, Serialize};

fn bench_schedule_and_drain(c: &mut Criterion) {
    c.bench_function("scheduler_schedule_1k_then_drain", |b| {
        b.iter(|| {
            let mut scheduler = Scheduler::new();
            for cycle in 0..1_000_u64 {
                scheduler.schedule(cycle % 1_232, Event::TimerOverflow(0));
            }
            while let Some(event) = scheduler.pop_due() {
                scheduler.advance(1);
                black_box(event);
            }
            black_box(scheduler.now())
        })
    });
}

fn bench_advance(c: &mut Criterion) {
    c.bench_function("scheduler_advance_600_frames", |b| {
        b.iter(|| {
            let mut scheduler = Scheduler::new();
            // 228 scanlines x 1232 cycles x 600 trames.
            for _ in 0..600 {
                for _ in 0..228 {
                    scheduler.advance(1_232);
                }
            }
            black_box(scheduler.now())
        })
    });
}

/// Bus plat sans ROM ni timing : la mesure porte uniquement sur la lecture
/// de l'observation, sans avancer le `Scheduler` ni facturer de cycles.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct BusObservation;

impl Bus for BusObservation {
    fn read8(&mut self, _addr: u32) -> u8 {
        0
    }

    fn read16(&mut self, _addr: u32) -> u16 {
        0
    }

    fn read32(&mut self, _addr: u32) -> u32 {
        0
    }

    fn write8(&mut self, _addr: u32, _value: u8) {}

    fn write16(&mut self, _addr: u32, _value: u16) {}

    fn write32(&mut self, _addr: u32, _value: u32) {}
}

/// Coût par lecture du point d'observation : le CPU et le réceptacle de la
/// copie sont construits **avant** `b.iter()`, donc hors de la mesure.
/// `InstructionObservation` est `Copy` : aucune allocation dans la boucle.
fn bench_observation_par_instruction(c: &mut Criterion) {
    let cpu = Cpu::new(BusObservation);
    let mut copie = InstructionObservation::default();

    c.bench_function("scheduler/observation_par_instruction", |b| {
        b.iter(|| {
            let observation = black_box(cpu.last_observation());
            copie = observation;
            black_box(copie)
        })
    });
}

criterion_group!(
    benches,
    bench_schedule_and_drain,
    bench_advance,
    bench_observation_par_instruction
);
criterion_main!(benches);
