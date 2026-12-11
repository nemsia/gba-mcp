# GBA-MCP

Émulateur **Game Boy Advance** en Rust (`ARM7TDMI`, horloge maître 16,78 MHz, 240×160), conçu autour d'un moteur de **Time-Travel** (rembobinage déterministe) et d'un serveur **MCP** (Model Context Protocol).

> **État :** le cœur d'exécution (CPU, bus, CLI headless), le rendu PPU,
> l'APU, le moteur Time-Travel, le serveur MCP et l'application desktop sont
> **livrés**. Les vagues W1–W21 sont closes ; voir la
> [synthèse finale du programme](./docs/roadmap/synthese-programme.md).
> Les dettes conservées et l'état de la release sont précisés
> [plus bas](#état-de-la-release).

Le projet est conçu pour un développement collaboratif piloté par une équipe d'agents IA : chaque agent dispose d'un périmètre de fichiers exclusif et d'un ensemble de garde-fous automatiques.

## Où en sommes-nous ?

| Sprint | Contenu | Statut |
| :--- | :--- | :--- |
| **1. Fondation & CPU** | Workspace, contrats `gba-core`, exécution ARM/Thumb, CLI headless | ✅ livré |
| **2. Bus, DMA & BIOS** | Carte mémoire, IRQ, DMA, Timers, HLE BIOS, suites de référence | ✅ livré |
| **3. PPU & Affichage** | Rendu par scanline, fenêtre desktop | ✅ livré |
| **4. Audio, Time-Travel & MCP** | APU/FIFO, ring-buffer de *savestates*, serveur MCP | ✅ livré |
| **Vagues W5–W21** | Finition matérielle, observation, mesure et clôture du programme | ✅ livré — dettes conservées (SIO Normal en NO-GO, cause HLE qualifiée, arbitrage en attente) |

Détail et critères d'acceptation : [`docs/roadmap/sprints.md`](./docs/roadmap/sprints.md), backlog : [`docs/roadmap/backlog-sprint2.md`](./docs/roadmap/backlog-sprint2.md), synthèse finale et suites W30/W31 : [`docs/roadmap/synthese-programme.md`](./docs/roadmap/synthese-programme.md), cadrage SIO : [`ADR-019`](./docs/architecture/adr/019-reouverture-sio-normal.md), dernière vague clôturée : [`docs/roadmap/backlog-vague-w21.md`](./docs/roadmap/backlog-vague-w21.md).

## Démarrage rapide

```bash
# Prérequis : Rust stable + clippy + rustfmt (voir rust-toolchain.toml)
# Prérequis système : pkg-config + en-têtes/bibliothèque de développement ALSA
#   (libasound2-dev sur Debian/Ubuntu) : gate.sh compile cpal (feature audio
#   active par défaut depuis G1).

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

> `./scripts/gate.sh` ne lance pas la suite de référence : l'orchestrateur la
> rejoue séparément avec `GBA_REF_ROMS=1` et la consigne dans la section LEDGER
> générée dans `tests/README.md`. Avant la porte humaine, la release est
> consignée par `./scripts/release_check.sh`, sans résultat ni compteur recopié
> ici.

## Structure du dépôt

| Chemin | Contenu | État |
| :--- | :--- | :--- |
| [`docs/`](./docs/) | **Source de vérité** : règles globales, architecture, fiches de rôles, workflow, roadmap. | ✅ |
| [`AGENTS.md`](./AGENTS.md) | Symlink vers `docs/AGENTS.md` : point d'entrée des règles pour tous les agents. | ✅ |
| [`.opencode/agents/`](./.opencode/agents/) | Agents OpenCode des 5 rôles (`@architect`, `@dev-core`, `@dev-media`, `@dev-mcp`, `@qa-reviewer`) : prompt système + périmètre appliqué par l'outil — `@architect`. | ✅ |
| [`.opencode/commands/`](./.opencode/commands/) | Commande **`/ticket <id>`** : orchestre les 5 étapes du pipeline (profile `build`, fusion humaine) — `@architect`. | ✅ |
| `opencode.json` | Config projet OpenCode (schéma `$schema`, **cinq règles de permissions shell** en `opencode.json:5-11` : `git push`, `gh pr create`, `gh pr comment` autorisés ; push vers `main` et `--delete` refusés — l'orchestrateur n'appelle plus l'API) — `@architect`. | ✅ |
| `Cargo.toml` | Racine du workspace : lints, dépendances partagées, membres — `@architect`. | ✅ |
| `src/` | Crate racine `gba-emu` : conteneur de `tests/` et `benches/`, aucune logique d'émulation — `@qa-reviewer`, ADR-002. | ✅ |
| `clippy.toml`, `rust-toolchain.toml` | Verrouillage du toolchain et des lints (voir [`docs/workflow/quality-gates.md`](./docs/workflow/quality-gates.md)) — `@architect`. | ✅ |
| `crates/gba-core/` | Contrats partagés : traits `Bus`, `Machine`, `Scheduler`, `Savestate`, constantes GBATEK. | ✅ |
| `crates/gba-cpu/` | Cœur `ARM7TDMI` : décodage/exécution ARM & Thumb, pipeline, HLE BIOS, comptage des cycles. | ✅ Sprint 1-2 |
| `crates/gba-mem/` | Carte mémoire, miroirs, waitstates, *open bus*, IRQ, DMA, Timers. | ✅ Sprint 2 |
| `crates/gba-cli/` | Binaire headless (`--rom`/`--frames`/`--trace`) — ADR-002. | ✅ Sprint 1 |
| `crates/gba-ppu/` | Rendu par scanline, sprites, fenêtres, alpha blending. | ✅ livré |
| `crates/gba-apu/` | 4 canaux PSG + 2 FIFO Direct Sound. | ✅ livré |
| `crates/gba-mcp/` | Ring-buffer Time-Travel, désassembleur live, serveur MCP (JSON-RPC). | ✅ livré |
| `crates/gba-app/` | Application desktop (boucle, fenêtre, sortie audio hôte sous feature `audio` activée par défaut sous G1 — `cpal` restant optionnel au sens Cargo — avec repli strict sur `RecepteurApuSilencieux` si la sonde échoue et chemin headless conservé avec `--no-default-features`, vues de debug). | ✅ livré |
| `tests/`, `benches/` | Suites d'intégration et benchmarks `criterion` — `@qa-reviewer`. | ✅ |
| `roms/` | ROMs de test (ignorées par git, seules les sommes de contrôle sont versionnées — `roms/checksums.txt` → `@qa-reviewer`) — ADR-003. | ⚙ local |
| `scripts/` | `gate.sh` (contrôles pré-PR : source unique des commandes et du décompte), `check-perimeter.sh` et `check-branch-integrity.sh` (CI), `check-doc-drift.sh` (dérive doc ↔ code), `fetch-roms.sh` (ROMs) — `@architect`. | ✅ |
| `.github/workflows/ci.yml` | CI : job Quality gates (provisionnement ALSA avant l'unique appel à `gate.sh`, garde-fous, contrôle des périmètres de branches, dérive doc ↔ code) ; jobs `audio-build` (audio optionnel) et `bench-build` (benchmarks) non bloquants — `@architect`. | ✅ |

## Workflow en 5 étapes

Cadrage → spécification exécutable (tests TDD sur `main`) → implémentation sur branche `feat/*` → CI Gate → audit & fusion de la PR en *merge-commit*.

Aux étapes 3-4, l'orchestrateur `/ticket` crée le worktree puis lance le sous-agent `@dev-*` avec un **brief prescriptif** jusqu'à `gate.sh` = 0 ; les portes de merge restent humaines. La boucle `/goal` a été essayée puis **rejetée** (surcoût mesuré, voir [ADR-005](./docs/architecture/adr/005-goal-workflow.md)).

Les vagues W1–W21 ont suivi le même mode : une PR de contrats TDD puis une PR d'intégration, fusionnées en *merge-commit* par l'humain. Le NO-GO HLE reste maintenu : la cause est qualifiée au sens de l'ADR-017, mais l'arbitrage est en attente, sans ticket de cycles ni levée de porte. Synthèse et suites W30/W31 : [`docs/roadmap/synthese-programme.md`](./docs/roadmap/synthese-programme.md).

Détails : [`docs/workflow/git-workflow.md`](./docs/workflow/git-workflow.md) et [`docs/workflow/quality-gates.md`](./docs/workflow/quality-gates.md).

> **Point d'entrée :** la commande **`/ticket <id>`** (`.opencode/commands/ticket.md`)
> déroule ces 5 étapes en orchestrant les sous-agents — elle ouvre la PR,
> mais **ne fusionne jamais** (la merge reste humaine).

## État de la release

La gate de release est dans son état nominal : `scripts/release_check.sh` consolide les preuves avant la porte humaine, mais la release **n'est pas déclarée prête**. Les sondes WIP maintenues par construction sont documentées par l'[arbitrage humain daté du 2026-12-09](./docs/workflow/quality-gates.md) (§4.1) ; un contrôle vert, même répété, ne vaut pas autorisation de fusion.

Les dettes restent conservées : chemin SIO Normal en NO-GO pour sa clôture
(divergence du `subs pc,lr,#4` disparue après PR #191, première divergence
déplacée vers l'épilogue BIOS agrégé non appariable en HLE, écart final `r6`
non attribué), cause HLE qualifiée au sens de l'ADR-017 avec arbitrage en
attente (deux réserves de provenance, aucun ticket de cycles ni levée de
porte), sortie audio `cpal` activée par défaut sous G1 via la feature `audio`,
avec repli silencieux conservé sur `RecepteurApuSilencieux` si la sonde échoue.
La mesure VBlank sur `roms/sky.gba` est conforme, avec deux écarts résiduels
documentés et aucun correctif proposé.

Pour l'issue #193, les contrats multi-BG P0 (#197) et `tap_keys` /
`read_bg_tile` (#196) sont fusionnés, leur implémentation est lancée mais non
livrée ; l'alias de capture (#195) est livré et le cadrage `load_rom` (#194) est
livré au statut **Proposé**. Aucun contrat fusionné ne vaut livraison d'implémentation.

Aucune valeur de verdict, de score, de PC ni d'ancre n'est recopiée ici : la
section LEDGER générée dans `tests/README.md` reste l'artefact canonique. Détails
des suites : [`docs/roadmap/synthese-programme.md`](./docs/roadmap/synthese-programme.md).
