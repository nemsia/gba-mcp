# Backlog — Vague W6 (fenêtre desktop, SIO R/W)

Règles de la vague (ADR-006) : tests d'abord (`test/*`, `#[ignore = "WIP"]`),
puis implémentation (`feat/*`/`arch/*`) depuis `integ/w6`, `scripts/gate.sh`
vert avant chaque fusion dans la vague, verdict 14 suites par ticket, audit
`@qa-reviewer`, fusion finale de la PR en *merge-commit*. Les deux portes
humaines ne sont jamais franchies par un sous-agent.

## Admissibilité (§1 de la commande `/wave`)

- **Dépendances livrées** : noyau `App` déterministe (W5), bus I/O et open bus
  (S2-10), `gba-core::Bus` (S2-01), décodeur `gba-cpu` ; les dépendances GUI
  `eframe 0.29` est déclarée au workspace et à `gba-app` dans la PR A
  (exception d'outillage assumée par l'orchestrateur). `cpal` est **reporté** :
  son backend `alsa-sys` exige `pkg-config`/libasound, absents de
  l'environnement (`cargo check -p gba-app` échoue) ; la sortie audio système
  passe en W7 avec F4.
- **Un seul ticket de cycles** : S2-22 (SIO R/W) modifie `gba-mem` ; la GUI
  (`gba-app`) ne change pas le modèle de cycles. Le verdict doit être mesuré
  avant/après chaque ticket, avec une attention particulière à S2-22.
- **Périmètres disjoints** : deux tickets seulement (ADR-006 autorise 2–3) —
  `crates/gba-app/` (`@dev-media`) et `crates/gba-mem/` (`@dev-core`) ; aucun
  croisement, aucun `crates/gba-core/`, aucun script/CI.
- **Base au cadrage** : `origin/main = cd69878` (fin W5), arbre propre, ROMs
  épinglées vérifiées. Verdict de référence consigné dans le LEDGER généré —
  aucune valeur n'est recopiée ici.
- **Reporté en W7** : F4 (câblage bus→APU des `TMnCNT_*`) touche deux
  périmètres (`gba-mem` + `gba-apu`) et nécessite un contrat `@architect` ; il
  n'entre pas dans cette vague. La sortie audio `cpal` y est également
  reportée ( voir §Admissibilité ).

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S3-06** | W6 | **Fenêtre desktop** (`eframe`/`egui`) et durcissement F-A du snapshot `scanline` | `@dev-media` | `test/app-gui` → `feat/app-gui` | `tests/app_gui.rs` (nouveau, QA) | noyau App W5 | ✅ **Livré** (contrats #110, implémenté et verdict rejoué par ticket ; table et provenance dans le LEDGER généré) |
| **S2-22** | W6 | **Registres SIO R/W** : valeurs de lecture par mode (`SIOCNT`, `RCNT`, `SIODATA*`, `JOY*`) conformes à l'oracle `sio-read.c` | `@dev-core` | `test/mem-sio-read` → `feat/mem-sio-read` | `tests/mem_sio_read.rs` (nouveau, QA) | open bus I/O (S2-10) | ✅ **Livré** (contrats #110, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |
| ~~S2-18A~~ | — | **Branche `arch/irq-delay` close** : son contrat (`irq_dispatchable`/`wake_dispatchable`, ADR-004 §3) est déjà livré sur `main` ; aucune fusion supplémentaire nécessaire | — | — | — | — | ✅ **Résorbé** (branche obsolète supprimée, aucun contenu perdu) |

## Surfaces d'API

### `gba-app` (S3-06) — `@dev-media`

- `App::run(&mut self)` : boucle `eframe` + sortie `cpal` branchée sur le
  noyau déterministe (le temps reste injecté dans le cœur ; l'horloge réelle
  n'apparaît que dans l'adaptateur GUI) ;
- l'API headless existante (`advance_cycles`, `framebuffer`, `set_keypad`,
  `keypad_state`, `cycle_remainder`, `frame_count`) reste inchangée ;
- **F-A** : `scanline` est normalisée à la désérialisation (`scanline % 228`)
  ou via un incrément masqué, afin qu'un snapshot JSON avec
  `"scanline": 65535` ne panique pas en debug et ne saute pas de frame en
  release ; tous les champs restent sérialisables (aucun `#[serde(skip)]`).
- Les tests n'ouvrent jamais de fenêtre : `run()` n'est pas appelé ; les
  contrats vérifient la déclaration des dépendances et le comportement
  headless/F-A.

### `gba-mem` (S2-22) — `@dev-core`

- `MemoryMap::write16(0x04000128, SIOCNT)` / `write16(0x04000134, RCNT)`
  configurent le mode ; `read16(addr)` doit restituer les valeurs de l'oracle
  `roms/mgba-suite/src/sio-read.c` pour les 6 modes × 15 adresses ;
- mGBA : `io.c` rend `gba->sio.siocnt` pour `SIOCNT`, `gba->sio.rcnt` pour
  `RCNT`, les données sinon ; `sio.c` (`GBASIOWriteSIOCNT`,
  `GBASIOWriteRCNT`, `_switchMode`) dérive les valeurs de mode. Aucun calage
  sur le verdict : la source de vérité est l'oracle + mGBA/GBATEK.

### `gba-core` (S2-18A) — branche résorbée

Vérification au cadrage : `irq_dispatchable()`/`wake_dispatchable()` et la
documentation ADR-004 §3 sont **déjà présents** sur `main`. La branche locale
`arch/irq-delay` (`f5b163b`) ne contenait que du contenu antérieur et une ligne
de backlog dupliquée ; elle est supprimée sans fusion. Aucun ticket W6 n'est
donc ouvert sur `gba-core`.

## Contrats attendus (écrits par `@qa-reviewer` avant tout code)

1. **S3-06** — dépendance `eframe` déclarée (`cpal` reporté W7) ; `run()` présent ;
   snapshot `scanline = 65535` accepté puis `advance_cycles` sûr ; framebuffer
   et clavier inchangés ; aucun `Instant`/`rand` dans le noyau ; zéro
   `.unwrap()`/`.expect()`/`panic!()`/`unsafe` ajouté.
2. **S2-22** — vecteurs extraits de `sio-read.c` (colonnes `siocnt`/`rcnt`
   par mode), valeurs attendues documentées avec la ligne de l'oracle ;
   aucun special-casing de `suite.gba`, PC ou `KEY_A` ; non-régression des
   130 tests `I/O read` et du reste de la carte mémoire.
## Critères d'acceptation de la vague W6

- Une seule PR de contrats (`test/w6-contracts`) fusionnée par l'humain avant
  tout code ; une seule PR d'intégration (`integ/w6`) fusionnée en
  merge-commit par l'humain.
- `gate.sh` = 0 rejoué par l'orchestrateur sur chaque branche de ticket avec
  `GBA_DIFF_BASE=integ/w6`, puis `check-perimeter.sh` = 0, puis verdict 14
  suites avant chaque `git merge --no-ff` (S2-22 est le seul ticket de cycles).
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté par une
  branche d'implémentation, aucun ajustement empirique (décision CP S2-17).
- Verdict sans régression ; LEDGER régénéré une seule fois depuis les journaux
  réels.
- Worktrees et branches de ticket supprimés juste après leur fusion dans la
  vague ; la branche orpheline `arch/irq-delay` résorbée.

## Audit final

`@qa-reviewer` : **APPROVE WITH COMMENTS** — aucun blocage, toutes les portes
rejouées vertes et le verdict mesuré avant/après chaque ticket (table et
provenance dans le LEDGER généré, PC final inchangé). Findings non bloquants
à traiter en W7 :

- **[INFO]** la branche a bougé pendant l'audit (commit de documentation
  régénérant le LEDGER) ; vérifié hors implementation, sans impact.
- **[LOW]** `crates/gba-mem/src/map.rs` (`sio_write_half`) : le commentaire
  attribue le routage des données à `GBASIOWriteRegister` alors que les valeurs
  retenues sont celles de l'oracle `sio-read.c` (cas UART/GPIO/JOYBUS divergents) ;
  reformuler en « masques/mode dérivés de mGBA, valeurs validées par l'oracle ».
- **[LOW]** `crates/gba-app/src/lib.rs` : le commentaire de `App::run` affirme
  qu'un échec d'ouverture laisse le noyau intact, alors que `std::mem::take`
  transfère l'état ; corriger la documentation (aucune panique introduite).
- **[LOW/perf]** `crates/gba-app/src/gui.rs` : double copie de l'image par frame
  (`image.clone()`), à remplacer par une réutilisation de buffer ; bench GUI à
  ajouter, hors boucles chaudes PPU/APU.
- **[LOW]** l'en-tête de `tests/app_gui.rs` affirme encore que les tests sont
  `#[ignore = "WIP"]` alors qu'ils sont réarmés ; mise à jour documentaire en W7.

Dettes W7 déjà tracées : F4 (câblage bus→APU des `TMnCNT_*`, deux périmètres,
contrat `@architect`), sortie audio `cpal` (reportée : `alsa-sys` exige
`pkg-config`/libasound absents ici) et les findings ci-dessus.
