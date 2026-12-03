//! `gba-mem` — Carte mémoire et périphériques temporisés de la GBA.
//!
//! # Périmètre (`@dev-core`, Sprint 2)
//!
//! Ce crate est le **propriétaire du [`gba_core::Scheduler`] et du bus
//! complet** (voir `docs/architecture/workspace-and-rules.md` et l'ADR-004) :
//!
//! | Zone | Adresse | Taille |
//! | :--- | :--- | :--- |
//! | BIOS | `0x0000_0000` | 16 Ko (en ROM : écritures ignorées) |
//! | EWRAM | `0x0200_0000` | 256 Ko (miroir 256 Ko) |
//! | IWRAM | `0x0300_0000` | 32 Ko (miroir 32 Ko) |
//! | I/O | `0x0400_0000` | 1 Ko (DISPSTAT, IE/IF/IME, DMA, Timers) |
//! | Palette | `0x0500_0000` | 1 Ko |
//! | VRAM | `0x0600_0000` | 96 Ko (fenêtre 128 Ko, miroir 32 Ko) |
//! | OAM | `0x0700_0000` | 1 Ko |
//! | GamePak | `0x08/0x0A/0x0C` | 32 Mo par fenêtre (ROM grossie à la demande) |
//! | SRAM | `0x0E00_0000` | 64 Ko, **bus 8 bits** (octet dupliqué en lecture) |
//!
//! # Tickets
//!
//! - **S2-02 (livré)** : [`MemoryMap`] — régions, miroirs, bus 8 bits SRAM ;
//! - **S2-03** : branche le `Scheduler` (HBlank/VBlank, Timers, DMA) ;
//! - **S2-04** : contrôleur d'interruptions `IE`/`IF`/`IME` ;
//! - **S2-05** : 4 canaux DMA ; **S2-06** : 4 Timers ;
//! - **S2-07** : HLE BIOS minimal (`SWI` Div/DivArm) ;
//! - **S2-08** : `DISPSTAT`/`VCOUNT` réels (remplace l'alternance temporaire) ;
//! - **S2-12** : *waitstates* + *prefetch* derrière `take_access_cycles`
//!   (ADR-004 §3) ;
//! - **S2-15b** : cycle de contribution bus manquant à `S = 1` — ajouté
//!   uniquement aux **chargements Thumb** en ROM (dérivation GBATEK +
//!   `timing.c`) ; écritures, ARM et `S > 1` inchangés.
//!
//! # Invariants
//!
//! - **Zéro panique** : miroirs et adresses par masquage, `Option`/`unwrap_or` ;
//! - **Déterminisme strict** : aucun accès à l'horloge système ;
//! - **Sérialisable** : l'état complet dérive `Serialize`/`Deserialize` ;
//! - **Compensation matérielle** : le mode d'exécution et la nature de
//!   l'accès (lecture/écriture) pilotent le cycle `S = 1`, sans ancre de
//!   score ni special-casing d'opcode.
//!
//! # État : S2-02/03/04/05/06/08 livrés ; S2-09 : **ce crate est LE bus du
//! dépôt** — les `FlatBus` de `tests/` et de `gba-cli` ont été supprimés
//! (duplication de l'ADR-003 levée).

mod map;

pub use map::{
    IWRAM_BASE, KEY_A, KEY_B, KEY_DOWN, KEY_L, KEY_LEFT, KEY_R, KEY_RIGHT, KEY_SELECT, KEY_START,
    KEY_UP, MemoryMap,
};
