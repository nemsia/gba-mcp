# Backlog — Vague W16 (mesure différentielle et traçabilité bout en bout, zéro ticket de cycles)

Base au cadrage : `origin/main = 73de3e5` (fin W15). Les dix worktrees sont
créés sous `.worktree/<nom>` (répertoire ignoré par git) ; chaque ticket a sa
branche, son sous-agent neuf et son brief prescriptif. La numérotation du tableau
ci-dessous est **normative** : elle fait foi pour rattacher chaque livrable à son
ticket, indépendamment des libellés de branches de fusion. Règles applicables :
GBATEK comme source de vérité matérielle, ADR-001 (Time-Travel), ADR-004
(Scheduler), ADR-006 amendée (vagues et concurrence par périmètres disjoints),
ADR-007 (pont d'écritures audio), ADR-008 et ADR-009 (SIO, IRQ), ADR-011
(lecture vidéo pure), ADR-012 (observation matérielle consignable) et ADR-013
(mesure différentielle instruction par instruction, W16-07).

**Au cadrage**, cette vague était une phase **TDD/cadrage** : aucun contrat
n'était encore armé définitivement, aucune implémentation métier n'était écrite
dans `gba-cpu`,
`gba-mem`, `gba-ppu`, `gba-apu`, `gba-app`, `gba-cli` ni `gba-mcp`. Le mode de
fusion retenu reste **Pull request / merge-commit**, avec deux portes humaines ;
aucun sous-agent ne pousse, n'ouvre de PR et ne fusionne. Chaque agent s'arrête
avant la porte humaine.

## Admissibilité et état d'entrée

- **Livré avant la vague :** contrats W15 de traçabilité et d'observation :
  point d'observation passif `InstructionObservation` publié par `gba-cpu` et
  relisible par `Cpu::last_observation()`, relais hôte W15-01 (observation
  produite par l'appelant puis consignée via `params`), récepteur
  `RecepteurApuSilencieux` dans `gba-app`, champs `irq_window`,
  `video_raw_read` et `pending_audio_writes` consignables dans
  `Session`/`Snapshot`, ADR-012 et études de provisionnement `cpal`. Aucune
  branche W15 n'est réactivée : les dix tickets partent de `origin/main`, pas
  d'un worktree ni d'un commit de W15.
- **Dettes W15 conservées telles quelles, comme entrées de cadrage et non comme
  valeurs :** déficit SIO Normal (W14-03 NO-GO / ESCALADE, sans dérive ni
  contrat, table `1S+nI` de `tests/cpu_halt_irq.rs` immuable) ; `cpal`
  indisponible dans l'environnement avec sortie silencieuse recommandée, aucun
  manifeste touché ; absence de producteur machine embarqué — le relais hôte
  W15-01 ne constitue pas un chemin machine → MCP automatique ; verdict
  matériel de référence rejoué uniquement par l'orchestrateur, sans valeur,
  ancre ni PC recopié dans une assertion, un libellé de contrôle ou la prose.
  Ce sont des diagnostics : aucune valeur d'oracle, ancre de score, offset plat
  ni gain n'en est déduit ici.
- **Invariant de cycles — zéro ticket de cycles :** aucun ticket W16 n'est
  habilité à modifier le modèle de cycles de `gba-cpu`/`gba-mem`, ni aucun
  modèle de waitstates. `crates/gba-cpu/` et `crates/gba-mem/` sont uniquement
  en lecture, y compris pour les plans hors dépôt. Les livrables sont des
  contrats, une décision, des croisements et des plans de mesure : ni `+22`,
  ni offset plat, ni ancre, ni valeur d'oracle, ni lecture de la colonne
  `expected` de `roms/mgba-suite/src/sio-timing.c`, ni special-casing
  `suite.gba`/PC/`KEY_A`, ni assertion existante modifiée. Le point
  d'observation livré en W15 est la source de vérité de la trace.
- **Ticket SIO conditionnel :** aucun ticket de cycles SIO n'est ouvert dans
  cette vague. Un tel ticket ne pourrait être ouvert que sur une divergence
  instruction par instruction réellement démontrée, avec preuve RED et une
  porte humaine dédiée avant tout code ; il serait un ticket neuf, hors des
  dix numérotés ici, avec un sous-agent propre et un brief répétant
  l'interdiction de calage. Aucun code de cycles n'est écrit dans W16.
- **Concurrence :** les dix worktrees sont distincts et les périmètres
  d'écriture disjoints ; plusieurs tickets peuvent avancer en parallèle avec
  un sous-agent neuf et un brief répétant les interdictions. Un seul écrivain
  par fichier ou par crate, y compris en lecture-écriture différée sur une même
  branche. La concurrence ne dispense ni du re-run des contrôles par
  l'orchestrateur, ni de l'attribution par ticket, ni des deux portes humaines.
- **Verdict :** l'orchestrateur seul lance le verdict matériel de référence et
  le rejoue avant/après ; aucun agent de ticket ne le lance ni ne recopie de
  valeur dans une assertion, un libellé de contrôle ou la prose. Le verdict est
  enregistré uniquement dans la section LEDGER générée une fois par la vague
  dans `tests/README.md`, depuis les deux journaux réels. Aucun gain n'est
  annoncé.

## Tickets

| ID | Ticket | Agent | Branche · worktree | Périmètre d'écriture exclusif | Dépendances / entrées | Livrable attendu et preuve | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **W16-01** | **Producteur machine → MCP end-to-end** : exiger la capture automatique de l'état matériel réel avant la consignation, sans `params` | `@qa-reviewer` | `test/w16-tt-end-to-end-contracts` · `.worktree/test-w16-tt-end-to-end` | `tests/w16_tt_end_to_end.rs` (nouveau) | Relais hôte W15-01 et finding F2 de l'audit W15, ADR-001 et ADR-012, `Cpu::last_observation()`, `Bus::irq_window`, `Bus::raw_read16`, `drain_audio_writes` et plan W16-10 en lecture seule | 2–4 contrats `#[ignore = "WIP"]` dont un RED structurel (compilation verte, sans appeler une méthode inexistante) sur l'absence de chemin machine → MCP ; journal `--ignored --nocapture` avec cause matérielle ; interface attendue documentée ; garde verte de compatibilité du relais W15 ; aucune assertion existante touchée | ✅ LIVRÉ — machine attachable dans `gba-mcp` : `consigner_machine` lit `last_observation`, `irq_window`, `raw_read16` et `drain_audio_writes` puis renseigne `Session` avant le snapshot ; chemin machine → MCP sans `params` |
| **W16-02** | **Harnais de trace différentielle SIO** : comparer l'observation instruction par instruction à une trace mGBA fournie en entrée externe | `@qa-reviewer` | `test/w16-sio-diff-contracts` · `.worktree/test-w16-sio-diff` | `tests/w16_sio_diff.rs` (nouveau) | `InstructionObservation` livré W15-02, infirmation W14-03, ADR-013 (W16-07), plan W16-09, table `1S+nI` en lecture seule | 2–4 contrats `#[ignore = "WIP"]` dont un RED sur l'absence de harnais ; collecte des observations sur la fenêtre SIO, première divergence structurée (PC, mnémonique, cycles) ; aucune lecture de `roms/` à l'exécution (ADR-003), aucune colonne `expected`, aucun `+22`, offset plat ni ancre ; le harnais mesure, il ne corrige pas ; journal RED sur cause matérielle | ✅ LIVRÉ — harnais `tests/tools/sio_diff.rs` : collecte sur la fenêtre SIO et première divergence structurée, trace externe `GBA_SIO_TRACE` ; aucune lecture de ROM à l’exécution |
| **W16-03** | **Garde de passivité du point d'observation** : verrouiller `InstructionObservation` sans cycle propre | `@qa-reviewer` | `test/w16-observation-guard-contracts` · `.worktree/test-w16-observation-guard` | `tests/w16_observation_guard.rs` (nouveau) | W15-02 en lecture seule, ADR-004 et ADR-012, table `1S+nI` immuable | 2–4 contrats : type `Copy` à mnémonique `&'static str` sans allocation, champ `#[serde(skip)]` du `Cpu` donc format de savestate inchangé, remise à zéro sur `new`/`reset`/`load_rom`, publication après le `tick` du bus ; au moins un contrat RED si une lacune réelle de couverture existe, sinon des gardes vertes avec explication explicite ; aucun compteur de cycles, `expected` ni assertion existante modifiée | ✅ LIVRÉ — test nominatif `reset_et_load_rom_remettent_l_observation_a_zero` : observation remise à zéro sans cycle propre ni oracle |
| **W16-04** | **Consignation automatique de l'état audio hôte** : exiger un chemin d'exécution sans injection JSON | `@qa-reviewer` | `test/w16-audio-trace-contracts` · `.worktree/test-w16-audio-trace` | `tests/w16_audio_trace.rs` (nouveau) | `RecepteurApuSilencieux` W15-05, relais `params` W15-01, ADR-007 et ADR-012, dette `cpal`, plan W16-10 en lecture seule | 2–4 contrats `#[ignore = "WIP"]` dont un RED structurel (compilation verte) sur l'absence de consignation de l'état du récepteur et des écritures en attente dans `Session`/`Snapshot` ; garde verte de compatibilité des savestates antérieurs (`#[serde(default)]`) et de la boucle `gba-cli` inchangée ; aucun `cpal`, cycle propre, allocation par échantillon ni valeur d'oracle | ✅ LIVRÉ — `Fenetre` possède `McpServer` ; drain ADR-007 → collecteur → `consigner_audio_hote` → `Apu::step` |
| **W16-05** | **Verrou global anti-calage** : interdire toute reconstitution d'un score par ajustement empirique | `@qa-reviewer` | `test/w16-no-calage-contracts` · `.worktree/test-w16-no-calage` | `tests/w16_no_calage.rs` (nouveau) | `crates/*` et `tests/` en lecture seule, ADR-006 et ADR-012, table `1S+nI`, section LEDGER de `tests/README.md` | 2–4 contrats analysant le code en lecture seule : absence d'ajustement empirique, d'offset plat, d'ancre de score, de lecture de la colonne `expected`, de special-casing `suite.gba`/PC/`KEY_A` ; présence des marqueurs immuables de la table `1S+nI` et du marqueur `VERDICT:SHA256` comme source unique du verdict ; motifs interdits assemblés à l'exécution, jamais recopiés littéralement ; RED si lacune réelle, sinon gardes vertes expliquées | ✅ LIVRÉ — gardes anti-calage vertes, aucun RED fabriqué ; verrou sans ajustement empirique |
| **W16-06** | **Cadrage de la vague** : tableau des dix tickets, agents, branches, worktrees, périmètres disjoints, dépendances, portes et mode de fusion | `@architect` | `arch/w16-cadrage` · `.worktree/arch-w16-cadrage` | `docs/roadmap/backlog-vague-w16.md` (ce document) | Brief commun W16 et numérotation normative, base `origin/main = 73de3e5`, ADR-006 amendée | Backlog livré avant la porte A, diff strictement limité à ce fichier ; portes du brief vertes ; aucun autre fichier du dépôt modifié | ✅ LIVRÉ — cadrage livré : tableau normatif, périmètres disjoints, portes et mode de fusion |
| **W16-07** | **ADR-013 — mesure différentielle instruction par instruction** : décider la méthode d'investigation d'un déficit de cycles | `@architect` | `arch/w16-adr-013` · `.worktree/arch-w16-adr-013` | `docs/architecture/adr/013-mesure-differentielle-instruction.md` (nouveau) | ADR-001, ADR-004, ADR-008, ADR-009, ADR-011 et ADR-012 en lecture seule ; W16-02 et W16-09 en lecture seule pour le vocabulaire de trace | ADR datée 2026-12-09, statut **Accepté**, auteur `@architect` : comparaison instruction par instruction entre trace de l'émulateur et trace mGBA instrumentée en externe, première divergence structurée, jamais d'écart agrégé ni de score ; aucune décision existante modifiée, aucun code de cycles, aucune prose au futur ni compteur près d'un libellé de contrôle ; diff limité à l'ADR | ✅ LIVRÉ — ADR-013 acceptée : mesure différentielle instruction par instruction, sans score agrégé |
| **W16-08** | **Croisements ADR-012 et backlog W15** : renvoyer vers la mesure sans déplacer de décision | `@architect` | `arch/w16-crossrefs` · `.worktree/arch-w16-crossrefs` | `docs/architecture/adr/012-observation-materielle-consignable.md`, `docs/roadmap/backlog-vague-w15.md` | ADR-013 (W16-07) pour le titre et le statut normatif ; dettes W15 ; ce backlog en lecture seule | Un croisement court dans ADR-012 (observation consignable devient mesurable, aucun cycle n'en découle automatiquement) et une note de suite dans le backlog W15 (reprise des dettes avec la méthode ADR-013 et zéro ticket de cycles) ; aucun statut W15, valeur de verdict, décision d'ADR, gain ni table de cycles modifié ; diff limité aux deux fichiers | ✅ LIVRÉ — croisements ADR-012 et backlog W15 livrés sans déplacer de décision |
| **W16-09** | **Plan hors dépôt d'instrumentation mGBA SIO** : protocole de trace externe et critères d'ouverture conditionnelle | `@dev-core` | `fix/w16-sio-instrumentation-plan` · `.worktree/devcore-w16-sio-plan` | `/tmp/opencode/w16-sio-instrumentation-plan.md` (**hors dépôt**, worktree laissé propre) | W16-02 et ADR-013 en lecture seule ; `roms/mgba-suite/src/` (notamment `sio-timing.c`, `InterruptDispatcher.s`) et `crates/gba-cpu/src/` en lecture seule | Plan : compiler une variante instrumentée de la ROM épinglée hors du dépôt, émettre une trace (PC, mnémonique, cycles) sur la fenêtre SIO, l'aligner avec l'observation de l'émulateur et produire la première divergence structurée ; séquence TDD, go/no-go d'un ticket de cycles conditionnel et critères de non-régression du verdict ; aucun fichier du dépôt modifié, aucune lecture de `expected`, aucun calage ni gain annoncé | ✅ LIVRÉ — plan hors dépôt d’instrumentation mGBA SIO livré ; aucun ticket de cycles ouvert |
| **W16-10** | **Plan hors dépôt du câblage machine → MCP** : tracer un chemin automatique sans `params` ni cycle ajouté | `@dev-mcp` | `fix/w16-tt-machine-plan` · `.worktree/devmcp-w16-tt-plan` | `/tmp/opencode/w16-tt-machine-plan.md` (**hors dépôt**, worktree laissé propre) | W16-01 et W16-04 en lecture seule ; ADR-001 et ADR-012 ; `crates/gba-mcp/src/lib.rs`, `crates/gba-cpu/src/`, `crates/gba-mem/src/` et `crates/gba-app/src/` en lecture seule | Plan : identifier le possesseur de la machine, capturer les trois états et l'observation d'instruction avant `Snapshot::capturer`, sans `params` ni cycle ajouté, avec compatibilité des savestates ; séquence TDD, risques de sérialisation, critères de non-régression du verdict et go/no-go ; escalade `@architect` si un trait `gba-core` est nécessaire ; aucun fichier du dépôt modifié | ✅ LIVRÉ — plan hors dépôt du câblage machine → MCP livré ; producteur machine embarqué désormais livré côté MCP |

Les livrables sont saisis comme **attendus** au cadrage ; leur état réel est
consolidé par l'orchestrateur aux portes. Aucun statut de livraison n'est
implicite dans ce tableau.

## Propriété des écritures

- **Contrats QA :** cinq fichiers disjoints, un seul écrivain par fichier —
  `tests/w16_tt_end_to_end.rs`, `tests/w16_sio_diff.rs`,
  `tests/w16_observation_guard.rs`, `tests/w16_audio_trace.rs` et
  `tests/w16_no_calage.rs`. Aucun de ces agents ne touche aux suites W12–W15,
  à `tests/README.md`, au LEDGER, aux scripts, aux manifestes ni à `crates/*`.
- **Documentation :** `docs/roadmap/backlog-vague-w16.md` appartient à W16-06 ;
  `docs/architecture/adr/013-mesure-differentielle-instruction.md` à W16-07 ;
  `docs/architecture/adr/012-observation-materielle-consignable.md` et
  `docs/roadmap/backlog-vague-w15.md` à W16-08. Ces surfaces ne se
  recouvrent pas, y compris en lecture-écriture différée sur une même branche.
  ADR-013 n'est écrit que par W16-07 ; les autres ADR restent intactes.
- **Plans :** W16-09 et W16-10 livrent chacun un fichier hors dépôt et
  laissent leur worktree propre. Aucun des deux n'écrit dans `crates/*`,
  `docs/`, `tests/` ni dans le dépôt d'une autre manière. `roms/` est lu en
  lecture seule par W16-09, jamais modifié, et jamais lu à l'exécution des
  tests (ADR-003).
- **Réservations pour l'intégration (après la porte A, tickets neufs) :**
  `crates/gba-mcp/` à `@dev-mcp` pour le chemin machine → MCP ;
  `crates/gba-app/` à `@dev-media` pour la consignation de l'état audio hôte ;
  un éventuel point d'observation dans `crates/gba-cpu/` à `@dev-core` ;
  toute évolution de `crates/gba-core/` reste à `@architect` sur une branche
  `arch/*` dédiée, avec go/no-go et escalade si un trait manquant bloque un
  producteur. Ces attributions sont distinctes, ne sont pas activées par le
  présent backlog et n'autorisent aucun changement de cycles. Aucun `dyn Bus`
  dans les boucles critiques, aucun `Arc<Mutex<…>>` croisé, dispatch statique
  `<B: Bus>` et ordonnanceur central conservés.
- **Garde-fous :** retrait des `#[ignore]` ciblés uniquement après livraison et
  décision humaine ; LEDGER régénéré une seule fois par la vague depuis les
  deux journaux de verdict réels, par l'orchestrateur ; aucun compteur de
  contrôle recopié près d'un libellé de gate, de check ou de vérification ;
  aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP.

## Dépendances et points de go/no-go

- **W16-01 → W16-10 / ADR-012.** Les contrats s'écrivent contre les chemins
  publics existants et documentent l'interface attendue ; le plan W16-10 est
  une entrée de séquence TDD, pas un droit d'écrire `gba-mcp`. Aucun producteur
  automatique n'est implémenté avant la porte A. Si aucun chemin public ne
  permet de capturer l'état réel, le contrat échoue pour cause matérielle et
  l'escalade suit la règle des trois tentatives.
- **W16-02 → W16-07 / W16-09 / infirmation W14-03.** La table `1S+nI`, la
  colonne `expected` et la ROM épinglée sont hors d'atteinte : ce ticket fournit
  une **méthode de mesure**, pas des cycles. Une divergence réelle n'autorise
  ni correctif ni ticket de cycles implicite : elle exige la preuve RED, le
  go/no-go du plan W16-09, une porte humaine dédiée et un ticket neuf. Aucun
  gain n'est annoncé et aucun écart agrégé ne remplace la première divergence.
- **W16-03 / W16-05 → W15-02 / GBATEK.** Garde de passivité et verrou
  anti-calage sont strictement observationnels : ils verrouillent une
  propriété existante, sans valeur d'oracle ni ajustement empirique. Une
  dérive matérielle neuve, si elle apparaît, suit le chemin conditionnel ci-dessus ;
  elle ne peut pas être greffée sur ces contrats.
- **W16-04 → W15-05 / dette `cpal`.** La consignation audio est déterministe et
  sans dépendance native ; la boucle `gba-cli` et les savestates antérieurs
  restent inchangés. Le plan W16-10 précise le chemin, sans autoriser d'écrire
  `gba-app`, `gba-apu` ni `gba-mcp` dans cette phase.
- **W16-06 / W16-07 / W16-08 / W16-09 / W16-10 → porte A.** Ce sont des
  livrables de cadrage, de décision, de croisement ou de plan : aucun ne
  modifie d'implémentation, de manifeste ni de comportement matériel. Dans la
  PR A, W16-07 est fusionné avant W16-08 pour éviter un croisement pendant ;
  W16-08 ne modifie aucune décision d'ADR ni aucun statut W15. Si un choix
  structurant apparaît, il relève d'une ADR nouvelle écrite par `@architect`
  dans un ticket distinct.
- **Escalade.** Une surface contractuelle non couverte, révélée par un RED
  invalide ou un blocage de contrat (notamment un trait `gba-core` manquant),
  suit la règle des trois tentatives puis est documentée à l'orchestrateur. Le
  Chef de Projet peut décider une PR de contrats complémentaire fusionnée avant
  l'implémentation concernée ; cela n'ajoute pas de porte ordinaire à la vague.

## Portes humaines et séquence

1. **PR A de contrats et de cadrage — `test/w16-contracts`.** Elle regroupe les
   suites WIP de W16-01 à W16-05, le cadrage W16-06, l'ADR-013 W16-07 et les
   croisements W16-08 (W16-07 avant W16-08). Les plans hors dépôt W16-09 et
   W16-10 sont fournis comme preuves sans être commités. Chaque contrat QA
   portant un RED fournit son journal `--ignored --nocapture`. Portes exigées
   avant la PR, puis rejouées par l'orchestrateur : `cargo fmt --all -- --check`,
   `./scripts/gate.sh`, `./scripts/check-doc-drift.sh`, `git diff --check`. Sur
   les branches `feat/*`/`fix/*`, l'orchestrateur joue aussi
   `GBA_DIFF_BASE=origin/main ./scripts/check-perimeter.sh` et
   `check-branch-integrity.sh` ; sur les branches `arch/*`, ces contrôles de
   périmètre et d'intégrité sont sans objet. Le Chef de Projet fusionne sur
   `main` avant tout code ; aucun sous-agent ne franchit cette porte.
2. **Branche d'intégration — `integ/w16`.** Créée depuis `origin/main` après la
   PR A. Chaque implémentation ultérieure part d'une branche `feat/*` ou
   `fix/*` propre, avec un sous-agent neuf et un brief répétant les
   interdictions — zéro ticket de cycles, pas de calage, pas d'ajustement
   empirique. Avant chaque fusion dans `integ/w16`, l'orchestrateur rejoue les
   contrôles, le contrôle de périmètre avec la base `integ/w16` selon ADR-006,
   le contrôle d'intégrité et le verdict matériel, puis effectue un commit de
   fusion dédié (`--no-ff`) en consignant l'attribution par ticket. Le verdict
   reste mesuré par ticket, jamais agrégé ; aucun gain n'est annoncé dans un
   message de fusion ni dans la prose.
3. **PR B d'intégration — `integ/w16` vers `main`.** Audit `@qa-reviewer` sur
   le diff complet, LEDGER régénéré une seule fois depuis les deux journaux de
   verdict réels, puis fusion humaine en **Pull request / merge-commit** : c'est
   la deuxième porte. Aucun `push`, aucune PR et aucun merge depuis un
   sous-agent ; un contrôle vert ne vaut pas autorisation de fusionner. Les
   worktrees de ticket sont supprimés par l'orchestrateur après leur fusion,
   jamais par les agents.

## Critères d'acceptation de la vague W16

- Deux portes humaines franchies uniquement par le Chef de Projet ; mode de
  fusion conservé : **Pull request / merge-commit**.
- Un seul écrivain par fichier ou par crate ; dix worktrees distincts sous
  `.worktree/` ; **zéro ticket de cycles** : aucun modèle de cycles, aucun
  `gba-cpu`/`gba-mem` modifié avant la porte A, aucune valeur d'oracle, ancre
  de score, offset plat ni special-casing `suite.gba`/PC/`KEY_A`. Tout ticket
  SIO éventuel reste conditionnel à une divergence démontrée, une preuve RED
  et une porte humaine dédiée avant tout code.
- Portes du brief rejouées par l'orchestrateur sur chaque branche ; verdict
  matériel mesuré par ticket et enregistré seulement dans le LEDGER généré
  depuis les journaux ; aucun compteur de contrôle recopié dans la prose ni
  près d'un libellé de gate, de check ou de vérification.
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP,
  aucun ajustement empirique, aucun gain annoncé, aucune table `1S+nI`
  altérée, aucune colonne `expected` recopiée, aucune lecture de `roms/` à
  l'exécution des tests.
- Zéro `.unwrap()`, `.expect()`, `panic!()`, `unsafe`, `Instant` ni aléatoire
  ajouté dans `crates/*` ; dispatch statique et ordonnanceur central conservés ;
  GBATEK reste la source de vérité matérielle.
- Dettes W15 conservées : SIO Normal, `cpal`, producteur machine embarqué.
  Aucune dette n'est soldée par une valeur de score ou un calage implicite.

**Phrase de cadrage :** écrire d'abord les contrats de mesure et de
traçabilité, la décision différentielle et les plans hors dépôt sur des
périmètres disjoints, sans aucun ticket de cycles, puis laisser les deux portes
humaines décider de toute implémentation ; le ticket SIO éventuel reste
conditionnel à une divergence démontrée, et les dettes W15 restent ouvertes.

## Livraison W16

Les statuts du tableau font foi de l’état réel intégré dans `integ/w16` ; les
paragraphes de cadrage ci-dessus décrivent l’état d’entrée de la vague. Les dix
tickets sont livrés sur des périmètres disjoints et avec un seul écrivain par
fichier ou par crate. Aucun contrat d’ajustement, aucune valeur d’oracle, aucune
ancre de score, aucun offset plat ni special-casing n’a été introduit.
`Cargo.lock` a été mis à jour par `chore/w16-lock` (dépendance `gba-mem` de
`gba-mcp`) ; le gel du manifeste a été vérifié avec `--locked`, sans compteur
recopié.

### Verdict et LEDGER

Le verdict 14 suites a été rejoué avant/après sur `integ/w16` depuis les journaux
réels `/tmp/opencode/verdict-w16-avant.log` et
`/tmp/opencode/verdict-w16-final.log` : table par suite, `TOTAL` et PC final
strictement inchangés, ni gain ni régression. Aucune valeur de verdict n’est
recopiée ici ni dans un libellé de gate, de check ou de vérification. La table
avant/après et le marqueur `VERDICT:SHA256` ont été générés une seule fois à
partir de ces deux journaux, dans la section LEDGER de `tests/README.md`
(source unique), où le marqueur (`11eb5c1d…`) est présent.

### Corrections post-audit

L’audit final W16 avait rendu REQUEST CHANGES sur quatre constats, désormais
corrigés et intégrés dans `integ/w16` :

- **F1 (HIGH) — observation machine :** `consigner_machine` lisait le miroir BIOS
  `0x03007FF8`, hors couverture de `raw_read16` ; il lit désormais le registre IF
  matériel `0x04000202`. Contrat comportemental `tests/w16_if_mirror_real.rs`
  armé et vert ; priorité de la machine sur le relais `params` documentée.
- **F2 (HIGH) — audio hôte :** `consigner_audio_hote` n’est plus appelée à chaque
  instruction, où elle allouait du JSON ; elle est appelée une seule fois en
  frontière de trame, avec accumulation bornée des écritures. Contrat
  `tests/w16_audio_frame.rs` armé et vert ; ordre ADR-007 conservé.
- **F3 (MEDIUM) — harnais SIO :** `tests/tools/sio_diff.rs` n’était jamais
  compilé ; le pilote `tests/w16_sio_pilot.rs` l’inclut par `#[path]` et ses
  contrats sont verts, sans exiger `GBA_SIO_TRACE`.
- **F4 (LOW) — priorité machine/params :** rendue explicite dans `gba-mcp` et
  dans le contrat de garde, au lieu d’être implicite.

Ces corrections changent le chemin d’observation, non la mesure : le verdict 14
suites reste strictement inchangé et le LEDGER a été régénéré une seule fois
depuis les deux journaux réels, marqueur `11eb5c1d…` (source unique en
`tests/README.md`). Aucun ticket de cycles n’a été ouvert et aucun gain n’est
annoncé ; aucun statut de ticket, compteur de gate, valeur de verdict ni mode de
fusion n’a été modifié.

### Dettes et garde-fous

- **SIO Normal :** dette ouverte conservée — W14-03 reste NO-GO / ESCALADE, sans
  dérive ni contrat ; le harnais W16-02 mesure une divergence éventuelle sans
  autoriser de correctif ni de ticket de cycles implicite.
- **`cpal` :** dette ouverte conservée — indisponible dans l’environnement,
  sortie silencieuse recommandée, aucun manifeste touché.
- **Producteur machine embarqué :** dette soldée côté MCP par W16-01 : la
  machine est attachable et `consigner_machine` capture les états matériels
  avant le snapshot, sans `params`. Le relais hôte W15-01 reste compatible ;
  aucun cycle propre n’a été ajouté.
- **Cycles :** zéro ticket de cycles ouvert — ADR-013 et W16-09 fournissent la
  méthode de mesure ; aucune divergence agrégée, aucun calage, aucune table
  `1S+nI` altérée ni assertion existante modifiée.
- **Contrôles :** gates et contrôles rejoués par l’orchestrateur sans compteur
  recopié ; aucun `#[ignore]` ajouté hors WIP.

Le mode de fusion reste **Pull request / merge-commit** : les livraisons passent
par `integ/w16` et les deux portes humaines, sans `push`, PR ni merge depuis un
sous-agent. Aucun gain n’est annoncé et aucun compteur de gate n’est recopié.

## Note de suite (W17)

La vague W17 prépare l'environnement de mesure reproductible (ADR-014) et les
benches de performance, avec **zéro ticket de cycles** : aucun modèle de cycles,
aucune valeur d'oracle, ancre de score ni offset plat n'est introduit. Les
dettes SIO Normal et `cpal` restent ouvertes, telles qu'enregistrées dans ce
backlog. Cette note ne modifie aucun statut de ticket ni aucune valeur de
verdict ; elle n'annonce aucun gain. Le verdict de référence reste consigné
uniquement dans la section LEDGER générée de `tests/README.md`.
