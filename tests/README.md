# `tests/` — périmètre exclusif de `@qa-reviewer`

## Règles

1. **TDD piloté par spécifications GBATEK** : les tests sont écrits et fusionnés
   sur `main` *avant* l'ouverture de la branche `feat/*` correspondante.
2. Tant que l'implémentation n'existe pas, un test est annoté
   `#[ignore = "WIP"]` : il doit compiler et documenter le comportement attendu.
3. Aucune branche `feat/*` ni `fix/*` ne peut modifier ce dossier (contrôle CI :
   `scripts/check-perimeter.sh`).

## Conventions de nommage

| Fichier | Objet |
| :--- | :--- |
| `smoke.rs` | Invariants de base du workspace (compilation, constantes, sérialisation). |
| `cpu-<sujet>.rs` | Validation des instructions ARM/Thumb (`armwrestler-gba`). |
| `mem-<sujet>.rs` | DMA, Timers, interruptions, miroirs mémoire (`gba-tests`). |
| `ppu-<sujet>.rs` | Modes de rendu, sprites, fenêtres, blending (demos TONC). |
| `mcp-<sujet>.rs` | Outils MCP, snapshots et rembobinage. |

## Harnais de ROMs

Les ROMs de test communautaires se téléchargent dans `roms/` (ignoré par git).
Le harnais d'exécution headless doit être déterministe et ne jamais
déalouer en boucle : échec explicite avec le PC et le registre fautif.
