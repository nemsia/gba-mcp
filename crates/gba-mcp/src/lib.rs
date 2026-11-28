//! `gba-mcp` — Observabilité de l'émulation : **Time-Travel**, désassembleur
//! live et serveur **MCP** (JSON-RPC).
//!
//! # Périmètre (`@dev-mcp`)
//!
//! - `RingBuffer` de *savalstates* sérialisés et compressés (capture complète
//!   de l'état toutes les `N` frames) permettant un rembobinage déterministe ;
//! - Désassembleur ARM/Thumb réutilisant le décodeur de `gba-cpu` ;
//! - Serveur MCP exposant des outils typés et documentés à un agent externe.
//!
//! # Outils MCP (spécification fonctionnelle)
//!
//! | Catégorie | Outils |
//! | :--- | :--- |
//! | Inspection d'état | `get_cpu_state`, `read_memory`, `disassemble_at` |
//! | Introspection graphique | `dump_vram_tiles`, `inspect_oam_sprites` |
//! | Contrôle temporel | `step_instruction`, `step_frame`, `rewind_frames`, `save_snapshot`, `load_snapshot` |
//! | Contrôleur virtuel | `set_keypad_state(buttons, duration_frames)` |
//!
//! # Invariants techniques
//!
//! 1. Les réponses JSON-RPC restent concises et structurées pour ne pas
//!    saturer la fenêtre de contexte de l'agent appelant.
//! 2. Toute structure d'état dérive `Serialize` + `Deserialize`.
//! 3. Seules dépendances autorisées : `gba-core` et `gba-cpu` (décodeur).
//!
//! # État d'avancement
//!
//! Squelette initial (Sprint 4 « Audio, Time-Travel & MCP »).
