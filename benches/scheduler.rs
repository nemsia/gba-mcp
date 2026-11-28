//! Benchmark `criterion` de l'ordonnanceur central.
//!
//! Vérifie le coût des primitives les plus utilisées par le CPU, le PPU, les
//! Timers et le DMA (périmètre `@qa-reviewer`).
//!
//! Exécution : `cargo bench --bench scheduler`

use criterion::{Criterion, black_box, criterion_group, criterion_main};

use gba_core::{Event, Scheduler};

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

criterion_group!(benches, bench_schedule_and_drain, bench_advance);
criterion_main!(benches);
