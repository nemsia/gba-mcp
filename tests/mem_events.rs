//! Tests d'acceptation du **branchement du `Scheduler`** (ticket S2-03,
//! ADR-004 §1).
//!
//! Périmètre `@qa-reviewer`. Le bus propriétaire fait avancer le temps après
//! chaque instruction (`Bus::tick`) et émet HBlank (fin de dessin, `+960`),
//! VBlank (ligne 160) et fin de trame (`228 × 1232`) au cycle exact.

use gba_core::{
    CYCLES_PER_HBLANK, CYCLES_PER_SCANLINE, Event, Machine, SCANLINES_PER_FRAME, VISIBLE_SCANLINES,
};
use gba_cpu::{CYCLES_PER_FRAME, Cpu};
use gba_mem::MemoryMap;

/// Événements émis après `cycles` ticks sur une carte neuve.
fn evenements(cycles: u64) -> Vec<Event> {
    let mut map = MemoryMap::new();
    map.tick(cycles);
    map.drain_events()
}

fn compte(evenements: &[Event], cible: Event) -> usize {
    evenements.iter().filter(|event| **event == cible).count()
}

#[test]
fn tick_avance_l_horloge_de_l_ordonnanceur() {
    let mut map = MemoryMap::new();
    map.tick(10);
    assert_eq!(map.scheduler().now(), 10);
    map.tick(5);
    assert_eq!(map.scheduler().now(), 15);
    assert!(map.drain_events().is_empty());
}

#[test]
fn aucun_evenement_premature() {
    // Premier HBlank : fin du dessin de la ligne 0 = cycle 960 (1232 - 272).
    let premier_hblank = CYCLES_PER_SCANLINE - CYCLES_PER_HBLANK;
    assert!(evenements(premier_hblank - 1).is_empty());
    let evenements = evenements(premier_hblank);
    assert_eq!(compte(&evenements, Event::HBlankStart), 1);
}

#[test]
fn hblank_toutes_les_1232_cycles() {
    let premier = CYCLES_PER_SCANLINE - CYCLES_PER_HBLANK;
    let evenements = evenements(premier + CYCLES_PER_SCANLINE);
    assert_eq!(compte(&evenements, Event::HBlankStart), 2);
}

#[test]
fn vblank_a_la_ligne_160() {
    let cycle_vblank = u64::from(VISIBLE_SCANLINES) * CYCLES_PER_SCANLINE;
    let evenements = evenements(cycle_vblank);

    assert_eq!(compte(&evenements, Event::VBlankStart), 1, "un seul VBlank");
    assert_eq!(
        compte(&evenements, Event::HBlankStart),
        u32::from(VISIBLE_SCANLINES) as usize,
        "160 HBlank (lignes 0..159)"
    );
    assert_eq!(
        compte(&evenements, Event::FrameComplete),
        0,
        "trame non finie"
    );
}

#[test]
fn fin_de_trame_et_reprise_au_cycle_suivant() {
    let mut map = MemoryMap::new();
    map.tick(CYCLES_PER_FRAME);
    let evenements = map.drain_events();

    assert_eq!(compte(&evenements, Event::FrameComplete), 1);
    assert_eq!(compte(&evenements, Event::VBlankStart), 1);
    assert_eq!(
        compte(&evenements, Event::HBlankStart),
        usize::from(SCANLINES_PER_FRAME),
        "228 HBlank par trame"
    );

    // La trame suivante reprend au bon repère absolu (HBlank à +960).
    map.tick(CYCLES_PER_SCANLINE - CYCLES_PER_HBLANK);
    let suivants = map.drain_events();
    assert_eq!(compte(&suivants, Event::HBlankStart), 1);
    assert_eq!(compte(&suivants, Event::FrameComplete), 0);
}

#[test]
fn les_evenements_ne_sortent_qu_une_fois() {
    let mut map = MemoryMap::new();
    map.tick(2_000);
    assert!(!map.drain_events().is_empty());
    assert!(
        map.drain_events().is_empty(),
        "déjà consommé : pas de doublon"
    );
}

#[test]
fn l_executeur_pilote_le_temps_du_bus() {
    // Cpu::step_instruction appelle Bus::tick : une trame complète avance
    // l'horloge du bus de 280 896 cycles et émet la fin de trame.
    // Boucle explicite : depuis S2-10 une ROM qui déborde de son image lit
    // le bus cartouche (formule hors bornes) — plus de nop-slide de zéros.
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    rom[0..4].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes()); // b .
    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));

    let cycles = cpu.run_frame();
    // Waitstates réels (S2-12) : frontière franchie avec un dépassement
    // borné par le coût de l'instruction (ici `b .` = fetch + refill).
    assert!(
        (CYCLES_PER_FRAME..CYCLES_PER_FRAME + 64).contains(&cycles),
        "trame en {cycles} cycles"
    );

    let bus = cpu.bus_mut();
    assert!(
        bus.scheduler().now() >= CYCLES_PER_FRAME,
        "horloge du bus : {} < {}",
        bus.scheduler().now(),
        CYCLES_PER_FRAME
    );
    let evenements = bus.drain_events();
    assert_eq!(compte(&evenements, Event::FrameComplete), 1);
    assert_eq!(compte(&evenements, Event::VBlankStart), 1);
}
