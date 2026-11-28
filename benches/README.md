# `benches/` — périmètre exclusif de `@qa-reviewer`

Benchmarks `criterion` du workspace. Ils veillent au maintien des **60 FPS**
(≈ 280 896 cycles CPU par trame) et à l'absence de régression dans les boucles
chaudes (PPU/APU).

## Exécution

```bash
cargo bench --bench scheduler
cargo bench --workspace   # tous les bancs d'essai
```

## Conventions

- Un fichier par domaine (`scheduler.rs`, `cpu_decode.rs`, `ppu_scanline.rs`, …).
- Mesurer **sans allocation** dans la boucle mesurée : les tampons sont
  pré-alloués avant `b.iter()`.
- Tout nouveau banc d'essai est référencé dans la racine `Cargo.toml` via
  `[[bench]] harness = false`.
