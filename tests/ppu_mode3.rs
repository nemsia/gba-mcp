//! Contrats TDD — Rendu bitmap **mode 3** (S3-01, vague pilote W1).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : **GBATEK** — VRAM mode 3
//! organisée en demi-mots RGB555 little-endian, écran natif 240 × 160.
//! Ces trois contrats ont été rédigés **avant** toute implémentation et sont
//! restés `#[ignore = "WIP"]` jusqu'à la PR `feat/ppu-mode3` : seul le retrait de
//! l'attribut est alors autorisé, aucune assertion n'est à modifier.
//!
//! Depuis la livraison, ils sont armés et verts : l'attribut a déjà été retiré,
//! sans modifier la moindre vérification.

use gba_core::constants::{SCREEN_HEIGHT, SCREEN_WIDTH};
use gba_ppu::Ppu;

/// Point de l'écran retenu pour l'écriture VRAM (colonnes/lignes visibles).
const X: u16 = 12;
const Y: u16 = 34;

/// Décalage octet d'un pixel mode 3 : `2 * (y * 240 + x)` (GBATEK).
fn offset_mode3(x: u16, y: u16) -> usize {
    2 * (usize::from(y) * usize::from(SCREEN_WIDTH) + usize::from(x))
}

#[test]
fn p1_framebuffer_noir_au_reset() {
    let ppu = Ppu::default();
    let framebuffer = ppu.framebuffer();

    assert_eq!(
        framebuffer.len(),
        usize::from(SCREEN_WIDTH) * usize::from(SCREEN_HEIGHT),
        "le framebuffer doit couvrir exactement 240 x 160 demi-mots"
    );
    assert!(
        framebuffer.iter().all(|&pixel| pixel == 0),
        "au reset, tous les pixels du framebuffer doivent etre noirs (0x0000)"
    );
}

#[test]
fn p2_mode3_pixel_egale_vram() {
    let mut ppu = Ppu::default();
    let offset = offset_mode3(X, Y);

    let vram = ppu.vram_mut();
    assert!(
        vram.len() >= offset + 2,
        "la VRAM doit contenir le demi-mot mode 3 a l'octet {offset}"
    );
    // Little-endian : 0x34 puis 0x12 composent le demi-mot 0x1234.
    vram[offset] = 0x34;
    vram[offset + 1] = 0x12;

    let scanline = ppu.render_scanline(Y);
    assert_eq!(
        scanline.len(),
        usize::from(SCREEN_WIDTH),
        "une scanline rendue doit comporter exactement 240 demi-mots"
    );
    assert_eq!(
        scanline[usize::from(X)],
        0x1234,
        "le pixel RGB555 rendu doit etre celui ecrit en VRAM, sans conversion"
    );
}

#[test]
fn p3_etat_serialisable() {
    let mut ppu = Ppu::default();
    let offset = offset_mode3(X, Y);

    let vram = ppu.vram_mut();
    assert!(
        vram.len() >= offset + 2,
        "prealable : ecriture VRAM possible a l'octet {offset}"
    );
    vram[offset] = 0x34;
    vram[offset + 1] = 0x12;

    // Le rendu alimente egalement le framebuffer interne du Ppu.
    let scanline = ppu.render_scanline(Y);
    assert_eq!(
        scanline.len(),
        usize::from(SCREEN_WIDTH),
        "prealable : la scanline rendue doit couvrir 240 pixels"
    );

    let vram_avant = ppu.vram().to_vec();
    let framebuffer_avant = ppu.framebuffer().to_vec();
    assert!(
        framebuffer_avant.iter().any(|&pixel| pixel != 0),
        "prealable : le rendu mode 3 doit remplir le framebuffer avant l'aller-retour"
    );

    let serialisation = serde_json::to_string(&ppu);
    assert!(
        serialisation.is_ok(),
        "Ppu doit etre serialisable en JSON (Time-Travel)"
    );
    let Ok(json) = serialisation else {
        return;
    };

    let deserialisation = serde_json::from_str::<Ppu>(&json);
    assert!(deserialisation.is_ok(), "Ppu doit etre deserialisable");
    let Ok(restaure) = deserialisation else {
        return;
    };

    assert_eq!(
        restaure.vram(),
        vram_avant.as_slice(),
        "l'aller-retour serde doit conserver toute la VRAM"
    );
    assert_eq!(
        restaure.framebuffer(),
        framebuffer_avant.as_slice(),
        "l'aller-retour serde doit conserver tout le framebuffer"
    );
}
