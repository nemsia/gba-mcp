# Backlog — Vague W20 (qualification d'une cause matérielle sourcée, cohérence documentaire, zéro ticket de cycles)

Base au cadrage : `main = 8592557` (fin W19). Les dix worktrees sont créés sous
`.worktree/<nom>` (répertoire ignoré par git) ; chaque ticket a sa branche, son
sous-agent neuf et son brief prescriptif. La numérotation du tableau ci-dessous
est **normative** : elle fait foi pour rattacher chaque livrable à son ticket,
indépendamment des libellés de branches de fusion. Règles applicables : GBATEK
comme source de vérité matérielle, ADR-003 (ROM non versionnées, verdict non
recopié), ADR-006 amendée (vagues et concurrence par périmètres disjoints),
ADR-007 (pont d'écritures audio), ADR-012 (observation matérielle consignable),
ADR-013 (mesure différentielle instruction par instruction), ADR-014
(environnement reproductible de mesure), ADR-015 (ticket de cycles conditionnel)
et ADR-016 (écart structurel du modèle BIOS HLE, investigation ouverte).

La décision humaine d'ouvrir une investigation distincte du modèle BIOS HLE est
enregistrée ; elle n'est pas un droit de correctif. Aucun contrat n'est armé
définitivement par ce cadrage, aucune implémentation métier n'est écrite dans
`crates/gba-cpu/`, `crates/gba-mem/`, `crates/gba-ppu/`, `crates/gba-apu/`,
`crates/gba-app/`, `crates/gba-cli/` ni `crates/gba-mcp/`, aucun changement
n'est apporté à `crates/gba-core/`, aux manifestes, à `Cargo.lock`, aux scripts,
à la CI, aux ROM ni au verdict. Le mode de fusion retenu reste **Pull request /
merge-commit**, avec deux portes humaines ; aucun sous-agent ne pousse, n'ouvre
de PR et ne fusionne. Chaque agent s'arrête avant la porte humaine.

## Admissibilité et état d'entrée

- **Décision humaine enregistrée avant le cadrage :** une investigation distincte
  du modèle BIOS HLE est ouverte (ADR-016). La divergence reste `unclassified`
  au sens de l'ADR-015 : l'écart structurel entre le HLE `Halt` et le BIOS
  interprété n'établit aucune cause matérielle localisée par GBATEK ni par un
  fichier source épinglé décrivant le chemin exécuté.
- **NO-GO HLE maintenu :** aucun ticket de cycles n'est ouvert dans W20. Le
  NO-GO ne peut être levé qu'après les quatre preuves cumulatives de l'ADR-015 —
  trace instrumentée reproductible, première divergence structurée, cause
  matérielle localisée par source et contrat QA RED portant cette cause — puis
  une porte humaine dédiée distincte des deux portes de la vague. La cause
  sourcée et le contrat RED font encore défaut à l'entrée de W20 ; l'absence
  d'une seule preuve interdit tout code de cycles. Un gate vert ne remplace ni
  une preuve ni la porte.
- **Livré avant la vague :** contrats et rapports W18/W19, ADR-014, ADR-015 et
  ADR-016, croisements, plans hors dépôt, trace instrumentée et gardes de
  verrou. Aucune branche W19 n'est réactivée : les dix tickets partent de
  `main`, pas d'un worktree ni d'un commit de W19.
- **Dettes conservées telles quelles, comme entrées de cadrage et non comme
  valeurs :** déficit SIO Normal (NO-GO / ESCALADE, sans dérive ni contrat),
  divergence HLE `unclassified`. Avant la porte G1, désormais ouverte et
  consignée dans la synthèse finale, `cpal` était livré en dépendance
  optionnelle derrière la feature `audio`, **non activé par défaut**, avec
  repli silencieux déterministe. Ce sont des diagnostics : aucune valeur d'oracle,
  ancre de score, ancre de cycles, offset plat ni gain n'en est déduit ici.
- **Invariant de cycles — zéro ticket de cycles dans W20 :** aucun des dix
  tickets n'est habilité à modifier le modèle de cycles de `gba-cpu`/`gba-mem`
  ni un modèle de waitstates. `crates/gba-cpu/` et `crates/gba-mem/` sont
  uniquement en lecture, y compris pour les plans hors dépôt. Les livrables
  sont un cadrage, une décision, des croisements, des contrats, des plans et un
  inventaire : ni valeur d'oracle, ni colonne `expected`, ni ajustement
  empirique, ni offset plat, ni ancre de score, ni special-casing de suite, de
  PC ou de touche, ni assertion existante modifiée. En application de l'ADR-003,
  aucune lecture de `roms/` n'a lieu à l'exécution des tests ou des benches.
- **Immuabilité :** la table `1S+nI` et `tests/cpu_halt_irq.rs` restent
  immuables ; ce sont des contraintes déjà dérivées, pas des valeurs
  ajustables. Le `Scheduler` reste l'unique horloge, le dispatch reste statique
  `<B: Bus>` sans `dyn Bus` ni `Arc<Mutex<...>>`, et le sens de dépendance reste
  `gba-cpu`/`gba-mem`/`gba-ppu`/`gba-apu`/`gba-mcp` → `gba-core`. Aucun
  `.unwrap()`, `.expect()`, `panic!`, `unsafe`, accès à l'horloge système ni
  tirage aléatoire n'est introduit dans `crates/*`.
- **Verdict :** l'orchestrateur seul lance et rejoue le verdict de référence ;
  aucun agent de ticket ne le lance ni ne recopie une valeur de verdict, un PC,
  un compteur ou un gain dans une assertion, un libellé de contrôle ou la prose.
  Le verdict est enregistré uniquement dans la section LEDGER générée une fois
  par la vague dans `tests/README.md`, depuis les deux journaux réels. Aucun
  gain n'est annoncé.
- **Concurrence :** les dix worktrees sont distincts et les périmètres
  d'écriture disjoints ; plusieurs tickets peuvent avancer en parallèle avec un
  sous-agent neuf et un brief répétant les interdictions. Un seul écrivain par
  fichier, artefact hors dépôt ou crate, y compris en lecture-écriture différée
  sur une même branche. La concurrence ne dispense ni du re-run des contrôles
  par l'orchestrateur, ni de l'attribution par ticket, ni des deux portes
  humaines.

## Tickets

| ID | Ticket | Agent | Branche · worktree | Périmètre d'écriture exclusif | Dépendances / entrées | Livrable attendu et preuve | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **W20-01** | **Cadrage normatif de la vague** : tableau des dix tickets, agents, branches, worktrees, périmètres, dépendances, portes et mode de fusion | `@architect` | `arch/w20-cadrage` · `.worktree/arch-w20-cadrage` | `docs/roadmap/backlog-vague-w20.md` (ce document) | Brief W20-01 et numérotation normative, base `main = 8592557`, ADR-006 amendée, état W19 en lecture seule | Backlog livré avant la PR A, diff strictement limité à ce fichier : dix tickets dont zéro ticket de cycles, un seul écrivain par fichier, NO-GO HLE maintenu, quatre preuves cumulatives et porte humaine dédiée rappelées, deux portes humaines de vague, dettes conservées, `cpal` optionnel non activé par défaut avant la porte G1, désormais ouverte et consignée dans la synthèse finale. Aucune valeur de verdict, ancre de score, offset ni gain ; portes du brief vertes | ✅ LIVRÉ — cadrage normatif livré : tableau, périmètres disjoints et deux portes humaines consignés, zéro ticket de cycles. |
| **W20-02** | **ADR-017 — qualification d'une cause matérielle sourcée** : définir ce qui constitue la troisième preuve sans la déclarer présente | `@architect` | `arch/w20-adr-017` · `.worktree/arch-w20-adr-017` | `docs/architecture/adr/017-qualification-cause-materielle.md` (nouveau) | ADR-015 §1 (cause localisée par source), ADR-016 §1–3 (classification `unclassified`, investigation ouverte), ADR-003/013/014 en lecture seule ; GBATEK comme source de vérité | ADR datée, statut **Accepté**, auteur `@architect` : critères de qualification d'une cause matérielle sourcée (entrée GBATEK ou fichier source épinglé décrivant le chemin exécuté), exclusion de la colonne `expected`, des ancres de verdict, des constantes de calage et de tout special-casing, distinction entre écart reproductible/structurel et cause sourcée. La qualification ne constate pas la preuve, ne lève pas le NO-GO, n'autorise aucun code de cycles ni changement de table `1S+nI` ou de `tests/cpu_halt_irq.rs`, n'altère aucune décision antérieure et n'annonce aucun gain. Aucune valeur de cycles, ancre, offset ni compteur de contrôle ; diff limité à l'ADR | ✅ LIVRÉ — ADR-017 acceptée : qualification d'une cause sourcée sans déclarer la preuve acquise. |
| **W20-03** | **Croisement ADR-016 ↔ ADR-017** : renvoyer à la qualification sans déplacer le `unclassified` ni la porte | `@architect` | `arch/w20-crossrefs` · `.worktree/arch-w20-crossrefs` | `docs/architecture/adr/016-modele-bios-hle.md`, `docs/architecture/adr/015-ticket-cycles-conditionnel.md`, `docs/roadmap/backlog-vague-w19.md` | ADR-017 (W20-02) livrée puis fusionnée ; ADR-015/016 et ce backlog en lecture seule ; dettes W19 conservées | Croisements courts : ADR-016 renvoie à ADR-017 pour la qualification d'une cause sourcée sans changer sa classification ni créer de droit de correctif ; ADR-015 renvoie à ADR-017 comme critère de la cause localisée par source sans modifier les quatre preuves ni la porte humaine dédiée ; note de suite W20 dans le backlog W19 (cause sourcée, cohérence documentaire, zéro ticket de cycles, dettes conservées). Aucun statut W19 modifié, aucune valeur recopiée, aucune décision déplacée ; diff limité aux trois fichiers | ✅ LIVRÉ — croisements ADR-016 ↔ ADR-017 et note de suite W19 livrés, sans déplacer `unclassified` ni la porte. |
| **W20-04** | **Contrat QA RED de cause sourcée** : exiger la qualification avant tout correctif sans fabriquer de cause | `@qa-reviewer` | `test/w20-cause-sourcee` · `.worktree/test-w20-cause-sourcee` | `tests/w20_cause_sourcee.rs` (nouveau) | ADR-017 (W20-02), ADR-015 §1 preuves 3 et 4, ADR-016 classification, rapport d'investigation W19 et artefacts hors dépôt en lecture seule ; table `1S+nI` immuable | 2–3 contrats `#[ignore = "WIP"]` dont au moins un RED portant l'exigence de cause sourcée définie par ADR-017 : échec sur l'absence de qualification constatée, journal `--ignored --nocapture` (code 101), compilation intacte. Aucune cause inventée, aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP, aucune valeur d'oracle, ancre, offset ni colonne `expected` recopiée, aucune lecture de `roms/` à l'exécution, verdict non lancé. Le RED ne constitue ni la preuve de cause sourcée ni le contrat RED de l'ADR-015 et ne lève pas le NO-GO ; zéro ticket de cycles | ✅ LIVRÉ — contrat RED livré et volontairement maintenu `#[ignore = "WIP"]` : aucune cause fabriquée, preuve de l'ADR-015 non fournie. |
| **W20-05** | **Verrou QA vert « pas de cycle depuis HLE »** : constater l'état réel sans fabriquer de preuve | `@qa-reviewer` | `test/w20-no-cycle-lock` · `.worktree/test-w20-no-cycle-lock` | `tests/w20_no_cycle_lock.rs` (nouveau) | État de `main` : `crates/gba-cpu/`, `crates/gba-mem/`, table `1S+nI`, `tests/cpu_halt_irq.rs`, ADR-015/016/017 et backlogs W19/W20 en lecture seule | 2–4 contrats de verrou vérifiant en lecture seule l'absence de changement de modèle de cycles depuis la divergence HLE, l'immuabilité de la table `1S+nI` et de `tests/cpu_halt_irq.rs`, le NO-GO consigné, les quatre preuves cumulatives requises par l'ADR-015, le maintien de `unclassified` et l'absence de droit de correctif dans ADR-017. Si une lacune réelle existe : au moins un RED et rapport explicite ; sinon des gardes vertes et un rapport explicite — jamais de RED fabriqué. Aucune valeur de verdict, score, ancre ni offset ; aucune assertion existante modifiée, verdict non lancé, zéro ticket de cycles | ✅ LIVRÉ — verrou livré, gardes vertes sur l'absence de cycles depuis HLE, sans preuve fabriquée. |
| **W20-06** | **Contrat QA de cohérence documentaire** : vérifier les invariants énoncés sans toucher aux documents ni aux libellés de contrôle | `@qa-reviewer` | `test/w20-doc-consistency` · `.worktree/test-w20-doc-consistency` | `tests/w20_doc_consistency.rs` (nouveau) | ADR-003/006/007/012/013/014/015/016/017, backlogs W19/W20 et `docs/AGENTS.md` en lecture seule ; libellés et décomptes des contrôles appartiennent aux scripts | 2–3 contrats vérifiant en lecture seule la cohérence documentaire : ADR-017 datée et acceptée, croisements ADR-015/016 présents, numérotation W20 normative et un seul écrivain par fichier, NO-GO maintenu, zéro ticket de cycles, mode **Pull request / merge-commit** et deux portes humaines, `cpal` optionnel non activé par défaut avant la porte G1, désormais ouverte et consignée dans la synthèse finale, dettes SIO Normal et HLE conservées. Aucune valeur de verdict, ancre, offset, compteur de contrôle, ni modification de doc, script, manifeste, CI ou assertion existante ; RED uniquement sur une lacune réelle constatée, jamais fabriqué | ✅ LIVRÉ — contrat de cohérence documentaire armé, contrôles verts et aucun `#[ignore]` résiduel sur cette surface. |
| **W20-07** | **Plan d'investigation instruction par instruction hors dépôt** : préparer la qualification sourcée sans toucher aux cycles | `@dev-core` | `fix/cpu-w20-investigation-plan` · `.worktree/devcore-w20-plan` | `/tmp/opencode/w20-investigation-plan.md` (**hors dépôt**, worktree laissé propre) | `crates/gba-cpu/src/` et `crates/gba-mem/src/` en lecture seule (chemin HLE, fenêtre IRQ, descripteur) ; traces et rapports W19, ADR-013/014/015/016/017 | Protocole d'investigation de la divergence par appariement instruction par instruction via `InstructionObservation` et la trace de référence, en vue d'une cause matérielle sourcée au sens de l'ADR-017 : quatre preuves cumulatives, séquence TDD, critères de non-régression du verdict et go/no-go. Aucun cycle modifié, aucun outil installé, aucune lecture de `roms/` à l'exécution, aucune valeur d'oracle ni calage, aucun code, test, manifeste ni fichier du dépôt modifié ; rapport du chemin du plan et résumé court | ✅ LIVRÉ — plan d'investigation hors dépôt livré, aucun fichier du dépôt modifié. |
| **W20-08** | **Plan de traçabilité déterministe via l'outillage MCP hors dépôt** : rendre la mesure retraçable sans injecter d'observation | `@dev-mcp` | `fix/mcp-w20-trace-plan` · `.worktree/devmcp-w20-trace-plan` | `/tmp/opencode/w20-mcp-trace-plan.md` (**hors dépôt**, worktree laissé propre) | `crates/gba-mcp/` en lecture seule ; contrat `Machine: Savestate` (ADR-001), ADR-012/013/014, plan W20-07 et artefacts hors dépôt en lecture seule | Protocole de traçabilité déterministe des observations via l'outillage MCP : état sérialisable, séquence d'entrées et frontière d'arrêt reproductibles, provenance de la mesure, sans horloge système ni tirage aléatoire, sans observation fabriquée, sans cycle injecté, sans extension de `gba-core`, sans changement de manifeste ni de CI et sans verdict. Critères de non-régression et go/no-go ; aucun fichier du dépôt modifié ; rapport du chemin du plan et résumé court | ✅ LIVRÉ — plan de traçabilité MCP hors dépôt livré, aucun fichier du dépôt modifié. |
| **W20-09** | **Inventaire en lecture seule des commentaires périmés** : recenser sans corriger ni fabriquer de RED | `@qa-reviewer` | `test/w20-stale-comments` · `.worktree/qa-w20-stale-comments` | `/tmp/opencode/w20-stale-comments.md` (**hors dépôt**, worktree laissé propre ; aucun fichier du dépôt modifié) | `docs/`, `tests/`, `benches/` et `crates/*` en lecture seule ; retours W19 et backlog W20 | Inventaire des commentaires observés comme périmés, localisés par chemin et par nature (texte décrivant un contrat WIP alors qu'il est armé, prose décrivant un état dépassé), avec recommandations laissées à une décision distincte. Aucun commentaire corrigé, aucune assertion modifiée, aucun `#[ignore]` ajouté, aucun RED fabriqué, aucune valeur de verdict ni ancre recopiée ; rapport du chemin de l'inventaire et résumé court | ✅ LIVRÉ — inventaire des commentaires périmés hors dépôt livré, aucune correction appliquée. |
| **W20-10** | **Plan de non-régression audio/APU hors dépôt** : préserver le pont d'écritures et le repli déterministe | `@dev-media` | `fix/apu-w20-non-regression-plan` · `.worktree/devmedia-w20-plan` | `/tmp/opencode/w20-apu-non-regression.md` (**hors dépôt**, worktree laissé propre) | `crates/gba-apu/`, `crates/gba-ppu/`, `crates/gba-app/` en lecture seule ; ADR-007, ADR-014, dette `cpal` optionnel non activé par défaut avant la porte G1, désormais ouverte et consignée dans la synthèse finale | Protocole de non-régression audio/APU : drain avant `Apu::step` à sa frontière de trame, repli silencieux déterministe si l'outillage manque, `cpal` conservé optionnel et non activé par défaut avant la porte G1, désormais ouverte et consignée dans la synthèse finale, vérifications ADR-007. Aucun manifeste, `Cargo.lock`, CI, paquet, dépendance native, test ni code du dépôt modifié, aucun verdict ni gain annoncé ; séquence TDD, risques et go/no-go ; rapport du chemin du plan et résumé court | ✅ LIVRÉ — plan de non-régression audio/APU hors dépôt livré, aucun manifeste ni code modifié. |

Les livrables ont été saisis comme **attendus** au cadrage ; la colonne Statut
ci-dessus consolide leur état réel observé dans `integ/w20`. Aucun statut de
livraison n'est implicite dans les autres colonnes.

## Propriété des écritures

- **Documentation :** `docs/roadmap/backlog-vague-w20.md` appartient à W20-01 ;
  `docs/architecture/adr/017-qualification-cause-materielle.md` à
  W20-02 ; `docs/architecture/adr/016-modele-bios-hle.md`,
  `docs/architecture/adr/015-ticket-cycles-conditionnel.md` et
  `docs/roadmap/backlog-vague-w19.md` à W20-03. Ces surfaces ne se recouvrent
  pas, y compris en lecture-écriture différée sur une même branche. ADR-017
  n'est écrite que par W20-02 ; le backlog W20 n'est écrit que par W20-01 ;
  W20-03 est fusionné après W20-02.
- **Contrats QA :** trois surfaces disjointes, un seul écrivain par fichier —
  `tests/w20_cause_sourcee.rs` (W20-04), `tests/w20_no_cycle_lock.rs` (W20-05),
  `tests/w20_doc_consistency.rs` (W20-06). Aucun de ces agents ne touche aux
  suites antérieures, à `tests/README.md`, au LEDGER, aux scripts, aux
  manifestes, aux benches ni à `crates/*`.
- **Artefacts hors dépôt :** W20-07 possède son plan d'investigation, W20-08
  son plan de traçabilité, W20-09 son inventaire et W20-10 son plan de
  non-régression audio/APU. Chacun laisse son worktree propre : aucun de ces
  agents n'écrit dans `crates/*`, `docs/`, `tests/`, `benches/`, dans les
  manifestes, dans `.github/` ni dans le dépôt d'une autre manière. Les traces,
  rapports et outils déjà provisionnés sont lus en lecture seule, jamais
  modifiés, et `roms/` n'est jamais lu à l'exécution des tests ou des benches.
- **Surfaces réservées, non activées par W20 :** `crates/gba-core/` reste à
  `@architect` sur une branche `arch/*` et une décision distincte, avec
  escalade si un trait manquant bloque un producteur ; `crates/gba-cpu/` et
  `crates/gba-mem/` restent à `@dev-core` mais aucun ticket de cycles n'est
  ouvert ; `.github/`, `Cargo.toml` et `Cargo.lock` restent gelés dans cette
  vague, `cpal` demeurant optionnel et non activé par défaut avant la porte G1,
  désormais ouverte et consignée dans la synthèse finale ; le verdict et le
  LEDGER appartiennent à l'orchestrateur. Aucun `dyn Bus` dans les boucles
  critiques, aucun `Arc<Mutex<...>>` croisé, dispatch statique `<B: Bus>` et
  ordonnanceur central conservés.
- **Garde-fous :** retrait des `#[ignore]` ciblés uniquement après livraison et
  décision humaine ; aucun `#[ignore]` ajouté hors WIP ; aucune assertion
  existante modifiée ; aucun compteur de contrôle recopié près d'un libellé de
  gate, de check ou de vérification ; zéro `.unwrap()`, `.expect()`,
  `panic!()`, `unsafe`, `Instant` ni aléatoire ajouté dans `crates/*`.

## Dépendances et points de go/no-go

- **W20-01 → brief W20-01 et état W19.** Cadrage livré avant la PR A ; il ne
  constate aucune preuve, n'arme aucun contrat et ne franchit aucune porte.
- **W20-02 → ADR-015 §1 et ADR-016.** L'ADR-017 définit la qualification de la
  cause sourcée sans déclarer la troisième preuve présente, sans modifier le
  `unclassified` et sans créer de droit de correctif ; le NO-GO reste entier.
- **W20-03 → ADR-017 (W20-02) fusionnée avant W20-03.** Les croisements ne
  déplacent ni une décision d'ADR, ni un statut de ticket, ni une dette ; ils
  ne recopient aucune valeur de mesure.
- **W20-04 → ADR-017 et état réel de l'absence de cause sourcée.** Le RED porte
  l'exigence de qualification constatée absente : il n'invente pas de cause et
  ne fournit pas la preuve manquante. Aucun ajustement empirique n'est tenté.
- **W20-05 → état de `main`.** Le verrou constate l'état réel en lecture seule ;
  une lacune réelle donne un RED documenté, son absence donne des gardes vertes
  et un rapport explicite. Les croisements W20-03 ne déplacent ni la décision
  ni le statut : le verrou reste valable avant et après eux.
- **W20-06 → documents normatifs en lecture seule.** La cohérence est vérifiée
  sans modifier les documents, les scripts ni les libellés de contrôle ; un RED
  n'est écrit que sur une lacune réellement observée.
- **W20-07 / W20-08 / W20-09 / W20-10 → PR A.** Cadrage, décision, croisements,
  contrats et artefacts hors dépôt : aucun n'implémente de comportement
  matériel, de cycle, de manifeste ni de CI. Les plans et l'inventaire sont
  fournis comme preuves, sans être commités.
- **Ticket de cycles conditionnel.** Aucun ticket de cycles n'est ouvert dans
  W20. Les quatre preuves cumulatives de l'ADR-015, une cause matérielle sourcée
  qualifiée au sens de l'ADR-017, un contrat QA RED portant cette cause et une
  porte humaine dédiée restent requis pour ouvrir, hors des dix numérotés ici,
  un ticket neuf avec sous-agent propre et brief répétant l'interdiction de
  calage. Aucun code de cycles n'est écrit dans W20 ; la dette SIO Normal
  demeure NO-GO / ESCALADE.
- **Escalade.** Une surface contractuelle non couverte, un RED invalide, un
  blocage de contrat (notamment un trait `gba-core` manquant) ou l'épuisement
  des trois tentatives d'une chaîne d'outils suit la règle des trois tentatives
  puis est documenté à l'orchestrateur : arrêt des contournements, symptôme
  exact et hypothèse d'origine, escalade vers `@architect` pour un contrat
  `gba-core` ou vers le Chef de Projet. Aucun quatrième contournement ni calage
  n'est admis.

## Portes humaines et séquence

1. **PR A de cadrage, de décision, de croisements et de contrats —
   `test/w20-contracts`.** Elle regroupe W20-01, W20-02, W20-03, les suites WIP
   de W20-04, W20-05 et W20-06, et fournit comme preuves les artefacts hors
   dépôt de W20-07 à W20-10, sans les committer. W20-02 est fusionné avant
   W20-03 pour éviter un croisement pendant ; aucune décision d'ADR n'est
   déplacée. Les contrats portant un RED fournissent leur journal
   `--ignored --nocapture` sur une lacune réelle, compilation intacte. Portes
   exigées avant la PR puis rejouées par l'orchestrateur : `cargo fmt --all --
   --check`, `./scripts/gate.sh`, `./scripts/check-doc-drift.sh`,
   `git diff --check`. Sur les branches `feat/*`/`fix/*`, l'orchestrateur joue
   aussi `GBA_DIFF_BASE=main ./scripts/check-perimeter.sh` et
   `check-branch-integrity.sh` ; sur les branches `arch/*`, ces contrôles de
   périmètre et d'intégrité sont sans objet. Le Chef de Projet fusionne sur
   `main` avant tout code : c'est la première porte humaine.
2. **PR B d'intégration — `integ/w20` vers `main`.** Créée depuis `main` après
   la PR A, la branche d'intégration reçoit les livrables de la vague par des
   commits de fusion dédiés de l'orchestrateur, chacun précédé du re-run des
   contrôles, du contrôle de périmètre avec la base `integ/w20` selon ADR-006,
   du contrôle d'intégrité et du verdict matériel mesuré par ticket. Le verdict
   n'est jamais agrégé ni annoncé comme un gain. Audit `@qa-reviewer` sur le
   diff complet, LEDGER régénéré une seule fois depuis les deux journaux de
   verdict réels, puis fusion humaine en **Pull request / merge-commit** : c'est
   la deuxième porte humaine. Aucun `push`, aucune PR et aucun merge depuis un
   sous-agent ; un contrôle vert ne vaut pas autorisation de fusionner. Les
   worktrees de ticket sont supprimés par l'orchestrateur après leur fusion,
   jamais par les agents. La porte dédiée de l'ADR-015 pour un ticket de cycles
   n'est pas activée par W20 et ne fait pas partie de ces deux portes.

## Critères d'acceptation de la vague W20

- Deux portes humaines franchies uniquement par le Chef de Projet ; mode de
  fusion conservé : **Pull request / merge-commit**.
- Un seul écrivain par fichier, artefact hors dépôt ou crate ; dix worktrees
  distincts sous `.worktree/` ; **zéro ticket de cycles** : aucun modèle de
  cycles modifié, aucun `gba-cpu`/`gba-mem` écrit, aucune valeur d'oracle, ancre
  de score, offset plat ni special-casing de suite, de PC ou de touche. La
  divergence HLE reste `unclassified` ; tout ticket SIO éventuel reste
  conditionnel aux quatre preuves de l'ADR-015, à la qualification de l'ADR-017,
  à un contrat QA RED portant la cause et à une porte humaine dédiée avant tout
  code.
- NO-GO HLE maintenu : la cause sourcée et le contrat RED font défaut à
  l'entrée de W20 ; aucun correctif, aucun calage et aucun gain annoncé. Table
  `1S+nI` et `tests/cpu_halt_irq.rs` immuables.
- Aucun changement de `crates/gba-core/`, de manifeste, de `Cargo.lock`, de
  script, de CI, de ROM ni de verdict ; avant la porte G1, désormais ouverte et
  consignée dans la synthèse finale, `cpal` restait optionnel et non activé par
  défaut ; aucune lecture de `roms/` à l'exécution des tests ou des benches.
- Portes du brief rejouées par l'orchestrateur sur chaque branche ; verdict
  matériel mesuré par ticket et enregistré seulement dans le LEDGER généré
  depuis les deux journaux réels ; aucun compteur de contrôle recopié dans la
  prose ni près d'un libellé de gate, de check ou de vérification.
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP, aucun
  ajustement empirique, aucune colonne `expected` recopiée, aucune valeur de
  verdict ni ancre de score réintroduite. Zéro `.unwrap()`, `.expect()`,
  `panic!()`, `unsafe`, `Instant` ni aléatoire ajouté dans `crates/*` ; dispatch
  statique et ordonnanceur central conservés ; GBATEK reste la source de vérité
  matérielle.
- Dettes conservées : SIO Normal NO-GO / ESCALADE, divergence HLE
  `unclassified`. Avant la porte G1, désormais ouverte et consignée dans la
  synthèse finale, `cpal` était optionnel et non activé par défaut. Aucune dette
  n'est soldée par une valeur de score, un calage implicite ou un changement de
  manifeste sans porte humaine.

**Phrase de cadrage :** qualifier ce qui constitue une cause matérielle sourcée
sans déclarer la preuve acquise, croiser ADR-016 et ADR-017 sans lever le
`unclassified`, porter l'exigence par un contrat RED sans fabriquer de cause,
verrouiller l'absence de cycles depuis HLE et la cohérence documentaire, puis
préparer hors dépôt investigation, traçabilité MCP, inventaire et non-régression
audio, **zéro ticket de cycles dans W20**, en laissant les deux portes humaines
décider de toute implémentation ; les dettes SIO Normal et HLE restent ouvertes
et aucun gain n'est annoncé.

## Livraison W20

- **Statuts consolidés :** les dix tickets sont livrés sur `integ/w20` ; la
  colonne Statut ci-dessus consolide leur état réel, les autres colonnes
  restant normatives telles qu'au cadrage. Aucune valeur de verdict, de score,
  de PC, d'ancre, d'offset ni de compteur de contrôle n'est recopiée dans un
  libellé.
- **Investigation `unclassified` :** l'investigation HLE est reproductible mais
  reste sans rubrique GBATEK ni ligne source revendiquée comme cause ; la
  qualification d'une cause matérielle sourcée au sens de l'ADR-017 n'est pas
  acquise. Aucun correctif n'en est déduit.
- **NO-GO maintenu pour un ticket de cycles :** les preuves 3 et 4 de l'ADR-015
  — cause matérielle localisée par source et contrat QA RED portant cette
  cause — sont toujours absentes. Aucun ticket de cycles n'est ouvert, aucun
  code n'est écrit dans `crates/gba-cpu/` ni `crates/gba-mem/`, la table
  `1S+nI` et `tests/cpu_halt_irq.rs` restent immuables, et le `Scheduler`
  demeure l'unique horloge.
- **Contrat RED maintenu par construction :** `tests/w20_cause_sourcee.rs`
  reste `#[ignore = "WIP"]` ; aucun rapport de cause n'est fabriqué pour le
  faire passer. Sa couleur rouge attendue n'est ni la preuve de cause sourcée
  de l'ADR-015 ni le contrat RED exigé par cette ADR.
- **Porte de release attendue rouge :** `scripts/release_check.sh` doit rester
  rouge sur le contrôle des sondes WIP tant que ce contrat RED n'est pas armé
  sur une cause sourcée puis validé par une porte humaine dédiée, distincte
  des deux portes de la vague. Aucun retrait d'`#[ignore]` ni calage n'est
  admis pour masquer ce point.
- **Arbitrage humain du 2026-12-09 :** l'état nominal est consigné au §4.1 de
  [`docs/workflow/quality-gates.md`](../workflow/quality-gates.md) : aucun
  assouplissement de la gate de release, aucun changement de script, release non
  déclarée prête ; la sortie est conditionnée à une cause sourcée qualifiée au
  sens de l'ADR-017, à son rapport, au contrat RED armé et à une porte humaine
  dédiée. Cet arbitrage ne modifie aucun statut de ticket ni aucune autre puce.
- **Immuabilité :** aucun changement de `crates/gba-core/`, de manifeste, de
  `Cargo.lock`, de script, de CI, de ROM, de verdict ni de LEDGER ; aucun gain
  n'est annoncé. GBATEK reste la source de vérité matérielle.
- **Dettes conservées :** SIO Normal reste NO-GO / ESCALADE et la divergence
  HLE reste `unclassified` ; avant la porte G1, désormais ouverte et consignée
  dans la synthèse finale, `cpal` demeurait optionnel derrière la feature
  `audio`, non activé par défaut, avec repli silencieux déterministe.
- **Portes du brief :** `./scripts/gate.sh`, `./scripts/check-doc-drift.sh` et
  `git diff --check` verts ; le verdict n'est pas lancé par ce rôle et les
  libellés et décomptes des contrôles appartiennent aux scripts.
- **Mode de fusion conservé :** **Pull request / merge-commit** avec les deux
  portes humaines ; aucun `push`, aucune ouverture de PR et aucun merge depuis
  un sous-agent, la porte dédiée de l'ADR-015 n'étant pas activée par W20.
