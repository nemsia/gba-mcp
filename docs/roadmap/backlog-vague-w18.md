# Backlog — Vague W18 (boucle de mesure SIO sous provisionnement contrôlé, zéro ticket de cycles)

Base au cadrage : `origin/main = 98a8902` (fin W17). Les dix worktrees sont
créés sous `.worktree/<nom>` (répertoire ignoré par git) ; chaque ticket a sa
branche, son sous-agent neuf et son brief prescriptif. La numérotation du tableau
ci-dessous est **normative** : elle fait foi pour rattacher chaque livrable à son
ticket, indépendamment des libellés de branches de fusion. Règles applicables :
GBATEK comme source de vérité matérielle, ADR-003 (ROM non versionnées),
ADR-006 amendée (vagues et concurrence par périmètres disjoints), ADR-007 (pont
d'écritures audio), ADR-012 (observation matérielle consignable), ADR-013
(mesure différentielle instruction par instruction), ADR-014 (environnement
reproductible de mesure) et ADR-015 (ticket de cycles conditionnel, ticket
W18-08).

**Au cadrage**, cette vague était une phase **TDD/cadrage et mesure sous
provisionnement contrôlé** : aucun contrat n'était encore armé définitivement
hors correction ciblée W18-05, aucune implémentation métier n'était écrite dans
`gba-cpu`, `gba-mem`,
`gba-ppu`, `gba-apu`, `gba-app`, `gba-cli` ni `gba-mcp`. Le mode de fusion
retenu reste **Pull request / merge-commit**, avec deux portes humaines ; aucun
sous-agent ne pousse, n'ouvre de PR et ne fusionne. Chaque agent s'arrête avant
la porte humaine.

## Admissibilité et état d'entrée

- **Livré avant la vague :** contrats W17 de performance et de traçabilité,
  benches de la consignation audio par trame et du point d'observation dans les
  cibles existantes `cpu_bus` et `scheduler`, validateur de format de trace
  `tests/tools/sio_trace_format.rs`, harnais `tests/tools/sio_diff.rs` alimenté
  par `GBA_SIO_TRACE`, inventaire Video NON EXECUTE, ADR-014, croisements et
  plans hors dépôt de construction mGBA instrumentée et de provisionnement ALSA.
  Aucune branche W17 n'est réactivée : les dix tickets partent de
  `origin/main`, pas d'un worktree ni d'un commit de W17.
- **Dettes W17 conservées telles quelles, comme entrées de cadrage et non comme
  valeurs :** déficit SIO Normal (W14-03 NO-GO / ESCALADE, sans dérive ni
  contrat, table `1S+nI` de `tests/cpu_halt_irq.rs` immuable) ; `cpal`
  indisponible dans l'environnement avec repli sur `RecepteurApuSilencieux`,
  aucun manifeste touché ; coût hôte de la consignation audio mesuré mais non
  isolé du blob JSON. Ce sont des diagnostics : aucune valeur d'oracle, ancre
  de score, offset plat ni gain n'en est déduit ici.
- **Autorisation humaine de provisionnement :** installer `DEVKITARM`/`mgba`
  (et, pour W18-02, `pkg-config` + `libasound2-dev`) est autorisé **uniquement
  dans un bac à sable isolé hors du dépôt** (`/tmp/opencode/`, conteneur, ou
  téléchargement et extraction de paquets sans installation globale). Aucun
  `sudo` interactif, aucun paquet installé sur le système, aucun fichier du
  dépôt, manifeste, `Cargo.lock`, workflow, script ni ROM modifié. L'autorisation
  porte sur le bac à sable, pas sur une levée des garde-fous du dépôt.
- **Au maximum trois tentatives :** chaque provisionnement fait l'objet d'au plus
  trois tentatives documentées, avec commande exacte, code de sortie et
  symptôme. Après trois échecs : arrêt immédiat, NO-GO motivé et escalade à
  l'orchestrateur ; aucun contournement, aucun calage, aucune quatrième voie.
  Une sonde qui échoue constate un état d'environnement (ADR-014), jamais une
  divergence matérielle.
- **Invariant de cycles — zéro ticket de cycles dans W18 :** aucun des dix
  tickets n'est habilité à modifier le modèle de cycles de `gba-cpu`/`gba-mem`,
  ni un modèle de waitstates. `crates/gba-cpu/` et `crates/gba-mem/` sont
  uniquement en lecture, y compris pour les plans hors dépôt. Les livrables
  sont des rapports de mesure, des contrats, une décision, des croisements et
  un plan : ni valeur d'oracle, ni lecture de la colonne `expected` de
  `roms/mgba-suite/src/sio-timing.c`, ni `+22`, ni offset plat, ni ancre de
  score, ni special-casing `suite.gba`/PC/`KEY_A`, ni assertion existante
  modifiée. En application de l'ADR-003, aucune lecture de `roms/` à
  l'exécution des tests ou des benches ; `roms/checksums.txt` n'est lu qu'en
  lecture seule pour une empreinte de cadrage.
- **Ticket SIO conditionnel et porte dédiée :** aucun ticket de cycles SIO
  n'est ouvert dans W18. L'ouverture éventuelle requiert quatre preuves
  cumulatives — trace instrumentée reproductible ×2, première divergence
  structurée (rang, PC, mnémonique, cycles des deux côtés), cause matérielle
  localisée d'après GBATEK et contrat QA RED — puis une **porte humaine
  dédiée** avant tout code (ADR-015). Elle donnerait lieu à un ticket neuf,
  hors des dix numérotés ici, avec sous-agent propre et brief répétant
  l'interdiction de calage. Aucun écart agrégé ne tient lieu de preuve.
- **Verdict :** l'orchestrateur seul lance le verdict de référence 14 suites et
  le rejoue ; aucun agent de ticket ne le lance ni ne recopie une valeur, un
  PC, un compteur ou un gain dans une assertion, un libellé de contrôle ou la
  prose. Le verdict est enregistré uniquement dans la section LEDGER générée
  une fois par la vague dans `tests/README.md`, depuis les deux journaux réels.
  Aucun gain n'est annoncé.
- **Concurrence :** les dix worktrees sont distincts et les périmètres
  d'écriture disjoints ; plusieurs tickets peuvent avancer en parallèle avec
  un sous-agent neuf et un brief répétant les interdictions. Un seul écrivain
  par fichier, par artefact hors dépôt ou par crate, y compris en
  lecture-écriture différée sur une même branche. La concurrence ne dispense
  ni du re-run des contrôles par l'orchestrateur, ni de l'attribution par
  ticket, ni des deux portes humaines.

## Tickets

| ID | Ticket | Agent | Branche · worktree | Périmètre d'écriture exclusif | Dépendances / entrées | Livrable attendu et preuve | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **W18-01** | **Mesure SIO instrumentée en bac à sable** : produire une trace externe reproductible sans toucher au dépôt | `@dev-core` | `fix/cpu-w18-sio-measure` · `.worktree/devcore-w18-sio-measure` | `/tmp/opencode/w18-sio-measurement.md` et `/tmp/opencode/w18-sio-trace.jsonl` (**hors dépôt**, worktree laissé propre) | Plans `/tmp/opencode/w17-mgba-instrumentation-plan.md` et `/tmp/opencode/w16-sio-instrumentation-plan.md` en lecture seule ; harnais W16-02, validateur W17-03, ADR-013/014, empreinte de `roms/checksums.txt` en lecture seule | Sonde des outils (`command -v`, versions), puis au plus trois tentatives de provisionnement documentées (commande, code, symptôme) ; GO/NO-GO motivé. En cas de succès : sources épinglées copiées hors dépôt, build témoin puis variante instrumentée, vérification bit à bit de la fenêtre ARM, trace JSONL `(pc, mnemonic, cycles, provenance)` alignée sur `InstructionObservation` et compatible avec `tests/tools/sio_diff.rs` et `tests/tools/sio_trace_format.rs` ; première divergence structurée sans colonne `expected`, `+22`, offset, ancre ni oracle ; reproductibilité ×2 exigée avant tout GO. Aucun cycle modifié, aucun ticket de cycles ouvert | ✅ LIVRÉ — mesure SIO instrumentée hors dépôt : outillage épinglé en bac à sable, ROM instrumentée bit à bit identique, traces reproductibles sur deux exécutions, première divergence structurée ; aucun fichier du dépôt modifié, zéro ticket de cycles |
| **W18-02** | **Provisionnement ALSA en bac à sable** : établir la faisabilité d'un futur chemin `cpal` sans levée de verrou | `@dev-media` | `fix/app-w18-alsa` · `.worktree/devmedia-w18-alsa` | `/tmp/opencode/w18-alsa-result.md` (**hors dépôt**, worktree laissé propre) | Plan `/tmp/opencode/w17-alsa-provision-plan.md`, `docs/roadmap/w14-cpal-provision.md` et ADR-014 en lecture seule ; dette `cpal` | Rejeu de la sonde, puis au plus trois voies de provisionnement documentées dans un bac à sable isolé (commande, code, symptôme). Si le provisionnement aboutit : sonde `pkg-config --exists alsa`, présence de `asoundlib.h` et de `libasound.so`, constat qu'un build `cpal` serait possible sans modifier le dépôt. Sinon : NO-GO et confirmation que `RecepteurApuSilencieux` reste le repli déterministe. Aucun manifeste, verrou, CI, verdict, valeur d'oracle ni gain | ✅ LIVRÉ — provisionnement ALSA hors dépôt : sonde puis sysroot isolé, `alsa-sys` compile ; livraison `cpal` NO-GO sans image CI, `RecepteurApuSilencieux` maintenu, manifeste, verrou et CI inchangés |
| **W18-03** | **Contrats du rapport de divergence SIO** : exiger une mesure structurée avant toute interprétation | `@qa-reviewer` | `test/w18-sio-report-contracts` · `.worktree/test-w18-sio-report` | `tests/w18_sio_report.rs` (nouveau) | Rapport W18-01 et trace éventuelle en lecture seule ; harnais W16-02, validateur W17-03, ADR-013/015, table `1S+nI` immuable | 2–3 contrats `#[ignore = "WIP"]` dont au moins un RED exigeant un rapport structuré (interface future documentée `tests/w18_sio_report/report.txt`, hors de ce commit) : provenance de la trace externe, reproductibilité ×2, première divergence avec rang et PC/mnémonique/cycles des deux côtés. Interdiction de la colonne `expected`, de `+22`, d'offset plat, d'ancre, de special-casing et de valeur d'oracle ; aucune lecture de `roms/` à l'exécution. Gardes vertes : table `1S+nI` intacte, harnais et validateur présents. Journal RED `--ignored --nocapture` code 101 sur cause matérielle ; aucune assertion existante modifiée, verdict non lancé | ✅ LIVRÉ — rapport `tests/w18_sio_report/report.txt` consigné depuis les artefacts réels (provenance, reproductibilité, divergence structurée), contrats verts |
| **W18-04** | **Contrats de provenance de trace** : refuser une trace non sourcée ou encastrée | `@qa-reviewer` | `test/w18-trace-provenance-contracts` · `.worktree/test-w18-trace-provenance` | `tests/w18_trace_provenance.rs` (nouveau) | Trace et rapport W18-01 en lecture seule ; validateur W17-03, ADR-003/013/014 | 2–3 contrats `#[ignore = "WIP"]` dont au moins un RED exigeant un sidecar documenté (interface future `tests/w18_trace_provenance/provenance.txt`, hors de ce commit) : origine externe de la trace, empreinte du fichier, version des outils, date de production, absence de ROM versionnée. Garde verte sur l'absence d'encastrement (`include_str!`/`include_bytes!`) d'une trace. Aucune valeur de verdict, score, ancre, lecture de `roms/` à l'exécution ni assertion existante modifiée ; journal RED code 101 sur cause matérielle, verdict non lancé | ✅ LIVRÉ — sidecar `tests/w18_trace_provenance/provenance.txt` consigné depuis les artefacts réels (empreinte, outils, date, absence de ROM versionnée), contrats verts |
| **W18-05** | **Fuite du harnais SIO** : borner la mémoire du validateur sans changer son interface | `@qa-reviewer` | `test/w18-sio-leak-contracts` · `.worktree/test-w18-leak` | `tests/tools/sio_diff.rs` (correction ciblée), `tests/w18_sio_leak.rs` (nouveau) | Réaudit W17 (constat sur le `Box::leak` préexistant), harnais W16-02, validateur W17-03, pilote `tests/w16_sio_pilot.rs` en lecture seule | Remplacement du `Box::leak` de `tests/tools/sio_diff.rs` par un texte possédé ou un internant borné, interface publique utilisée par le pilote W16 inchangée, sans cycle, sans oracle ni lecture de ROM. Contrat **armé** vérifiant l'absence de `Box::leak` dans `tests/tools/*.rs` et la compilation du pilote ; commentaire corrigé si nécessaire. Aucune assertion existante modifiée, aucun `#[ignore]` ajouté. Preuve : `cargo test --test w16_sio_pilot --test w18_sio_leak` vert, verdict non lancé | ✅ LIVRÉ — `Box::leak` du harnais remplacé par un internant borné, interface publique et pilote W16 inchangés, contrat armé vert |
| **W18-06** | **Isolation du bench audio** : distinguer le coût de consignation du coût hôte | `@qa-reviewer` | `test/w18-bench-isolation-contracts` · `.worktree/test-w18-bench-isolation` | `tests/w18_bench_isolation.rs` (nouveau) | Bench W17-01 dans la cible `cpu_bus`, correction F2 W16 (consignation en frontière de trame), ADR-007, plan W18-10 en lecture seule | 2–3 contrats `#[ignore = "WIP"]` dont au moins un RED exigeant une API de consignation typée sans blob JSON dans `gba-mcp` (état du récepteur sérialisable directement, ni `serde_json::to_value` ni `ecritures.to_vec()` dans la fonction), ordre ADR-007 et cycles inchangés ; interface future documentée, implémentation hors de ce commit. Garde verte : bench maintenu dans la cible existante `cpu_bus`, sans nouvelle cible `[[bench]]`, sans score ni `Instant` direct. Journal RED code 101 sur cause matérielle ; aucune assertion existante modifiée | ✅ LIVRÉ — consignation audio typée sans blob JSON (`EtatRecepteurApu`, trait statique, ponts `gba-mcp`/`gba-app`/`gba-apu`/bench), contrats verts, ordre ADR-007 et cycles inchangés |
| **W18-07** | **Cadrage de la vague** : tableau des dix tickets, agents, branches, worktrees, périmètres disjoints, dépendances, portes et mode de fusion | `@architect` | `arch/w18-cadrage` · `.worktree/arch-w18-cadrage` | `docs/roadmap/backlog-vague-w18.md` (ce document) | Brief commun W18 et numérotation normative, base `origin/main = 98a8902`, ADR-006 amendée, briefs W18-01 à W18-10 en lecture seule | Backlog livré avant la PR A, diff strictement limité à ce fichier ; portes du brief vertes ; aucun autre fichier du dépôt modifié | ✅ LIVRÉ — cadrage livré : tableau normatif, périmètres disjoints, dépendances, portes et mode de fusion |
| **W18-08** | **ADR-015 — ticket de cycles conditionnel** : fixer les preuves cumulatives et la porte humaine dédiée | `@architect` | `arch/w18-adr-015` · `.worktree/arch-w18-adr-015` | `docs/architecture/adr/015-ticket-cycles-conditionnel.md` (nouveau) | ADR-003, ADR-012, ADR-013 et ADR-014 en lecture seule ; rapports W18-01/02 pour le vocabulaire d'outillage | ADR datée 2026-12-09, statut **Accepté**, auteur `@architect` : ouverture d'un ticket de cycles SIO subordonnée à quatre preuves cumulatives — trace reproductible ×2, première divergence structurée (rang, PC, mnémonique, cycles), cause matérielle localisée d'après GBATEK et contrat QA RED — puis porte humaine dédiée avant tout code. Aucun correctif par écart agrégé, offset plat, `+22`, ancre ou colonne `expected` ; table `1S+nI` immuable, verdict indépendant. Aucune décision existante modifiée, aucune prose au futur, aucun compteur près d'un libellé de contrôle, aucune mention du mode de fusion écarté ni gain annoncé ; diff limité à l'ADR | ✅ LIVRÉ — ADR-015 acceptée : quatre preuves cumulatives et porte humaine dédiée, aucun ticket de cycles ouvert |
| **W18-09** | **Croisements et note de suite** : renvoyer vers ADR-015 sans déplacer de décision | `@architect` | `arch/w18-crossrefs` · `.worktree/arch-w18-crossrefs` | `docs/architecture/adr/003-roms-et-bus.md`, `docs/architecture/adr/013-mesure-differentielle-instruction.md`, `docs/architecture/adr/014-environnement-reproductible-de-mesure.md`, `docs/roadmap/backlog-vague-w17.md` | ADR-015 (W18-08) pour le titre et le statut normatif ; dettes W17 ; ce backlog en lecture seule | Croisement court vers ADR-015 dans les trois ADR : la mesure ne suffit pas à autoriser un correctif, la divergence structurée et la porte humaine sont requises, source de vérité GBATEK et méthode par rang inchangées. Note de suite W18 dans le backlog W17 : provisionnement bac à sable, mesure SIO, zéro ticket de cycles, dettes conservées, aucun statut, verdict ni gain modifié. Ni ADR-015 ni ce backlog ne sont touchés ; diff limité aux quatre fichiers | ✅ LIVRÉ — croisements ADR-003/013/014 et note de suite du backlog W17 livrés sans déplacer de décision |
| **W18-10** | **Plan hors dépôt de consignation typée** : préparer une API sans blob JSON | `@dev-mcp` | `fix/mcp-w18-typed-plan` · `.worktree/devmcp-w18-typed-plan` | `/tmp/opencode/w18-typed-consignation-plan.md` (**hors dépôt**, worktree laissé propre) | `crates/gba-mcp/src/lib.rs` (`consigner_audio_hote`), `crates/gba-app/src/gui.rs`, contrat W18-06 et ADR-007 en lecture seule | Plan d'API de consignation typée remplaçant `serde_json::to_value(recepteur)` et `ecritures.to_vec()` par un état sérialisable direct, sans cycle, sans `dyn`, sans dépendance circulaire (`gba-app` dépend déjà de `gba-mcp`), avec compatibilité des savestates (`#[serde(default)]`). Séquence TDD, risques, critères de non-régression du verdict et go/no-go. Aucun code, test, manifeste ni valeur d'oracle ; rapport du chemin du plan et résumé en cinq lignes | ✅ LIVRÉ — plan hors dépôt de consignation typée livré ; aucun code, manifeste ni valeur d'oracle |

Les livrables sont saisis comme **attendus** au cadrage ; leur état réel est
consolidé par l'orchestrateur aux portes. Aucun statut de livraison n'est
implicite dans ce tableau.

## Propriété des écritures

- **Contrats QA :** quatre fichiers de contrats disjoints, un seul écrivain par
  fichier — `tests/w18_sio_report.rs` (W18-03),
  `tests/w18_trace_provenance.rs` (W18-04), `tests/w18_sio_leak.rs` et
  `tests/tools/sio_diff.rs` (W18-05), `tests/w18_bench_isolation.rs` (W18-06).
  W18-05 est le seul à corriger un fichier existant, et uniquement sur la fuite
  nommée. Aucun de ces agents ne touche aux suites antérieures, à
  `tests/README.md`, au LEDGER, aux scripts, aux manifestes, aux benches ni à
  `crates/*`.
- **Documentation :** `docs/roadmap/backlog-vague-w18.md` appartient à W18-07 ;
  `docs/architecture/adr/015-ticket-cycles-conditionnel.md` à W18-08 ;
  `docs/architecture/adr/003-roms-et-bus.md`,
  `docs/architecture/adr/013-mesure-differentielle-instruction.md`,
  `docs/architecture/adr/014-environnement-reproductible-de-mesure.md` et
  `docs/roadmap/backlog-vague-w17.md` à W18-09. Ces surfaces ne se recouvrent
  pas, y compris en lecture-écriture différée sur une même branche. ADR-015
  n'est écrit que par W18-08 ; le backlog W18 n'est écrit que par W18-07.
- **Artefacts hors dépôt :** W18-01 possède ses deux artefacts de mesure,
  W18-02 son rapport ALSA et W18-10 son plan de consignation typée. Chacun
  laisse son worktree propre : aucun de ces agents n'écrit dans `crates/*`,
  `docs/`, `tests/`, `benches/`, dans les manifestes, dans `.github/` ni dans
  le dépôt d'une autre manière. `roms/` est lu en lecture seule par W18-01,
  jamais modifié, et jamais lu à l'exécution des tests ou des benches.
- **Réservations pour l'intégration (après la porte A, tickets neufs) :**
  `.github/`, `Cargo.toml`, `Cargo.lock` et `clippy.toml` restent à `@architect`
  sur une branche dédiée, avec porte humaine préalable ; `crates/gba-mcp/` à
  `@dev-mcp` pour une consignation typée éventuelle ; `crates/gba-app/` à
  `@dev-media` pour tout adaptateur audio natif éventuel ; `crates/gba-cpu/` et
  `crates/gba-mem/` à `@dev-core` ; toute évolution de `crates/gba-core/` reste
  à `@architect` sur une branche `arch/*` dédiée, avec go/no-go et escalade si
  un trait manquant bloque un producteur. Ces attributions ne sont pas activées
  par le présent backlog et n'autorisent aucun changement de cycles. Aucun
  `dyn Bus` dans les boucles critiques, aucun `Arc<Mutex<…>>` croisé, dispatch
  statique `<B: Bus>` et ordonnanceur central conservés.
- **Garde-fous :** retrait des `#[ignore]` ciblés uniquement après livraison et
  décision humaine ; LEDGER régénéré une seule fois par la vague depuis les
  deux journaux de verdict réels, par l'orchestrateur ; aucun compteur de
  contrôle recopié près d'un libellé de gate, de check ou de vérification ;
  aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP,
  zéro `.unwrap()`, `.expect()`, `panic!()`, `unsafe`, `Instant` ni aléatoire
  ajouté dans `crates/*`.

## Dépendances et points de go/no-go

- **W18-01 → plans W16/W17 et ADR-014.** La mesure est externe et sourcée :
  sonde, au plus trois tentatives documentées, GO/NO-GO, reproductibilité ×2
  avant tout GO. Une absence d'outil n'est pas une divergence ; une divergence
  n'est pas un correctif. Le harnais mesure, il ne corrige pas ; aucun modèle
  de cycles n'est modifié, aucun ticket de cycles n'est ouvert ici.
- **W18-02 → plan W17-10 / `w14-cpal-provision.md` / dette `cpal`.** Le
  provisionnement est tentative, documentée et bornée à trois voies ; le
  manifeste, le verrou et la CI restent gelés. Le repli silencieux conserve son
  caractère déterministe, sans dépendance au verdict ni annonce de gain.
- **W18-03 / W18-04 → W18-01 / ADR-013 / ADR-015.** Les contrats décrivent
  l'interface future d'un rapport et d'un sidecar de provenance sans créer ces
  fichiers : la preuve RED porte sur une cause matérielle, avec compilation
  intacte. Aucune trace n'est encastrée, aucune ROM n'est lue à l'exécution,
  aucune valeur de verdict n'est recopiée.
- **W18-05 → réaudit W17.** La correction est strictement ciblée sur le
  `Box::leak` et son commentaire ; l'interface publique du harnais et le pilote
  W16 restent compilables. Le contrat associé est armé, sans `#[ignore]` ; les
  assertions existantes demeurent intactes.
- **W18-06 / W18-10 → ADR-007 / bench W17-01.** Le contrat RED et le plan hors
  dépôt préparent une consignation typée sans modifier `gba-mcp` ni le bench ;
  l'ordre du drain avant `Apu::step`, la frontière de trame et la cible
  `cpu_bus` existante sont conservés. Aucune implémentation n'est faite avant
  une porte humaine distincte.
- **W18-07 / W18-08 / W18-09 / W18-10 → PR A.** Ce sont des livrables de
  cadrage, de décision, de croisement ou de plan : aucun ne modifie
  d'implémentation, de bench, de manifeste, de CI ni de comportement matériel.
  Dans la PR A, W18-08 est fusionné avant W18-09 pour éviter un croisement
  pendant ; W18-09 ne modifie aucune décision d'ADR ni aucun statut de ticket.
  Les rapports et mesures hors dépôt W18-01 et W18-02 sont fournis comme
  preuves, sans être commités.
- **Ticket de cycles conditionnel.** Aucun ticket de cycles n'est ouvert dans
  W18. Une divergence instruction par instruction réellement démontrée, avec
  les quatre preuves cumulatives de l'ADR-015 et une porte humaine dédiée,
  pourrait ouvrir un ticket neuf hors des dix numérotés ici, avec un sous-agent
  propre et un brief répétant l'interdiction de calage. Aucun code de cycles
  n'est écrit dans W18.
- **Escalade.** Une surface contractuelle non couverte, un RED invalide, un
  blocage de contrat (notamment un trait `gba-core` manquant) ou l'épuisement
  des trois tentatives de provisionnement suit la règle des trois tentatives
  puis est documenté à l'orchestrateur. Le Chef de Projet peut décider une PR
  de contrats complémentaire fusionnée avant l'implémentation concernée ; cela
  n'ajoute pas de porte ordinaire à la vague.

## Portes humaines et séquence

1. **PR A de contrats, de cadrage et de décision — `test/w18-contracts`.**
   Elle regroupe les suites WIP de W18-03, W18-04 et W18-06, le contrat armé
   W18-05, le cadrage W18-07, l'ADR-015 W18-08 et les croisements W18-09
   (W18-08 avant W18-09). Les artefacts hors dépôt W18-01, W18-02 et W18-10
   sont fournis comme preuves, sans être commités. Les contrats portant un RED
   fournissent leur journal `--ignored --nocapture`, et W18-05 fournit le sien
   sur les deux tests ciblés. Portes exigées avant la PR, puis rejouées par
   l'orchestrateur : `cargo fmt --all -- --check`, `./scripts/gate.sh`,
   `./scripts/check-doc-drift.sh`, `git diff --check`. Sur les branches
   `feat/*`/`fix/*`, l'orchestrateur joue aussi
   `GBA_DIFF_BASE=origin/main ./scripts/check-perimeter.sh` et
   `check-branch-integrity.sh` ; sur les branches `arch/*`, ces contrôles de
   périmètre et d'intégrité sont sans objet. Le Chef de Projet fusionne sur
   `main` avant tout code ; aucun sous-agent ne franchit cette porte.
2. **Branche d'intégration — `integ/w18`.** Créée depuis `origin/main` après la
   PR A. Chaque implémentation ultérieure part d'une branche `feat/*` ou
   `fix/*` propre, avec un sous-agent neuf et un brief répétant les
   interdictions — zéro ticket de cycles, pas de calage, pas d'ajustement
   empirique, benches uniquement dans les cibles existantes. Avant chaque
   fusion dans `integ/w18`, l'orchestrateur rejoue les contrôles, le contrôle
   de périmètre avec la base `integ/w18` selon ADR-006, le contrôle
   d'intégrité et le verdict matériel, puis effectue un commit de fusion
   dédié (`--no-ff`) en consignant l'attribution par ticket. Le verdict reste
   mesuré par ticket, jamais agrégé ; aucun gain n'est annoncé dans un message
   de fusion ni dans la prose.
3. **PR B d'intégration — `integ/w18` vers `main`.** Audit `@qa-reviewer` sur
   le diff complet, LEDGER régénéré une seule fois depuis les deux journaux de
   verdict réels, puis fusion humaine en **Pull request / merge-commit** : c'est
   la deuxième porte. Aucun `push`, aucune PR et aucun merge depuis un
   sous-agent ; un contrôle vert ne vaut pas autorisation de fusionner. Les
   worktrees de ticket sont supprimés par l'orchestrateur après leur fusion,
   jamais par les agents.

## Critères d'acceptation de la vague W18

- Deux portes humaines franchies uniquement par le Chef de Projet ; mode de
  fusion conservé : **Pull request / merge-commit**.
- Un seul écrivain par fichier, artefact hors dépôt ou crate ; dix worktrees
  distincts sous `.worktree/` ; **zéro ticket de cycles** : aucun modèle de
  cycles, aucun `gba-cpu`/`gba-mem` modifié, aucune valeur d'oracle, ancre de
  score, offset plat ni special-casing `suite.gba`/PC/`KEY_A`. Tout ticket SIO
  éventuel reste conditionnel aux quatre preuves de l'ADR-015, à une preuve
  RED et à une porte humaine dédiée avant tout code.
- Provisionnement strictement bac à sable, au plus trois tentatives par chaîne
  d'outils, journalisées ; au-delà : NO-GO et escalade, sans contournement.
  Aucun paquet système, manifeste, verrou, CI ni `.github/` modifié sans porte
  humaine ; les seules cibles de bench enregistrées restent `cpu_bus` et
  `scheduler`, sans nouvelle cible `[[bench]]`.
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
- Dettes W17 conservées : SIO Normal et `cpal`. Aucune dette n'est soldée par
  une valeur de score, un calage implicite ou un changement de manifeste sans
  porte humaine.

**Phrase de cadrage :** sonder et provisionner l'outillage de mesure dans un
bac à sable borné à trois tentatives, produire une trace SIO externe
reproductible et ses contrats de rapport et de provenance, borner la fuite du
harnais et préparer une consignation typée, puis fixer par ADR-015 les preuves
d'un ticket de cycles conditionnel ; écrire cadrage, décision et croisements sur
des périmètres disjoints, **zéro ticket de cycles dans W18**, et laisser les
deux portes humaines décider de toute implémentation ; les dettes SIO Normal et
`cpal` restent ouvertes et aucun gain n'est annoncé.

## Livraison W18

État consolidé après intégration dans `integ/w18` : les dix tickets du tableau
sont livrés. Seule leur colonne de statut a été mise à jour ; aucune autre
colonne n'est modifiée.

- **W18-01 :** mesure SIO instrumentée **hors dépôt** : devkitARM et mGBA
  épinglés en bac à sable, ROM instrumentée bit à bit identique à la ROM
  épinglée, traces mGBA et émulateur reproductibles sur deux exécutions,
  validateur conforme sur la totalité des entrées et première divergence
  structurée ; aucun fichier du dépôt modifié.
- **W18-02 :** provisionnement ALSA **hors dépôt** : sonde initiale puis
  extraction de paquets dans un sysroot isolé, `alsa-sys` compile ; livraison
  `cpal` NO-GO sans image CI ni porte humaine, `RecepteurApuSilencieux` maintenu
  comme repli déterministe, manifeste, verrou et CI inchangés.
- **W18-03 / W18-04 :** rapport `tests/w18_sio_report/report.txt` et sidecar
  `tests/w18_trace_provenance/provenance.txt` consignés depuis les artefacts
  réels : provenance, empreinte, reproductibilité, divergence structurée,
  outils, date de production et absence de ROM versionnée ; contrats verts,
  aucune trace encastrée.
- **W18-05 :** `Box::leak` du harnais SIO remplacé par un internant borné ;
  interface publique et pilote W16 inchangés, contrat armé vert.
- **W18-06 :** consignation audio typée sans blob JSON (`EtatRecepteurApu`, trait
  statique, ponts `gba-mcp`/`gba-app`/`gba-apu`/bench) ; contrats verts, ordre
  ADR-007 et cycles inchangés.
- **W18-07 à W18-10 :** cadrage, ADR-015, croisements ADR-003/013/014 et note
  de suite, plan hors dépôt de consignation typée ; aucune décision antérieure
  modifiée.

La compilation des benches (`cargo bench --no-run`) et l'absence de sondes
`#[ignore = "WIP"]` résiduelles ont été vérifiées par l'orchestrateur.

### Verdict et LEDGER

Le verdict 14 suites est strictement identique entre
`/tmp/opencode/verdict-w18-avant.log` et `/tmp/opencode/verdict-w18-final.log` :
aucune divergence de suite, de total ni de PC final, diff structuré vide.
Aucune valeur de verdict, ancre de score, ancre de cycles, gain ni compteur de
contrôle n'est recopié ici, en particulier dans un libellé de gate, de check ou
de vérification. La section LEDGER de `tests/README.md` a été générée une seule
fois par l'orchestrateur depuis ces deux journaux réels ; marqueur
`VERDICT:SHA256` `42fe902d…`, sans édition manuelle de la zone générée. Le
contrôle de provenance du LEDGER et la gate de release ont été rejoués sans
échec par l'orchestrateur.

Les coûts en cycles mentionnés dans cette section sont une **grandeur de mesure
historique** et le fragment `VERDICT:SHA256` un **marqueur de provenance** du
LEDGER généré, non des valeurs de verdict recopiées : la section LEDGER de
`tests/README.md` reste la référence canonique, sans nouvelle valeur ni
compteur de contrôle ajouté ici.

### Mesure et escalade NO-GO

La mesure instrumentée donne une première divergence au rang 14 : `swi` à
`0x03000264`, 131 206 cycles côté émulateur contre 3 côté mGBA, reproduite à
l'identique sur les deux exécutions. Elle est classée `unclassified` :
différence structurelle entre le BIOS HLE de `gba-cpu` et le BIOS interprété de
mGBA, non une cause matérielle localisée d'après GBATEK. Les quatre preuves
cumulatives de [ADR-015](../architecture/adr/015-ticket-cycles-conditionnel.md)
ne sont pas réunies : la cause matérielle sourcée et le contrat QA RED portant
cette cause manquent. **NO-GO pour un ticket de cycles** : aucun ticket ouvert,
aucun cycle modifié, aucun calage, aucune assertion existante modifiée.
Décision humaine en attente : clore en dette documentée ou autoriser une
investigation distincte du modèle BIOS HLE, avec porte humaine dédiée avant
tout code.

### Dettes et mode de fusion

Les dettes W17 restent ouvertes : SIO Normal demeure NO-GO / ESCALADE, sans
dérive ni contrat, table `1S+nI` immuable ; `cpal` reste sans image CI ni
autorisation de manifeste, et `RecepteurApuSilencieux` demeure le repli
déterministe. **Zéro ticket de cycles dans W18** : aucun modèle de cycles,
aucune colonne `expected`, aucun offset plat, ancre de score, `+22` ni
special-casing de suite, de PC ou de touche ; aucun ajustement empirique et
aucun gain n'est annoncé. Le mode de fusion conservé reste **Pull request /
merge-commit** avec ses deux portes humaines ; ce document ne pousse pas,
n'ouvre pas de PR et ne fusionne pas.

## Note de suite W19

La suite W19 ouvre une investigation distincte du modèle BIOS HLE
([ADR-016](../architecture/adr/016-modele-bios-hle.md)) : la divergence
reste `unclassified` au sens de l'ADR-015, sans cause matérielle sourcée
d'après GBATEK ni contrat QA RED portant cette cause. Cette investigation ne
crée aucun droit de correctif et n'ouvre **aucun ticket de cycles** : table
`1S+nI`, modèle de cycles et verdict de référence demeurent inchangés.

Le chemin `cpal` reste soumis à une porte humaine dédiée avant tout
changement de manifeste, de `Cargo.lock`, de CI ou de paquet ; en phase A,
seuls des contrats et un plan sont écrits, et `RecepteurApuSilencieux`
demeure le repli déterministe. Les dettes conservées — SIO Normal NO-GO /
ESCALADE et `cpal` en attente de porte — restent ouvertes.

Cette note ne modifie aucun statut de ticket, aucun verdict, aucune valeur
d'oracle ni aucun gain dans ce backlog ; elle ne pousse pas, n'ouvre pas de
PR et ne fusionne pas.
