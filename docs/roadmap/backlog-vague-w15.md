# Backlog — Vague W15 (observation et traçabilité, zéro ticket de cycles)

Base au cadrage : `origin/main = be4e668` (fin W14). Les dix worktrees sont
créés sous `.worktree/<nom>` (répertoire ignoré par git) ; chaque ticket a sa
branche, son sous-agent neuf et son brief prescriptif. La numérotation du tableau
ci-dessous est **normative** : elle fait foi pour rattacher chaque livrable à son
ticket, indépendamment des libellés de branches de fusion. Règles applicables :
GBATEK comme source de vérité matérielle, ADR-001 (Time-Travel), ADR-004
(Scheduler), ADR-006 amendée (vagues et concurrence par périmètres disjoints),
ADR-007 (pont d'écritures audio), ADR-008, ADR-009 et ADR-010 (SIO, IRQ, lecture I/O),
ADR-011 (accès mémoire partagé) et ADR-012 (observation matérielle consignable,
ticket W15-07).

**Au cadrage**, cette vague était une phase **TDD/cadrage** : aucun contrat
n'était encore armé définitivement, aucune implémentation métier n'était écrite
dans `gba-cpu`,
`gba-mem`, `gba-ppu`, `gba-apu`, `gba-app`, `gba-cli` ni `gba-mcp`. Le mode de
fusion retenu reste **Pull request / merge-commit**, avec deux portes humaines ;
aucun sous-agent ne pousse, n'ouvre de PR et ne fusionne. Chaque agent s'arrête
avant la porte humaine.

## Admissibilité et état d'entrée

- **Livré avant la vague :** contrats W14 de file d'écritures audio, de
  cohérence documentaire, de câblage hôte du rendu bus-backed et de Time-Travel
  MCP ; champs `irq_window`, `video_raw_read` et `pending_audio_writes` de
  `Session`/`Snapshot` consignables et restaurables ; ADR-011 et étude de
  provisionnement `cpal`. Aucune branche W14 n'est réactivée : les tickets
  partent de `origin/main`, pas d'un worktree ni d'un commit de W14.
- **Dettes W14 conservées telles quelles, comme entrées de cadrage et non comme
  valeurs :** déficit de la suite SIO Normal (W14-03 NO-GO / ESCALADE, sans
  dérive ni contrat, table `1S+nI` de `tests/cpu_halt_irq.rs` immuable) ;
  `cpal` indisponible dans l'environnement avec sortie silencieuse recommandée,
  aucun manifeste touché ; absence de producteur automate pour les trois états
  Time-Travel consignables (finding de l'audit W14) ; suites Multiply long et
  Misc. edge case non dérivées. Ce sont des diagnostics : aucune valeur
  d'oracle, ancre de score, offset plat ni gain n'en est déduit ici.
- **Invariant de cycles — zéro ticket de cycles :** aucun ticket W15 n'est
  habilité à modifier le modèle de cycles de `gba-cpu`/`gba-mem`, ni aucun
  modèle de waitstates. W15-02 et W15-04 ne font qu'inspecter structurellement le
  code existant (lecture seule) et verrouiller des règles GBATEK ; aucun
  `+22`, aucune ancre, aucun special-casing `suite.gba`/PC/`KEY_A`, aucune
  colonne `expected` de `roms/mgba-suite/src/sio-timing.c` recopiée et aucune
  assertion existante modifiée. Toute reprise de cycles exigera une dérive
  matérielle neuve, un ticket dédié et une porte humaine — pas une modification
  implicite dans un contrat d'observation.
- **Concurrence :** les dix worktrees sont distincts et les périmètres
  d'écriture disjoints ; plusieurs tickets peuvent avancer en parallèle avec un
  sous-agent neuf et un brief répétant les interdictions. Un seul écrivain par
  fichier ou par crate, y compris en lecture-écriture différée sur une même
  branche. La concurrence ne dispense ni du re-run des contrôles par
  l'orchestrateur, ni de l'attribution par ticket, ni des deux portes humaines.
- **Verdict :** l'orchestrateur seul lance le verdict matériel de référence et
  le rejoue avant/après ; aucun agent de ticket ne le lance ni ne recopie de
  valeur, de compteur ou de PC final dans une assertion, un libellé de gate ou
  la prose. Le verdict est enregistré uniquement dans la section LEDGER générée
  une fois par la vague dans `tests/README.md`, depuis les deux journaux réels.
  Aucun gain n'est annoncé.

## Tickets

| ID | Vague | Ticket | Agent | Branche · worktree | Périmètre d'écriture exclusif | Dépendances / entrées | Livrable attendu et preuve | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **W15-01** | W15 | **Producteurs réels Time-Travel** : exiger qu'un chemin de production alimente `irq_window`, `video_raw_read` et `pending_audio_writes`, puis que `rewind_frames` les restitue | `@qa-reviewer` | `test/w15-tt-producers-contracts` · `.worktree/test-w15-tt-producers` | `tests/w15_tt_producers.rs` (nouveau) | ADR-001, ADR-012 (W15-07), champs livrés W14 et finding de l'audit, plan W15-09 en lecture seule ; état observé non constant | 2–4 contrats `#[ignore = "WIP"]` échouant aujourd'hui par absence de producteur constatée via les API existantes (pas d'appel à une méthode inexistante) ; journal `--ignored --nocapture` avec cause matérielle ; aucune assertion existante touchée | ✅ LIVRÉ — `McpServer::outil` (`step_instruction`) consigne `irq_window`, `video_raw_read` et `pending_audio_writes` depuis les params avant la capture du snapshot ; 3 contrats armés ; finding 4 traité par un relais hôte : observation produite par le chemin hôte puis consignée via `params` ; un producteur automatique embarqué reste à cadrer séparément |
| **W15-02** | W15 | **Trace différentielle SIO sans score** : exiger un point d'observation public par instruction (PC, mnémonique, coût cyclique) pour comparer une trace mGBA instrumentée | `@qa-reviewer` | `test/w15-sio-trace-contracts` · `.worktree/test-w15-sio-trace` | `tests/w15_sio_trace.rs` (nouveau) | Infirmation W14-03, table `1S+nI` et `tests/cpu_halt_irq.rs` en lecture seule, GBATEK ; colonne `expected` jamais lue | 2–4 contrats `#[ignore = "WIP"]` avec contrôle structurel de l'absence de lecture de `expected`, de `+22`, d'offset plat et d'ancre ; aucun contrat d'ajustement ; journal RED sur l'absence d'observation, pas une erreur de compilation ; aucun gain annoncé | ✅ LIVRÉ — `InstructionObservation` public `Copy` exporté par `gba-cpu`, publié dans `step_instruction`, accesseur `last_observation()` ; 3 contrats armés + garde anti-oracle ; zéro changement de cycles (bloc de calcul au hash identique, aucune ligne de calcul de cycles supprimée ; seules 3 lignes de ré-export reflowées dans `lib.rs`) |
| **W15-03** | W15 | **Inventaire GBATEK des cas Misc** : nommer et documenter la provenance de chaque scénario sans poursuivre de score | `@qa-reviewer` | `test/w15-misc-cases-contracts` · `.worktree/test-w15-misc-cases` | `tests/w15_misc_cases.rs` (nouveau) | GBATEK, sources mGBA épinglées, suite Misc. edge case en lecture seule | 2–4 contrats `#[ignore = "WIP"]` exigeant section GBATEK/fichier source par scénario et interdisant tout compteur de réussite recopié dans le harnais ; journal RED par absence d'inventaire ; strictement observationnel | ✅ LIVRÉ — inventaire `tests/w15_misc_cases/inventory.txt` (3 scénarios nommés et sourcés), 4 contrats armés |
| **W15-04** | W15 | **Verrou de non-dérivabilité Multiply long** : vérifier que `multiply_wait`/`multiply_cycles` suivent la règle GBATEK `1S+mI` | `@qa-reviewer` | `test/w15-multiply-lock-contracts` · `.worktree/test-w15-multiply-lock` | `tests/w15_multiply_lock.rs` (nouveau) | `crates/gba-cpu/src/exec.rs` en lecture seule, GBATEK, table `1S+nI` intacte | 2–4 contrats `#[ignore = "WIP"]`, au moins un RED sur l'absence de verrou nominatif ; jeu de cas nommés dérivés de GBATEK (Rs nul, Rs unité, signes) sans valeur d'oracle ; gardes vertes acceptées ; journal RED avec cause imprimée | ✅ LIVRÉ — test nominatif `gbatek_multiply_long_cas_nommes`, 4 contrats du verrou armés |
| **W15-05** | W15 | **Sortie audio silencieuse** : exiger un récepteur déterministe des échantillons APU sans dépendance native | `@qa-reviewer` | `test/w15-silent-audio-contracts` · `.worktree/test-w15-silent-audio` | `tests/w15_silent_audio.rs` (nouveau) | ADR-007, dette `cpal` et `docs/roadmap/w14-cpal-provision.md`, plan W15-10, `tests/cli_audio_loop.rs` en lecture seule | 2–4 contrats `#[ignore = "WIP"]` : même drain `drain_audio_writes` avant `Apu::step(cycles)`, zéro `cpal`, `Instant`, aléatoire, allocation par échantillon ni cycle propre ; garde verte `cli_audio_loop` inchangée ; journal RED sur l'absence de récepteur | ✅ LIVRÉ — `RecepteurApuSilencieux` sérialisable dans `gba-app`, drain ADR-007 avant `Apu::step`, 3 contrats armés |
| **W15-06** | W15 | **Cadrage de la vague** : tableau des dix tickets, agents, branches, worktrees, périmètres disjoints, dépendances, portes et mode de fusion | `@architect` | `arch/w15-cadrage` · `.worktree/arch-w15-cadrage` | `docs/roadmap/backlog-vague-w15.md` (ce document) | Brief commun W15 et numérotation normative, base `origin/main = be4e668`, ADR-006 amendée | Backlog livré avant la porte A, diff strictement limité à ce fichier ; portes du brief vertes ; aucun autre fichier du dépôt modifié | ✅ LIVRÉ — cadrage livré au cadrage de la vague |
| **W15-07** | W15 | **ADR-012 — observation matérielle consignable** : décider qu'un état observé doit être produit par un chemin d'exécution avant d'être consignable | `@architect` | `arch/w15-adr-012` · `.worktree/arch-w15-adr-012` | `docs/architecture/adr/012-observation-materielle-consignable.md` (nouveau) | ADR-001, ADR-004, ADR-007, ADR-009 et ADR-011 en lecture seule ; distinction « consignable » (W14) / « alimenté » (dette ouverte) | ADR datée, statut **Accepté**, auteur `@architect` ; aucune décision existante modifiée, aucun cycle, aucune prose au futur ni compteur près d'un libellé de contrôle ; diff limité à l'ADR | ✅ LIVRÉ — ADR-012 acceptée au cadrage |
| **W15-08** | W15 | **Hygiène des croisements ADR** : ajouter un renvoi court vers ADR-012 sans déplacer de décision | `@architect` | `arch/w15-adr-hygiene` · `.worktree/arch-w15-adr-hygiene` | `docs/architecture/adr/001-contrat-machine.md`, `docs/architecture/adr/004-scheduler-open-bus-waitstates.md`, `docs/architecture/adr/007-pont-ecritures-audio.md` | ADR-012 (W15-07) pour le titre et le statut normatif ; ADR-009, ADR-010 et ADR-011 et ce backlog en lecture seule | Une ligne de croisement par ADR (contrat machine et sérialisation ; scheduler sans cycle propre ; pont d'écritures et drain) ; aucune table de cycles, signature, décision ni mode de fusion modifié ; diff limité aux trois ADR | ✅ LIVRÉ — croisements ADR livrés au cadrage |
| **W15-09** | W15 | **Plan des producteurs Time-Travel** : points d'injection de l'état réel, hors dépôt | `@dev-core` | `fix/w15-tt-producers-plan` · `.worktree/devcore-w15-tt-plan` | `/tmp/opencode/w15-tt-producers-plan.md` (**hors dépôt**, worktree laissé propre) | W15-01 en lecture seule, ADR-001, ADR-004, ADR-007, ADR-009 et ADR-011, `crates/gba-mcp/src/lib.rs`, `crates/gba-cpu/src/`, `crates/gba-mem/src/` et contrats W14 en lecture seule | Plan : capturer `IrqWindow`, dernière observation `raw_read16` et écritures en attente sans cycle, sans détourner `Bus::tick`/`read16` ; séquence TDD, garde-fous de verdict, risques de sérialisation, critères de non-calage ; aucun fichier du dépôt modifié ; escalade `@architect` si un trait `gba-core` est nécessaire | ✅ LIVRÉ — plan des producteurs Time-Travel livré hors dépôt au cadrage |
| **W15-10** | W15 | **Plan de la sortie audio silencieuse** : récepteur isolé dans `gba-app`, hors dépôt | `@dev-media` | `fix/w15-silent-audio-plan` · `.worktree/devmedia-w15-silent-plan` | `/tmp/opencode/w15-silent-audio-plan.md` (**hors dépôt**, worktree laissé propre) | W15-05 en lecture seule, ADR-007, `docs/roadmap/w14-cpal-provision.md`, `crates/gba-app/src/`, `crates/gba-cli/src/lib.rs`, `crates/gba-apu/src/` en lecture seule | Plan : même chemin de drain avant `Apu::step(cycles)`, zéro allocation par échantillon, aucun `Instant`/aléatoire/cycle propre/dépendance native, boucle `gba-cli` inchangée ; séquence TDD, risques, critères de non-régression et go/no-go ; aucun fichier du dépôt modifié | ✅ LIVRÉ — plan de la sortie audio silencieuse livré hors dépôt au cadrage |

Les livrables sont saisis comme **attendus** au cadrage ; leur état réel est
consolidé par l'orchestrateur aux portes. Aucun statut de livraison n'est
implicite dans ce tableau.

## Propriété des écritures

- **Contrats QA :** cinq fichiers disjoints, un seul écrivain par fichier —
  `tests/w15_tt_producers.rs`, `tests/w15_sio_trace.rs`,
  `tests/w15_misc_cases.rs`, `tests/w15_multiply_lock.rs` et
  `tests/w15_silent_audio.rs`. Aucun de ces agents ne touche aux suites W12/W13/W14,
  à `tests/README.md`, au LEDGER, aux scripts, aux manifestes ni à `crates/*`.
- **Documentation :** `docs/roadmap/backlog-vague-w15.md` appartient à W15-06 ;
  `docs/architecture/adr/012-observation-materielle-consignable.md` à W15-07 ;
  les ADR-001, ADR-004 et ADR-007 à W15-08. Ces surfaces ne se recouvrent pas, y compris
  en lecture-écriture différée sur une même branche. ADR-009, ADR-010 et ADR-011 restent
  intacts et ADR-012 n'est écrit que par W15-07.
- **Plans :** W15-09 et W15-10 livrent chacun un fichier hors dépôt et
  laissent leur worktree propre. Aucun des deux n'écrit dans `crates/*`,
  `docs/`, `tests/` ni dans le dépôt d'une autre manière.
- **Réservations pour l'intégration (après la porte A, tickets neufs) :**
  `crates/gba-mcp/` à `@dev-mcp` pour les producteurs Time-Travel ;
  `crates/gba-app/` à `@dev-media` pour le récepteur silencieux ; point
  d'observation éventuel dans `crates/gba-cpu/` à `@dev-core` ; toute évolution
  de `crates/gba-core/` reste à `@architect` sur une branche `arch/*` dédiée,
  avec go/no-go et escalade si un trait manquant bloque un producteur. Ces
  attributions sont distinctes, ne sont pas activées par le présent backlog et
  n'autorisent aucun changement de cycles. Aucun `dyn Bus` dans les boucles
  critiques, aucun `Arc<Mutex<…>>` croisé, dispatch statique `<B: Bus>` et
  ordonnanceur central conservés.
- **Garde-fous :** retrait des `#[ignore]` ciblés uniquement après livraison et
  décision humaine ; LEDGER régénéré une seule fois par la vague depuis les
  deux journaux de verdict réels ; `GBA_DIFF_BASE=integ/w15` sur chaque branche
  d'implémentation pour que le diff ne contienne que son ticket ; aucun
  compteur de contrôle recopié près d'un libellé de gate, de check ou de
  vérification.

## Dépendances et points de go/no-go

- **W15-01 → W15-07 / W15-09.** Les contrats s'écrivent contre les champs
  consignables livrés W14 et la décision ADR-012 ; le plan W15-09 est une entrée
  de la séquence TDD ultérieure, pas un droit d'écrire `gba-mcp` ni `gba-cpu`.
  Aucun producteur automatisé n'est implémenté avant la porte A. Si aucun
  chemin public ne permet d'observer l'état réel, le contrat échoue pour cause
  matérielle et l'escalade suit la règle des trois tentatives.
- **W15-02 → infirmation W14-03.** La table `1S+nI` et la colonne `expected`
  sont hors d'atteinte : ce ticket fournit une **méthode d'observation**, pas
  des cycles. Un point d'observation sans allocation est un contrat ; son
  implémentation éventuelle, après la porte A, reste dans un ticket dédié, sans
  modifier le modèle de cycles et sans annoncer de gain.
- **W15-03 / W15-04 → GBATEK.** L'inventaire Misc et le verrou Multiply long
  sont strictement observationnels : provenance et règles nommées, sans
  valeur d'oracle ni ajustement empirique. Une dérive matérielle neuve, si elle
  apparaît, exige un ticket de cycles distinct et une porte humaine ; elle ne
  peut pas être greffée sur ces contrats.
- **W15-05 → W15-10 / dette `cpal`.** La sortie silencieuse est
  déterministe et sans dépendance native ; la boucle `gba-cli` et la garde
  `tests/cli_audio_loop.rs` restent inchangées. Le plan W15-10 précise le
  récepteur, sans autoriser d'écrire `gba-app` ni `gba-apu` dans cette phase.
- **W15-06 / W15-07 / W15-08 / W15-09 / W15-10 → porte A.** Ce sont des
  livrables de cadrage, de décision ou de plan : aucun ne modifie
  d'implémentation, de manifeste ni de comportement matériel. Dans la PR A,
  W15-07 est fusionné avant W15-08 pour éviter un croisement pendant ; W15-08
  ne modifie aucune décision d'ADR. Si un choix structurant apparaît, il
  relève d'une ADR nouvelle écrite par `@architect` dans un ticket distinct.
- **Escalade.** Une surface contractuelle non couverte, révélée par un RED
  invalide ou un blocage de contrat (notamment un trait `gba-core` manquant),
  suit la règle des trois tentatives puis est documentée à l'orchestrateur. Le
  Chef de Projet peut décider une PR de contrats complémentaire fusionnée avant
  l'implémentation concernée ; cela n'ajoute pas de porte ordinaire à la vague.

## Portes humaines et séquence

1. **PR A de contrats et de cadrage — `test/w15-contracts`.** Elle regroupe les
   suites WIP de W15-01 à W15-05, le cadrage W15-06, l'ADR-012 W15-07 et les
   croisements W15-08 (W15-07 avant W15-08). Les plans hors dépôt W15-09 et
   W15-10 sont fournis comme preuves sans être commités. Chaque contrat QA
   porte son journal RED `--ignored --nocapture`. Portes exigées avant la PR,
   puis rejouées par l'orchestrateur : `cargo fmt --all -- --check`,
   `./scripts/gate.sh`, `./scripts/check-doc-drift.sh`, `git diff --check`. Sur
   les branches `feat/*`/`fix/*`, l'orchestrateur joue aussi
   `GBA_DIFF_BASE=origin/main ./scripts/check-perimeter.sh` et
   `check-branch-integrity.sh` ; sur les branches `arch/*`, ces contrôles
   sont sans objet. Le Chef de Projet fusionne sur `main` avant tout code ;
   aucun sous-agent ne franchit cette porte.
2. **Branche d'intégration — `integ/w15`.** Créée depuis `origin/main` après la
   PR A. Chaque implémentation ultérieure part d'une branche `feat/*` ou
   `fix/*` propre, avec un sous-agent neuf et un brief répétant les
   interdictions, en particulier l'invariant zéro ticket de cycles. Avant
   chaque fusion dans `integ/w15`, l'orchestrateur rejoue le gate, le contrôle
   de périmètre avec `GBA_DIFF_BASE=integ/w15`, le contrôle d'intégrité et le
   verdict matériel avant/après, puis effectue un commit de fusion dédié
   (`--no-ff`) en consignant l'attribution par ticket. Le verdict reste mesuré
   par ticket, jamais agrégé ; aucun gain n'est annoncé dans un message de
   fusion ni dans la prose.
3. **PR B d'intégration — `integ/w15` vers `main`.** Audit `@qa-reviewer` sur
   le diff complet, LEDGER régénéré depuis les deux journaux de verdict réels,
   puis fusion humaine en **Pull request / merge-commit** : c'est la deuxième
   porte. Aucun `push`, aucune PR et aucun merge depuis un sous-agent ; un
   gate vert ne vaut pas autorisation de fusionner. Les worktrees de ticket
   sont supprimés par l'orchestrateur après leur fusion, jamais par les agents.

## Critères d'acceptation de la vague W15

- Deux portes humaines franchies uniquement par le Chef de Projet ; mode de
  fusion conservé : **Pull request / merge-commit**.
- Un seul écrivain par fichier ou par crate ; dix worktrees distincts sous
  `.worktree/` ; **zéro ticket de cycles** : aucun modèle de cycles, aucun
  `gba-cpu`/`gba-mem` modifié avant la porte A, aucune valeur d'oracle, ancre
  de score, offset plat ou special-casing `suite.gba`/PC/`KEY_A`.
- Portes du brief vertes, rejouées par l'orchestrateur sur chaque branche ;
  verdict matériel mesuré par ticket et enregistré seulement dans le LEDGER
  généré depuis les journaux ; aucun compteur de contrôle recopié dans la
  prose ni près d'un libellé de gate, de check ou de vérification.
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP,
  aucun ajustement empirique, aucun gain annoncé, aucune table `1S+nI`
  altérée, aucune colonne `expected` recopiée.
- Zéro `.unwrap()`, `.expect()`, `panic!()`, `unsafe`, `Instant` ni aléatoire
  ajouté dans `crates/*` ; dispatch statique et ordonnanceur central conservés ;
  GBATEK reste la source de vérité matérielle.

**Phrase de cadrage :** écrire d'abord les contrats d'observation et les
décisions de traçabilité sur des périmètres disjoints, sans aucun ticket de
cycles, puis laisser les deux portes humaines décider de toute implémentation ;
les dettes W14 restent ouvertes et le verdict n'est enregistré que par le
LEDGER généré depuis les journaux réels.


## Livraison W15

Les statuts du tableau font foi de l'état réel intégré dans `integ/w15` ; les
paragraphes de cadrage ci-dessus décrivent l'état d'entrée de la vague. Les dix
tickets sont livrés, sur des périmètres disjoints et avec un seul écrivain par
fichier ou par crate. Aucun contrat d'ajustement, aucune valeur d'oracle, aucune
ancre de score, aucun offset plat ni special-casing n'a été introduit.

### Verdict et LEDGER

Le verdict 14 suites a été rejoué avant/après sur `integ/w15` depuis les journaux
réels `/tmp/opencode/verdict-w15-avant.log` et
`/tmp/opencode/verdict-w15-final.log` : table par suite, `TOTAL` et PC final
strictement inchangés, ni gain ni régression. Aucune valeur de verdict n'est
recopiée ici ni dans un libellé de gate, de check ou de vérification. La table
avant/après et le marqueur `VERDICT:SHA256` ont été générés une seule fois à
partir de ces deux journaux, dans la section LEDGER de `tests/README.md`
(source unique), où le marqueur est présent.

### Dettes et garde-fous

- **SIO Normal :** dette ouverte conservée — W14-03 reste NO-GO / ESCALADE, sans
  dérive ni contrat ; toute reprise exige une dérive neuve et une porte humaine.
- **`cpal` :** dette ouverte conservée — indisponible dans l'environnement,
  sortie silencieuse recommandée, aucun manifeste touché.
- **Producteurs automatiques :** dette de l'audit W14 non entièrement soldée :
  finding 4 traité par un relais hôte — observation produite par le chemin hôte
  puis consignée via `params` ; W15-05 livre le consommateur hôte, pas la
  consignation MCP automatique ; un producteur automatique embarqué reste à
  cadrer séparément.
- **Gardes :** quatre gardes initialement ignorées (trois Multiply, une audio)
  sont armées et intégrées dans `integ/w15` ; tous les contrats W15 sont verts
  et ne portent plus `#[ignore]`.
- **Invariant de cycles :** zéro ticket de cycles ; W15-02 ajoute un point
  d'observation public sans modifier le calcul des cycles (bloc de calcul au
  hash identique, aucune ligne de calcul de cycles supprimée ; seules 3 lignes
  de ré-export reflowées dans `lib.rs`). Aucun calage, aucun `+22`, aucune
  assertion existante modifiée et aucune table `1S+nI` altérée.

Le mode de fusion reste **Pull request / merge-commit** : les livraisons passent
par `integ/w15` et les deux portes humaines, sans `push`, PR ni merge depuis un
sous-agent. Aucun compteur de gate n'est modifié et aucun gain n'est annoncé.

## Note de suite W16

W16 reprend les dettes ouvertes — SIO Normal, `cpal` et producteur machine
embarqué — avec la méthode de mesure différentielle instruction par instruction
de l'ADR-013, et **zéro ticket de cycles** : aucun modèle de cycles n'est modifié
et aucune divergence observée n'autorise d'ajustement sans dérive neuve et porte
humaine dédiée. Cette note ne modifie ni un statut de ticket W15, ni une valeur
de verdict ; aucun gain n'est annoncé et le LEDGER généré reste la source unique
des mesures.
