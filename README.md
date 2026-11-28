# GBA-MCP

Émulateur **Game Boy Advance** en Rust (`ARM7TDMI`, horloge maître 16,78 MHz, 240×160) doté d'un moteur de **Time-Travel** (rembobinage déterministe) et d'un serveur **MCP** (Model Context Protocol) intégré.

Le projet est conçu pour un développement collaboratif piloté par une équipe d'agents IA : chaque agent dispose d'un périmètre de fichiers exclusif et d'un ensemble de garde-fous automatiques.

## Démarrage rapide

```bash
# Prérequis : Rust stable + clippy + rustfmt (voir rust-toolchain.toml)
./scripts/gate.sh   # fmt, clippy, check, tests — doit renvoyer 0 avant toute PR
```

## Structure du dépôt

| Chemin | Contenu |
| :--- | :--- |
| [`docs/`](./docs/) | **Source de vérité** : règles globales, architecture, fiches de rôles, workflow, roadmap. |
| `Cargo.toml` | Racine du workspace (lints, dépendances partagées) — `@architect`. |
| `crates/gba-core/` | Contrats partagés : traits `Bus`, `Scheduler`, `Savestate`, constantes GBATEK. |
| `crates/gba-cpu/` | Cœur `ARM7TDMI` : décodage/exécution ARM & Thumb, pipeline. |
| `crates/gba-mem/` | Carte mémoire, waitstates, IRQ, DMA, Timers. |
| `crates/gba-ppu/` | Rendu par scanline, sprites, fenêtres, alpha blending. |
| `crates/gba-apu/` | 4 canaux PSG + 2 FIFO Direct Sound. |
| `crates/gba-mcp/` | Ring-buffer Time-Travel, désassembleur live, serveur MCP (JSON-RPC). |
| `crates/gba-cli/` | Binaire headless (armwrestler en CI, `--rom`/`--frames`) — ADR-002. |
| `crates/gba-app/` | Application desktop (boucle, fenêtre, audio, vues de debug). |
| `tests/`, `benches/` | Suites d'intégration et benchmarks `criterion` — `@qa-reviewer`. |
| `scripts/gate.sh` | Validation pré-PR obligatoire (4 contrôles). |

## Workflow en 5 étapes

Cadrage → spécification exécutable (tests TDD sur `main`) → implémentation sur branche `feat/*` → CI Gate → audit & *squash and merge*.

Détails : [`docs/workflow/git-workflow.md`](./docs/workflow/git-workflow.md) et [`docs/workflow/quality-gates.md`](./docs/workflow/quality-gates.md).

## Roadmap

4 sprints : Fondation & CPU → Bus/DMA/BIOS → PPU & Affichage → Audio, Time-Travel & MCP.
Voir [`docs/roadmap/sprints.md`](./docs/roadmap/sprints.md).
