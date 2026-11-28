# Backlog détaillé — Sprint 1 « Fondation & CPU »

Source : [`sprints.md`](./sprints.md). Objectif du Sprint 1 : *passage à 100 %
des suites de tests **armwrestler-gba** (instructions ARM et Thumb) en CLI
headless.*

Rappel du pipeline (`../workflow/git-workflow.md`) : **tests d'abord**
(`test/*`, `#[ignore = "WIP"]`), puis implémentation (`feat/*`), `scripts/gate.sh`
vert sur chaque PR, audit `@qa-reviewer`, *squash and merge* par le Chef de Projet.

## Tickets

| ID | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S1-01** | Contrat d'entrée `Machine` + ADR-001 | `@architect` | `arch/sprint1-cadrage` | `tests/machine_contract.rs` | — | ✅ Livré (en revue) |
| **S1-02** | Type concret `Cpu<B: Bus>` : registres bankés (`IRQ`/`FIQ`/`SVC`/`ABT`/`UND`), CPSR/SPSR, `reset` | `@dev-core` | `arch/cpu-contract` | `tests/cpu_registers.rs` | S1-01 | ✅ Livré (12 tests verts) |
| **S1-03** | Décodeur **ARM** pur : `decode_arm(u32) -> Instruction`, zéro effet de bord | `@dev-core` | `feat/cpu-decode` | `tests/cpu_decode_arm.rs` | S1-02 | ✅ Livré (27 tests verts) |
| **S1-04** | Décodeur **Thumb** pur : `decode_thumb(u16) -> Instruction` | `@dev-core` | `feat/cpu-decode` | `tests/cpu_decode_thumb.rs` | S1-03 | ✅ Livré (22 tests verts) |
| **S1-05** | Exécuteur ARM : ALU + Barrel Shifter, mémoire, branches, pipeline 3 étages (`PC + 8`) | `@dev-core` | `feat/cpu-exec-arm` | `tests/cpu_exec_arm.rs` | S1-03 | ✅ Livré (13 tests verts) |
| **S1-06** | Exécuteur Thumb (`PC + 4`), formats 1 à 19 | `@dev-core` | `feat/cpu-exec-thumb` | `tests/cpu_exec_thumb.rs` | S1-04, S1-05 | ✅ Livré (11 tests verts) |
| **S1-07** | Harnais headless `armwrestler-gba` : chargement ROM, exécution, compte-rendu des vecteurs + `scripts/fetch-roms.sh` (ADR-003) | `@qa-reviewer` | `test/cpu-armwrestler` | `tests/cpu_armwrestler.rs` | S1-02, S1-05 | ✅ Livré (harnais + fetch-roms.sh) |
| **S1-08** | Binaire CLI headless : `run --rom <fichier> --frames <n>` | `@dev-core` | `feat/cli-headless` | `tests/cli_headless.rs` | S1-05, S1-06 | ⬜ À faire (ADR-002) |
| **S1-09** | Validation continue : `gate.sh` vert + audit de chaque PR | `@qa-reviewer` | revues | — | tous | ⟳ Continu |

### Résidus connus (suites de référence, après S1-07)

| Suite | Verdict | Sujet | Ticket proposé |
| :--- | :--- | :--- | :--- |
| ARM (`arm.gba`) | ≥ 226 tests verts, puis dérive hors ROM (PC = 0x007A_05C0) | branche/cible invalide après `t225` | `feat/cpu-exec-arm-suite` : instruire la boucle pour localiser la cible fautive |
| Thumb (`thumb.gba`) | 212 | `t212` « Misaligned load half signed » (LDRSH non aligné) | rotation matérielle sur les chargements signés (suite de `read_halfword_unaligned`) |

Correctifs déjà apportés par les suites (6 bugs CPU) : groupe demi-mot gated sur
`I = 0`, quantité de décalage par registre lue en *valeur*, remplissage ASR
signé, suffixe BL non signé, `PC + 12` avec décalage par registre, rotation des
`LDRH` impairs.

## Chemin critique

```
S1-01 ─┬─> S1-02 ─┬─> S1-03 ─┬─> S1-05 ─┬─> S1-06 ─┬─> S1-08 (CLI)
       │          │          │          │          │
       │          └─> S1-04 ─┘          │          │
       │                               └──────────┤
       └──────────> S1-07 (harnais armwrestler) <─┘
```

- **S1-07 exige S1-02 et S1-05** : le harnais doit *construire*
  une machine. Le contrat (`Machine`) est déjà livré (S1-01).
- Les tests TDD des tickets S1-03 à S1-06 sont rédigés **et fusionnés sur
  `main` avant** l'ouverture de la branche `feat/*` correspondante (règle n°2
  de `docs/agents/README.md`), marqués `#[ignore = "WIP"]`.

## Critères d'acceptation du Sprint 1 (DoD)

1. `./scripts/gate.sh` vert sur `main`.
2. 100 % des vecteurs **armwrestler-gba** (ARM + Thumb) au vert en CLI headless.
3. Aucun `.unwrap()`, `.expect()` ni `panic!()` dans `crates/*` (vérifié par Clippy).
4. Toute structure d'état créée dérive `Serialize + Deserialize`.

## Questions ouvertes

1. **Emplacement du binaire CLI** (`S1-08`) — ✅ **tranché par
   [ADR-002](../architecture/adr/002-cli-headless.md)** : nouveau crate
   `crates/gba-cli/`, périmètre de `@dev-core`, sans dépendance d'interface.
   Le crate-racine `gba-emu` reste réservé aux tests/benches de `@qa-reviewer`
   et `gba-app` devient l'application desktop de `@dev-media` au Sprint 3.
2. **Acquisition des ROMs de référence** (`armwrestler-gba`, `gba-tests`, `TONC`) — ✅ **tranché par
   [ADR-003](../architecture/adr/003-roms-et-bus.md)** : `roms/` n'est jamais versionné,
   `scripts/fetch-roms.sh` + `roms/checksums.txt` (SHA-256) pour les suites redistribuables
   (`gba-tests` = **MIT**), téléchargement **manuel** pour `armwrestler-gba` (licence non
   explicite), suites de référence activées via `GBA_REF_ROMS=1` et absentes de la CI
   quotidienne.
3. **Bus mémoire** : le brief du Sprint 1 dit « en mémoire plate » — ✅ **tranché par
   [ADR-003](../architecture/adr/003-roms-et-bus.md)** : bus de test local
   `tests/common/flat_bus.rs` (+ copie mince dans `gba-cli`) jusqu'à la première livraison
   de `gba-mem` au Sprint 2, où le harnais bascule sur le bus réel.
