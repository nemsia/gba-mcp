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
| `machine_contract.rs` | Contrat d'entrée `Machine` (ADR-001) piloté en générique statique. |
| `cpu-<sujet>.rs` | Validation des instructions ARM/Thumb (`armwrestler-gba`). |
| `mem-<sujet>.rs` | DMA, Timers, interruptions, miroirs mémoire (`gba-tests`). |
| `ppu-<sujet>.rs` | Modes de rendu, sprites, fenêtres, blending (demos TONC). |
| `mcp-<sujet>.rs` | Outils MCP, snapshots et rembobinage. |

## État du Sprint 1 (branche `test/core-fondation`)

| Test | Statut |
| :--- | :--- |
| `smoke.rs`, `gbatek_constants.rs`, `contract_bus.rs`, `savestate_contract.rs`, `machine_contract.rs` | ✅ verts : ils verrouillent les **contrats** livrés par `@architect`. |
| `cpu-armwrestler.rs` (suite de référence complète) | ⛔ **Bloqué** : voir ci-dessous. |

### Blocage Sprint 1 — harnais `armwrestler-gba`

La *Definition of Done* du Sprint 1 exige l'exécution headless de la suite
`armwrestler-gba`. Le contrat d'entrée unique est désormais livré
(**ADR-001**, trait `gba_core::Machine`) : le harnais sait *quoi* appeler
(`load_rom`, `step_instruction`, `run_frame`) mais ne peut pas encore *construire*
une machine.

**Action attendue (ticket S1-02 du backlog) :** `@dev-core` livre le type
concret `gba_cpu::Cpu<B: Bus>` sur `feat/cpu-decode-arm`, capable de s'instancier
sur un bus à mémoire plate. Dès sa fusion, `@qa-reviewer` ouvre
`test/cpu-armwrestler` avec les tests annotés `#[ignore = "WIP"]`, que
`@dev-core` fera passer sur ses branches suivantes.


## Harnais de ROMs

Les ROMs de test communautaires se téléchargent dans `roms/` (ignoré par git).
Le harnais d'exécution headless doit être déterministe et ne jamais
déalouer en boucle : échec explicite avec le PC et le registre fautif.
