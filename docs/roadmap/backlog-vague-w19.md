# Backlog — Vague W19 (investigation BIOS HLE et traçabilité de la divergence SIO, zéro ticket de cycles)

Base au cadrage : `origin/main = 88c1672` (fin W18). Les dix worktrees sont
créés sous `.worktree/<nom>` (répertoire ignoré par git) ; chaque ticket a sa
branche, son sous-agent neuf et son brief prescriptif. La numérotation du tableau
ci-dessous est **normative** : elle fait foi pour rattacher chaque livrable à son
ticket, indépendamment des libellés de branches de fusion. Règles applicables :
GBATEK comme source de vérité matérielle, ADR-003 (ROM non versionnées),
ADR-006 amendée (vagues et concurrence par périmètres disjoints), ADR-007 (pont
d'écritures audio), ADR-012 (observation matérielle consignable), ADR-013
(mesure différentielle instruction par instruction), ADR-014 (environnement
reproductible de mesure), ADR-015 (ticket de cycles conditionnel) et ADR-016
(écart structurel du modèle BIOS HLE, décision W19-07).

Au cadrage de cette phase **TDD, cadrage et plans hors dépôt**, avant la porte
G0, désormais ouverte et consignée en Livraison W19, aucun contrat n'était armé
définitivement, aucune implémentation métier n'était écrite dans
`gba-cpu`, `gba-mem`, `gba-ppu`, `gba-apu`, `gba-app`, `gba-cli` ni `gba-mcp`,
aucun manifeste, verrou, CI, image, paquet ni dépendance native n'était modifié.
Le mode de fusion retenu reste **Pull request / merge-commit**, avec deux portes
humaines ; aucun sous-agent ne pousse, n'ouvre de PR et ne fusionne. Chaque agent
s'arrête avant la porte humaine.

## Admissibilité et état d'entrée

- **Décisions humaines enregistrées avant le cadrage :**
  1. une investigation distincte du modèle BIOS HLE est ouverte ; l'écart
     reproductible du rang 14 (`swi 0x20000`, adresse `0x03000264`) reste
     `unclassified` au sens de l'ADR-015, sans cause matérielle sourcée GBATEK ;
  2. **aucun ticket de cycles n'est ouvert dans W19** : cet écart n'autorisera un
     correctif qu'après les quatre preuves cumulatives de l'ADR-015, un contrat
     QA RED portant la cause matérielle et une porte humaine dédiée ;
  3. Avant la porte G0, désormais ouverte et consignée en Livraison W19, `cpal`
     était livré **avec porte humaine** : en phase A, seuls des contrats et un
     plan étaient écrits ; aucun manifeste, `Cargo.lock`, CI, paquet ni
     dépendance native n'était touché par un sous-agent, et l'implémentation
     éventuelle passait par une porte dédiée avant tout changement de manifeste.
- **Livré avant la vague :** contrats W18 de rapport, de provenance et de
  consignation typée, harnais `tests/tools/sio_diff.rs` borné et validateur de
  format, trace instrumentée externe et rapport de mesure W18, ADR-014 et
  ADR-015, croisements et plans hors dépôt de mesure et de provisionnement.
  Aucune branche W18 n'est réactivée : les dix tickets partent de
  `origin/main`, pas d'un worktree ni d'un commit de W18.
- **Dettes W18 conservées telles quelles, comme entrées de cadrage et non comme
  valeurs :** déficit SIO Normal (NO-GO / ESCALADE, sans dérive ni contrat, table
  `1S+nI` de `tests/cpu_halt_irq.rs` immuable) ; `cpal` indisponible avant la
  porte G0, désormais ouverte et consignée en Livraison W19, sans image CI ni
  autorisation de manifeste, avec repli déterministe sur
  `RecepteurApuSilencieux` ; divergence HLE `unclassified`, sans cause matérielle
  localisée. Ce sont des diagnostics : aucune valeur d'oracle, ancre de score,
  ancre de cycles, offset plat ni gain n'en est déduit ici.
- **Outils déjà provisionnés hors dépôt en W18 :** avant la porte G0, désormais
  ouverte et consignée en Livraison W19, devkitARM, mGBA épinglé et le sysroot
  ALSA étaient lus en lecture seule ; aucune réinstallation, aucun
  téléchargement, aucun `sudo` ni paquet système sans porte humaine. Une sonde
  qui échoue constate un état d'environnement (ADR-014), jamais une divergence
  matérielle ; chaque chaîne d'outils est bornée à au plus trois tentatives
  documentées, puis NO-GO et escalade, sans contournement.
- **Invariant de cycles — zéro ticket de cycles dans W19 :** aucun des dix
  tickets n'est habilité à modifier le modèle de cycles de `gba-cpu`/`gba-mem`
  ni un modèle de waitstates. `crates/gba-cpu/` et `crates/gba-mem/` sont
  uniquement en lecture, y compris pour les plans hors dépôt. Les livrables sont
  des contrats, un cadrage, une décision, des croisements et des plans : ni
  valeur d'oracle, ni colonne `expected`, ni ajustement empirique, ni offset
  plat, ni ancre de score, ni special-casing `suite.gba`/PC/`KEY_A`, ni
  assertion existante modifiée. En application de l'ADR-003, aucune lecture de
  `roms/` à l'exécution des tests ou des benches.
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
| **W19-01** | **Contrats du rapport d'investigation BIOS HLE** : exiger une cause sourcée avant tout correctif | `@qa-reviewer` | `test/w19-hle-report-contracts` · `.worktree/test-w19-hle-report` | `tests/w19_hle_report.rs` (nouveau) | Rapport W18 `tests/w18_sio_report/report.txt` et artefacts de mesure hors dépôt en lecture seule ; ADR-015, ADR-016 (W19-07) pour le vocabulaire, table `1S+nI` immuable | 2–3 contrats `#[ignore = "WIP"]` dont au moins un RED exigeant un rapport documenté (interface future `tests/w19_hle_report/report.txt`, hors de ce commit) : divergence du rang 14 (`swi` à `0x03000264` / `0x20000`), coût émulateur et mGBA, classification `unclassified`, rubrique GBATEK explicitant HLE (`Halt`) contre BIOS interprété, conclusion « aucune cause matérielle localisée ». Aucune valeur de verdict, ancre, colonne `expected`, offset, lecture de `roms/` à l'exécution ni assertion existante modifiée ; journal RED `--ignored --nocapture` code 101 sur cause matérielle, compilation intacte, verdict non lancé, zéro ticket de cycles | ✅ LIVRÉ — rapport `tests/w19_hle_report/report.txt` consigné depuis l'investigation HLE réelle (rang 14, `0x03000264`, `0x20000`, coûts mesurés, `unclassified`, rubrique GBATEK Halt/HLE contre BIOS interprété, aucune cause matérielle localisée), contrats armés |
| **W19-02** | **Contrats de préparation `cpal` sous porte humaine** : adéquation matérielle sans levée de verrou | `@qa-reviewer` | `test/w19-cpal-contracts` · `.worktree/test-w19-cpal` | `tests/w19_cpal_ready.rs` (nouveau) | Sysroot ALSA validé en W18, plan W19-10 en lecture seule ; dette `cpal`, ADR-007, trait `AudioWriteSink` | 2–3 contrats `#[ignore = "WIP"]` dont au moins un RED exigeant, par une interface future documentée hors de ce commit, un adaptateur `cpal` optionnel dans `gba-app` implémentant `AudioWriteSink`, une sonde `pkg-config`/ALSA et un repli strict sur `RecepteurApuSilencieux` si l'outillage manque, **sans changement de manifeste avant porte humaine**. Aucune dépendance ajoutée, aucun build `cpal`, aucun verdict, score ni cycle ; garde verte sur le drain ADR-007 et la boucle `gba-cli`. Journal RED code 101 sur cause matérielle, compilation intacte, aucune assertion existante modifiée | ✅ LIVRÉ — porte humaine G0 ouverte : `cpal 0.15.3` optionnel derrière la feature `audio` dans `gba-app`, adaptateur `AudioWriteSink`, sonde ALSA, repli silencieux conservé si la sonde ALSA échoue, `Cargo.lock` verrouillé, jobs CI `audio-build` et `bench-build` non bloquants ; gardes pré-G0 révisées sous porte humaine par QA et contrat post-G0 armé |
| **W19-03** | **Contrat de reproductibilité CI** : épingler l'outillage sans attacher le verdict | `@qa-reviewer` | `test/w19-ci-repro-contracts` · `.worktree/test-w19-ci-repro` | `tests/w19_ci_repro.rs` (nouveau) | ADR-014, outillage provisionné en W18 et rapport de reproductibilité en lecture seule ; surface future `docs/ci/w19-reproducibilite.md` à produire par `@architect`, hors de ce commit | 2 contrats `#[ignore = "WIP"]` dont au moins un RED exigeant un document de reproductibilité épinglant l'image devkitARM (digest), le commit mGBA, le sysroot ALSA et un job bench **non bloquant**, sans valeur de verdict ni ancre de score. Garde verte : `gate.sh` reste l'unique source des décomptes et le verdict n'est pas attaché à la CI bench. Aucun fichier CI, script, manifeste ni doc touché par cet agent ; journal RED code 101 sur cause matérielle, aucune assertion existante modifiée | ✅ LIVRÉ — document `docs/ci/w19-reproducibilite.md` livré (digest devkitARM, révision mGBA, sysroot ALSA, job bench non bloquant), contrats armés |
| **W19-04** | **Commentaires obsolètes F5** : aligner le texte sur le chemin typé et le contrat vert | `@qa-reviewer` | `test/w19-stale-comments` · `.worktree/test-w19-stale-comments` | `benches/cpu_bus.rs` et `tests/w18_trace_provenance.rs` uniquement | Audit W18 finding F5 (LOW), consignation typée W18-06 et retrait d'`#[ignore]` W18-04 en lecture seule | Correction documentaire des deux commentaires signalés : préambule du bench qui décrit encore une sérialisation alors que le chemin est typé, et doc-comment du contrat W18-04 qui le décrit encore comme WIP/rouge alors qu'il est vert. Aucune assertion, aucun test, aucun `#[ignore]`, aucune ligne de code bench modifiée, aucun RED fabriqué. Preuve : `./scripts/gate.sh`, `cargo bench --no-run`, `cargo test --test w18_trace_provenance`, `check-doc-drift.sh`, `git diff --check` verts ; verdict non lancé | ✅ LIVRÉ — commentaires F5 corrigés, code et assertions intacts |
| **W19-05** | **Verrou « pas de cycle depuis HLE »** : vérifier l'état livré sans fabriquer de preuve | `@qa-reviewer` | `test/w19-no-cycle-lock-contracts` · `.worktree/test-w19-no-cycle-lock` | `tests/w19_no_cycle_lock.rs` (nouveau) | État W18 à `origin/main` : `crates/gba-cpu/`, `crates/gba-mem/`, table `1S+nI`, backlog W18, ADR-015 et rapport `tests/w18_sio_report/report.txt` en lecture seule | 2–4 contrats de verrou vérifiant en lecture seule qu'aucun changement de modèle de cycles n'a été introduit depuis W18, que la table `1S+nI` est intacte, que le backlog W18 consigne le NO-GO et que l'ADR-015 exige les quatre preuves cumulatives, et que le rapport classe la divergence `unclassified`. Si une lacune réelle existe : au moins un RED ; sinon des gardes vertes avec rapport explicite — ne pas fabriquer de RED. Aucune valeur de verdict, score, ancre, offset ni special-casing ; portes du brief commun, verdict non lancé | ✅ LIVRÉ — quatre gardes vertes verrouillant l'absence de cycle depuis la divergence HLE sans les quatre preuves cumulatives de l'ADR-015 |
| **W19-06** | **Cadrage de la vague** : tableau des dix tickets, agents, branches, worktrees, périmètres, dépendances, portes et mode de fusion | `@architect` | `arch/w19-cadrage` · `.worktree/arch-w19-cadrage` | `docs/roadmap/backlog-vague-w19.md` (ce document) | Brief commun W19 et numérotation normative, base `origin/main = 88c1672`, ADR-006 amendée, briefs W19-01 à W19-10 en lecture seule | Backlog livré avant la PR A, diff strictement limité à ce fichier ; décisions humaines (investigation HLE, zéro ticket de cycles, `cpal` sous porte) enregistrées sans activation de porte ; portes du brief vertes, aucun autre fichier du dépôt modifié | ✅ LIVRÉ — cadrage livré : tableau normatif, périmètres disjoints, dépendances et portes |
| **W19-07** | **ADR-016 — modèle BIOS HLE** : qualifier l'écart et enregistrer l'investigation distincte | `@architect` | `arch/w19-adr-016` · `.worktree/arch-w19-adr-016` | `docs/architecture/adr/016-modele-bios-hle.md` (nouveau) | ADR-001/003/013/015 en lecture seule ; rapport et artefacts W18 pour le vocabulaire ; ne modifie aucune décision existante | ADR datée 2026-12-09, statut **Accepté**, auteur `@architect` : divergence reproductible du rang 14 (`swi` à `0x03000264` / `0x20000`) qualifiée d'écart **structurel** entre le HLE `Halt` de `gba-cpu`/`gba-mem` et le BIOS interprété de mGBA, donc `unclassified` ; investigation distincte ouverte, quatre preuves cumulatives et porte humaine dédiée requises avant tout correctif. Aucun calage, offset, changement de table `1S+nI` ni de verdict, aucune prose au futur, aucun compteur près d'un libellé de contrôle ni gain annoncé ; diff limité à l'ADR | ✅ LIVRÉ — ADR-016 acceptée : écart structurel du modèle BIOS HLE, investigation distincte et `unclassified`, sans droit de correctif |
| **W19-08** | **Croisements et note de suite** : renvoyer vers ADR-016 sans déplacer de décision | `@architect` | `arch/w19-crossrefs` · `.worktree/arch-w19-crossrefs` | `docs/architecture/adr/015-ticket-cycles-conditionnel.md`, `docs/architecture/adr/014-environnement-reproductible-de-mesure.md`, `docs/roadmap/backlog-vague-w18.md` | ADR-016 (W19-07) pour le titre et le statut normatif ; dettes W18 ; ce backlog en lecture seule. Ne touche ni ADR-016 (W19-07) ni le backlog W19 (W19-06) | Croisement court vers ADR-016 dans ADR-015 et ADR-014 : l'investigation HLE ne crée aucun droit de correctif et le provisionnement n'autorise pas de changement de cycles. Dans le backlog W18, note de suite W19 : investigation BIOS HLE, `cpal` sous porte humaine, zéro ticket de cycles, dettes conservées ; aucun statut de ticket, verdict ni gain modifié. Diff limité aux trois fichiers | ✅ LIVRÉ — croisements ADR-014/015 et note de suite du backlog W18 renvoyant vers ADR-016 sans déplacer de décision |
| **W19-09** | **Plan hors dépôt d'investigation BIOS HLE** : préparer la comparaison instruction par instruction sans toucher aux cycles | `@dev-core` | `fix/cpu-w19-hle-investigation` · `.worktree/devcore-w19-hle` | `/tmp/opencode/w19-hle-investigation-plan.md` (**hors dépôt**, worktree laissé propre) | `crates/gba-cpu/src/exec.rs` (`Halt`, `simule_dispatch_irq`, `execution_imbriquee`) et `crates/gba-mem/src/` en lecture seule ; traces W18, outillage déjà provisionné, ADR-013/015, ADR-016 (W19-07) | Protocole d'investigation de la divergence au `swi 0x20000` : instrumenter le chemin HLE et le comparer au BIOS interprété mGBA via `InstructionObservation` et `GBA_SIO_TRACE`, sans modifier de cycle, sans installer d'outil, sans lecture de `roms/` à l'exécution, sans valeur d'oracle ni calage. Inclure les quatre preuves de l'ADR-015, la séquence TDD, les critères de non-régression du verdict et un go/no-go. Aucun code, test, manifeste ni changement de cycles ; rapport du chemin du plan et résumé en cinq lignes | ✅ LIVRÉ — plan hors dépôt d'investigation HLE livré, sans cycle ni fichier du dépôt modifié |
| **W19-10** | **Plan hors dépôt de livraison `cpal` sous porte** : préparer la dépendance sans la poser | `@dev-media` | `fix/app-w19-cpal-plan` · `.worktree/devmedia-w19-cpal-plan` | `/tmp/opencode/w19-cpal-delivery-plan.md` (**hors dépôt**, worktree laissé propre) | Sysroot ALSA validé en W18, plan `/tmp/opencode/w17-alsa-provision-plan.md`, ADR-007, contrat W19-02 en lecture seule | Description précise d'une livraison conditionnée à une porte humaine : dépendance au manifeste `gba-app`, image CI épinglée avec `pkg-config`/`libasound2-dev`, adaptation optionnelle de `RecepteurApuSilencieux` implémentant `AudioWriteSink`, repli silencieux conservé si l'outillage manque, tests de non-régression ADR-007 et verdict. Aucun manifeste, `Cargo.lock`, CI, paquet ou installation modifié ici, aucun gain annoncé ; séquence TDD, risques et go/no-go ; rapport du chemin du plan et résumé en cinq lignes | ✅ LIVRÉ — plan hors dépôt de livraison `cpal` sous porte livré, sans manifeste ni verrou modifié ici |

Les livrables sont saisis comme **attendus** au cadrage ; leur état réel est
consolidé par l'orchestrateur aux portes. Aucun statut de livraison n'est
implicite dans ce tableau.

## Propriété des écritures

- **Contrats QA :** cinq surfaces disjointes, un seul écrivain par fichier —
  `tests/w19_hle_report.rs` (W19-01), `tests/w19_cpal_ready.rs` (W19-02),
  `tests/w19_ci_repro.rs` (W19-03), `benches/cpu_bus.rs` et
  `tests/w18_trace_provenance.rs` en commentaires seulement (W19-04),
  `tests/w19_no_cycle_lock.rs` (W19-05). W19-05 lit W18 en lecture seule ;
  W19-04 est le seul à reprendre des fichiers existants, et uniquement sur les
  commentaires nommés par l'audit. Aucun de ces agents ne touche aux suites
  antérieures, à `tests/README.md`, au LEDGER, aux scripts, aux manifestes, aux
  benches hors commentaires ni à `crates/*`.
- **Documentation :** `docs/roadmap/backlog-vague-w19.md` appartient à W19-06 ;
  `docs/architecture/adr/016-modele-bios-hle.md` à W19-07 ;
  `docs/architecture/adr/015-ticket-cycles-conditionnel.md`,
  `docs/architecture/adr/014-environnement-reproductible-de-mesure.md` et
  `docs/roadmap/backlog-vague-w18.md` à W19-08. Ces surfaces ne se recouvrent
  pas, y compris en lecture-écriture différée sur une même branche. ADR-016
  n'est écrite que par W19-07 ; le backlog W19 n'est écrit que par W19-06.
- **Artefacts hors dépôt :** W19-09 possède son plan d'investigation HLE et
  W19-10 son plan de livraison `cpal`. Chacun laisse son worktree propre : aucun
  de ces agents n'écrit dans `crates/*`, `docs/`, `tests/`, `benches/`, dans les
  manifestes, dans `.github/` ni dans le dépôt d'une autre manière. Les outils
  provisionnés et les traces W18 sont lus en lecture seule, jamais modifiés, et
  `roms/` n'est jamais lu à l'exécution des tests ou des benches.
- **Réservations après la porte A :** avant la porte G0, désormais ouverte et
  consignée en Livraison W19, `docs/ci/w19-reproducibilite.md` était une
  interface future produite par `@architect` sur une branche `arch/*` dédiée,
  sans être écrite par W19-03 ni par ce backlog. `.github/`, `Cargo.toml` et
  `Cargo.lock` étaient réservés à `@architect` sous porte humaine préalable et
  dédiée pour `cpal` ; `crates/gba-app/` à `@dev-media` pour un éventuel adaptateur
  natif, `crates/gba-mcp/` à `@dev-mcp`, `crates/gba-cpu/` et `crates/gba-mem/`
  à `@dev-core` ; toute évolution de `crates/gba-core/` reste à `@architect`
  sur une branche `arch/*`, avec go/no-go et escalade si un trait manquant bloque
  un producteur. Ces attributions n'étaient pas activées par ce backlog avant
  la porte G0, désormais ouverte et consignée en Livraison W19 : aucun
  manifeste, verrou, CI ni paquet n'était modifié à ce stade, et aucun changement
  de cycles n'était autorisé. Aucun `dyn Bus` dans les boucles critiques, aucun
  `Arc<Mutex<…>>` croisé, dispatch statique `<B: Bus>` et ordonnanceur central
  conservés.
- **Garde-fous :** retrait des `#[ignore]` ciblés uniquement après livraison et
  décision humaine ; LEDGER régénéré une seule fois par la vague depuis les deux
  journaux de verdict réels, par l'orchestrateur ; aucun compteur de contrôle
  recopié près d'un libellé de gate, de check ou de vérification ; aucune
  assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP, zéro
  `.unwrap()`, `.expect()`, `panic!()`, `unsafe`, `Instant` ni aléatoire ajouté
  dans `crates/*`.

## Dépendances et points de go/no-go

- **W19-01 → rapports et mesures W18 / ADR-015 / ADR-016.** Le contrat décrit
  l'interface future d'un rapport d'investigation sans créer ce fichier : la
  preuve RED porte sur une cause matérielle ou son absence documentée, avec
  compilation intacte. L'investigation n'est pas un droit de correctif : la
  divergence reste `unclassified` et aucune valeur de cycles n'est transformée
  en oracle.
- **W19-02 → provisionnement ALSA W18 / dette `cpal` / ADR-007.** Avant la porte
  G0, désormais ouverte et consignée en Livraison W19, les contrats préparaient
  un adaptateur optionnel sans ajouter de dépendance ni lancer de build `cpal` ;
  le manifeste, le verrou et la CI restaient gelés. Le repli
  silencieux conserve son caractère déterministe et le drain avant `Apu::step`
  reste à sa frontière de trame.
- **W19-03 → ADR-014 / outillage épinglé.** Avant la porte G0, désormais ouverte
  et consignée en Livraison W19, la reproductibilité était documentée, pas
  imposée à la CI : le job bench restait non bloquant et aucun verdict n'y était
  attaché. Aucun fichier CI n'était modifié par le contrat, et le document était
  écrit par `@architect` après la porte A, sur une surface réservée.
- **W19-04 → audit W18 finding F5.** Correction strictement documentaire sur
  deux commentaires ; aucune assertion, aucun test et aucune ligne de code
  bench modifiés, aucun RED fabriqué.
- **W19-05 → état W18.** Le verrou constate l'état réel en lecture seule ; une
  lacune réelle donne un RED, son absence donne des gardes vertes et un rapport
  explicite. Les croisements W19-08 ne déplacent ni la décision ni le statut :
  le verrou reste valable avant et après eux.
- **W19-06 / W19-07 / W19-08 / W19-09 / W19-10 → PR A.** Cadrage, décision,
  croisements et plans hors dépôt : aucun n'implémente de comportement
  matériel, de test armé, de manifeste ni de CI. Dans la PR A, W19-07 est
  fusionné avant W19-08 pour éviter un croisement pendant ; W19-08 ne modifie
  aucune décision d'ADR ni aucun statut de ticket. Les plans W19-09 et W19-10
  sont fournis comme preuves, sans être commités.
- **Ticket de cycles conditionnel.** Aucun ticket de cycles n'est ouvert dans
  W19. Les quatre preuves cumulatives de l'ADR-015, une cause matérielle
  sourcée GBATEK, un contrat QA RED et une porte humaine dédiée restent requis
  pour ouvrir, hors des dix numérotés ici, un ticket neuf avec sous-agent propre
  et brief répétant l'interdiction de calage. Aucun code de cycles n'est écrit
  dans W19 ; la dette SIO Normal demeure NO-GO / ESCALADE.
- **Porte `cpal` non activée avant G0.** Avant la porte G0, désormais ouverte et
  consignée en Livraison W19, aucun manifeste, `Cargo.lock`, CI, image, paquet
  ni dépendance native n'était modifié dans W19. La porte dédiée qui autoriserait
  ces changements n'était pas franchie par ce backlog ; le plan W19-10 ne la
  précédait que sur le plan documentaire.
- **Escalade.** Une surface contractuelle non couverte, un RED invalide, un
  blocage de contrat (notamment un trait `gba-core` manquant) ou l'épuisement
  des trois tentatives d'une chaîne d'outils suit la règle des trois tentatives
  puis est documenté à l'orchestrateur. Le Chef de Projet peut décider une PR
  de contrats complémentaire fusionnée avant l'implémentation concernée ; cela
  n'ajoute pas de porte ordinaire à la vague.

## Portes humaines et séquence

1. **PR A de contrats, de cadrage, de décision et de plans — `test/w19-contracts`.**
   Elle regroupe les suites WIP de W19-01, W19-02, W19-03 et W19-05 (RED si une
   lacune réelle existe pour W19-05), la correction commentaire W19-04, le
   cadrage W19-06, l'ADR-016 W19-07 et les croisements W19-08 (W19-07 avant
   W19-08). Les plans hors dépôt W19-09 et W19-10 sont fournis comme preuves,
   sans être commités. Les contrats portant un RED fournissent leur journal
   `--ignored --nocapture` sur cause matérielle, compilation intacte. Portes
   exigées avant la PR, puis rejouées par l'orchestrateur : `cargo fmt --all --
   --check`, `./scripts/gate.sh`, `./scripts/check-doc-drift.sh`,
   `git diff --check`. Sur les branches `feat/*`/`fix/*`, l'orchestrateur joue
   aussi `GBA_DIFF_BASE=origin/main ./scripts/check-perimeter.sh` et
   `check-branch-integrity.sh` ; sur les branches `arch/*`, ces contrôles de
   périmètre et d'intégrité sont sans objet. Le Chef de Projet fusionne sur
   `main` avant tout code ; aucun sous-agent ne franchit cette porte.
2. **Branche d'intégration — `integ/w19`.** Créée depuis `origin/main` après la
   PR A. Chaque implémentation ultérieure part d'une branche `feat/*` ou
   `fix/*` propre, avec un sous-agent neuf et un brief répétant les
   interdictions — zéro ticket de cycles, pas de calage ni d'ajustement
   empirique, pas de changement de manifeste/CI pour `cpal` avant sa porte
   dédiée, benches uniquement dans les cibles existantes. Avant chaque fusion
   dans `integ/w19`, l'orchestrateur rejoue les contrôles, le contrôle de
   périmètre avec la base `integ/w19` selon ADR-006, le contrôle d'intégrité et
   le verdict matériel, puis effectue un commit de fusion dédié (`--no-ff`) en
   consignant l'attribution par ticket. Le verdict reste mesuré par ticket,
   jamais agrégé ; aucun gain n'est annoncé dans un message de fusion ni dans
   la prose.
3. **PR B d'intégration — `integ/w19` vers `main`.** Audit `@qa-reviewer` sur
   le diff complet, LEDGER régénéré une seule fois depuis les deux journaux de
   verdict réels, puis fusion humaine en **Pull request / merge-commit** : c'est
   la deuxième porte. Aucun `push`, aucune PR et aucun merge depuis un
   sous-agent ; un contrôle vert ne vaut pas autorisation de fusionner. Les
   worktrees de ticket sont supprimés par l'orchestrateur après leur fusion,
   jamais par les agents. Les portes dédiées de l'ADR-015 (ticket de cycles)
   et de `cpal` (manifeste/CI) n'étaient pas activées par W19 avant la porte G0,
   désormais ouverte et consignée en Livraison W19.

## Critères d'acceptation de la vague W19

- Deux portes humaines franchies uniquement par le Chef de Projet ; mode de
  fusion conservé : **Pull request / merge-commit**.
- Un seul écrivain par fichier, artefact hors dépôt ou crate ; dix worktrees
  distincts sous `.worktree/` ; **zéro ticket de cycles** : aucun modèle de
  cycles, aucun `gba-cpu`/`gba-mem` modifié, aucune valeur d'oracle, ancre de
  score, offset plat ni special-casing `suite.gba`/PC/`KEY_A`. La divergence du
  rang 14 reste `unclassified` ; tout ticket SIO éventuel reste conditionnel
  aux quatre preuves de l'ADR-015, à une preuve RED et à une porte humaine
  dédiée avant tout code.
- Avant la porte G0, désormais ouverte et consignée en Livraison W19, `cpal`
  restait sans manifeste, verrou, CI, image, paquet ni dépendance native
  modifié : seuls les contrats et le plan hors dépôt étaient livrés, et toute
  implémentation était subordonnée à la porte dédiée.
- Portes du brief rejouées par l'orchestrateur sur chaque branche ; verdict
  matériel mesuré par ticket et enregistré seulement dans le LEDGER généré
  depuis les deux journaux ; aucun compteur de contrôle recopié dans la prose
  ni près d'un libellé de gate, de check ou de vérification.
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP,
  aucun ajustement empirique, aucun gain annoncé, aucune table `1S+nI`
  altérée, aucune colonne `expected` recopiée, aucune lecture de `roms/` à
  l'exécution des tests ou des benches (ADR-003).
- Zéro `.unwrap()`, `.expect()`, `panic!()`, `unsafe`, `Instant` ni aléatoire
  ajouté dans `crates/*` ; dispatch statique et ordonnanceur central conservés ;
  GBATEK reste la source de vérité matérielle.
- Dettes conservées : SIO Normal NO-GO / ESCALADE, `cpal` en attente de porte
  avant la porte G0, désormais ouverte et consignée en Livraison W19,
  divergence HLE `unclassified`. Aucune dette n'est soldée par une valeur de
  score, un calage implicite ou un changement de manifeste sans porte humaine.

**Phrase de cadrage (avant la porte G0, désormais ouverte et consignée en
Livraison W19) :** ouvrir une investigation distincte du modèle BIOS HLE
sans en tirer de droit de correctif, exiger un rapport sourcé et un verrou
« pas de cycle depuis HLE », préparer `cpal` par contrats et plan hors dépôt
sous porte humaine avant tout manifeste ou CI, documenter la reproductibilité
et corriger les commentaires obsolètes, puis écrire cadrage, ADR-016 et
croisements sur des périmètres disjoints, **zéro ticket de cycles dans W19**, en
laissant les deux portes humaines décider de toute implémentation ; les dettes
SIO Normal, `cpal` et HLE restaient ouvertes à ce stade et aucun gain n'est
annoncé.

## Livraison W19

- **Verdict :** inchangé. L'orchestrateur seul l'a rejoué ; aucune valeur de
  verdict, aucun PC, aucun gain ni aucun compteur de contrôle n'est repris dans
  la prose de ce backlog.
- **LEDGER :** régénéré une seule fois par la vague, par l'orchestrateur, depuis
  les deux journaux réels, dans la section générée de `tests/README.md` ;
  marqueur `eba99dd7…` consigné sans recopie de valeurs dans un libellé de
  contrôle. Aucun compteur de gate n'est déplacé hors des scripts.
- **NO-GO maintenu pour un ticket de cycles :** l'investigation HLE est
  reproductible mais reste `unclassified` ; deux des quatre preuves cumulatives
  de l'ADR-015 manquent encore (cause matérielle sourcée et contrat QA RED sur
  cette cause). Aucune cause n'est localisée, aucun correctif n'est écrit,
  aucun ticket de cycles n'est ouvert et le modèle de cycles est intact.
- **Porte G0 consignée :** franchie sous porte humaine. `cpal` est livré en
  dépendance optionnelle derrière la feature `audio` de `gba-app`, avec
  adaptateur `AudioWriteSink`, sonde ALSA et repli silencieux conservé si la
  sonde ALSA échoue ; `Cargo.lock` est verrouillé et les jobs CI `audio-build` et
  `bench-build` sont non bloquants. Les gardes historiques pré-G0 ont été
  révisées sous porte humaine par `@qa-reviewer`, et le contrat post-G0 est armé.
- **Dettes conservées :** SIO Normal reste NO-GO / ESCALADE ; la divergence HLE
  reste `unclassified`. Avant la porte G1, désormais ouverte et consignée dans
  la synthèse finale, `cpal` était optionnel mais non activé par défaut. Aucune
  dette n'est soldée par un calage, une ancre ou un gain annoncé.
- **Zéro ticket de cycles :** table `1S+nI` immuable, aucune assertion
  existante modifiée, aucun `#[ignore = "WIP"]` résiduel sur les surfaces W19.
- **Contrôles :** `cargo bench --no-run` et `cargo check --workspace --locked`
  verts, gate de release validée ; les libellés et décomptes des contrôles
  appartiennent aux scripts, jamais à ce document.
- **Mode de fusion conservé :** **Pull request / merge-commit**, avec les deux
  portes humaines ; aucun `push`, aucune ouverture de PR et aucun merge depuis
  un sous-agent.
