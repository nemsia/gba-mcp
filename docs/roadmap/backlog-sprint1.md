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
| **S1-02** | Type concret `Cpu<B: Bus>` : registres bankés (`IRQ`/`FIQ`/`SVC`/`ABT`/`UND`), CPSR/SPSR, `reset` | `@dev-core` | `feat/cpu-core-regs` | `tests/cpu_registers.rs` | S1-01 | ⬜ À faire |
| **S1-03** | Décodeur **ARM** pur : `decode_arm(u32) -> Instruction`, zéro effet de bord | `@dev-core` | `feat/cpu-decode-arm` | `tests/cpu_decode_arm.rs` | S1-02 | ⬜ À faire |
| **S1-04** | Décodeur **Thumb** pur : `decode_thumb(u16) -> Instruction` | `@dev-core` | `feat/cpu-decode-thumb` | `tests/cpu_decode_thumb.rs` | S1-03 | ⬜ À faire |
| **S1-05** | Exécuteur ARM : ALU + Barrel Shifter, mémoire, branches, pipeline 3 étages (`PC + 8`) | `@dev-core` | `feat/cpu-exec-arm` | `tests/cpu_exec_arm.rs` | S1-03 | ⬜ À faire |
| **S1-06** | Exécuteur Thumb (`PC + 4`), formats 1 à 19 | `@dev-core` | `feat/cpu-exec-thumb` | `tests/cpu_exec_thumb.rs` | S1-04, S1-05 | ⬜ À faire |
| **S1-07** | Harnais headless `armwrestler-gba` : chargement ROM, exécution, compte-rendu des vecteurs | `@qa-reviewer` | `test/cpu-armwrestler` | `tests/cpu_armwrestler.rs` | S1-02 | ⛔ Bloqué |
| **S1-08** | Binaire CLI headless : `run --rom <fichier> --frames <n>` | à cadrer | `feat/cli-headless` | `tests/cli_headless.rs` | S1-05, S1-06 | ❓ Question ouverte n°1 |
| **S1-09** | Validation continue : `gate.sh` vert + audit de chaque PR | `@qa-reviewer` | revues | — | tous | ⟳ Continu |

## Chemin critique

```
S1-01 ─┬─> S1-02 ─┬─> S1-03 ─┬─> S1-05 ─┬─> S1-06 ─┬─> S1-08 (CLI)
       │          │          │          │          │
       │          └─> S1-04 ─┘          │          │
       │                               └──────────┤
       └──────────> S1-07 (harnais armwrestler) <─┘
```

- **S1-07 ne peut être écrit qu'après S1-02** : le harnais doit *construire*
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

1. **Emplacement du binaire CLI** (`S1-08`) — trois options à trancher par
   `@architect` (ADR-002) :
   - `crates/gba-cli/` : nouveau crate dédié, propre mais ajoute un membre au
     workspace ;
   - `crates/gba-app/` : déjà le crate « exécutable », mais tire `eframe`/`cpal`
     dans les garde-fous du Sprint 1 ;
   - binaire du crate racine `gba-emu` : rapide, mais le crate racine est le
     périmètre de `@qa-reviewer` (tests/benches), pas celui des bins.
2. **Acquisition des ROMs de référence** (`armwrestler-gba`, `gba-tests`, `TONC`) :
   `roms/` est ignoré par git. Qui livre le script de téléchargement/vérification
   des checksums, et sous quelle licence ?
3. **Bus mémoire** : le brief du Sprint 1 dit « en mémoire plate ». Le harnais
   doit-il utiliser un bus de test local dans `tests/` (proposé : oui, `gba-mem`
   est livré au Sprint 2) ou attendre un premier jet de `gba-mem` ?
