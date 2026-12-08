# Backlog — Vague W12 (chemin SIO Normal, épilogue de la fenêtre IRQ)

Règles de la vague (ADR-006) : tests d'abord (`test/*`, `#[ignore = "WIP"]`),
puis implémentation (`feat/*`) depuis `integ/w12`, `scripts/gate.sh` vert avant
chaque fusion dans la vague, verdict 14 suites avant/après le ticket de
cycles, audit `@qa-reviewer`, fusion finale de la PR en *merge-commit*. Les
deux portes humaines ne sont jamais franchies par un sous-agent.

## Admissibilité (§1 de la commande `/wave`)

- **Dépendances livrées** : table `1S+nI` committée de `irqBase` + `IntrMain`
  + `IntrRet` (`tests/cpu_halt_irq.rs`, immuable), contrat `IrqWindow` / ADR-009,
  lecture pure de `TMxCNT_L` + ADR-010 (W11), sonde SRAM permanente enrichie
  en ventilation par phase, oracle `sio-timing.c`, sources mGBA/libgba locales.
- **Preuve de départ (diagnostic, pas une constante)** : exécutée sur `main`
  depuis `/tmp/opencode/w11-sonde-sram.log`, la sonde classe les 4 scénarios
  Multi `SKIPPED` (timeout matériel) et les 4 scénarios Normal en
  « Got X vs Y », **tous avec le même écart brut**. La phase « lecture compteur »
  montre `TM1CNT_L` à sa recharge et `TM0CNT_H` désarmé : le chemin revient
  bien, il mesure trop peu de cycles. Cet écart est une observation de
  diagnostic ; il n'est autorisé à devenir une valeur d'implémentation que
  s'il est dérivé instruction par instruction de la table committée.
- **Hypothèse de travail (à prouver ou infirmer par la trace)** : la table
  committée porte une étape `IntrRet` (`InterruptDispatcher.s` L96-L110)
  dont le coût dérivé est `C_EPILOGUE`. Un retour de la fenêtre IRQ qui ne
  facture pas cette étape produit un déficit uniforme, indépendant de la
  vitesse SIO — ce qui correspond à la forme de l'écart observé. Aucune
  assertion ne doit être écrite pour « rattraper » l'écart brut : la trace
  doit d'abord identifier l'étape manquante.
- **Trois tickets, un seul ticket de cycles** : la dérivation QA est dans
  `tests/`, la mise à jour documentaire des commentaires d'audit W11 est dans
  `docs/`, l'éventuelle correction du chemin IRQ est dans `gba-cpu`.
- **Périmètres disjoints** : `tests/` (`@qa-reviewer`), `docs/`
  (`@architect`), `crates/gba-cpu/` (`@dev-core`). Aucun `gba-mem`, aucun
  `gba-core`, aucun script/CI, aucun `Cargo.toml` racine.
- **Base au cadrage** : `origin/main = a4a1ba4` (fin W11), arbre propre, ROMs
  épinglées vérifiées. Verdict de référence consigné dans le LEDGER généré —
  aucune valeur n'est recopiée ici.
- **Écarté** : l'offset plat rejeté en W9, le décalage de valeur retiré en W10,
  la lecture pure livrée en W11 (score inchangé), `cpal`, Multiply long,
  Misc edge cases et Timer count-up (hors périmètre W12).
- **Règle d'arrêt** : si la trace infirme l'hypothèse `IntrRet`, on s'arrête
  et on escalade avant d'écrire du code ; si la même hypothèse échoue trois
  fois de suite, pas de quatrième contournement (retours S2-17 et W10).

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S9-04** | W12 | **Dérivation du déficit SIO Normal** : tracer instruction par instruction la fenêtre IRQ du chemin `Halt`/SIO, identifier l'étape manquante, contrats RED sur sa présence et son coût dérivé de la table committée | `@qa-reviewer` | `test/w12-contracts` | `tests/w12_sio_normal.rs` (nouveau) | audit W11, sonde SRAM | ⬜ **Contrats TDD à écrire** |
| **S5-05** | W12 | **Commentaires d'audit W11** : tracer la bascule de référence de dénominateur entre W10 et la PR A, aligner la prose sur le helper partagé `cycles_lecture_compteur` | `@architect` | `arch/w11-audit-comments` → `test/w12-contracts` | aucun nouveau test (contrat neutre) | audit W11 (F6, F7) | ⬜ **Documentation à écrire** |
| **S2-28** | W12 | **Facturation de l'étape manquante** : faire exécuter et facturer l'étape dérivée dans le chemin de retour de la fenêtre IRQ, sans offset plat ni valeur d'oracle | `@dev-core` | `feat/cpu-irq-epilogue` depuis `integ/w12` | `tests/w12_sio_normal.rs` | S9-04, S5-05 | ⬜ **En attente des contrats** |

## Surfaces d'API

### `tests/` (S9-04) — `@qa-reviewer`

- nouveau fichier `tests/w12_sio_normal.rs` : contrats annotés
  `#[ignore = "WIP"]`, dérivés de la table `1S+nI` immuable et des sources
  archivées (`hle-bios.s::irqBase`, `InterruptDispatcher.s::IntrMain` /
  `IntrRet`, `sio-timing.c`) ;
- la trace doit nommer l'étape présente ou absente dans la fenêtre IRQ réelle
  du chemin `Halt`/SIO (achèvement, entrée BIOS, `IntrMain`, handler,
  `IntrRet`, retour Thumb) et vérifier que le total facturé correspond à la
  somme dérivée — jamais une valeur lue dans la colonne `expected` de
  l'oracle ;
- si l'écart observé ne correspond à aucune étape de la table, **ne pas écrire
  de contrat d'ajustement** : rapporter l'infirmation de l'hypothèse et
  s'arrêter avant le code ;
- aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP,
  table `1S+nI` immuable, sonde SRAM conservée sous son motif permanent.

### `docs/` (S5-05) — `@architect`

- dans `docs/roadmap/backlog-vague-w11.md`, consigner la provenance des deux
  références de verdict (`7002` avant la PR A, `6998` après : 4 scénarios
  Multi `SKIPPED` par timeout matériel, effet de harnais) pour éviter toute
  lecture en gain ou perte ;
- aligner la prose qui dit « échantillonnée via le contrat
  `timer_read_elapsed_cycles` » sur l'implémentation réelle : la surcharge de
  trait est définie, `io_read8` appelle le helper partagé
  `cycles_lecture_compteur`, même dérivation, aucune double facturation ;
- aucun changement de code, aucun `gba-core`, aucun compteur recopié depuis
  un journal dans un libellé de gate.

### `gba-cpu` (S2-28) — `@dev-core`

- si et seulement si la trace QA confirme l'étape manquante : faire exécuter
  et facturer cette étape dans `execution_imbriquee` / le chemin `Halt`, en
  respectant la table committée instruction par instruction ;
- aucun offset plat, aucune constante issue de l'oracle, aucun
  special-casing `suite.gba`/PC/`KEY_A`, aucun détournement de
  `take_access_cycles`, table `1S+nI` immuable ;
- si la correction demandait `gba-mem`, arrêt et arbitrage avant tout code.

## Critères d'acceptation de la vague W12

- Une seule PR de contrats (`test/w12-contracts`) fusionnée par l'humain avant
  tout code ; une seule PR d'intégration (`integ/w12`) fusionnée en
  merge-commit par l'humain.
- `gate.sh` = 0 rejoué par l'orchestrateur sur chaque branche de ticket avec
  `GBA_DIFF_BASE=integ/w12`, puis `check-perimeter.sh` = 0, puis verdict 14
  suites avant/après le ticket de cycles (S2-28).
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté par une branche
  d'implémentation, aucun ajustement empirique (décision CP S2-17).
- Verdict sans régression ; LEDGER régénéré une seule fois depuis les journaux
  réels ; `release_check.sh` sans `FAIL` sur `main`.
- Worktrees et branches de ticket supprimés juste après leur fusion dans la
  vague.
