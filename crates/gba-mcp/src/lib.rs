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
//! `RingBuffer` est opérationnel (vague W1) : historique borné par une
//! capacité, rembobinage non destructif et aller-retour `serde`. Le
//! désassembleur et le serveur MCP restent à livrer dans les tickets suivants.

use std::collections::VecDeque;

/// Tampon circulaire de *savestates* sérialisés (vague W1).
///
/// Les états sont conservés du plus ancien au plus récent ; l'ajout d'un état
/// à capacité atteinte écarte l'état le plus ancien. Une capacité de zéro ne
/// conserve aucun état (aucune division n'est effectuée).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RingBuffer<T> {
    capacity: usize,
    states: VecDeque<T>,
}

impl<T> RingBuffer<T> {
    /// Crée un tampon de la capacité demandée, sans aucun état enregistré.
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            states: VecDeque::new(),
        }
    }

    /// Enregistre l'état le plus récent en écartant, si nécessaire, le plus
    /// ancien. Une capacité de zéro est un tampon inerte.
    pub fn push(&mut self, state: T) {
        if self.capacity == 0 {
            return;
        }
        if self.states.len() >= self.capacity {
            self.states.pop_front();
        }
        self.states.push_back(state);
    }

    /// Rembobine de `frames` frames sans modifier l'historique.
    ///
    /// Rend l'état daté de `frames` frames avant le plus récent (`rewind(1)`
    /// rend l'état immédiatement précédent), ou `None` si l'historique est
    /// trop court. Un rembobinage infructueux ne consomme aucun état.
    pub fn rewind(&mut self, frames: usize) -> Option<&T> {
        let recul = frames.checked_add(1)?;
        let index = self.states.len().checked_sub(recul)?;
        self.states.get(index)
    }

    /// Nombre d'états actuellement conservés.
    pub fn len(&self) -> usize {
        self.states.len()
    }

    /// Vrai si aucun état n'est conservé.
    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }
}
