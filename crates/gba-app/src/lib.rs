//! `gba-app` — Application desktop de l'émulateur.
//!
//! # Périmètre (`@dev-media`)
//!
//! - Boucle principale d'émulation et fenêtre (`eframe`/`egui`) ;
//! - Sortie audio (`cpal`) branchée sur `gba-apu` ;
//! - Vues de debug : tuiles VRAM, palette, OAM, timeline de rembobinage ;
//! - Contrôles clavier/manette mappés sur le keypad virtuel.
//!
//! # Invariants techniques
//!
//! 1. L'avance de l'émulateur est **découplée** du taux de rafraîchissement de
//!    l'écran via un accumulateur de cycles, tout en exposant des hooks pour le
//!    pilotage externe par `gba-mcp`.
//! 2. Seul crate autorisé à dépendre de `gba-mcp`.
//!
//! # État d'avancement
//!
//! Squelette initial (Sprint 3 « PPU & Affichage ») : la boucle et la fenêtre
//! sont à implémenter.
