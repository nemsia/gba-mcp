# Backlog — Vague W21 (appariement L3 par événements matériels datés, zéro ticket de cycles)

Base au cadrage : `main = 5fbb71f` (fin W20). Les dix worktrees sont créés sous
`.worktree/<nom>` (répertoire ignoré par git) ; chaque ticket part de `main`, a
sa branche, son sous-agent propre et son brief prescriptif. La numérotation du
tableau ci-dessous est **normative** : elle fait foi pour rattacher chaque
livrable à son ticket, indépendamment des libellés de branches de fusion.
Règles applicables : GBATEK comme source de vérité matérielle, ADR-003 (ROM non
versionnées, verdict non recopié), ADR-006 amendée (vagues et concurrence par
périmètres disjoints), ADR-013 (mesure différentielle par rang d'instruction),
ADR-014 (environnement reproductible de mesure), ADR-015 (ticket de cycles
conditionnel), ADR-016 (écart structurel du modèle BIOS HLE, investigation
ouverte) et ADR-017 (qualification d'une cause matérielle sourcée). W21 ouvre un
niveau L3 **d'appariement par événements matériels datés identiques des deux
côtés**, sans fabricer d'instruction ni de cycle ; il ne remplace et n'assouplit
aucune de ces décisions.

Aucun contrat n'est armé définitivement par ce cadrage, aucune cause n'est
annoncée, aucune implémentation métier n'est écrite dans `crates/gba-cpu/`,
`crates/gba-mem/`, `crates/gba-ppu/`, `crates/gba-apu/`, `crates/gba-app/`,
`crates/gba-cli/` ni `crates/gba-mcp/`, aucun changement n'est apporté à
`crates/gba-core/`, aux manifestes, à `Cargo.lock`, aux scripts, à la CI, aux
ROM, au verdict ni au LEDGER. Le mode de fusion reste **Pull request /
merge-commit**, avec deux portes humaines ; aucun sous-agent ne pousse, n'ouvre
de PR et ne fusionne. Chaque agent s'arrête avant la porte humaine.

## Admissibilité et état d'entrée

- **Rejeux W20 en entrée :** L1 et L2 ont été rejoués deux fois chacun ; la
  divergence reste classée `unclassified` au sens de l'ADR-015 et de l'ADR-017.
  Quatre frontières ont été appariées ; deux restent non appariables — l'entrée
  du vecteur `08h` et l'écriture `HALTCNT` — faute d'événements comparables des
  deux côtés. Le décorateur d'observation a été prouvé sans effet matériel.
  Aucune cause n'est déduite de ces constatations.
- **Niveau L3 ouvert, sans cycle :** la mesure porte sur des événements
  matériels identifiés des deux côtés — écriture `0x04000301` (`HALTCNT`), levée
  ou acquittement de `IF`, entrée du vecteur `08h`, entrée IRQ `18h`, retour
  `movs pc, lr` et retour applicatif. L'identité d'événement et un temps relatif
  **reconstruit** servent à l'appariement, jamais un index de rang, un
  `cycles_cumulative` ni une recherche de décalage. Le temps relatif est une
  provenance de mesure dans une exécution déterministe : il n'est ni un cycle
  fabriqué, ni une valeur de verdict, ni une ancre. Aucune instruction BIOS
  n'est fabriquée côté émulateur pour rendre une frontière appariable. Un rejeu
  intégral deux fois identique est requis ; une divergence de hash classe la
  mesure `mesure invalide`, jamais une cause.
- **NO-GO HLE maintenu :** les preuves 3 et 4 de l'ADR-015 — cause matérielle
  localisée par source et contrat QA RED portant cette cause — font toujours
  défaut. Les quatre preuves cumulatives de l'ADR-015 et la porte humaine
  dédiée, distincte des deux portes de la vague, restent requises avant tout
  ticket de cycles et tout code dans `crates/gba-cpu/` ou `crates/gba-mem/`.
  L'absence d'une seule preuve suffit ; un gate vert ne remplace ni une preuve
  ni la porte. Le contrat RED maintenu `#[ignore = "WIP"]` de W21 n'est ni la
  quatrième preuve de l'ADR-015 ni une autorisation de correctif.
- **État de release nominal documenté, non masqué :** sept contrôles verts et
  un contrôle rouge sur la sonde WIP de `tests/w20_cause_sourcee.rs`, selon
  l'arbitrage humain du 2026-12-09 consigné au §4.1 de
  [`docs/workflow/quality-gates.md`](../workflow/quality-gates.md). Le rouge
  constate un état matériel documenté ; la release n'est pas déclarée prête.
  Aucun assouplissement de script, aucune liste d'exceptions ni retrait
  d'`#[ignore]` n'est admis pour masquer ce point. La sortie de cet état reste
  subordonnée à une cause sourcée qualifiée au sens de l'ADR-017, à son rapport,
  au contrat RED armé sur cette cause puis à une porte humaine dédiée.
- **Livré avant la vague :** cadrage, ADR et croisements W20, contrats WIP et
  verrou W20, plans et inventaires hors dépôt, ADR-017, traces et rapports
  reproductibles. Aucune branche W20 n'est réactivée : les dix tickets partent
  de `main`, pas d'un worktree ni d'un commit de W20.
- **Dettes conservées telles quelles, comme entrées de cadrage et non comme
  valeurs :** déficit SIO Normal (NO-GO / ESCALADE, sans dérive ni contrat),
  divergence HLE `unclassified`. Avant la porte G1, désormais ouverte et
  consignée dans la synthèse finale, `cpal` était livré en dépendance
  optionnelle derrière la feature `audio`, **non activé par défaut**, avec
  repli silencieux déterministe. Ce sont des diagnostics : aucune valeur
  d'oracle, ancre de score, ancre de cycles, offset plat ni gain n'en est déduit
  ici.
- **Invariant de cycles — zéro ticket de cycles dans W21 :** aucun des dix
  tickets n'est habilité à modifier le modèle de cycles de `gba-cpu`/`gba-mem`
  ni un modèle de waitstates. `crates/gba-cpu/` et `crates/gba-mem/` sont
  uniquement en lecture, y compris pour les plans hors dépôt. Les livrables
  sont un cadrage, une décision, un croisement, des contrats, des plans et des
  inventaires : ni valeur d'oracle, ni colonne `expected`, ni ajustement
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
  un compteur ou un gain dans une assertion, un libellé de contrôle ou la
  prose. Le verdict est enregistré uniquement dans la section LEDGER générée
  une fois par la vague dans `tests/README.md`, depuis les deux journaux réels.
  Aucun gain n'est annoncé.
- **Concurrence :** les dix worktrees sont distincts et les périmètres
  d'écriture disjoints ; plusieurs tickets peuvent avancer en parallèle avec un
  sous-agent propre et un brief répétant les interdictions. Un seul écrivain par
  fichier, artefact hors dépôt ou crate, y compris en lecture-écriture différée
  sur une même branche. La concurrence ne dispense ni du re-run des contrôles
  par l'orchestrateur, ni de l'attribution par ticket, ni des deux portes
  humaines.

## Tickets

| ID | Ticket | Agent | Branche · worktree | Périmètre d'écriture exclusif | Dépendances / entrées | Livrable attendu et preuve | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **W21-01** | **Cadrage normatif de la vague** : tableau des dix tickets, agents, branches, worktrees, périmètres, dépendances, portes et mode de fusion | `@architect` | `arch/w21-cadrage` · `.worktree/arch-w21-cadrage` | `docs/roadmap/backlog-vague-w21.md` (ce document) | Brief W21-01 et numérotation normative, base `main = 5fbb71f`, état W20 en lecture seule, ADR-003/006/013/014/015/016/017 | Backlog livré avant la PR A, diff strictement limité à ce fichier : dix tickets dont zéro ticket de cycles, un seul écrivain par fichier, NO-GO maintenu, quatre preuves cumulatives et porte humaine dédiée rappelées, état de release nominal sans masquage, deux portes humaines de vague, dettes conservées, `cpal` optionnel non activé par défaut avant la porte G1, désormais ouverte et consignée dans la synthèse finale. Aucune valeur de verdict, ancre, offset ni gain ; portes du brief vertes | ✅ LIVRÉ — backlog normatif livré avant la PR A, diff strictement limité à ce fichier |
| **W21-02** | **ADR-018 — appariement par événements matériels datés** : définir le niveau L3 sans fabriquer d'instruction ni de cycle | `@architect` | `arch/w21-adr-018` · `.worktree/arch-w21-adr-018` | `docs/architecture/adr/018-appariement-evenements-materiels.md` (nouveau) | W20 : quatre frontières appariées, `08h` et `HALTCNT` non appariables, décorateur prouvé sans effet matériel ; ADR-013/014/015/016/017 en lecture seule ; GBATEK comme source de vérité | ADR datée du 2026-12-10, statut **Accepté**, auteur `@architect` : identité d'événement partagée (écriture `0x04000301`, levée `IF`, entrée vecteur `08h`, entrée IRQ `18h`, `movs pc, lr`, retour applicatif) journalisée des deux côtés sans instruction fabriquée ; appariement par identité et temps relatif reconstruit, jamais par index, `cycles_cumulative` ni décalage recherché ; rejeu deux fois identique, divergence de hash = `mesure invalide` ; qualification d'une cause toujours régie par l'ADR-017, preuves 3 et 4 absentes et NO-GO maintenu ; invariants `Scheduler`, table `1S+nI`, verdict par l'orchestrateur, zéro `.unwrap()`/`.expect()`/`panic!`/`unsafe` dans `crates/*`. Aucune cause annoncée, aucun cycle ni PC imposé, aucun score, verdict, compteur ni gain, aucune suggestion de correctif ; diff limité à l'ADR | ✅ LIVRÉ — ADR-018 acceptée : appariement par événements matériels datés, sans instruction ni cycle fabriqué |
| **W21-03** | **Croisement ADR-017 ↔ ADR-018** : renvoyer au niveau L3 sans déplacer la qualification ni la porte | `@architect` | `arch/w21-crossrefs` · `.worktree/arch-w21-crossrefs` | `docs/architecture/adr/017-qualification-cause-materielle.md` uniquement | ADR-018 (W21-02) livrée puis fusionnée avant W21-03 ; ADR-015/016 et ce backlog en lecture seule | Croisement court vers `docs/architecture/adr/018-appariement-evenements-materiels.md` dans la section « Croisements » et phrase brève en « Conséquences » indiquant que la mesure L3 relève de l'ADR-018, sans modifier le statut, les critères de qualification, la porte humaine dédiée ni le NO-GO de l'ADR-017. Aucune valeur numérique, PC, score, verdict, compteur ni gain ajouté ; ADR-018 non créée ici ; diff limité à l'ADR-017 | ✅ LIVRÉ — croisement ADR-017 ↔ ADR-018 livré, décision et porte inchangées |
| **W21-04** | **Contrat QA RED d'investigation par événements** : exiger l'appariement L3 sans fabriquer d'événement ni de cause | `@qa-reviewer` | `test/w21-events-contract` · `.worktree/test-w21-events` | `tests/w21_evenements_hle.rs` (nouveau) et son répertoire, **sans créer le rapport** | ADR-018 (W21-02), ADR-015 §1 preuves 3 et 4, ADR-017, rapports et artefacts W20 hors dépôt en lecture seule ; table `1S+nI` immuable | Trois contrats `#[ignore = "WIP"]` — `evenements_materiels_apparies_sans_invention`, `reproductibilite_deux_rejeux_sans_valeur_attendue`, `contrat_red_porte_la_cause_avant_armement` — et une garde verte `contrat_sans_oracle_score_offset_ni_lecture_de_rom`. Rapport attendu `tests/w21_evenements_hle/report.txt` : `## Evenements` (`evenement`, `cote.emulateur`, `cote.reference`, `frontiere.partagee`), `## Reproductibilite` (`rejeu.1` = `rejeu.2`, sans valeur figée), `## Contrat` (`contrat.red`, `etat: WIP`). Lecture des fichiers avec échec doux, jamais `include_str!` ; motifs interdits assemblés à l'exécution (oracle, `+22`, offset plat, ancre, special-casing suite/PC/touche, `roms/`). Journal `cargo test --test w21_evenements_hle -- --ignored --nocapture` → code 101 par cause matérielle (rapport absent), compilation intacte. Le RED n'est ni la preuve de cause sourcée ni le contrat RED de l'ADR-015 et ne lève pas le NO-GO ; aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP, verdict non lancé, zéro ticket de cycles | ✅ LIVRÉ — contrat RED livré et maintenu `#[ignore = "WIP"]` par construction, sans rapport fabriqué |
| **W21-05** | **Verrou QA vert anti-cycle** : constater l'absence de cycle depuis HLE sans fabriquer de preuve | `@qa-reviewer` | `test/w21-lock-contract` · `.worktree/test-w21-lock` | `tests/w21_no_cycle_lock.rs` (nouveau) | État de `main` : `crates/gba-cpu/`, `crates/gba-mem/`, table `1S+nI`, `tests/cpu_halt_irq.rs`, ADR-015/016/017 et contrats W20 en lecture seule | Gardes vertes sans `#[ignore]` : sources et marqueurs de dérivation de `crates/gba-cpu`/`crates/gba-mem` inchangés, sans vocabulaire de calage/score/oracle/ancre ni special-casing touche↔temps dans le code ; table `1S + nI` et `tests/cpu_halt_irq.rs` immuables ; ADR-015/016/017 maintiennent les quatre preuves et le NO-GO ; contrats W20 (`tests/w20_no_cycle_lock.rs`, `tests/w20_cause_sourcee.rs`) intacts et contrat de cause toujours WIP ; état de release nominal documenté sans modification de `scripts/release_check.sh`. Ne pas exiger la présence du backlog W21 sur la branche (non intégré) ; un commentaire indique son contrôle à l'armement. Si une lacune réelle existe : au moins un RED et rapport explicite ; sinon des gardes vertes et un rapport explicite — jamais de RED fabriqué. Aucune valeur de verdict, PC, score, ancre, `+22`, offset ni lecture de ROM à l'exécution, `cargo test --test w21_no_cycle_lock` = 0, zéro ticket de cycles | ✅ LIVRÉ — verrou anti-cycle livré : gardes vertes, aucune preuve fabriquée |
| **W21-06** | **Contrat QA de cohérence documentaire** : vérifier les invariants W21 sans toucher aux documents ni aux libellés de contrôle | `@qa-reviewer` | `test/w21-doc-contract` · `.worktree/test-w21-doc` | `tests/w21_doc_consistency.rs` (nouveau) | ADR-003/006/013/014/015/016/017/018, backlogs W20/W21 et `docs/AGENTS.md` en lecture seule ; libellés et décomptes des contrôles appartiennent aux scripts | Contrat `#[ignore = "WIP"]` RED sur l'absence des documents W21, armable après intégration : vérifier que `docs/roadmap/backlog-vague-w21.md` contient dix tickets W21-01…W21-10 exacts, zéro ticket de cycles et le NO-GO ; que `docs/architecture/adr/018-appariement-evenements-materiels.md` contient l'appariement par événements matériels datés, le rejeu deux fois identique, la qualification régie par l'ADR-017 et la porte humaine dédiée ; que `docs/architecture/adr/017-qualification-cause-materielle.md` croise l'ADR-018. Contrôle structurel, lecture avec échec doux, jamais `include_str!` ; journal `--ignored --nocapture` → code 101 par cause matérielle (documents absents), compilation intacte. Aucun compteur de gate, valeur de verdict, PC, score, ancre, `+22`, offset, gain ni lecture de ROM ; RED uniquement sur une lacune réellement constatée, jamais fabriqué | ✅ LIVRÉ — contrat de cohérence documentaire armé après intégration, gardes vertes sans RED fabriqué |
| **W21-07** | **Plan d'instrumentation L3 par événements hors dépôt** : rendre les deux frontières appariables sans toucher aux cycles | `@dev-core` | `fix/cpu-w21-l3-plan` · `.worktree/devcore-w21-plan` | `/tmp/opencode/w21-l3-event-plan.md` et artefacts sous `/tmp/opencode/w21-hle/` (**hors dépôt**, worktree laissé propre) | `crates/gba-cpu/src/` et `crates/gba-mem/src/` en lecture seule ; rapport W20, traces `frontieres`, `classification`, `instructions`, harnais `/tmp/opencode/w20-hle/harness/`, outils `/tmp/opencode/w18-tools/`, ADR-018 | Protocole L3 : journaliser des deux côtés les événements matériels partagés — écriture `0x04000301` (`HALTCNT`), levée/acquittement `IF`, entrée vecteur `08h`, entrée IRQ `18h`, `movs pc, lr`, retour applicatif — avec identité d'événement, temps relatif reconstruit et provenance ; apparier par identité, jamais par index ni `cycles_cumulative` ; interdire toute instruction BIOS fabriquée côté émulateur et tout décalage recherché ; exiger rejeu deux fois octet pour octet et classer `mesure invalide` en cas de divergence. Décrire le piège `hle-bios.s` : analogue structurel seulement, l'image interprétée est `bios.bin` épinglée. Aucune cause annoncée, aucun correctif, offset, ancre, `+22`, special-casing, table `1S+nI` modifiée ni ticket de cycles ; arrêt après trois tentatives d'instrumentation. Aucun fichier du dépôt modifié ; rapport du chemin et résumé court | ✅ LIVRÉ — plan d'instrumentation L3 livré hors dépôt, aucun fichier du dépôt modifié |
| **W21-08** | **Plan de traçabilité des événements via l'outillage MCP hors dépôt** : rendre la mesure retraçable sans injecter d'observation | `@dev-mcp` | `fix/mcp-w21-events-plan` · `.worktree/devmcp-w21-plan` | `/tmp/opencode/w21-events-mcp-plan.md` (**hors dépôt**, worktree laissé propre) | `crates/gba-mcp/` en lecture seule ; points d'observation existants (Time-Travel, `consigner_machine`, `derniere_instruction`, `states`, `save_snapshot`/`rewind_frames`) ; ADR-001/012/014/018, plan W21-07 | Protocole de capture des événements matériels de l'ADR-018 : recenser les événements déjà exposés et ceux qui exigent un journal externe sans modification de crate, appariement par identité d'événement, rejeu deux fois sur deux serveurs et machines fraîches, sérialisation octet pour octet, provenance de la mesure, sans horloge système ni tirage aléatoire, sans observation fabriquée, sans cycle injecté, sans extension de `gba-core`, sans changement de manifeste ni de CI et sans verdict. Aucune nouvelle API, aucun test, aucune valeur de verdict, PC, score, ancre, offset ni gain ; arrêt après trois tentatives infructueuses ; aucun fichier du dépôt modifié ; rapport du chemin et résumé court | ✅ LIVRÉ — plan de traçabilité MCP livré hors dépôt, aucun fichier du dépôt modifié |
| **W21-09** | **Inventaire en lecture seule des lacunes d'appariement W20** : recenser ce qui manque sans inventer d'événement ni fabriquer de RED | `@qa-reviewer` | `test/w21-pairing-gaps` · `.worktree/test-w21-gaps` | `/tmp/opencode/w21-pairing-gaps.md` (**hors dépôt**, worktree laissé propre ; aucun fichier du dépôt modifié) | Traces `frontieres`, `classification`, `instructions`, bornes et journaux L2 de W20, rapport W20 et ADR-018 en lecture seule | Inventaire des données manquantes des deux côtés pour les deux frontières non appariables (`08h`, `HALTCNT`) et des entrées BIOS étiquetées : distinguer les événements déjà journalisés de ceux qui exigeraient une instrumentation L3, classer par faisabilité sans jamais inventer d'événement ni de cycle. Aucune cause annoncée, aucune assertion ni `#[ignore]` touché, aucune valeur de verdict, score, ancre, offset ni gain ; rapport du chemin et résumé court | ✅ LIVRÉ — inventaire des lacunes d'appariement livré hors dépôt, aucun fichier du dépôt modifié |
| **W21-10** | **Inventaire GBATEK des rubriques HALTCNT / Halt / IRQ / vecteur 08h** : classer le contexte matériel sans localiser de cause | `general` | `general/w21-gbatek-rubrics` · `.worktree/general-w21-gbatek` | `/tmp/opencode/w21-gbatek-rubriques.md` (**hors dépôt**, worktree laissé propre ; aucun fichier du dépôt modifié) | Source locale épinglée `/tmp/opencode/w20-hle/sources/gbatek.htm` (SHA-256 consigné dans le rapport W20), rapport W20 et ADR-018 en lecture seule | Inventaire littéral des passages GBATEK : `SWI 02h — Halt`, `4000301h HALTCNT`, `4000200h IE`, `4000202h IF`, `4000208h IME`, vecteurs ARM `08h`/`18h` et actions CPU à l'entrée d'exception. Pour chaque rubrique : citation courte, numéro de ligne ou ancre, ce qu'elle établit exactement et ce qu'elle ne fixe pas — notamment le nombre de cycles du prologue BIOS HLE et le contenu de l'écriture `HALTCNT` côté HLE. Classement comme **contexte** uniquement : aucune rubrique présentée comme cause localisée ni rattachée à un écart mesuré sur frontière partagée ; aucune valeur de verdict, score, PC, ancre, offset ni gain ; aucun téléchargement ni paquet ; rapport du chemin et résumé court | ✅ LIVRÉ — inventaire GBATEK livré hors dépôt, classé contexte, aucun fichier du dépôt modifié |

Les livrables ont été saisis comme **attendus** au cadrage ; la colonne Statut
ci-dessus consolide leur état réel observé dans `integ/w21`. Aucun statut de
livraison n'est implicite dans les autres colonnes.

## Propriété des écritures

- **Documentation :** `docs/roadmap/backlog-vague-w21.md` appartient à W21-01 ;
  `docs/architecture/adr/018-appariement-evenements-materiels.md` à W21-02 ;
  `docs/architecture/adr/017-qualification-cause-materielle.md` à W21-03. Ces
  surfaces ne se recouvrent pas, y compris en lecture-écriture différée sur une
  même branche. W21-03 est fusionné après W21-02 ; l'ADR-017 n'est écrite que
  par W21-03 et le backlog W21 que par W21-01.
- **Contrats QA :** trois surfaces disjointes, un seul écrivain par fichier —
  `tests/w21_evenements_hle.rs` et son répertoire (W21-04),
  `tests/w21_no_cycle_lock.rs` (W21-05), `tests/w21_doc_consistency.rs`
  (W21-06). Aucun de ces agents ne touche aux suites antérieures, à
  `tests/README.md`, au LEDGER, aux scripts, aux manifestes, aux benches ni à
  `crates/*`.
- **Artefacts hors dépôt :** W21-07 possède son plan d'instrumentation et ses
  artefacts, W21-08 son plan de traçabilité, W21-09 son inventaire des lacunes
  et W21-10 son inventaire GBATEK. Chacun laisse son worktree propre : aucun de
  ces agents n'écrit dans `crates/*`, `docs/`, `tests/`, `benches/`, dans les
  manifestes, dans `.github/` ni dans le dépôt d'une autre manière. Les traces,
  sources, rapports et outils déjà provisionnés sont lus en lecture seule,
  jamais modifiés, et `roms/` n'est jamais lu à l'exécution des tests ou des
  benches.
- **Surfaces réservées, non activées par W21 :** `crates/gba-core/` reste à
  `@architect` sur une branche `arch/*` et une décision distincte, avec escalade
  si un trait manquant bloque un producteur ; `crates/gba-cpu/` et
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

- **W21-01 → brief W21-01 et état W20.** Cadrage livré avant la PR A ; il ne
  constate aucune cause, n'arme aucun contrat et ne franchit aucune porte.
- **W21-02 → ADR-013/014/015/016/017 et état W20.** L'ADR-018 définit le
  niveau L3 comme protocole d'appariement, sans déclarer de cause, sans
  modifier le `unclassified`, sans créer de droit de correctif et sans toucher
  aux quatre preuves ni à la porte humaine dédiée ; le NO-GO reste entier.
- **W21-03 → ADR-018 (W21-02) fusionnée avant W21-03.** Les croisements ne
  déplacent ni une décision d'ADR, ni un statut de ticket, ni une dette ; ils ne
  recopient aucune valeur de mesure.
- **W21-04 → ADR-018 et état réel de l'absence d'événements comparables sur les
  deux frontières ouvertes.** Le RED porte l'exigence d'appariement constatée
  absente : il n'invente ni événement ni cause et ne fournit pas la preuve
  manquante. Aucun ajustement empirique n'est tenté.
- **W21-05 → état de `main`.** Le verrou constate l'état réel en lecture seule ;
  une lacune réelle donne un RED documenté, son absence donne des gardes vertes
  et un rapport explicite. Le croisement W21-03 ne déplace ni la décision ni le
  statut : le verrou reste valable avant et après lui.
- **W21-06 → documents normatifs en lecture seule, armement après intégration.**
  La cohérence est vérifiée sans modifier les documents, les scripts ni les
  libellés de contrôle ; un RED n'est écrit que sur une lacune réellement
  observée, jamais fabriqué.
- **W21-07 / W21-08 / W21-09 / W21-10 → PR A.** Cadrage, décision, croisement,
  contrats et artefacts hors dépôt : aucun n'implémente de comportement
  matériel, de cycle, de manifeste ni de CI. Les plans et inventaires sont
  fournis comme preuves, sans être commités.
- **Ticket de cycles conditionnel.** Aucun ticket de cycles n'est ouvert dans
  W21. Les quatre preuves cumulatives de l'ADR-015, une cause matérielle
  sourcée qualifiée au sens de l'ADR-017, un contrat QA RED portant cette cause
  et une porte humaine dédiée restent requis pour ouvrir, hors des dix
  numérotés ici, un ticket neuf avec sous-agent propre et brief répétant
  l'interdiction de calage. Aucun code de cycles n'est écrit dans W21 ; la dette
  SIO Normal demeure NO-GO / ESCALADE.
- **Escalade.** Une surface contractuelle non couverte, un RED invalide, un
  blocage de contrat (notamment un trait `gba-core` manquant) ou l'épuisement
  des trois tentatives d'une chaîne d'outils suit la règle des trois tentatives
  puis est documenté à l'orchestrateur : arrêt des contournements, symptôme
  exact et hypothèse d'origine, escalade vers `@architect` pour un contrat
  `gba-core` ou vers le Chef de Projet. Aucun quatrième contournement ni calage
  n'est admis.

## Portes humaines et séquence

1. **PR A de cadrage, de décision, de croisement et de contrats — branche
   `test/w21-contracts`.** Elle regroupe W21-01, W21-02, W21-03, les suites WIP
   de W21-04 et W21-06, le verrou vert de W21-05, et fournit comme preuves les
   artefacts hors dépôt de W21-07 à W21-10, sans les committer. W21-02 est
   fusionné avant W21-03 pour éviter un croisement pendant ; aucune décision
   d'ADR n'est déplacée. Les contrats portant un RED fournissent leur journal
   `--ignored --nocapture` sur une lacune réelle, compilation intacte. Portes
   exigées avant la PR puis rejouées par l'orchestrateur : `cargo fmt --all --
   --check`, `./scripts/gate.sh`, `./scripts/check-doc-drift.sh`,
   `git diff --check`, `cargo bench --no-run` et
   `cargo check --workspace --locked`. Sur les branches `feat/*`/`fix/*`,
   l'orchestrateur joue aussi `GBA_DIFF_BASE=main
   ./scripts/check-perimeter.sh` et `check-branch-integrity.sh` ; sur les
   branches `arch/*` et `general/*`, ces contrôles de périmètre et d'intégrité
   sont sans objet. Le Chef de Projet valide et fusionne sur `main` avant tout
   code : c'est la première porte humaine.
2. **PR B d'intégration — `integ/w21` vers `main`.** Créée depuis `main` après
   la PR A, la branche d'intégration reçoit les livrables de la vague par des
   commits de fusion dédiés de l'orchestrateur, chacun précédé du re-run des
   contrôles, du contrôle de périmètre avec la base `integ/w21` selon ADR-006,
   du contrôle d'intégrité et du verdict matériel mesuré par ticket. Le verdict
   n'est jamais agrégé ni annoncé comme un gain. Audit `@qa-reviewer` sur le
   diff complet, LEDGER régénéré une seule fois depuis les deux journaux de
   verdict réels, puis fusion humaine en **Pull request / merge-commit** : c'est
   la deuxième porte humaine. Aucun `push`, aucune PR et aucun merge depuis un
   sous-agent ; un contrôle vert ne vaut pas autorisation de fusionner. Les
   worktrees de ticket sont supprimés par l'orchestrateur après leur fusion,
   jamais par les agents. La porte dédiée de l'ADR-015 pour un ticket de cycles
   n'est pas activée par W21 et ne fait pas partie de ces deux portes.

## Critères d'acceptation de la vague W21

- Deux portes humaines franchies uniquement par le Chef de Projet ; mode de
  fusion conservé : **Pull request / merge-commit**.
- Un seul écrivain par fichier, artefact hors dépôt ou crate ; dix worktrees
  distincts sous `.worktree/` ; **zéro ticket de cycles** : aucun modèle de
  cycles modifié, aucun `gba-cpu`/`gba-mem` écrit, aucune valeur d'oracle, ancre
  de score, offset plat ni special-casing de suite, de PC ou de touche. Aucune
  instruction BIOS n'est fabriquée, aucun index ni `cycles_cumulative` n'est
  utilisé comme clé d'appariement. La divergence HLE reste `unclassified` ; tout
  ticket SIO éventuel reste conditionnel aux quatre preuves de l'ADR-015, à la
  qualification de l'ADR-017, à un contrat QA RED portant la cause et à une
  porte humaine dédiée avant tout code.
- NO-GO HLE maintenu : les preuves 3 et 4 de l'ADR-015 font défaut à l'entrée de
  W21 ; aucun correctif, aucun calage et aucun gain annoncé. Table `1S+nI` et
  `tests/cpu_halt_irq.rs` immuables. L'état de release nominal — sept contrôles
  verts et un rouge sur la sonde WIP W20 — est documenté sans être masqué.
- Aucun changement de `crates/gba-core/`, de manifeste, de `Cargo.lock`, de
  script, de CI, de ROM, de verdict ni de LEDGER ; avant la porte G1, désormais
  ouverte et consignée dans la synthèse finale, `cpal` restait optionnel et non
  activé par défaut ; aucune lecture de `roms/` à l'exécution des tests ou des
  benches.
- Portes du brief rejouées par l'orchestrateur sur chaque branche ; verdict
  matériel mesuré par ticket et enregistré seulement dans le LEDGER généré
  depuis les deux journaux réels ; aucun compteur de contrôle recopié dans la
  prose ni près d'un libellé de gate, de check ou de vérification.
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP, aucun
  ajustement empirique, aucune colonne `expected` recopiée, aucune valeur de
  verdict ni ancre de score réintroduite. Zéro `.unwrap()`, `.expect()`,
  `panic!()`, `unsafe`, `Instant` ni aléatoire ajouté dans `crates/*` ; dispatch
  statique et ordonnanceur central conservés ; GBATEK reste la source de
  vérité matérielle.
- Dettes conservées : SIO Normal reste NO-GO / ESCALADE et la divergence HLE
  reste `unclassified` ; avant la porte G1, désormais ouverte et consignée dans
  la synthèse finale, `cpal` demeurait optionnel derrière la feature `audio`,
  non activé par défaut, avec repli silencieux déterministe. Aucune dette n'est
  soldée par une valeur de score, un calage implicite ou un changement de
  manifeste sans porte humaine.

**Phrase de cadrage :** rendre appariables les deux frontières laissées ouvertes
par W20 (`08h`, `HALTCNT`) par des événements matériels datés identiques des
deux côtés, définir ce protocole L3 dans l'ADR-018 sans fabriquer d'instruction
ni de cycle, croiser l'ADR-017 sans déplacer la qualification ni la porte,
porter l'exigence par un contrat RED sans fabriquer d'événement ni de cause,
verrouiller l'absence de cycles depuis HLE et la cohérence documentaire, puis
préparer hors dépôt instrumentation, traçabilité MCP, inventaire des lacunes et
inventaire GBATEK, **zéro ticket de cycles dans W21**, en laissant les deux
portes humaines décider de toute implémentation ; les dettes SIO Normal et HLE
restent ouvertes, l'état de release nominal n'est pas masqué et aucun gain
n'est annoncé.

## Livraison W21

- **Statuts consolidés :** les dix tickets sont livrés ; la colonne Statut ci-dessus consolide leur état réel observé dans `integ/w21`, les autres colonnes restant normatives telles qu'au cadrage. Aucune valeur de verdict, de score, de PC, d'ancre, d'offset ni de compteur de contrôle n'est recopiée dans un libellé.
- **Investigation L3 `unclassified` :** les identités d'événements matériels datés (`haltcnt`, `if`, `vecteur_08`, `irq_18`, `retour_bios`, `retour_app`) ont été journalisées des deux côtés et appariées par identité et temps relatif reconstruit, sans index ni `cycles_cumulative` ; rejeu ×2 octet pour octet, aucune instruction BIOS fabriquée, piège `hle-bios.s` écarté comme analogue structurel. Aucune rubrique GBATEK ni ligne source épinglée ne localise un écart sur une frontière partagée : GO pour la mesure, NO-GO pour un ticket de cycles. Aucune cause n'est annoncée et aucun correctif n'en est déduit.
- **NO-GO HLE maintenu :** les preuves 3 et 4 de l'ADR-015 — cause matérielle localisée par source et contrat QA RED portant cette cause — font toujours défaut ; les quatre preuves cumulatives et la porte humaine dédiée restent requises. Aucun code n'est écrit dans `crates/gba-cpu/` ni `crates/gba-mem/`, la table `1S+nI` et `tests/cpu_halt_irq.rs` restent immuables, le `Scheduler` demeure l'unique horloge et le dispatch statique `<B: Bus>` est conservé.
- **Contrat d'événements maintenu WIP par construction :** `tests/w21_evenements_hle.rs` reste `#[ignore = "WIP"]` ; aucun rapport d'événements ni de cause n'est fabriqué pour le faire passer. Sa couleur rouge attendue n'est ni la preuve de cause sourcée de l'ADR-015 ni le contrat RED exigé par cette ADR et ne lève pas le NO-GO.
- **État de release nominal arbitré conservé :** l'arbitrage humain du 2026-12-09 est consigné au §4.1 de [`docs/workflow/quality-gates.md`](../workflow/quality-gates.md). Le contrôle des sondes WIP de `scripts/release_check.sh` reste rouge, désormais six sondes couvrant W20 et W21 ; la release n'est pas déclarée prête. Aucun assouplissement de script, aucune liste d'exceptions ni retrait d'`#[ignore]` n'est admis pour masquer ce point. La sortie de cet état reste subordonnée à une cause sourcée qualifiée au sens de l'ADR-017, à son rapport, au contrat RED armé sur cette cause puis à une porte humaine dédiée, distincte des deux portes de la vague.
- **Immuabilité et verdict :** aucun changement de `crates/gba-core/`, de manifeste, de `Cargo.lock`, de script, de CI, de ROM, de verdict ni de LEDGER ; le verdict n'est pas lancé par ce rôle et l'orchestrateur seul le mesure et le consigne. Aucun gain, valeur de verdict, score, PC, ancre, offset ni compteur de contrôle n'est recopié dans la prose ; GBATEK reste la source de vérité matérielle.
- **Dettes conservées :** SIO Normal reste NO-GO / ESCALADE, la divergence HLE reste `unclassified` et, avant la porte G1, désormais ouverte et consignée dans la synthèse finale, `cpal` demeurait optionnel derrière la feature `audio`, non activé par défaut, avec repli silencieux déterministe. Aucune dette n'est soldée par un calage ni un gain annoncé.
- **Portes du brief :** `./scripts/gate.sh`, `./scripts/check-doc-drift.sh` et `git diff --check` verts ; les libellés et décomptes des contrôles appartiennent aux scripts.
- **Mode de fusion conservé :** **Pull request / merge-commit** avec les deux portes humaines ; aucun `push`, aucune ouverture de PR et aucun merge depuis un sous-agent. La porte dédiée de l'ADR-015 pour un ticket de cycles n'est pas activée par W21.
