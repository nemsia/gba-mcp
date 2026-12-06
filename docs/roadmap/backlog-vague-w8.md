# Backlog — Vague W8 (boucle audio hôte, timing SIO, hygiène QA)

Règles de la vague (ADR-006) : tests d'abord (`test/*`, `#[ignore = "WIP"]`),
puis implémentation (`feat/*`) depuis `integ/w8`, `scripts/gate.sh` vert avant
chaque fusion dans la vague, verdict 14 suites avant/après le ticket de
cycles, audit `@qa-reviewer`, fusion finale de la PR en *merge-commit*. Les
deux portes humaines ne sont jamais franchies par un sous-agent.

## Admissibilité (§1 de la commande `/wave`)

- **Dépendances livrées** : pont audio `gba-core::audio` / ADR-007 (W7),
  `Apu::write16` et cadence des timers (W4/W7), bus I/O et timers (S2-10),
  lecture des registres SIO (S2-22, W6), boucle headless `gba-cli` (S1-08).
- **Trois tickets, un seul ticket de cycles** : S4-09 n'ajoute aucun cycle au
  harnais (CLI hors verdict) ; S2-24 est le seul ticket dont le verdict doit
  progresser ; S3-08 est purement documentaire (`tests/`).
- **Périmètres disjoints** : `crates/gba-cli/` (`@dev-core`),
  `crates/gba-mem/` (`@dev-core`), `tests/` (`@qa-reviewer`) ; aucun
  croisement, aucun `crates/gba-core/`, aucun script/CI.
- **Base au cadrage** : `origin/main = 4e6e506` (fin W7), arbre propre, ROMs
  épinglées vérifiées. Verdict de référence consigné dans le LEDGER généré —
  aucune valeur n'est recopiée ici.
- **Écartés** : Multiply long (C/V non significatifs d'après GBATEK/mGBA),
  Misc edge cases (deux périmètres `gba-mem` + `gba-ppu` et contrat
  `@architect` requis), sortie audio `cpal` (`alsa-sys` sans `pkg-config` /
  libasound-dev ici).

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S4-09** | W8 | **Point d'appel hôte du drain audio** : intégrer `Apu` dans la boucle headless `gba-cli`, drainer les miroirs avant `Apu::step(cycles)` | `@dev-core` | `test/cli-audio-loop` → `feat/cli-audio-loop` | `tests/cli_audio_loop.rs` (nouveau, QA) | ADR-007, W7 | ✅ **Livré** (contrats #115, verdict inchangé ; table et provenance dans le LEDGER généré) |
| **S2-24** | W8 | **Timing SIO** : achèvement de transfert et IRQ `SIO` pour Normal8/Normal32 (horloge interne/externe), timeouts Multi, plus reformulation du commentaire de routage SIO | `@dev-core` | `test/mem-sio-timing` → `feat/mem-sio-timing` | `tests/mem_sio_timing.rs` (nouveau, QA) | lectures SIO (S2-22), timers (S2-10) | ⚠️ **Livraison partielle** (contrats 5/5 verts, câblage et réveil IRQ livrés ; cible de verdict non atteinte, 2 itérations sans gain, dette W9 — table et provenance dans le LEDGER généré) |
| **S3-08** | W8 | **Hygiène documentaire QA** : en-têtes de `tests/apu_bus_wiring.rs` et `tests/cpu_carry.rs` à jour (contrats réarmés) | `@qa-reviewer` | `test/qa-headers` → intégré directement dans `integ/w8` par l'orchestrateur | aucun test nouveau | audit W7 | ✅ **Livré** (PR A #115, aucun changement de comportement) |

## Surfaces d'API

### `gba-cli` (S4-09) — `@dev-core`

- `run` possède une boucle déterministe `Cpu` + `MemoryMap` + `Apu` :
  pour chaque trame (ou instruction), `bus.drain_audio_writes(&mut apu)` est
  appelé **avant** `apu.step(cycles)` ; l'ordre FIFO et l'unicité de livraison
  sont conservés ;
- `Apu::sample()` peut être observé sans ouvrir de périphérique audio ;
  la sortie de la CLI et les codes de retour restent compatibles ;
- aucune horloge système, aucun aléa, aucun changement du modèle de cycles.

### `gba-mem` (S2-24) — `@dev-core`

- À l'écriture `SIOCNT` avec bit 7 (Start) en mode Normal8/Normal32, une
  échéance est armée sur le `Scheduler` d'après mGBA
  `GBASIOTransferCycles` (`src/gba/sio.c` L351) :
  `8/32 × 16_777_216 / ((interne ? 2048 : 256) × 1024)` cycles, où
  `InternalSc` est le bit 1 de `SIOCNT` (`include/mgba/internal/gba/sio.h`) ;
- à l'échéance, l'IRQ `SIO` est levée (bit du registre `IF`) ; les modes
  Multi sans liaison physique n'achèvent pas de transfert — le harnais
  `sio-timing.c` attend un timeout et ces colonnes sont ignorées par
  l'oracle ;
- **aucun terme constant calé sur la suite** : le surcoût mesuré par
  `sio-timing.c` (~121 cycles) vient de la séquence d'instructions du
  harnais (écriture des timers et `swi IntrWait`) et doit émerger du modèle
  de cycles existant, pas d'une constante ajoutée au transfert ;
- reformuler le commentaire de `sio_write_half` : masques/mode dérivés de
  mGBA, valeurs de lecture et routage validés par l'oracle `sio-read.c`.

### `tests/` (S3-08) — `@qa-reviewer`

Deux doc-comments d'en-tête seulement ; aucune assertion, aucun test, aucun
`#[ignore]` modifié.

## Contrats attendus (écrits par `@qa-reviewer` avant tout code)

1. **S4-09** — la boucle CLI draine les miroirs avant `Apu::step`, une seule
   fois par écriture ; non-régression des codes de retour/format de sortie et
   des traces ; aucun `Instant`/`rand`.
2. **S2-24** — vecteurs dérivés de `sio-timing.c` et de la formule
   `GBASIOTransferCycles` (avec numéros de ligne), IRQ levée à l'échéance
   exacte, absence de transfert en Multi sans liaison, non-régression
   `mem_sio_read`, `mem_io_read`, timers ; aucun calage, ancre ni
   special-casing `suite.gba`/PC/`KEY_A`.
3. **S3-08** — en-têtes exacts, aucun changement de comportement.

## Critères d'acceptation de la vague W8

- Une seule PR de contrats (`test/w8-contracts`) fusionnée par l'humain avant
  tout code ; une seule PR d'intégration (`integ/w8`) fusionnée en
  merge-commit par l'humain.
- `gate.sh` = 0 rejoué par l'orchestrateur sur chaque branche de ticket avec
  `GBA_DIFF_BASE=integ/w8`, puis `check-perimeter.sh` = 0, puis verdict 14
  suites avant/après le ticket de cycles (S2-24).
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté par une
  branche d'implémentation, aucun ajustement empirique (décision CP S2-17).
- Verdict sans régression ; LEDGER régénéré une seule fois depuis les journaux
  réels.
- Worktrees et branches de ticket supprimés juste après leur fusion dans la
  vague.

## Audit final

`@qa-reviewer` : **APPROVE WITH COMMENTS** — livraison partielle exacte,
aucune assertion affaiblie, aucun calage ni ancre de score, LEDGER régénéré
depuis les journaux réels (`--check` = 0), verdict strictement inchangé et PC
final stable. Les trois findings (échéance IRQ partagée, T8 hors protocole,
en-tête CLI) alimentent la dette W9 ci-dessous.

## Dette W9 — cible SIO timing non atteinte

Le câblage SIO et le réveil IRQ sont livrés et couverts par 5 contrats verts,
mais deux itérations successives n'ont pas fait progresser la suite SIO timing
(verdict strictement inchangé, aucune régression). La cible reste ouverte en
W9 avec les éléments suivants, sans calage ni ajustement de score :

- **Contrat `@architect`** : remplacer le jeton local
  `Event::TimerOverflow(u8::MAX)` (`crates/gba-mem/src/map.rs`) par une
  variante dédiée `Event::SioComplete` dans `gba-core`, pour que l'achèvement
  de transfert soit un événement matériel de première classe.
- **Diagnostic** : le harnais `sio-timing.c` utilise `swi 0x20000` (`Halt`,
  pas `IntrWait`). Déterminer pourquoi les cases échouent encore (timeout ou
  cycles erronés) via une sonde sur le journal SRAM, puis dériver la latence
  de lecture des timers `TM0CNT_L`/`TM1CNT_L` et le chemin de réveil depuis
  GBATEK/mGBA — jamais depuis les colonnes `0x279`/`0xB9`/`0x879`/`0x179`.
- **Hygiène** : les en-têtes de `tests/mem_sio_timing.rs` **et**
  `tests/cli_audio_loop.rs` mentionnent encore les `#[ignore]` historiques ;
  correction documentaire `@qa-reviewer`.
- **Finding audit [MOYEN]** : dans `sio_acheve_transfert`, l'appel
  `consume_irq_deadline(at + IRQ_DELAY_HARDWARE)` immédiatement après
  `set_interrupt_flag_at(at)` avance le réveil de 7 cycles et consomme une
  échéance partagée sans filtrer sa source (une levée Timer/HBlank tombant
  dans l'intervalle pourrait être consommée à la place). Le retirer, laisser
  l'échéance `at + 7` sonner naturellement comme pour les autres levées, puis
  réécrire le contrat T8 en conséquence (voir ci-dessous). Aucune suite ne
  régresse aujourd'hui : le risque est latent, pas un score à corriger.
- **Finding audit [MOYEN]** : le test T8 a été ajouté par la branche
  d'implémentation (hors protocole « QA d'abord ») et cite à tort `IntrWait`
  alors que `sio-timing.c` L79 exécute `swi 0x20000` = `Halt` (SWI 0x02).
  `@qa-reviewer` réécrit T8 en W9 sur `test/*` avant toute implémentation :
  citation `Halt`, dispatch/réveil attendu à `at + 7`, aucune assertion
  préexistante affaiblie.
- **Finding audit [INFO]** : dérive temporelle de +17 à +51 cycles sur les
  pulsations de navigation et le compteur d'instructions, PC final inchangé :
  effet observable du câblage SIO, ni une régression ni une preuve que la
  suite 11 progresse.
- Arrêt après deux itérations infructueuses conformément à la règle des
  3 tentatives : pas de troisième contournement dans cette vague.
