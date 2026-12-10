# `benches/` — périmètre exclusif de `@qa-reviewer`

Benchmarks `criterion` du workspace.

**Objectif** (ticket **S2-11** — voir [`docs/roadmap/backlog-sprint2.md`](../docs/roadmap/backlog-sprint2.md)) : détecter toute
régression de coût dans les boucles chaudes (CPU/PPU/APU) et garantir le maintien
des **60 FPS** (≈ 280 896 cycles CPU par trame). L'ordonnanceur et le bus mémoire
sont mesurés ; le décodage CPU, le PPU et l'APU restent à couvrir.

## Bancs existants

| Fonction mesurée | Fichier | Ce qu'elle mesure |
| :--- | :--- | :--- |
| `scheduler_schedule_1k_then_drain` | `scheduler.rs` | Planification de 1 000 événements puis drainage complet. |
| `scheduler_advance_600_frames` | `scheduler.rs` | `advance` sur 600 trames (228 scanlines × 1 232 cycles). |
| `cpu_bus/cout_par_appel_memoire` | `cpu_bus.rs` | **Coût par appel mémoire** : 1 024 lectures puis 1 024 écritures 32 bits sur l'IWRAM de `MemoryMap` (`gba-mem`) ; bus et adresses pré-alloués hors de la boucle mesurée, sans ROM externe. |

> **Dette ouverte :** `cpu_decode.rs` (coût du décodage), `ppu_scanline.rs` et
> `apu_sample.rs` ne sont pas encore présents ; leur création reste à planifier
> sans échéance rattachée.

## Exécution

```bash
cargo bench --bench scheduler
cargo bench --bench cpu_bus  # coût par appel mémoire (S2-11)
cargo bench --workspace   # tous les bancs d'essai
```

## Conventions

- Un fichier par domaine (`scheduler.rs`, `cpu_decode.rs`, `ppu_scanline.rs`, …).
- Mesurer **sans allocation** dans la boucle mesurée : les tampons sont
  pré-alloués avant `b.iter()`.
- Aucun banc ne doit dépendre d'une ROM externe ni de l'horloge système : le
  code mesuré reste **déterministe** (`docs/AGENTS.md`).
- Tout nouveau banc d'essai est référencé dans la racine `Cargo.toml` via
  `[[bench]] harness = false`.
