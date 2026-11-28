//! `gba-ppu` — Unité de rendu (*Picture Processing Unit*).
//!
//! # Périmètre (`@dev-media`)
//!
//! - Rendu **par scanline** : à la fin des 960 cycles de dessin (`HDraw`),
//!   production d'un tampon de 240 pixels RGB555 puis déclenchement de
//!   l'événement `HBlank` sur le `Scheduler` ;
//! - Modes 0 à 2 (tuiles + affine/rotation-zoom), Modes 3 à 5 (bitmap) ;
//! - 128 sprites (OAM), fenêtres WIN0/WIN1 et *alpha blending* ;
//! - Registres `DISPCNT`, `BGxCNT`, `WININ`/`WINOUT`, `BLDCNT`/`BLDALPHA`.
//!
//! # Invariants techniques
//!
//! - **Zéro allocation** dans les fonctions appelées à chaque scanline :
//!   les tampons de travail sont pré-alloués dans la structure d'état.
//! - Toute structure d'état dérive `Serialize` + `Deserialize` (mode Time-Travel).
//!
//! # État d'avancement
//!
//! Squelette initial (Sprint 3 « PPU & Affichage ») : les pipelines de rendu
//! sont à implémenter.
