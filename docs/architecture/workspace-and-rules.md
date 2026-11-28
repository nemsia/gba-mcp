# Architecture du Cargo Workspace et règles techniques

## 1. Découpage en crates (1 Agent = 1 Périmètre)

| Crate | Agent responsable | Périmètre technique strict |
| :--- | :--- | :--- |
| **`gba-core`** | `@architect` | Traits fondamentaux (`Bus`, `Scheduler`, `Savestate`), registres, constantes d'adressage, types d'interruptions. **Zéro logique métier.** |
| **`gba-cpu`** | `@dev-core` | Cœur `ARM7TDMI` : décodeur/exécuteur ARM 32-bit & Thumb 16-bit, *Barrel Shifter*, registres bankés (`IRQ`, `FIQ`, `SVC`, `ABT`, `UND`), pipeline à 3 étages. |
| **`gba-mem`** | `@dev-core` | Carte mémoire (BIOS, IWRAM, EWRAM, GamePak ROM/SRAM/Flash), *waitstates*, contrôleur d'interruptions (`IE`/`IF`/`IME`), 4 canaux DMA et 4 Timers. |
| **`gba-ppu`** | `@dev-media` | Rendu par *scanline* (240×160), Modes 0 à 2 (tuiles + affine/rotation-zoom), Modes 3 à 5 (bitmap), 128 sprites (OAM), fenêtres et *alpha blending*. |
| **`gba-apu`** | `@dev-media` | 4 canaux legacy PSG (DMG) + 2 canaux *Direct Sound* FIFO A/B pilotés par les Timers 0/1 et le DMA. |
| **`gba-mcp`** | `@dev-mcp` | *Ring-buffer* de snapshots compressés (Time-Travel), désassembleur live ARM/Thumb et serveur **MCP** (JSON-RPC) pour piloter et inspecter la console. |
| **`gba-cli`** | `@dev-core` | Binaire **headless** : parsing d'arguments (`--rom`, `--frames`, `--trace`), construction de la machine via `gba_core::Machine`, exécution et rapports CI. Aucune interface graphique (ADR-002). |
| **`gba-app`** | `@dev-media` | Boucle principale, fenêtre desktop (`eframe`/`egui` ou `winit` + `pixels`), sortie audio (`cpal`), vues de debug (tuiles VRAM, palette, timeline). |

---

## 2. Les 3 invariants d'architecture verrouillés avant le Sprint 1

1. **Ordonnanceur d'événements (*Cycle Scheduler*) centralisé :**
   Sur GBA, le CPU, le PPU, les Timers et le DMA avancent à des rythmes liés à l'horloge maître (16,78 MHz). Les références croisées via `Arc<Mutex<...>>` sont interdites. Le bus mémoire (`gba-mem`) porte le `Scheduler` et déclenche les événements (`HBlank`, `VBlank`, débordement de Timer, transfert DMA) au cycle exact.

2. **Séparation stricte Décodage / Exécution dans `gba-cpu` :**
   Le décodage d'un opcode ARM ou Thumb est une fonction pure retournant une structure `Instruction` sans accès mémoire ni effet de bord. Cela permet à `@qa-reviewer` de tester des milliers d'opcodes en isolation totale et à `gba-mcp` de réutiliser directement ce décodeur comme désassembleur live.

3. **Contrainte `Serialize + Deserialize` dès le jour 1 :**
   Le mode *Time-Travel* repose sur la capture complète de l'état de la console dans un tampon circulaire toutes les *N* frames. Chaque structure matérielle doit implémenter `#[derive(Serialize, Deserialize)]` dès sa création (aucun pointeur brut ni closure dans les structures d'état).

---

## 3. Spécification fonctionnelle du serveur `gba-mcp`

Le crate `gba-mcp` expose l'émulateur comme un environnement interactif et observable via JSON-RPC :

- **Inspection d'état :**
  - `get_cpu_state()` : registres généraux `R0..R15`, `CPSR`, `SPSR` et mode processeur courant.
  - `read_memory(addr, len)` : lecture bornée sur le bus mémoire.
  - `disassemble_at(addr, count)` : désassemblage live ARM/Thumb via le décodeur de `gba-cpu`.
- **Introspection graphique :**
  - `dump_vram_tiles()` : extraction des tuiles et palettes actives.
  - `inspect_oam_sprites()` : lecture des attributs des 128 sprites (coordonnées, tuile, priorité, transformations affines).
- **Contrôle temporel (Time-Travel) :**
  - `step_instruction(count)` : exécution pas à pas.
  - `step_frame(count)` : avance rapide de *N* frames complètes.
  - `rewind_frames(count)` : restauration déterministe depuis le *Ring-Buffer* de snapshots.
  - `save_snapshot(slot)` / `load_snapshot(slot)` : gestion explicite de points de sauvegarde.
- **Contrôleur virtuel :**
  - `set_keypad_state(buttons, duration_frames)` : maintien d'une combinaison de touches (`A`, `B`, `Start`, `Select`, `L`, `R`, `Up`, `Down`, `Left`, `Right`) sur *N* frames.
