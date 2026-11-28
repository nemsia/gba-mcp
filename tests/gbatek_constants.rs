//! Tests d'acceptation des constantes matérielles GBATEK (Sprint 1).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : spécification **GBATEK**.
//! Toute régression sur ces valeurs fausserait l'ensemble des temporisations
//! (scanlines, VBlank, fréquence de trame) et casserait les suites de référence.

use gba_core::{
    CYCLES_PER_HBLANK, CYCLES_PER_SCANLINE, MASTER_CLOCK_HZ, SCANLINES_PER_FRAME, SCREEN_HEIGHT,
    SCREEN_WIDTH, VISIBLE_SCANLINES,
};

#[test]
fn resolution_native_240_sur_160() {
    assert_eq!(u32::from(SCREEN_WIDTH), 240);
    assert_eq!(u32::from(SCREEN_HEIGHT), 160);
    assert_eq!(u32::from(VISIBLE_SCANLINES), u32::from(SCREEN_HEIGHT));
}

#[test]
fn horloge_maitre_16_78_mhz() {
    // 2^24 Hz exactement.
    assert_eq!(MASTER_CLOCK_HZ, 16_777_216);
}

#[test]
fn cadence_scanline_1232_cycles() {
    // 960 cycles de dessin (HDraw) + 272 cycles de HBlank.
    assert_eq!(CYCLES_PER_SCANLINE, 1232);
    assert_eq!(CYCLES_PER_HBLANK, 272);
    assert_eq!(CYCLES_PER_SCANLINE, 960 + CYCLES_PER_HBLANK);
}

#[test]
fn cadence_trame_228_scanlines() {
    // 160 lignes visibles + 68 lignes de VBlank.
    assert_eq!(u32::from(SCANLINES_PER_FRAME), 228);
    assert_eq!(
        u32::from(SCANLINES_PER_FRAME) - u32::from(VISIBLE_SCANLINES),
        68
    );
}

#[test]
fn cycles_par_trame_et_frequence_de_rafraichissement() {
    // 280 896 cycles par trame -> 16,78 MHz / 280 896 ≈ 59,73 Hz.
    let cycles_per_frame = u64::from(SCANLINES_PER_FRAME) * CYCLES_PER_SCANLINE;
    assert_eq!(cycles_per_frame, 280_896);

    // Fréquence de trame exprimée en centièmes de Hz (≈ 5972,75 → 5972).
    let frame_rate_centi_hz = MASTER_CLOCK_HZ * 100 / cycles_per_frame;
    assert_eq!(frame_rate_centi_hz, 5972);
}
