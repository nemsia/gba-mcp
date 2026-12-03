//! Benchmark `criterion` du coût par appel au bus mémoire (ticket S2-11).
//!
//! Mesure un **nombre fixe** d'appels à l'API publique de `gba-mem` (`Bus`
//! sur `MemoryMap`) : une lecture 32 bits puis une écriture 32 bits par
//! adresse, soit un coût moyen **par appel mémoire**. Aucune ROM externe,
//! aucune horloge système, aucune allocation dans la boucle mesurée : le bus
//! et le tableau d'adresses sont pré-alloués avant la mesure.
//!
//! Exécution : `cargo bench --bench cpu_bus`

use criterion::{Criterion, black_box, criterion_group, criterion_main};
use gba_core::Bus;
use gba_mem::{IWRAM_BASE, MemoryMap};

/// Nombre d'adresses visitées par itération : 1 024 lectures et 1 024
/// écritures (4 Ko, bien dans les 32 Ko de l'IWRAM).
const ADRESSES: usize = 1_024;

fn bench_bus_lectures_ecritures(c: &mut Criterion) {
    // Tableau sur la pile pré-alloué avant la mesure, rempli sans allocation.
    let mut adresses = [IWRAM_BASE; ADRESSES];
    let mut suivante = IWRAM_BASE;
    for adresse in adresses.iter_mut() {
        *adresse = suivante;
        suivante = suivante.wrapping_add(4);
    }

    // Le bus est construit une seule fois, hors de la boucle mesurée.
    let mut bus = MemoryMap::new();

    c.bench_function("cpu_bus/cout_par_appel_memoire", |b| {
        b.iter(|| {
            let mut somme = 0_u32;
            for &adresse in adresses.iter() {
                let valeur = black_box(bus.read32(black_box(adresse)));
                bus.write32(black_box(adresse), black_box(valeur.wrapping_add(1)));
                somme = somme.wrapping_add(valeur);
            }
            black_box(somme)
        })
    });
}

criterion_group!(bancs, bench_bus_lectures_ecritures);
criterion_main!(bancs);
