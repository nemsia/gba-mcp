# Backlog — Vague W10 (fenêtre IRQ `Halt`, timing SIO par la voie matérielle)

Règles de la vague (ADR-006) : tests d'abord (`test/*`, `#[ignore = "WIP"]`),
puis implémentation (`feat/*`) depuis `integ/w10`, `scripts/gate.sh` vert avant
chaque fusion dans la vague, verdict 14 suites avant/après le ticket de
cycles, audit `@qa-reviewer`, fusion finale de la PR en *merge-commit*. Les
deux portes humaines ne sont jamais franchies par un sous-agent.

## Admissibilité (§1 de la commande `/wave`)

- **Dépendances livrées** : `Event::SioComplete` + ADR-008 (W9), réveil IRQ
  à `+7` prouvé par T8, sonde SRAM ventilant la suite SIO (toujours
  `#[ignore]`), oracle `sio-timing.c`, sources mGBA locales (`sio.c`,
  `hle-bios.s`) et source libgba `InterruptDispatcher.s` (`IntrMain`,
  map du ROM : `0x03002d88`, 184 octets).
- **Trois tickets, un seul ticket de cycles** : dérivation/contrats QA
  (`tests/`), contrat de fenêtre IRQ (`gba-core`), implémentation matérielle
  sur deux branches (`gba-cpu` + `gba-mem`) comptée comme un seul ticket de
  cycles (motif F4/W7).
- **Périmètres disjoints** : `tests/` (`@qa-reviewer`), `crates/gba-core/`
  (`@architect`), `crates/gba-cpu/` + `crates/gba-mem/` (`@dev-core`, un
  ticket / deux branches). Aucun script/CI, aucun `Cargo.toml` racine.
- **Base au cadrage** : `origin/main = 747b593` (fin W9 + correctif release),
  arbre propre, ROMs épinglées vérifiées. Verdict de référence consigné dans
  le LEDGER généré — aucune valeur n'est recopiée ici.
- **Écarté** : l'offset plat rejeté en W9 (calage empirique), Multiply long
  (C/V non significatifs), `cpal` (dépendances système absentes).

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S9-02** | W10 | **Dérivation `Halt` → IRQ → retour** : table `1S+nI` committée de `irqBase` + `IntrMain` + épilogue, contrats de cycles et de lecture des timers | `@qa-reviewer` | `test/w10-contracts` | `tests/cpu_halt_irq.rs` (nouveau), `tests/mem_sio_timing.rs` (créneaux) | audit W9 | ⬜ **Contrats TDD en cours** |
| **S5-03** | W10 | **Contrat de fenêtre IRQ matérielle** : point d'entrée testable pour exécuter le chemin `Halt` comme le font déjà `IntrWait`/`VBlankIntrWait` | `@architect` | `arch/halt-window` → `test/w10-contracts` | aucun nouveau test (contrat neutre) | `gba-core::Bus`/`Machine`, ADR-004/009 | ⬜ **Contrat TDD en cours** |
| **S2-26** | W10 | **Implémentation SIO timing matérielle** : fenêtre IRQ `Halt` dans `gba-cpu`, latence de lecture `TMnCNT_L`/`TM1CNT_L` et timeouts Multi dans `gba-mem` | `@dev-core` | `feat/cpu-halt-window` + `feat/mem-sio-timers` depuis `integ/w10` | `tests/cpu_halt_irq.rs`, `tests/mem_sio_timing.rs` (révision QA) | S9-02, S5-03 | ⬜ **Contrats TDD en cours** |

## Surfaces d'API

### `tests/` (S9-02) — `@qa-reviewer`

- table de cycles **committée** dans le code de test : chaque instruction de
  `hle-bios.s::irqBase` (vecteur `0x18`) et de `libgba::InterruptDispatcher.s::IntrMain`
  (map : `0x03002d88`, 0xB8 octets) avec son coût GBATEK `1S+nI` en BIOS/IWRAM,
  la source étant archivée en commentaire (URL + numéros de ligne) ;
- contrat sur la fenêtre IRQ : `IF` levé à l'achèvement SIO, entrée BIOS au
  vecteur, exécution de `IntrMain`, acquittement `IF`, retour `subs pc,lr,#4` ;
- créneaux de lecture des timers `TM0CNT_L`/`TM1CNT_L` dérivés de GBATEK/mGBA,
  et contrat de timeout matériel pour les 4 scénarios Multi ;
- la sonde SRAM reste `#[ignore = "diagnostic SIO permanent"]`.

### `gba-core` (S5-03) — `@architect`

Contrat livré par `arch/halt-window` (`3ed9d66`), ADR-009. Module public
`gba_core::irq` : `IRQ_VECTOR_ADDR = 0x18`, `IRQ_HANDLER_POINTER_ADDR =
0x03007FFC`, `IRQ_FLAG_ADDR = 0x03007FF8`, enum sérialisable `IrqRegister`,
descripteur sérialisable `IrqWindow` (`GBATEK`, `new`, `preserves`, `Default`)
et `Bus::irq_window()` avec implémentation par défaut neutre. Aucun cycle
encodé : la table `1S+nI` est produite par QA dans les tests. Aucun changement
de comportement pour les bus existants.

### `gba-cpu` + `gba-mem` (S2-26) — `@dev-core`

- remplacer la réplication HLE de `Halt` (`simule_dispatch_irq`) par
  l'exécution réelle de la fenêtre IRQ (ASM BIOS + `IntrMain` de la ROM), en
  facturant exactement les cycles de la table QA — **aucun offset plat** ;
- `gba-mem` : dériver la latence de lecture des compteurs et le timeout
  matériel des modes Multi depuis GBATEK/mGBA ;
- aucun special-casing `suite.gba`/PC/`KEY_A`, aucune ancre de score (décision
  CP S2-17), aucun détournement de `take_access_cycles`.

## Critères d'acceptation de la vague W10

- Une seule PR de contrats (`test/w10-contracts`) fusionnée par l'humain avant
  tout code ; une seule PR d'intégration (`integ/w10`) fusionnée en
  merge-commit par l'humain.
- `gate.sh` = 0 rejoué par l'orchestrateur sur chaque branche de ticket avec
  `GBA_DIFF_BASE=integ/w10`, puis `check-perimeter.sh` = 0, puis verdict 14
  suites avant/après le ticket de cycles (S2-26).
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté par une branche
  d'implémentation, aucun ajustement empirique (décision CP S2-17).
- Verdict sans régression ; LEDGER régénéré une seule fois depuis les journaux
  réels ; `release_check.sh` = 8 OK / 0 FAIL / 0 N/A sur `main`.
- Worktrees et branches de ticket supprimés juste après leur fusion dans la
  vague.
