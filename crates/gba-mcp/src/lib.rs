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
//! Amorce d'API non fonctionnelle pour la vague W1 : `RingBuffer` expose sa
//! signature publique, mais aucune règle métier n'est encore implémentée. Les
//! contrats TDD `tests/mcp_ring_buffer.rs` doivent rester rouges tant que la
//! fonctionnalité n'est pas livrée sur `feat/mcp-ring-buffer`.

/// Tampon circulaire de *savestates* sérialisés (amorce d'API, vague W1).
///
/// Toutes les méthodes sont intentionnellement des stubs : aucun état n'est
/// conservé et `rewind` rend toujours `None`.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RingBuffer<T> {
    capacity: usize,
    states: Vec<T>,
}

impl<T> RingBuffer<T> {
    /// Crée un tampon de la capacité demandée, sans aucun état enregistré.
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            states: Vec::new(),
        }
    }

    /// Enregistre un état (stub : rien n'est conservé).
    pub fn push(&mut self, _state: T) {}

    /// Rembobine de `frames` frames (stub : rend toujours `None`).
    pub fn rewind(&mut self, _frames: usize) -> Option<&T> {
        None
    }

    /// Nombre d'états conservés (stub : toujours `0`).
    pub fn len(&self) -> usize {
        0
    }

    /// Vrai si aucun état n'est conservé (stub : toujours `true`).
    pub fn is_empty(&self) -> bool {
        true
    }
}
