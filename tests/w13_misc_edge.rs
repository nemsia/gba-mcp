//! Contrats TDD (vague W13) — **cas limites de la suite « Misc. edge case tests »**.
//!
//! Périmètre `@qa-reviewer`, branche `test/w13-misc-contracts`. Fichier ajouté
//! **avant** l'implémentation : ses quatre contrats portent `#[ignore = "WIP"]`
//! et doivent être Rouges pour une raison **matérielle**, prouvée par
//! `cargo test --test w13_misc_edge -- --ignored --nocapture` — jamais pour une
//! erreur de compilation ou une fixture absente.
//!
//! # Dérivation (aucune valeur d'oracle, aucune ancre de score)
//!
//! Source du harnais : `mgba-emu/suite`, `src/misc-edge.c` (le chemin
//! `roms/mgba-suite/src/misc.c` n'est pas présent dans le dépôt ; seul
//! `roms/checksums.txt` y est versionné, ADR-003). Ses trois sous-tests sont
//! `dmaPrefetch`, `hblankBit` et `dmaCountLatch`. Les deux derniers ont déjà
//! des contrats commités (`tests/mem_dispstat.rs`, `tests/mem_dma_cycles.rs`)
//! et ne sont pas dupliqués ici. Le premier lit **délibérément** la fenêtre
//! IWRAM par son miroir `10000000h-10007FFFh` :
//!
//! ```c
//! u32* ptr = (u32*) 0x10000000;
//! for (...) { u32 value = *ptr; ++ptr; ... }
//! ```
//!
//! GBATEK « Internal Memory Map » : les 32 Ko de RAM interne sont accessibles
//! **aussi bien** à `03000000h-03007FFFh` qu'à `10000000h-10007FFFh` — ce sont
//! deux fenêtres du même banc, pour les lectures **et** les écritures, y
//! compris les accès DMA (qui passent par le même trait `Bus`). La colonne
//! `Break` de `dmaPrefetch` est précisément le point où cette lecture cesse de
//! restituer le contenu IWRAM : une implémentation qui ne mappe pas le miroir
//! renvoie l'open bus et casse la lecture dès les premières adresses.
//!
//! Aucune valeur de la colonne `expected`, aucun offset plat, aucune ancre de
//! score, aucun special-casing de `suite.gba`/PC/`KEY_A` : les seules valeurs
//! utilisées ci-dessous sont des adresses GBATEK et des motifs de test choisis
//! par ce contrat. Aucune assertion existante n'est modifiée ; aucun `#[ignore]`
//! n'est ajouté hors de ces WIP.

use gba_core::{Bus, GBA_HEADER_SIZE, Machine};
use gba_cpu::Cpu;
use gba_mem::MemoryMap;

/// Base IWRAM canonique (GBATEK, 32 Ko).
const IWRAM_BASE: u32 = 0x0300_0000;
/// Second fenêtrage du même banc (GBATEK, « Internal Memory Map »).
const IWRAM_MIRROR: u32 = 0x1000_0000;
/// Taille du banc IWRAM (GBATEK).
const IWRAM_LEN: u32 = 0x8000;

/// Motif arbitraire du contrat — pas une valeur attendue de la suite.
const MOTIF_8: u8 = 0x5A;
const MOTIF_16: u16 = 0x1234;
const MOTIF_32: u32 = 0xDEAD_BEEF;

/// `ldrh r4, [r0]` en ARM — même encodage que celui déjà verrouillé par
/// `tests/mem_sio_timing.rs` (lecture demi-mot d'une adresse tenue dans r0).
const LDRH_R4_R0: u32 = 0xE1D0_40B0;

#[test]
#[ignore = "WIP"]
fn lecture_octet_dans_le_miroir_iwram_restitue_le_banc() {
    let mut map = MemoryMap::new();
    let base = IWRAM_BASE.wrapping_add(0x10);
    let miroir = IWRAM_MIRROR.wrapping_add(0x10);
    map.write8(base, MOTIF_8);

    assert_eq!(
        map.read8(miroir),
        MOTIF_8,
        "GBATEK : {miroir:#010X} et {base:#010X} sont la même case IWRAM"
    );
}

#[test]
#[ignore = "WIP"]
fn lecture_demi_mot_et_mot_dans_le_miroir_iwram_restitue_le_banc() {
    let mut map = MemoryMap::new();
    // Dernier demi-mot du banc : le miroir couvre les 32 Ko entiers, pas
    // seulement son début (le balayage de `dmaPrefetch` traverse la fenêtre).
    let base = IWRAM_BASE.wrapping_add(IWRAM_LEN - 2);
    let miroir = IWRAM_MIRROR.wrapping_add(IWRAM_LEN - 2);
    map.write16(base, MOTIF_16);
    assert_eq!(
        map.read16(miroir),
        MOTIF_16,
        "dernier demi-mot : le miroir {miroir:#010X} doit lire {base:#010X}"
    );

    let base = IWRAM_BASE.wrapping_add(0x40);
    let miroir = IWRAM_MIRROR.wrapping_add(0x40);
    map.write32(base, MOTIF_32);
    assert_eq!(
        map.read32(miroir),
        MOTIF_32,
        "lecture 32 bits par le miroir {miroir:#010X} de la case {base:#010X}"
    );
}

#[test]
#[ignore = "WIP"]
fn ecriture_par_le_miroir_iwram_est_visible_a_la_base() {
    let mut map = MemoryMap::new();
    let base = IWRAM_BASE.wrapping_add(0x80);
    let miroir = IWRAM_MIRROR.wrapping_add(0x80);

    // Un DMA dont la destination est exprimée dans la fenêtre miroir doit
    // écrire dans le même banc que les accès à `03000000h` : c'est le même
    // trait `Bus`, aucun chemin DMA ne court-circuite la carte mémoire.
    map.write32(miroir, MOTIF_32);
    assert_eq!(
        map.read32(base),
        MOTIF_32,
        "GBATEK : écrire {miroir:#010X} doit modifier {base:#010X}"
    );
}

/// Machine ARM minimale : une seule instruction `ldrh` en ROM, aucune
/// dépendance envers une ROM externe (ADR-003).
fn machine_lecture_miroir() -> Cpu<MemoryMap> {
    let mut rom = vec![0_u8; GBA_HEADER_SIZE + 4];
    if let Some(slot) = rom.get_mut(GBA_HEADER_SIZE..GBA_HEADER_SIZE + 4) {
        slot.copy_from_slice(&LDRH_R4_R0.to_le_bytes());
    }
    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()), "ROM d'un mot au plus");
    cpu
}

#[test]
#[ignore = "WIP"]
fn cpu_qui_balaye_le_miroir_iwram_voit_les_donnees_du_banc() {
    let mut cpu = machine_lecture_miroir();
    let base = IWRAM_BASE.wrapping_add(0x20);
    let miroir = IWRAM_MIRROR.wrapping_add(0x20);
    cpu.bus_mut().write16(base, MOTIF_16);
    let _ = cpu.registers_mut().set(0, miroir);

    let cycles = cpu.step_instruction();
    assert!(
        cycles > 0,
        "l'instruction de lecture doit consommer au moins un cycle matériel"
    );
    assert_eq!(
        cpu.registers().get(4),
        Some(u32::from(MOTIF_16)),
        "r0 = {miroir:#010X} : le balayage de `dmaPrefetch` doit lire le banc \
         IWRAM, pas l'open bus d'une fenêtre non mappée"
    );
}
