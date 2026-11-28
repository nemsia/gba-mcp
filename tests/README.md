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
| `cpu_registers.rs` | Fichier de registres ARM7TDMI : banques de modes, CPSR/SPSR (S1-02). |
| `cpu_decode_arm.rs` | Vecteurs de décodage **ARM 32-bit** (S1-03). |
| `cpu_decode_thumb.rs` | Vecteurs de décodage **Thumb 16-bit** (S1-04). |
| `cpu_exec_arm.rs` | Exécuteur ARM : drapeaux, pipeline `PC + 8`, mémoire, branches (S1-05). |
| `cpu_exec_thumb.rs` | Exécuteur Thumb : formats 1 à 19, pipeline `PC + 4` (S1-06). |
| `cpu_ref_roms.rs` | Harnais des suites de référence (S1-07, `#[ignore = "roms"]`, verdict r12/r7). |
| `cli_headless.rs` | Contrat de la CLI headless (S1-08) : codes 0/1/2, rapport, trace registres. |
| `mem_map.rs` | Carte mémoire `gba-mem` (S2-02) : régions, miroirs, bus 8 bits SRAM, BIOS lecture seule. |
| `mem_events.rs` | Branchement du `Scheduler` (S2-03) : HBlank/VBlank/fin de trame au cycle exact. |
| `mem_dispstat.rs` | `DISPSTAT`/`VCOUNT` réels (S2-08). |
| `common/mod.rs` | Bus à mémoire plate des tests (ADR-003) : BIOS/EWRAM/IWRAM/I-O/ROM. |
| `cpu-<sujet>.rs` | Validation des instructions ARM/Thumb (`armwrestler-gba`). |
| `mem-<sujet>.rs` | DMA, Timers, interruptions, miroirs mémoire (`gba-tests`). |
| `ppu-<sujet>.rs` | Modes de rendu, sprites, fenêtres, blending (demos TONC). |
| `mcp-<sujet>.rs` | Outils MCP, snapshots et rembobinage. |

## État du Sprint 1 (branche `test/core-fondation`)

| Test | Statut |
| :--- | :--- |
| `smoke.rs`, `gbatek_constants.rs`, `contract_bus.rs`, `savestate_contract.rs`, `machine_contract.rs`, `cpu_registers.rs` | ✅ verts : ils verrouillent les **contrats** livrés par `@architect`. |
| `cpu_decode_arm.rs`, `cpu_decode_thumb.rs` | ✅ **verts** (S1-03 / S1-04 livrés par `feat/cpu-decode`) : 25 vecteurs GBATEK vérifiés contre Capstone. |
| `cpu_exec_arm.rs` | ✅ **verts** (S1-05 livré par `feat/cpu-exec-arm`) : 13 tests d'exécution ARM. |
| `cpu_exec_thumb.rs` | ✅ **verts** (S1-06 livré par `feat/cpu-exec-thumb`) : 11 tests d'exécution Thumb. |
| `cli_headless.rs` | ✅ **verts** (S1-08 livré par `feat/cli-headless`) : 6 tests de la CLI. |
| `cpu_ref_roms.rs` | ✅ **2 SUITES À 100 %** : `arm.gba` (verdict r12 = 0) et `thumb.gba` (verdict r7 = 0) passent intégralement ; armwrestler reste manuel (licence). |

### Blocage Sprint 1 — harnais `armwrestler-gba`

La *Definition of Done* du Sprint 1 exige l'exécution headless de la suite
`armwrestler-gba`. Le contrat d'entrée unique est livré (**ADR-001**, trait
`gba_core::Machine`) et le type concret `gba_cpu::Cpu<B: Bus>` sait s'instancier
sur un bus à mémoire plate. Il manque l'**exécution** : `step_instruction()`
(pipeline à 3 étages + exécuteur, tickets S1-05 / S1-06) et l'implémentation de
`Machine` pour `Cpu`.

**Action attendue :** `@dev-core` livre `step_instruction` sur
`feat/cpu-exec-arm` ; `@qa-reviewer` ouvre alors `test/cpu-armwrestler` avec les
tests annotés `#[ignore = "WIP"]` que `@dev-core` fera passer.


## Harnais de ROMs

Les ROMs de test communautaires se téléchargent dans `roms/` (ignoré par git).
Le harnais d'exécution headless doit être déterministe et ne jamais
déalouer en boucle : échec explicite avec le PC et le registre fautif.
