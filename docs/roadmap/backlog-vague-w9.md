# Backlog — Vague W9 (événement SIO, achèvement matériel, hygiène QA)

Règles de la vague (ADR-006) : tests d'abord (`test/*`, `#[ignore = "WIP"]`),
puis implémentation (`feat/*`) depuis `integ/w9`, `scripts/gate.sh` vert avant
chaque fusion dans la vague, verdict 14 suites avant/après le ticket de
cycles, audit `@qa-reviewer`, fusion finale de la PR en *merge-commit*. Les
deux portes humaines ne sont jamais franchies par un sous-agent.

## Admissibilité (§1 de la commande `/wave`)

- **Dépendances livrées** : câblage SIO Normal8/32 et réveil IRQ de W8
  (contrats 5/5 verts), contrat `gba-core::audio` / ADR-007 (W7), oracle
  `sio-timing.c`, sources mGBA `sio.c`/`io.c`/`sio.h` locales.
- **Trois tickets, un seul ticket de cycles** : le contrat `@architect`
  n'ajoute qu'une variante d'événement sans comportement ; la correction
  `gba-mem` est le seul ticket dont le verdict doit progresser ; l'hygiène QA
  est documentaire et diagnostique.
- **Périmètres disjoints** : `crates/gba-core/` (`@architect`),
  `crates/gba-mem/` (`@dev-core`), `tests/` (`@qa-reviewer`) ; aucun
  croisement, aucun script/CI.
- **Base au cadrage** : `origin/main = af38fe7` (fin W8), arbre propre, ROMs
  épinglées vérifiées. Verdict de référence consigné dans le LEDGER généré —
  aucune valeur n'est recopiée ici.
- **Écarté** : `cpal` (toujours bloqué : `pkg-config`/libasound-dev absents),
  Misc edge cases (deux périmètres + contrat `@architect` supplémentaire),
  Multiply long (C/V non significatifs d'après GBATEK/mGBA).
- **Règle des 3 tentatives** : W8 s'est arrêté après deux itérations sans gain
  SIO timing. W9 repart d'un contrat matériel de première classe, sans
  troisième contournement du même correctif.

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S5-02** | W9 | **Événement `Event::SioComplete`** dans `gba-core` + ADR-008 (remplace le sentinel `TimerOverflow(u8::MAX)`) | `@architect` | `arch/sio-event` → `test/w9-contracts` | aucun nouveau test (contrat neutre) | `Scheduler` (S2-01) | ✅ **Livré** (PR A #117 ; table et provenance dans le LEDGER généré) |
| **S2-25** | W9 | **Achèvement SIO matériel** : consommer `SioComplete`, laisser l'échéance IRQ sonner à `+7`, dériver la latence de lecture `TMnCNT_L`/`TM1CNT_L` | `@dev-core` | `test/mem-sio-final` → `feat/mem-sio-final` | `tests/mem_sio_timing.rs` (révision QA) | S2-24 (W8), S5-02 | ⚠️ **Livraison partielle** : événement et réveil `+7` livrés, T8 vert ; surcoût BIOS retiré après double audit (calage empirique), cible verdict non atteinte — dette W10 ; table et provenance dans le LEDGER généré |
| **S9-01** | W9 | **Hygiène et sonde QA** : réécrire T8 (`Halt` 0x02, dispatch à `+7`), rafraîchir les en-têtes `cli_audio_loop.rs`/`mem_sio_timing.rs`, ajouter une sonde SRAM sur la suite SIO | `@qa-reviewer` | `test/w9-contracts` | `tests/mem_sio_timing.rs`, `tests/cli_audio_loop.rs` | audit W8 | ✅ **Livré** (PR A #117 ; sonde conservée `#[ignore]`, aucun changement de comportement) |

## Surfaces d'API

### `gba-core` (S5-02) — `@architect`

Contrat livré par `arch/sio-event` (`ebc5a9c`), ADR-008. Variante
`Event::SioComplete` en dernière position de `gba_core::scheduler::Event`
(dérive déjà `Serialize`/`Deserialize`) : signal d'achèvement sans donnée,
à programmer après `GBASIOTransferCycles` (mGBA `sio.c` L351-366) ; l'IRQ
`SIO` est levée à l'échéance matérielle `+7` de `GBATestIRQ`/mGBA
`_triggerIRQ`. Aucun changement de comportement des bus existants ; les
trois `match Event` de `gba-mem` ont un bras `_` (à préciser par le ticket
S2-25 pour la consommation). Ajout en fin d'énumérateur pour préserver les
index de sérialisation existants.

### `gba-mem` (S2-25) — `@dev-core`

- supprimer `SIO_ACHEMENT_TIMER = u8::MAX` et le bras `Event::TimerOverflow`
  correspondant dans `advance_time` ; consommer `Event::SioComplete` comme
  tout événement matériel de première classe ;
- retirer `consume_irq_deadline(at + IRQ_DELAY_HARDWARE)` de
  `sio_acheve_transfert` : poser `IF` à `at` puis laisser l'échéance `+7`
  sonner naturellement (mGBA `GBATestIRQ` / `_triggerIRQ`), sans consommer
  l'échéance d'une autre source ;
- dériver la latence de lecture des compteurs `TM0CNT_L`/`TM1CNT_L` et le
  chemin de réveil `Halt` (SWI 0x02, **pas** `IntrWait`) depuis GBATEK/mGBA ;
  le surcoût du harnais doit émerger du modèle de cycles, sans constante
  calée sur les colonnes de l'oracle ;
- aucun special-casing `suite.gba`/PC/`KEY_A`, aucune ancre de score.

### `tests/` (S9-01) — `@qa-reviewer`

- réécrire le contrat T8 `revelation_sio_due_a_lecheance_du_transfert` :
  citer `Halt` et attendre le dispatch/réveil à `at + 7`, pas à l'instant
  d'achèvement ; RED prouvé avant implémentation ;
- rafraîchir les en-têtes de `tests/cli_audio_loop.rs` et
  `tests/mem_sio_timing.rs` (contrats réarmés) ;
- ajouter une sonde `#[ignore = "WIP"]` lisant le journal SRAM du harnais
  pour ventiler les échecs SIO timing (timeout vs cycles erronés) ; la sonde
  n'est **pas** réarmée par le ticket d'implémentation (outil de diagnostic,
  pas contrat de livraison).

## Critères d'acceptation de la vague W9

- Une seule PR de contrats (`test/w9-contracts`) fusionnée par l'humain avant
  tout code ; une seule PR d'intégration (`integ/w9`) fusionnée en
  merge-commit par l'humain.
- `gate.sh` = 0 rejoué par l'orchestrateur sur chaque branche de ticket avec
  `GBA_DIFF_BASE=integ/w9`, puis `check-perimeter.sh` = 0, puis verdict 14
  suites avant/après le ticket de cycles (S2-25).
- Aucune assertion existante modifiée hors réécriture QA approuvée de T8,
  aucun `#[ignore]` ajouté par une branche d'implémentation, aucun ajustement
  empirique (décision CP S2-17).
- Verdict sans régression ; LEDGER régénéré une seule fois depuis les journaux
  réels.
- Worktrees et branches de ticket supprimés juste après leur fusion dans la
  vague.

## Audit du surcoût BIOS — décision d'intégrité

Une première version du ticket ajoutait deux constantes de cycles
(`79` et `24`, soit exactement le déficit uniforme entre les 4 scénarios
Normal et les colonnes `expected` de `sio-timing.c`), facturées lors d'un
acquittement `IF` pendant le HLE `Halt`. Le verdict passait alors à un état
meilleur, mais **deux audits indépendants** (`@architect` et `@qa-reviewer`)
ont conclu à un **calage empirique** interdit par la décision CP S2-17 :
aucune dérivation instruction par instruction versionnée, chronologie des
mesures incompatible avec le récit, détournement de
`Bus::take_access_cycles` (waitstates → coût de dispatch CPU) et risque latent
sur toute levée d'IRQ. Les deux constantes et leur bloc de facturation ont
été retirés par un sous-agent neuf avant intégration. Le gain de verdict
n'est donc **pas** consigné comme progrès matériel : il aurait enregistré un
calage.

## Dette W10 — cible SIO timing toujours ouverte

- Exécuter réellement la fenêtre IRQ du chemin `Halt` dans `gba-cpu` (comme
  le font déjà `IntrWait`/`VBlankIntrWait`, SWI 0x04/0x05), avec décompte
  `1S+nI` committé instruction par instruction, y compris `IntrMain` réel
  (absent du dépôt) ; aucun offset plat, aucune constante issue de l'oracle.
- Dériver ensuite la latence de lecture de `TM0CNT_L`/`TM1CNT_L` depuis
  GBATEK/mGBA, sans special-casing `suite.gba`/PC/`KEY_A`.
- Rejouer la sonde SRAM (toujours `#[ignore]`) et le verdict 14 suites
  avant/après, puis régénérer le LEDGER une seule fois.
- Les 4 scénarios Multi restent en échec faute de modélisation du timeout
  matériel : à traiter dans le même contrat, sans calage.
