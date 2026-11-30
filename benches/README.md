# `benches/` — périmètre exclusif de `@qa-reviewer`

Benchmarks `criterion` du workspace.

**Objectif** (ticket **S2-11**, `⬜ À faire` — voir [`docs/roadmap/backlog-sprint2.md`](../docs/roadmap/backlog-sprint2.md)) : détecter toute
régression de coût dans les boucles chaudes (CPU/PPU/APU) et garantir le maintien
des **60 FPS** (≈ 280 896 cycles CPU par trame). Cet objectif n'est **pas encore
couvert** : seul l'ordonnanceur est mesuré aujourd'hui.

## Bancs existants

| Fonction mesurée | Fichier | Ce qu'elle mesure |
| :--- | :--- | :--- |
| `scheduler_schedule_1k_then_drain` | `scheduler.rs` | Planification de 1 000 événements puis drainage complet. |
| `scheduler_advance_600_frames` | `scheduler.rs` | `advance` sur 600 trames (228 scanlines × 1 232 cycles). |

> **À venir** (S2-11 puis Sprints 3-4) : `cpu_decode.rs` (coût du décodage),
> `cpu_bus.rs` (coût d'un appel mémoire), `ppu_scanline.rs`, `apu_sample.rs`.

## Exécution

```bash
cargo bench --bench scheduler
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
