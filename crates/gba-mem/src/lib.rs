//! `gba-mem` — Carte mémoire et périphériques temporisés de la GBA.
//!
//! # Périmètre (`@dev-core`, Sprint 2)
//!
//! Ce crate est le **propriétaire du [`gba_core::Scheduler`] et du bus
//! complet** (voir `docs/architecture/workspace-and-rules.md`) :
//!
//! | Zone | Adresse | Taille |
//! | :--- | :--- | :--- |
//! | BIOS | `0x0000_0000` | 16 Ko |
//! | EWRAM | `0x0200_0000` | 256 Ko (miroir 256 Ko) |
//! | IWRAM | `0x0300_0000` | 32 Ko (miroir 32 Ko) |
//! | I/O | `0x0400_0000` | 1 Ko (DISPSTAT, IE/IF/IME, DMA, Timers) |
//! | Palette | `0x0500_0000` | 1 Ko |
//! | VRAM | `0x0600_0000` | 96 Ko (miroirs selon le mode) |
//! | OAM | `0x0700_0000` | 1 Ko |
//! | GamePak | `0x0800_0000..0x0E00_0000` | ROM (miroirs 4×/16 Mo) |
//! | SRAM | `0x0E00_0000` | 64 Ko |
//!
//! # Tickets (voir `docs/roadmap/backlog-sprint2.md`)
//!
//! - **S2-02** : carte mémoire complète (miroirs, *open bus*, waitstates) ;
//! - **S2-03** : branche le `Scheduler` (HBlank/VBlank, Timers, DMA) ;
//! - **S2-04** : contrôleur d'interruptions `IE`/`IF`/`IME` + vecteurs ;
//! - **S2-05** : 4 canaux DMA (priorité DMA0 > DMA1 > DMA2 > DMA3) ;
//! - **S2-06** : 4 Timers (précharge, cascade) ;
//! - **S2-07** : HLE BIOS minimal (`SWI` Div/DivArm notamment — les suites de
//!   référence les appellent sur le chemin d'échec) ;
//! - **S2-09** : bascule `tests/` et `gba-cli` de `FlatBus` vers ce crate
//!   (suppression de la duplication assumée par l'ADR-003).
//!
//! # Invariants
//!
//! - **Zéro panique** : miroirs et adresses traités par masquage ;
//! - **Déterminisme strict** : aucun accès à l'horloge système ;
//! - **Sérialisable** : l'état complet (RAM + périphériques) dérive
//!   `Serialize`/`Deserialize` pour le *Time-Travel* (ADR-001).
//!
//! # État
//!
//! **Squelette** : les modules arrivent avec les tickets ci-dessus.
