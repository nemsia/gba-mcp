# GBA-MCP

Émulateur **Game Boy Advance** en Rust (`ARM7TDMI`, horloge maître 16,78 MHz, 240×160), conçu autour d'un moteur de **Time-Travel** (rembobinage déterministe) et d'un serveur **MCP** (Model Context Protocol).

> **État :** le cœur d'exécution (CPU, bus, CLI headless) est livré ; le moteur
> Time-Travel et le serveur MCP ne sont pour l'instant qu'un **squelette**
> (`crates/gba-mcp/`), à implémenter au **Sprint 4**. Idem pour le rendu
> (`gba-ppu`, `gba-app`) au Sprint 3 et l'audio (`gba-apu`) au Sprint 4.

Le projet est conçu pour un développement collaboratif piloté par une équipe d'agents IA : chaque agent dispose d'un périmètre de fichiers exclusif et d'un ensemble de garde-fous automatiques.

## Où en sommes-nous ?

| Sprint | Contenu | Statut |
| :--- | :--- | :--- |
| **1. Fondation & CPU** | Workspace, contrats `gba-core`, exécution ARM/Thumb, CLI headless | ✅ livré |
| **2. Bus, DMA & BIOS** | Carte mémoire, IRQ, DMA, Timers, HLE BIOS, suites de référence | ✅ livré (S2-11 ⬜) |
| **3. PPU & Affichage** | Rendu par scanline, fenêtre desktop | ⬜ à venir |
| **4. Audio, Time-Travel & MCP** | APU/FIFO, ring-buffer de *savestates*, serveur MCP | ⬜ à venir |

Détail et critères d'acceptation : [`docs/roadmap/sprints.md`](./docs/roadmap/sprints.md), backlog : [`docs/roadmap/backlog-sprint2.md`](./docs/roadmap/backlog-sprint2.md).

## Démarrage rapide

```bash
# Prérequis : Rust stable + clippy + rustfmt (voir rust-toolchain.toml)

# 1. Valider l'état du dépôt (commandes et décompte définis par gate.sh) — 0 exigé avant toute PR
./scripts/gate.sh

# 2. Récupérer les ROMs de test (licences vérifiées, jamais versionnées — ADR-003)
./scripts/fetch-roms.sh --yes
#    + placement MANUEL du BIOS officiel 16 Ko en `roms/gba_bios.bin`
#      (MD5 a860e8c0b6d573d191e4ec7db1b1e4f6 — requis par ref_mgba_suite)

# 3. Exécuter une ROM en headless (ADR-002)
cargo run -p gba-cli -- --rom roms/suite.gba --frames 60 --trace

# 4. Benchmarks criterion
cargo bench --workspace
```

## Structure du dépôt

| Chemin | Contenu | État |
| :--- | :--- | :--- |
| [`docs/`](./docs/) | **Source de vérité** : règles globales, architecture, fiches de rôles, workflow, roadmap. | ✅ |
| [`AGENTS.md`](./AGENTS.md) | Symlink vers `docs/AGENTS.md` : point d'entrée des règles pour tous les agents. | ✅ |
| [`.opencode/agents/`](./.opencode/agents/) | Agents OpenCode des 5 rôles (`@architect`, `@dev-core`, `@dev-media`, `@dev-mcp`, `@qa-reviewer`) : prompt système + périmètre appliqué par l'outil — `@architect`. | ✅ |
| [`.opencode/commands/`](./.opencode/commands/) | Commande **`/ticket <id>`** : orchestre les 5 étapes du pipeline (profile `build`, fusion humaine) — `@architect`. | ✅ |
| `opencode.json` | Config projet OpenCode (schéma `$schema`, aucune permission projet — l'orchestrateur n'appelle plus l'API) — `@architect`. | ✅ |
| `Cargo.toml` | Racine du workspace : lints, dépendances partagées, membres — `@architect`. | ✅ |
| `src/` | Crate racine `gba-emu` : conteneur de `tests/` et `benches/`, aucune logique d'émulation — `@qa-reviewer`, ADR-002. | ✅ |
| `clippy.toml`, `rust-toolchain.toml` | Verrouillage du toolchain et des lints (voir [`docs/workflow/quality-gates.md`](./docs/workflow/quality-gates.md)) — `@architect`. | ✅ |
| `crates/gba-core/` | Contrats partagés : traits `Bus`, `Machine`, `Scheduler`, `Savestate`, constantes GBATEK. | ✅ |
| `crates/gba-cpu/` | Cœur `ARM7TDMI` : décodage/exécution ARM & Thumb, pipeline, HLE BIOS, comptage des cycles. | ✅ Sprint 1-2 |
| `crates/gba-mem/` | Carte mémoire, miroirs, waitstates, *open bus*, IRQ, DMA, Timers. | ✅ Sprint 2 |
| `crates/gba-cli/` | Binaire headless (`--rom`/`--frames`/`--trace`) — ADR-002. | ✅ Sprint 1 |
| `crates/gba-ppu/` | Rendu par scanline, sprites, fenêtres, alpha blending. | ⬜ squelette (Sprint 3) |
| `crates/gba-apu/` | 4 canaux PSG + 2 FIFO Direct Sound. | ⬜ squelette (Sprint 4) |
| `crates/gba-mcp/` | Ring-buffer Time-Travel, désassembleur live, serveur MCP (JSON-RPC). | ⬜ squelette (Sprint 4) |
| `crates/gba-app/` | Application desktop (boucle, fenêtre, audio, vues de debug). | ⬜ squelette (Sprint 3) |
| `tests/`, `benches/` | Suites d'intégration et benchmarks `criterion` — `@qa-reviewer`. | ✅ |
| `roms/` | ROMs de test (ignorées par git, seules les sommes de contrôle sont versionnées — `roms/checksums.txt` → `@qa-reviewer`) — ADR-003. | ⚙ local |
| `scripts/` | `gate.sh` (contrôles pré-PR : source unique des commandes et du décompte), `check-perimeter.sh` et `check-branch-integrity.sh` (CI), `check-doc-drift.sh` (dérive doc ↔ code), `fetch-roms.sh` (ROMs) — `@architect`. | ✅ |
| `.github/workflows/ci.yml` | CI : `gate.sh` puis contrôle des périmètres de branches — `@architect`. | ✅ |

## Workflow en 5 étapes

Cadrage → spécification exécutable (tests TDD sur `main`) → implémentation sur branche `feat/*` → CI Gate → audit & fusion de la PR en *merge-commit*.

Aux étapes 3-4, l'orchestrateur `/ticket` crée le worktree puis lance le sous-agent `@dev-*` avec un **brief prescriptif** jusqu'à `gate.sh` = 0 ; les portes de merge restent humaines. La boucle `/goal` a été essayée puis **rejetée** (surcoût mesuré, voir [ADR-005](./docs/architecture/adr/005-goal-workflow.md)).

Détails : [`docs/workflow/git-workflow.md`](./docs/workflow/git-workflow.md) et [`docs/workflow/quality-gates.md`](./docs/workflow/quality-gates.md).

> **Point d'entrée :** la commande **`/ticket <id>`** (`.opencode/commands/ticket.md`)
> déroule ces 5 étapes en orchestrant les sous-agents — elle ouvre la PR,
> mais **ne fusionne jamais** (la merge reste humaine).
