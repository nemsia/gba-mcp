//! `gba-mem` — Carte mémoire et périphériques temporisés de la GBA.
//!
//! # Périmètre (`@dev-core`)
//!
//! - Carte mémoire complète : BIOS, IWRAM (32 Ko), EWRAM (256 Ko), VRAM,
//!   palette, OAM, GamePak ROM/SRAM/Flash ;
//! - *Waitstates* et fenêtres d'accès GamePak ;
//! - Contrôleur d'interruptions (`IE` / `IF` / `IME`) ;
//! - 4 canaux **DMA** (priorité DMA0 > DMA1 > DMA2 > DMA3) et 4 **Timers** ;
//! - Implémentation de référence du trait [`gba_core::Bus`] et portage du
//!   [`gba_core::Scheduler`] : c'est ici que sont déclenchés `HBlank`,
//!   `VBlank`, les débordements de Timer et les transferts DMA au cycle exact.
//!
//! # Invariants techniques
//!
//! 1. **Déterminisme strict** : aucune horloge système, aucun aléatoire.
//! 2. **Zéro panic** : masquages d'adresse et arithmétique *wrapping* /
//!    saturante conformes au matériel (`wrapping_add`, …).
//!
//! # État d'avancement
//!
//! Squelette initial (Sprint 2 « Bus, DMA & BIOS ») : la carte mémoire, les
//! Timers et le DMA sont à implémenter.
