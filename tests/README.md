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
| `gbatek_constants.rs` | Constantes matérielles GBATEK (horloge, résolution, cadence trame). |
| `contract_bus.rs` | Contrat `Bus` de `gba-core`, consommé en générique statique. |
| `savestate_contract.rs` | Contrainte « Sérialisation universelle » et aller-retours d'état. |
| `cpu-<sujet>.rs` | Validation des instructions ARM/Thumb (`armwrestler-gba`). |
| `mem-<sujet>.rs` | DMA, Timers, interruptions, miroirs mémoire (`gba-tests`). |
| `ppu-<sujet>.rs` | Modes de rendu, sprites, fenêtres, blending (demos TONC). |
| `mcp-<sujet>.rs` | Outils MCP, snapshots et rembobinage. |

## État du Sprint 1 (branche `test/core-fondation`)

| Test | Statut |
| :--- | :--- |
| `smoke.rs`, `gbatek_constants.rs`, `contract_bus.rs`, `savestate_contract.rs` | ✅ verts : ils verrouillent les **contrats** livrés par `@architect`. |
| `cpu-armwrestler.rs` (suite de référence complète) | ⛔ **Bloqué** : voir ci-dessous. |

### Blocage Sprint 1 — harnais `armwrestler-gba`

La *Definition of Done* du Sprint 1 exige l'exécution headless de la suite
`armwrestler-gba`. Le harnais doit piloter le CPU via un point d'entrée unique
(`fn run_frame(&mut self)`, chargement ROM, état initial) : **ce contrat n'existe
pas encore** dans `gba-core` et ne peut pas être référencé depuis `tests/` sans
casser la compilation (règle « ils doivent compiler contre `gba-core` »).

**Action attendue :** `@architect` livre le trait/type d'entrée machine dans
`crates/gba-core/` sur une branche `arch/*` (Sprint 1, cadrage). Dès sa fusion,
`@qa-reviewer` ouvre `test/cpu-armwrestler` avec les tests annotés
`#[ignore = "WIP"]`, que `@dev-core` fera passer sur `feat/cpu-*`.


## Harnais de ROMs

Les ROMs de test communautaires se téléchargent dans `roms/` (ignoré par git).
Le harnais d'exécution headless doit être déterministe et ne jamais
déalouer en boucle : échec explicite avec le PC et le registre fautif.
