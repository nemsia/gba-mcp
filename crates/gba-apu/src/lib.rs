//! `gba-apu` — Unité audio (*Audio Processing Unit*).
//!
//! # Périmètre (`@dev-media`)
//!
//! - 4 canaux legacy **PSG** hérités de la DMG (2 sons, 1 onde, 1 bruit) ;
//! - 2 canaux **Direct Sound** (FIFO A / B) pilotés par les Timers 0/1 et le DMA ;
//! - Mixage, registres `SOUNDCNT_x`, `SOUNDBIAS` et séquenceur de canaux.
//!
//! # Invariants techniques
//!
//! - **Zéro allocation** par échantillon : tampons pré-alloués dans l'état.
//! - **Déterminisme strict** : la génération d'échantillons est cadencée par
//!   les cycles du `Scheduler` (pas de `std::time::Instant`).
//! - Toute structure d'état dérive `Serialize` + `Deserialize` (mode Time-Travel).
//!
//! # État d'avancement
//!
//! Squelette initial (Sprint 4 « Audio, Time-Travel & MCP »).
