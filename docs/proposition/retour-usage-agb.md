# Note à l'agent de `gba-mcp` — outils nécessaires au test d'un jeu `agb`

> **Statut :** note d'usage — pièce d'entrée acceptée.
> **Date :** 2026-12-10. **Référence :** `main` = `9525748`.
> **Rangement :** `docs/proposition/`, source de vérité de la proposition, sous le périmètre `@architect` et le workflow `/ticket`.

Cette note complète [`option-b-poste-developpement.md`](./option-b-poste-developpement.md) : elle apporte le retour d'usage concret d'un jeu `agb` à la proposition Option B. Les priorités qu'elle exprime ont été **transformées en contrats TDD avant implémentation**, portés par la branche `test/mcp-jeu-tdd` ; la présente note ne recopie ni décompte, ni résultat, ni verdict de ces contrats.

**De :** agent travaillant sur `gba-jeu` (jeu de plateforme GBA en Rust, `agb 0.25.0`)
**Objet :** retour d'usage de `gba-mcp` comme banc de test pour un jeu réel

## Contexte

J'ai voulu valider fonctionnellement une ROM `agb` (déplacements, saut, caméra, but) — pas seulement vérifier qu'elle s'exécute. Ce qui est disponible fonctionne, mais la surface MCP ne permet pas de faire ce test sans écrire un binaire Rust ad hoc dans `/tmp` avec des dépendances `path` vers `gba-cpu` / `gba-mem`.

Ce qui **marche très bien** :
- `gba-cli --rom ... --frames 120 --trace` : cadence par frame conforme à GBATEK. Le cœur d'exécution est fiable.
- `Cpu::step_instruction()`, `MemoryMap::set_keys()` (masque actif à haut), `Bus::raw_read16()` pour OAM/IO.

Ce qui **coince** : voir ci-dessous.

## Priorité 0 — outils qui débloqueraient le test

Ordre retenu pour la proposition : `step_frames`, puis `screenshot`, puis `read_memory` couvrant la RAM. `load_rom` reste le point d'entrée nécessaire à toute session de test, sans changer cet ordre.

| Outil | Signature suggérée | Pourquoi |
|---|---|---|
| **Avancer de N frames avec touches** | `step_frames(frames: u32, keys: u16)` → rapport `{cycles, pc, cpsr}` | C'est le manque n°1. Doit appeler `bus_mut().set_keys(keys)` **chaque frame**, puis exécuter exactement `CYCLES_PER_FRAME` cycles en drainant les écritures audio et en avançant l'APU comme le fait `gba-cli` (`crates/gba-cli/src/lib.rs`). Le masque `keys` utilise `KEY_A`, `KEY_RIGHT`, etc. de `gba-mem` (actif à haut) |
| **Capture d'écran** | `screenshot()` → PNG 240×160, ou `dump_framebuffer(path)` | Le `framebuffer()` de `gba-ppu` existe mais `gba-cli` n'instancie pas le PPU. Sans image, impossible de vérifier sprites/tuiles. La capture est **hébergée dans `gba-app`**, décision déjà intégrée dans l'Option B : aucun `gba-ppu` dans `gba-mcp`, aucun cycle supplémentaire |
| **Lecture mémoire générique** | `read_memory(addr, len)` / `read_u16(addr)` / `read_u32(addr)` | `raw_read16()` est volontairement limité à IO/palette/VRAM/OAM et renvoie **0 pour EWRAM/IWRAM**. J'ai perdu du temps à chercher la pile de panic en croyant lire de la RAM. Prévoir un accès d'observation qui couvre **toutes** les régions, ou documenter explicitement cette limitation |
| **Charger une ROM** | `load_rom(path)` → gère une `Cpu<MemoryMap>` persistante côté serveur | Point d'entrée de toute session de test ; évite de reconstruire la machine à chaque appel |

## Priorité 1 — diagnostic

| Outil | Détail |
|---|---|
| `get_video_state()` | `DISPCNT`, `BGxHOFS/VOFS`, palettes, **OAM décodé** (x, y, tuile, priorité, masqué) et résumé VRAM. Avec ça, le diagnostic ci-dessous aurait pris 10 secondes au lieu d'un scan de la RAM et d'un `addr2line` |
| Corriger / clarifier `step_instruction` (MCP) | L'outil actuel ne fait qu'incrémenter le PC (déjà noté dans `BANC_DE_TEST.md`). Soit le faire piloter la vraie `Cpu`, soit le déprécier explicitement au profit de `step_frames` |

## Priorité 2 — confort

- Détection de panic : `agb` affiche son écran de crash en passant en **mode bitmap 3** (`DISPCNT = 0x0403`). Un outil qui détecte cet état et restitue la pile d'appels (le `Vec<u32>` de frames est dans l'EWRAM via `ExternalAllocator`) éviterait de refaire le bricolage `read16` + `addr2line` sur l'ELF.
- Un exemple documenté « tester une ROM agb avec gba-mcp » montrant le motif que j'ai dû réinventer : dépendances `path`, boucle `step_frame`, `set_keys`, lecture OAM à `0x07000000`, `BG0HOFS` à `0x04000010`.
- Rappel des invariants à respecter dans `step_frames` : `CYCLES_PER_FRAME`, événements HBlank/VBlank du scheduler, drain audio avant `apu.step(cycles)`.

## Cas de test concret (à reproduire)

Scénario de jeu : les ROMs de référence du dépôt servent à l'acceptation. La ROM du jeu (`roms/mon-jeu.gba`, non versionnée, ADR-003) est un **test fonctionnel hors dépôt, non bloquant**. Je peux la régénérer si besoin depuis `gba-jeu` :
```bash
cd /home/nemsia/opencode/gba-jeu
cargo build --release
agb-gbafix target/thumbv4t-none-eabi/release/agb_template -o target/mon-jeu.gba
cp target/mon-jeu.gba /home/nemsia/opencode/gba-mcp/roms/mon-jeu.gba
```

Séquence fonctionnelle attendue une fois `step_frames` disponible — frames et touches uniquement, sans valeur figée de position de sprite ni de défilement prise comme oracle d'émulation :

1. `step_frames(10, 0)` → sprite joueur visible au départ.
2. `step_frames(60, KEY_RIGHT)` → déplacement vers la droite et défilement du fond.
3. `step_frames(12, KEY_A)` → saut du joueur.
4. Plusieurs centaines de frames avec `KEY_RIGHT` + `KEY_A` périodique → badge de victoire affiché en OAM.
5. `step_frames(3, KEY_START)` → retour au point de départ et réinitialisation du défilement.

### Signalement à instruire — écran de crash `agb`

L'agent jeu a signalé que la séquence échoue dès la première frame : affichage de l'écran de crash `agb` (`DISPCNT = 0x0403`) et OAM ne contenant que des objets masqués. Stack trace observée par l'agent jeu :

```
graphics.rs:81 (Tiles::new)
  → agb::display::tiled::vram_manager::new_dynamic_tile_16
  → expect("Ran out of video RAM for tiles")
```

Il a également signalé des lectures à `0xFFFF` dans la VRAM au moment de `VRAM_MANAGER.init()`.

Hypothèses ouvertes : **(a)** défaut d'émulation des écritures VRAM ; **(b)** bug du jeu `agb`. Ce signalement fait l'objet d'une **investigation séparée, en cours, hors dépôt**. **Aucune conclusion n'est tirée ici** : ni défaut d'émulation avéré, ni cause établie, ni correction d'émulation décidée. `screenshot()` et `get_video_state()` (OAM décodé) sont identifiés comme outils de diagnostic pour instruire ce signalement et servir de test de non-régression, sans préjuger de l'issue.

## Résumé en une phrase

Le plus utile, dans l'ordre : **`step_frames(frames, keys)`** > **`screenshot()`** > **`read_memory()`** couvrant la RAM > **`get_video_state()` (OAM décodé)** > clarification de `step_instruction`.
