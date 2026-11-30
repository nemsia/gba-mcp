//! Tests d'acceptation des **waitstates GamePak** (ticket S2-12,
//! ADR-004 §3).
//!
//! Périmètre `@qa-reviewer`. Modèle **GBATEK** (tables N/S, WAITCNT) dans
//! la forme implémentée par **mGBA** — l'oracle de `suite.gba`
//! (sections Timing) : waitstates = temps d'accès **− 1**, charge =
//! `N + 2`, écriture = `N + 1`, instruction = `1 + S` (le CPU), refill
//! de branche = `2 + N + S`, pénalité load/store = `N − S`.

use gba_core::Bus;
use gba_mem::MemoryMap;

const WAITCNT: u32 = 0x0400_0204;

fn carte(waitcnt: u16) -> MemoryMap {
    let mut map = MemoryMap::new();
    map.write16(WAITCNT, waitcnt);
    map
}

/// Coût d'accès (compteur d'accès de l'instruction en cours).
fn cout(map: &mut MemoryMap, f: impl FnOnce(&mut MemoryMap)) -> u64 {
    map.reset_access_cycles();
    f(map);
    map.take_access_cycles()
}

#[test]
fn couts_donnees_par_region() {
    let mut map = carte(0);
    // Interne (BIOS/IWRAM/IO/OAM/palette/VRAM) : N = 0 → charge 2, éc. 1.
    assert_eq!(
        cout(&mut map, |m| {
            m.read32(0x0300_0000);
        }),
        2,
        "IWRAM 32"
    );
    assert_eq!(
        cout(&mut map, |m| {
            m.read16(0x0300_0000);
        }),
        2,
        "IWRAM 16"
    );
    assert_eq!(
        cout(&mut map, |m| {
            m.read8(0x0300_0000);
        }),
        2,
        "IWRAM 8"
    );
    assert_eq!(
        cout(&mut map, |m| {
            m.write32(0x0300_0000, 0);
        }),
        1,
        "éc. IWRAM 32"
    );
    assert_eq!(
        cout(&mut map, |m| {
            m.write8(0x0300_0000, 0);
        }),
        1,
        "éc. IWRAM 8"
    );
    assert_eq!(
        cout(&mut map, |m| {
            m.read32(0x0400_0000);
        }),
        2,
        "IO charge 32"
    );
    assert_eq!(
        cout(&mut map, |m| {
            m.read32(0x0000_0000);
        }),
        2,
        "BIOS charge 32"
    );
    assert_eq!(
        cout(&mut map, |m| {
            m.read32(0x0500_0000);
        }),
        2,
        "palette charge 32"
    );
    assert_eq!(
        cout(&mut map, |m| {
            m.write32(0x0700_0000, 0);
        }),
        1,
        "éc. OAM 32"
    );
    // EWRAM : N16 = 2 (3 total), N32 = 5 (6 total).
    assert_eq!(
        cout(&mut map, |m| {
            m.read16(0x0200_0000);
        }),
        4,
        "EWRAM charge 16"
    );
    assert_eq!(
        cout(&mut map, |m| {
            m.read32(0x0200_0000);
        }),
        7,
        "EWRAM charge 32"
    );
    assert_eq!(
        cout(&mut map, |m| {
            m.write16(0x0200_0000, 0);
        }),
        3,
        "éc. EWRAM 16"
    );
    assert_eq!(
        cout(&mut map, |m| {
            m.write32(0x0200_0000, 0);
        }),
        6,
        "éc. EWRAM 32"
    );
}

#[test]
fn rom_waitcnt_controle_les_attentes() {
    // WAITCNT = 0 : WS0 N = 4, S = 2 → N32 = 4+1+2 = 7, S32 = 2×2+1 = 5.
    let mut map = carte(0);
    assert_eq!(
        cout(&mut map, |m| {
            m.read16(0x0800_0000);
        }),
        6,
        "ROM N16 = 4+2"
    );
    assert_eq!(
        cout(&mut map, |m| {
            m.read32(0x0800_0000);
        }),
        9,
        "ROM N32 = 7+2"
    );
    // WS0 N = 3 (bits 2-3 = 01).
    let mut map = carte(0x0004);
    assert_eq!(
        cout(&mut map, |m| {
            m.read16(0x0800_0000);
        }),
        5,
        "ROM N16 = 3+2"
    );
    // WS0 S = 1 (bit 4) → N32 = 3+1+1 = 5.
    let mut map = carte(0x0014);
    assert_eq!(
        cout(&mut map, |m| {
            m.read32(0x0800_0000);
        }),
        7,
        "ROM N32 = 5+2"
    );
    // SRAM (bits 0-1) : 4 → 4+2 = 6 ; 3 (0..3 = 4,3,2,8) → 8+2 = 10.
    let mut map = carte(0);
    assert_eq!(
        cout(&mut map, |m| {
            m.read8(0x0E00_0000);
        }),
        6,
        "SRAM = 4+2"
    );
    let mut map = carte(0x0003);
    assert_eq!(
        cout(&mut map, |m| {
            m.read8(0x0E00_0000);
        }),
        10,
        "SRAM 8 clks = 8+2"
    );
    // Miroirs WS1 (0x0A) : S par défaut = 4.
    let mut map = carte(0);
    assert_eq!(map.fetch_cycles(0x0A00_0000, false), 9, "WS1 S32 = 2×4+1");
}

#[test]
fn fetch_refill_et_penalite() {
    let mut map = carte(0);
    // Coût de pré-fetch : 1 + S appliqué par le CPU — ici le « S » seul.
    assert_eq!(map.fetch_cycles(0x0300_0000, false), 0, "IWRAM S32 = 0");
    assert_eq!(map.fetch_cycles(0x0300_0000, true), 0, "IWRAM S16 = 0");
    assert_eq!(map.fetch_cycles(0x0200_0000, false), 5, "EWRAM S32 = 5");
    assert_eq!(map.fetch_cycles(0x0200_0000, true), 2, "EWRAM S16 = 2");
    assert_eq!(map.fetch_cycles(0x0800_0000, false), 5, "ROM S32 = 5");
    assert_eq!(map.fetch_cycles(0x0800_0000, true), 2, "ROM S16 = 2");
    // Refill de branche : 2 + N + S de la cible (mGBA ARMWritePC).
    assert_eq!(
        map.branch_refill_cycles(0x0300_0000, false),
        2,
        "refill IWRAM"
    );
    assert_eq!(
        map.branch_refill_cycles(0x0800_0000, false),
        14,
        "refill ROM = 2+7+5"
    );
    assert_eq!(
        map.branch_refill_cycles(0x0800_0000, true),
        8,
        "refill ROM thumb = 2+4+2"
    );
    // Pénalité load/store : N − S de la région d'exécution.
    assert_eq!(map.access_penalty_cycles(0x0300_0000, false), 0, "IWRAM");
    assert_eq!(
        map.access_penalty_cycles(0x0200_0000, false),
        0,
        "EWRAM N32 = S32"
    );
    assert_eq!(
        map.access_penalty_cycles(0x0800_0000, false),
        2,
        "ROM = 7−5"
    );
    assert_eq!(
        map.access_penalty_cycles(0x0800_0000, true),
        2,
        "ROM thumb = 4−2"
    );
}

#[test]
fn les_lectures_speculatives_ne_comptent_pas() {
    let mut map = carte(0);
    map.reset_access_cycles(); // l'écriture de WAITCNT a compté (1)
    map.set_speculative(true);
    map.read32(0x0800_0000);
    map.read16(0x0200_0000);
    assert_eq!(map.take_access_cycles(), 0, "pré-fetch spéculatif exclu");
    map.set_speculative(false);
    map.read32(0x0800_0000);
    assert_eq!(map.take_access_cycles(), 9, "reprise du comptage");
    // Le compteur survit à take : reset explicite par instruction.
    assert_eq!(map.take_access_cycles(), 0, "take vide le compteur");
}

#[test]
fn attentes_rom_pour_trois_etats_de_waitcnt() {
    // Les trois fenêtres GamePak (WS0/WS1/WS2) ont des S différents.
    let mut map = carte(0);
    assert_eq!(map.fetch_cycles(0x0800_0000, true), 2, "WS0 S = 2");
    assert_eq!(map.fetch_cycles(0x0A00_0000, true), 4, "WS1 S = 4");
    assert_eq!(map.fetch_cycles(0x0C00_0000, true), 8, "WS2 S = 8");
    // Bit 10 (WS2 S = 1).
    let mut map = carte(0x0400);
    assert_eq!(map.fetch_cycles(0x0C00_0000, true), 1, "WS2 S = 1");
}
