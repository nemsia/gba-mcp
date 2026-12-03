# Backlog — Vague W2 (prefetch `S = 1` & benchmarks mémoire)

Règles de la vague (ADR-006) : tests d'abord (`test/*`, `#[ignore = "WIP"]`),
puis implémentation (`feat/*`) depuis `integ/w2`, `scripts/gate.sh` vert avant
chaque fusion dans la vague, verdict 14 suites par ticket, audit
`@qa-reviewer`, fusion finale de la PR en *merge-commit*. Les deux portes
humaines (validation des contrats, fusion de la vague) ne sont jamais
franchies par un sous-agent.

## Admissibilité (§1 de la commande `/wave`)

- **Dépendances** : S2-15 (buffer de prefetch) et S2-16b (granularité IRQ) sont
  livrés ; S2-02 (carte mémoire) est livré. Aucune dépendance ouverte, aucune
  dépendance intra-vague à sens unique non résolue.
- **Un seul ticket de cycles** : S2-15b modifie le modèle de cycles de
  `gba-mem` ; S2-11 n'ajoute que des bancs `criterion` dans `benches/`.
- **Périmètres disjoints** : `@dev-core` pour `crates/gba-mem/`,
  `@qa-reviewer` pour `benches/`. Aucun des deux ne touche à
  `crates/gba-core/` ni au modèle de cycles de `gba-cpu`.
- **Arbre de départ** : `origin/main` = `ea3502d`, propre, ROMs épinglées
  présentes (non suivies, copiées dans le worktree).
- **Verdict de référence** : rejoué sur `ea3502d` depuis `roms/suite.gba` et
  `roms/gba_bios.bin`, journal brut conservé hors dépôt. Aucune valeur n'est
  recopiée ici : la section LEDGER générée dans `tests/README.md` reste
  l'unique artefact canonique (S2-20).

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S2-15b** | W2 | **Prefetch Game Pak `S = 1`** — réconcilier `GBAMemoryStall` / `*_POST_BODY` avec la table matérielle de `timing.c` (colonnes `4010`/`4014`) | `@dev-core` | `test/mem-prefetch-s1` → `feat/mem-prefetch-s1` | `tests/mem_prefetch_s1.rs` (nouveau, QA) | S2-15, S2-16b | ✅ **Livré** (contrats #99/#100, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |
| **S2-11** | W2 | **Benchmarks mémoire** : coût d'un appel mémoire, maintien des 60 FPS (`criterion`) | `@qa-reviewer` | `test/mem-bench` → `bench/mem-bench` | `tests/mem_bench.rs` (nouveau, QA) + `benches/cpu_bus.rs` | S2-02 | ✅ **Livré** (contrats #99/#100, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |

## Contrats attendus (écrits par `@qa-reviewer` avant tout code)

### S2-15b — `tests/mem_prefetch_s1.rs`

Constat documenté (ADR-004 §3) : avec `S = 1`, `GBAMemoryStall(2)` vaut
`2 − (4 − 1) − 2 = −3` et `THUMB_LOAD_POST_BODY = 4 − 1 = 3`, soit une
contribution nulle, alors que la table de `roms/mgba-suite/src/timing.c`
attend **un cycle de plus** (ex. `ldrh r2, [sp]` en `4010`, colonne
`arm_text_4010`/`thumb_text_4010`). La divergence est **structurelle**
(mGBA vs matériel), pas une erreur de calcul.

Contrats à écrire (noms définitifs laissés à QA, annotés
`#[ignore = "WIP"]`) :

1. **Dérivation matérielle** — le doc-comment du test cite la ligne de
   `timing.c`, la variante WAITCNT (`4010`/`4014`) et l'écart d'un cycle ; la
   valeur attendue est extraite de l'oracle, jamais du verdict ni d'une ancre
   de score.
2. **Pénalité `S = 1`** — sur un accès en ROM avec prefetch actif et `S = 1`,
   la contribution totale de `Bus::prefetch_stall` + `Bus::access_penalty_cycles`
   conserve le cycle que la table attend ; le test échoue en RED avec les deux
   valeurs (`left`/`right`) avant implémentation.
3. **Non-régression `S > 1`** — les variantes `4000`/`4004` (`S = 2`) et les
   accès hors ROM gardent leur coût actuel : le correctif est circonscrit à
   `S = 1`. `4014` porte également le bit 4 (`S = 1`) et fait donc partie de
   la cible du `+1`, au même titre que `4010`.
4. **Garde anti-empirisme** — aucune ancre de score, aucun special-casing de
   `suite.gba`, du PC final ou de `KEY_A` ; `dma_cout_mot`, `BASE_HLE_SWI`,
   waitstates et prefetch `S > 1` intacts ; zéro `.unwrap()` / `.expect()` /
   `panic!()` ajouté.

`RED` doit être **prouvé** par l'orchestrateur avant l'ouverture de la PR A
(tests activés avec `--ignored`, sortie exacte consignée). Le correctif sera
dérivé de GBATEK + `timing.c`, pas calé sur le verdict.

### S2-11 — `tests/mem_bench.rs`

Les benchmarks ne peuvent pas porter d'assertion sur un temps mur (le projet
interdit `std::time::Instant` dans les crates d'émulation et exige le
déterminisme). Les contrats sont donc des **contrats de structure**, dans le
style de `tests/vague_workflow.rs` : lecture du source à l'exécution via
`std::fs::read_to_string`, afin que les tests compilent avant l'implémentation
et échouent faux (RED) quand on les active.

1. **Banc enregistré** — `Cargo.toml` déclare `[[bench]] name = "cpu_bus"` avec
   `harness = false`.
2. **Banc déterministe** — `benches/cpu_bus.rs` mesure un nombre fixe d'appels
   à une API publique de `gba-mem`, sans ROM externe, sans horloge système et
   sans allocation dans `b.iter()` (buffers pré-alloués avant).
3. **Métrique annoncée** — le banc porte un libellé explicite du coût par appel
   mémoire et le `README.md` de `benches/` référence le nouveau fichier.

L'implémentation (ticket S2-11) ajoute `benches/cpu_bus.rs` et sa déclaration
dans la racine `Cargo.toml`, périmètre exclusif de `@qa-reviewer`. Aucun test
existant n'est modifié.

## Critères d'acceptation de la vague W2

- Une seule PR de contrats (`test/w2-contracts`), fusionnée par l'humain avant
  toute implémentation ; une seule PR d'intégration (`integ/w2`) fusionnée en
  merge-commit par l'humain.
- `gate.sh` = 0 rejoué par l'orchestrateur sur chaque branche de ticket avec
  `GBA_DIFF_BASE=integ/w2`, puis `check-perimeter.sh` = 0, puis verdict 14
  suites avant/après ; tableau et `PC final` consignés dans le message de
  fusion `--no-ff`.
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté par une
  branche `feat/*` ou `fix/*`, aucun `crates/gba-core/` touché, aucun
  ajustement empirique (décision CP S2-17).
- Le verdict ne doit régresser dans aucune suite ; le gain attendu est
  localisé aux colonnes `S = 1` de Timing. Le PC final reste inchangé.
- `tests/README.md` n'est régénéré qu'une fois en fin de vague, depuis les
  deux journaux réels, avec `update_ledger.py --check`.

## Réparation documentaire jointe au cadrage

La PR #97 (`a5bc973`) a réécrit la table de `docs/roadmap/backlog-sprint2.md`
depuis une base antérieure aux PR #94/#95 et y a remis la ligne **S2-21** en
`⬜ À faire` avec l'ancien texte de cadrage. La PR A restaure la version
livrée issue de `5b18575` (statut ✅ et bilan de verdict). Aucun code ni test
n'est concerné ; le ledger et son marqueur restent inchangés.
