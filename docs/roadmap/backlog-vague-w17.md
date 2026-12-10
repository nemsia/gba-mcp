# Backlog — Vague W17 (environnement de mesure et garde-fous de performance, zéro ticket de cycles)

Base au cadrage : `origin/main = 3fc204d` (fin W16). Les dix worktrees sont
créés sous `.worktree/<nom>` (répertoire ignoré par git) ; chaque ticket a sa
branche, son sous-agent neuf et son brief prescriptif. La numérotation du tableau
ci-dessous est **normative** : elle fait foi pour rattacher chaque livrable à son
ticket, indépendamment des libellés de branches de fusion. Règles applicables :
GBATEK comme source de vérité matérielle, ADR-003 (ROM non versionnées), ADR-006
amendée (vagues et concurrence par périmètres disjoints), ADR-007 (pont
d'écritures audio), ADR-012 (observation matérielle consignable), ADR-013
(mesure différentielle instruction par instruction) et ADR-014 (environnement
reproductible de mesure, ticket W17-07).

**Au cadrage**, cette vague était une phase **TDD/cadrage** : aucun contrat
n'était encore armé définitivement, aucune implémentation métier n'était écrite
dans `gba-cpu`,
`gba-mem`, `gba-ppu`, `gba-apu`, `gba-app`, `gba-cli` ni `gba-mcp`. Le mode de
fusion retenu reste **Pull request / merge-commit**, avec deux portes humaines ;
aucun sous-agent ne pousse, n'ouvre de PR et ne fusionne. Chaque agent s'arrête
avant la porte humaine.

## Admissibilité et état d'entrée

- **Livré avant la vague :** contrats W16 de traçabilité machine → MCP, de
  harnais différentiel SIO, de garde de passivité de l'observation, de
  consignation audio et de verrou anti-calage ; `InstructionObservation`
  remise à zéro sur `new`/`reset`/`load_rom`, chemin machine → MCP sans `params`,
  consignation audio en frontière de trame, harnais `tests/tools/sio_diff.rs`
  alimenté par `GBA_SIO_TRACE`, ADR-013 et plans hors dépôt d'instrumentation
  mGBA et de câblage machine → MCP. Aucune branche W16 n'est réactivée : les dix
  tickets partent de `origin/main`, pas d'un worktree ni d'un commit de W16.
- **Dettes W16 conservées telles quelles, comme entrées de cadrage et non comme
  valeurs :** déficit SIO Normal (W14-03 NO-GO / ESCALADE, sans dérive ni
  contrat, table `1S+nI` de `tests/cpu_halt_irq.rs` immuable) ; `cpal`
  indisponible dans l'environnement, sortie silencieuse recommandée, aucun
  manifeste touché. Ce sont des diagnostics : aucune valeur d'oracle, ancre de
  score, offset plat ni gain n'en est déduit ici.
- **Invariant de cycles — zéro ticket de cycles :** aucun ticket W17 n'est
  habilité à modifier le modèle de cycles de `gba-cpu`/`gba-mem`, ni aucun
  modèle de waitstates. `crates/gba-cpu/` et `crates/gba-mem/` sont uniquement
  en lecture, y compris pour les plans hors dépôt. Les livrables sont des
  contrats, des benches de mesure, une décision, des croisements et des plans :
  ni `+22`, ni offset plat, ni ancre, ni valeur d'oracle, ni lecture de la
  colonne `expected` de `roms/mgba-suite/src/sio-timing.c`, ni special-casing
  `suite.gba`/PC/`KEY_A`, ni assertion existante modifiée. Une divergence
  réelle n'autorise ni correctif ni ticket de cycles implicite : elle exigerait
  preuve RED, porte humaine dédiée et ticket neuf hors des dix numérotés ici.
- **Manifeste, verrou et CI gelés :** `criterion` est déjà une dépendance de
  développement du workspace ; les seules cibles bench enregistrées sont
  `cpu_bus` et `scheduler`. Les benches W17 s'ajoutent **dans ces deux fichiers
  existants** (`benches/cpu_bus.rs`, `benches/scheduler.rs`), sans nouvelle
  cible `[[bench]]`, sans `Cargo.toml`/`Cargo.lock` modifié, sans paquet
  installé et sans `.github/` touché. Tout changement de manifeste, de verrou
  ou de CI relève d'une porte humaine séparée et d'un ticket neuf, jamais d'un
  sous-agent de cette vague.
- **Reproductibilité :** l'outillage externe nécessaire à une mesure matérielle
  (trace mGBA instrumentée, `pkg-config` + en-têtes ALSA pour `cpal`) est
  documenté, sondé et provisionné de manière explicite selon ADR-014 ; aucun
  paquet n'est installé ici et le verdict ne dépend pas de cet outillage. En
  application de l'ADR-003, aucune lecture de `roms/` n'est tolérée à
  l'exécution des tests ou des benches.
- **Concurrence :** les dix worktrees sont distincts et les périmètres
  d'écriture disjoints ; plusieurs tickets peuvent avancer en parallèle avec
  un sous-agent neuf et un brief répétant les interdictions. Un seul écrivain
  par fichier ou par crate, y compris en lecture-écriture différée sur une même
  branche. La concurrence ne dispense ni du re-run des contrôles par
  l'orchestrateur, ni de l'attribution par ticket, ni des deux portes humaines.
- **Verdict :** l'orchestrateur seul lance le verdict matériel de référence et
  le rejoue avant/après ; aucun agent de ticket ne le lance ni ne recopie de
  valeur, de compteur ou de PC final dans une assertion, un libellé de gate ou
  la prose. Le verdict est enregistré uniquement dans la section LEDGER générée
  une fois par la vague dans `tests/README.md`, depuis les deux journaux réels.
  Aucun gain n'est annoncé.

## Tickets

| ID | Ticket | Agent | Branche · worktree | Périmètre d'écriture exclusif | Dépendances / entrées | Livrable attendu et preuve | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **W17-01** | **Bench de la consignation audio par trame** : mesurer le coût d'un chemin hôte réel, sans boucle d'instruction | `@qa-reviewer` | `test/w17-audio-bench-contracts` · `.worktree/test-w17-audio-bench` | `benches/cpu_bus.rs`, `tests/w17_audio_bench.rs` (nouveau) | W16-04 et correction F2 (consignation en frontière de trame), `McpServer::consigner_audio_hote`, ADR-007, dette `cpal`, cible `cpu_bus` en lecture seule | `bench_consigner_audio_par_trame` enregistré dans le groupe criterion existant de `cpu_bus`, récepteur sérialisable et tranche d'`AudioRegisterWrite` pré-alloués ; aucune boucle d'instruction dans la portion mesurée, aucune ROM, aucun `std::time::Instant` direct, aucune valeur de score ; `cargo bench --no-run --bench cpu_bus` = 0. Contrat `#[ignore = "WIP"]` : présence de la fonction, appel à `consigner_audio_hote`, absence de boucle par instruction et absence de ROM/oracle ; garde verte sur l'absence de nouvelle cible `[[bench]]` et de toute dépendance autre que `criterion`. Journal `--ignored --nocapture` code 101 sur la cause matérielle « bench absent », compilation intacte ; aucune assertion existante modifiée | ✅ LIVRÉ |
| **W17-02** | **Bench du point d'observation** : mesurer le coût de l'accès à l'observation par instruction | `@qa-reviewer` | `test/w17-observation-bench-contracts` · `.worktree/test-w17-observation-bench` | `benches/scheduler.rs`, `tests/w17_observation_bench.rs` (nouveau) | ADR-012 et ADR-013, `InstructionObservation`, `Cpu::last_observation()`, table `1S+nI` en lecture seule, cible `scheduler` | `bench_observation_par_instruction` enregistré dans le groupe criterion existant de `scheduler`, CPU pré-alloué ; aucune allocation dans la boucle mesurée, aucune ROM, aucun `Instant` direct, aucun cycle modifié, aucune valeur de score ; `cargo bench --no-run --bench scheduler` = 0. Contrat `#[ignore = "WIP"]` : fonction nommée, appel à `last_observation`, absence de `String`/`Vec`/`format!`/`to_string` dans la portion mesurée, absence de ROM/oracle, table `1S+nI` intacte ; garde verte sur l'absence de nouvelle cible `[[bench]]`. Journal RED code 101 sur cause matérielle, compilation intacte ; aucune assertion existante modifiée | ✅ LIVRÉ |
| **W17-03** | **Validateur du format de trace SIO externe** : refuser une trace incomplète sans la comparer silencieusement | `@qa-reviewer` | `test/w17-sio-format-contracts` · `.worktree/test-w17-sio-format` | `tests/w17_sio_format.rs` (nouveau) | `tests/tools/sio_diff.rs` (W16-02), variable `GBA_SIO_TRACE`, plan W17-09 en lecture seule | 2–3 contrats `#[ignore = "WIP"]` dont au moins un RED exigeant un validateur documenté (interface future `tests/tools/sio_trace_format.rs`, décrite dans le fichier, hors de ce commit) : chaque entrée porte `pc`, `mnemonic`, `cycles` avec provenance de la trace, et une entrée incomplète est refusée sans panique. Aucune lecture de `roms/`, colonne `expected`, `+22`, offset ni ancre de score ; contrats structurels, compilation verte. Journal `--ignored --nocapture` code 101 sur cause matérielle ; aucune assertion existante modifiée | ✅ LIVRÉ |
| **W17-04** | **Traçabilité release et LEDGER** : verrouiller les sources uniques de décompte et de marqueur | `@qa-reviewer` | `test/w17-release-contracts` · `.worktree/test-w17-release` | `tests/w17_release_contract.rs` (nouveau) | `scripts/gate.sh`, `scripts/release_check.sh`, `tests/tools/update_ledger.py`, section LEDGER de `tests/README.md`, docs normatifs en lecture seule | 2–4 contrats en lecture seule : `scripts/gate.sh` source unique des décomptes de portes, `scripts/release_check.sh` source unique du verdict release, `tests/tools/update_ledger.py` seul générateur du marqueur `VERDICT:SHA256`, marqueur unique dans `tests/README.md`, aucun compteur de contrôle recopié près d'un libellé gate/check dans les docs normatifs, aucune mention du mode de fusion écarté. Motifs interdits assemblés à l'exécution, jamais recopiés littéralement. Si aucune lacune réelle n'existe : gardes vertes et motif explicite, sans RED fabriqué. Aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP, aucun verdict lancé, aucune valeur recopiée | ✅ LIVRÉ |
| **W17-05** | **Inventaire de la suite Video NON EXECUTE** : documenter le périmètre sans poursuivre de score | `@qa-reviewer` | `test/w17-video-scope-contracts` · `.worktree/test-w17-video-scope` | `tests/w17_video_scope.rs` (nouveau) | Verdict 14 suites en lecture seule par l'orchestrateur, GBATEK et sources mGBA épinglées en lecture seule | 2–3 contrats `#[ignore = "WIP"]` dont au moins un RED exigeant un inventaire documentaire nommé (`tests/w17_video_scope/inventory.txt`, hors de ce commit) précisant pourquoi la suite n'est pas exécutée et quels prérequis (ROM épinglée, rubriques GBATEK, source mGBA) seraient nécessaires. Strictement observationnel : aucune lecture de `roms/` à l'exécution, aucune valeur d'oracle, compteur de réussite, PC, touche ni score ; contrats structurels, compilation verte, journal RED code 101 sur cause matérielle ; aucune assertion existante modifiée | ✅ LIVRÉ |
| **W17-06** | **Cadrage de la vague** : tableau des dix tickets, agents, branches, worktrees, périmètres disjoints, dépendances, portes et mode de fusion | `@architect` | `arch/w17-cadrage` · `.worktree/arch-w17-cadrage` | `docs/roadmap/backlog-vague-w17.md` (ce document) | Brief commun W17 et numérotation normative, base `origin/main = 3fc204d`, ADR-006 amendée, briefs W17-01 à W17-10 en lecture seule | Backlog livré avant la PR A, diff strictement limité à ce fichier ; portes du brief vertes ; aucun autre fichier du dépôt modifié | ✅ LIVRÉ |
| **W17-07** | **ADR-014 — environnement reproductible de mesure** : décider le provisionnement explicite de l'outillage externe | `@architect` | `arch/w17-adr-014` · `.worktree/arch-w17-adr-014` | `docs/architecture/adr/014-environnement-reproductible-de-mesure.md` (nouveau) | ADR-003, ADR-012 et ADR-013 en lecture seule ; plans W17-09 et W17-10 pour le vocabulaire d'outillage | ADR datée 2026-12-09, statut **Accepté**, auteur `@architect` : tout outil externe nécessaire à une mesure matérielle (trace mGBA instrumentée via `DEVKITARM`/`mgba`, compilation `cpal` via `pkg-config` + en-têtes ALSA) est provisionné de manière explicite et reproductible (CI documentée, sonde de présence, repli silencieux), sans modifier un manifeste ni installer un paquet depuis un sous-agent, et sans faire dépendre le verdict de cet outillage. Aucune décision existante modifiée, aucune prose au futur, aucun compteur près d'un libellé gate/check, aucune mention du mode de fusion écarté, aucun gain annoncé ; diff limité à l'ADR | ✅ LIVRÉ |
| **W17-08** | **Croisements et note de suite** : renvoyer vers ADR-014 sans déplacer de décision | `@architect` | `arch/w17-crossrefs` · `.worktree/arch-w17-crossrefs` | `docs/architecture/adr/003-roms-et-bus.md`, `docs/architecture/adr/013-mesure-differentielle-instruction.md`, `docs/roadmap/backlog-vague-w16.md` | ADR-014 (W17-07) pour le titre et le statut normatif ; dettes W16 ; ce backlog en lecture seule | Une courte ligne de croisement dans ADR-003 et ADR-013 vers ADR-014 (outillage de mesure externe et reproductible, source de vérité matérielle et méthode par rang inchangées) et une note de suite dans le backlog W16 (W17 prépare l'environnement de mesure et les benches, zéro ticket de cycles, dettes SIO Normal et `cpal` conservées, aucune valeur de verdict ni statut de ticket modifié, aucun gain annoncé). Ni ADR-014 ni ce backlog ne sont touchés ; diff limité aux trois fichiers | ✅ LIVRÉ |
| **W17-09** | **Plan hors dépôt de construction mGBA instrumentée** : protocole de trace SIO reproductible | `@dev-core` | `fix/w17-mgba-instrumentation-plan` · `.worktree/devcore-w17-mgba-plan` | `/tmp/opencode/w17-mgba-instrumentation-plan.md` (**hors dépôt**, worktree laissé propre) | Plan W16-09 (`/tmp/opencode/w16-sio-instrumentation-plan.md`) et W17-03 en lecture seule ; `roms/mgba-suite/src/` en lecture seule ; ADR-014 | Plan : provisionner `DEVKITARM`/`mgba` dans un bac à sable CI ou local (commandes non exécutées), construire une ROM instrumentée **hors du dépôt**, émettre la trace SIO `(PC, mnémonique, cycles)` au format validé par W17-03 et l'alimenter via `GBA_SIO_TRACE` dans `tests/tools/sio_diff.rs` ; sonde de présence des outils, go/no-go pour un futur ticket de cycles unique sur divergence prouvée, critères d'absence de calage et de non-régression du verdict. Aucun paquet installé, aucun `roms/` modifié, aucun code ni test touché, aucune valeur d'oracle ; rapport du chemin du plan et résumé en cinq lignes | ✅ LIVRÉ |
| **W17-10** | **Plan hors dépôt de provisionnement ALSA/`cpal`** : rendre une future compilation native reproductible | `@dev-media` | `fix/w17-alsa-provision-plan` · `.worktree/devmedia-w17-alsa-plan` | `/tmp/opencode/w17-alsa-provision-plan.md` (**hors dépôt**, worktree laissé propre) | `docs/roadmap/w14-cpal-provision.md` et ADR-014 en lecture seule ; dette `cpal` | Plan : provisionnement reproductible de `pkg-config` + en-têtes ALSA de développement pour une future compilation `cpal`, sonde de présence, étape d'installation **proposée mais non exécutée**, politique de repli sur `RecepteurApuSilencieux`, absence de changement de manifeste sans porte humaine, absence de dépendance au verdict (chemin headless) ; séquence TDD, risques, go/no-go et critères de non-calage. Aucun code, test, manifeste ni paquet touché, aucune valeur d'oracle ; rapport du chemin du plan et résumé en cinq lignes | ✅ LIVRÉ |

Les livrables sont saisis comme **attendus** au cadrage ; leur état réel est
consolidé par l'orchestrateur aux portes. Aucun statut de livraison n'est
implicite dans ce tableau.

## Propriété des écritures

- **Contrats et benches QA :** cinq fichiers de contrats disjoints, un seul
  écrivain par fichier — `tests/w17_audio_bench.rs`,
  `tests/w17_observation_bench.rs`, `tests/w17_sio_format.rs`,
  `tests/w17_release_contract.rs` et `tests/w17_video_scope.rs` — et deux
  fichiers de bench disjoints, un seul écrivain par cible — `benches/cpu_bus.rs`
  (W17-01) et `benches/scheduler.rs` (W17-02). Aucun de ces agents ne touche
  aux suites antérieures, à `tests/README.md`, au LEDGER, aux scripts, aux
  manifestes ni à `crates/*`.
- **Documentation :** `docs/roadmap/backlog-vague-w17.md` appartient à W17-06 ;
  `docs/architecture/adr/014-environnement-reproductible-de-mesure.md` à W17-07 ;
  `docs/architecture/adr/003-roms-et-bus.md`,
  `docs/architecture/adr/013-mesure-differentielle-instruction.md` et
  `docs/roadmap/backlog-vague-w16.md` à W17-08. Ces surfaces ne se recouvrent
  pas, y compris en lecture-écriture différée sur une même branche. ADR-014
  n'est écrit que par W17-07 ; les autres ADR restent intactes hors croisements
  nommés.
- **Plans :** W17-09 et W17-10 livrent chacun un fichier hors dépôt et
  laissent leur worktree propre. Aucun des deux n'écrit dans `crates/*`,
  `docs/`, `tests/`, `benches/`, dans les manifestes, dans `.github/` ni dans
  le dépôt d'une autre manière. `roms/` est lu en lecture seule par W17-09,
  jamais modifié, et jamais lu à l'exécution des tests ou des benches
  (ADR-003).
- **Réservations pour l'intégration (après la porte A, tickets neufs) :**
  `.github/`, `Cargo.toml`, `Cargo.lock` et `clippy.toml` restent à `@architect`
  sur une branche dédiée, avec porte humaine préalable ; `crates/gba-app/` à
  `@dev-media` pour tout adaptateur audio natif éventuel ; `crates/gba-mcp/`
  reste à `@dev-mcp` ; `crates/gba-cpu/` et `crates/gba-mem/` à `@dev-core` ;
  toute évolution de `crates/gba-core/` reste à `@architect` sur une branche
  `arch/*` dédiée, avec go/no-go et escalade si un trait manquant bloque un
  producteur. Ces attributions sont distinctes, ne sont pas activées par le
  présent backlog et n'autorisent aucun changement de cycles. Aucun `dyn Bus`
  dans les boucles critiques, aucun `Arc<Mutex<…>>` croisé, dispatch statique
  `<B: Bus>` et ordonnanceur central conservés.
- **Garde-fous :** retrait des `#[ignore]` ciblés uniquement après livraison et
  décision humaine ; LEDGER régénéré une seule fois par la vague depuis les
  deux journaux de verdict réels, par l'orchestrateur ; aucun compteur de gate
  recopié près d'un libellé de gate, de check ou de vérification ; aucune
  assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP.

## Dépendances et points de go/no-go

- **W17-01 → W16-04 / ADR-007 / dette `cpal`.** Le bench mesure une
  consignation par trame sur un chemin hôte déjà livré, sans introduire de
  dépendance native ni d'allocation par instruction. `cpal` reste hors de
  portée : son provisionnement est documenté par W17-10 et ADR-014, avec porte
  humaine avant tout manifeste.
- **W17-02 → ADR-012 / ADR-013 / table `1S+nI`.** Le bench est strictement
  observationnel : il mesure l'accès au point d'observation existant, il ne
  modifie ni sa publication ni le modèle de cycles. Aucune divergence mesurée
  n'autorise de correctif implicite.
- **W17-03 → W16-02 / W17-09 / ADR-013.** Le validateur verrouille le format
  de la trace externe avant toute comparaison : une trace mal formée est
  refusée sans panique. Le harnais mesure, il ne corrige pas. L'interface du
  validateur est documentée dans le contrat et créée dans un ticket distinct ;
  aucun `roms/` lu à l'exécution (ADR-003).
- **W17-04 → sources uniques et LEDGER.** Le contrat vérifie en lecture seule
  que décomptes, verdict release et marqueur ont une source unique ; il ne
  modifie ni script, ni doc, ni LEDGER, ne lance pas le verdict et ne recopie
  aucune valeur.
- **W17-05 → verdict 14 suites en lecture seule.** La suite Video NON EXECUTE
  est inventoriée comme périmètre à documenter, jamais comme cible de score ;
  aucun PC, touche, compteur de réussite ni valeur d'oracle n'est enregistré.
- **W17-06 / W17-07 / W17-08 / W17-09 / W17-10 → PR A.** Ce sont des livrables
  de cadrage, de décision, de croisement ou de plan : aucun ne modifie
  d'implémentation, de bench, de manifeste, de CI ni de comportement matériel.
  Dans la PR A, W17-07 est fusionné avant W17-08 pour éviter un croisement
  pendant ; W17-08 ne modifie aucune décision d'ADR ni aucun statut de ticket.
  Si un choix structurant apparaît, il relève d'une ADR nouvelle écrite par
  `@architect` dans un ticket distinct.
- **Ticket de cycles conditionnel.** Aucun ticket de cycles n'est ouvert dans
  W17. Une divergence instruction par instruction réellement démontrée, avec
  preuve RED, go/no-go explicite et porte humaine dédiée, pourrait ouvrir un
  ticket neuf hors des dix numérotés ici, avec un sous-agent propre et un brief
  répétant l'interdiction de calage. Aucun code de cycles n'est écrit dans W17.
- **Escalade.** Une surface contractuelle non couverte, révélée par un RED
  invalide ou un blocage de contrat (notamment un trait `gba-core` manquant),
  suit la règle des trois tentatives puis est documentée à l'orchestrateur.
  Le Chef de Projet peut décider une PR de contrats complémentaire fusionnée
  avant l'implémentation concernée ; cela n'ajoute pas de porte ordinaire à la
  vague.

## Portes humaines et séquence

1. **PR A de contrats et de cadrage — `test/w17-contracts`.** Elle regroupe les
   suites WIP de W17-01 à W17-05 (avec les benches ajoutés aux cibles
   existantes), le cadrage W17-06, l'ADR-014 W17-07 et les croisements W17-08
   (W17-07 avant W17-08). Les plans hors dépôt W17-09 et W17-10 sont fournis
   comme preuves sans être commités. Chaque contrat QA portant un RED fournit
   son journal `--ignored --nocapture` ; `cargo bench --no-run --bench cpu_bus`
   et `cargo bench --no-run --bench scheduler` sont exigés pour les deux
   benches. Portes exigées avant la PR, puis rejouées par l'orchestrateur :
   `cargo fmt --all -- --check`, `./scripts/gate.sh`,
   `./scripts/check-doc-drift.sh`, `git diff --check`. Sur les branches
   `feat/*`/`fix/*`, l'orchestrateur joue aussi
   `GBA_DIFF_BASE=origin/main ./scripts/check-perimeter.sh` et
   `check-branch-integrity.sh` ; sur les branches `arch/*`, ces contrôles de
   périmètre et d'intégrité sont sans objet. Le Chef de Projet fusionne sur
   `main` avant tout code ; aucun sous-agent ne franchit cette porte.
2. **Branche d'intégration — `integ/w17`.** Créée depuis `origin/main` après la
   PR A. Chaque implémentation ultérieure part d'une branche `feat/*` ou
   `fix/*` propre, avec un sous-agent neuf et un brief répétant les
   interdictions — zéro ticket de cycles, pas de calage, pas d'ajustement
   empirique, benches uniquement dans les cibles existantes. Avant chaque
   fusion dans `integ/w17`, l'orchestrateur rejoue les contrôles, le contrôle
   de périmètre avec la base `integ/w17` selon ADR-006, le contrôle
   d'intégrité et le verdict matériel, puis effectue un commit de fusion
   dédié (`--no-ff`) en consignant l'attribution par ticket. Le verdict reste
   mesuré par ticket, jamais agrégé ; aucun gain n'est annoncé dans un message
   de fusion ni dans la prose.
3. **PR B d'intégration — `integ/w17` vers `main`.** Audit `@qa-reviewer` sur
   le diff complet, LEDGER régénéré une seule fois depuis les deux journaux de
   verdict réels, puis fusion humaine en **Pull request / merge-commit** : c'est
   la deuxième porte. Aucun `push`, aucune PR et aucun merge depuis un
   sous-agent ; un contrôle vert ne vaut pas autorisation de fusionner. Les
   worktrees de ticket sont supprimés par l'orchestrateur après leur fusion,
   jamais par les agents.

## Critères d'acceptation de la vague W17

- Deux portes humaines franchies uniquement par le Chef de Projet ; mode de
  fusion conservé : **Pull request / merge-commit**.
- Un seul écrivain par fichier ou par crate ; dix worktrees distincts sous
  `.worktree/` ; **zéro ticket de cycles** : aucun modèle de cycles, aucun
  `gba-cpu`/`gba-mem` modifié, aucune valeur d'oracle, ancre de score, offset
  plat ni special-casing `suite.gba`/PC/`KEY_A`. Tout ticket SIO éventuel reste
  conditionnel à une divergence démontrée, une preuve RED et une porte humaine
  dédiée avant tout code.
- Aucun manifeste, verrou, paquet, CI ni `.github/` modifié sans porte humaine ;
  `criterion` reste la dépendance unique des benches et les seules cibles
  enregistrées restent `cpu_bus` et `scheduler`, sans nouvelle cible
  `[[bench]]`.
- Portes du brief rejouées par l'orchestrateur sur chaque branche ; verdict
  matériel mesuré par ticket et enregistré seulement dans le LEDGER généré
  depuis les journaux ; aucun compteur de contrôle recopié dans la prose ni
  près d'un libellé de gate, de check ou de vérification.
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP,
  aucun ajustement empirique, aucun gain annoncé, aucune table `1S+nI`
  altérée, aucune colonne `expected` recopiée, aucune lecture de `roms/` à
  l'exécution des tests ou des benches (ADR-003).
- Zéro `.unwrap()`, `.expect()`, `panic!()`, `unsafe`, `Instant` ni aléatoire
  ajouté dans `crates/*` ; dispatch statique et ordonnanceur central conservés ;
  GBATEK reste la source de vérité matérielle.
- Dettes W16 conservées : SIO Normal et `cpal`. Aucune dette n'est soldée par
  une valeur de score, un calage implicite ou un changement de manifeste sans
  porte humaine.

**Phrase de cadrage :** écrire d'abord les contrats de performance et de
traçabilité, les deux benches dans les cibles existantes, la décision
d'environnement reproductible, les croisements et les plans hors dépôt sur des
périmètres disjoints, sans aucun ticket de cycles, puis laisser les deux portes
humaines décider de toute implémentation ; l'outillage externe reste sondé et
provisionné sans paquet installé ni manifeste touché, et les dettes SIO Normal
et `cpal` restent ouvertes.

## Livraison W17

État consolidé après intégration dans `integ/w17` : les dix tickets du tableau
sont livrés. Seule leur colonne de statut a été mise à jour ; aucune autre
colonne n'est modifiée.

- **W17-01 / W17-02 :** benches de la consignation audio par trame et du point
  d'observation par instruction dans les cibles existantes `cpu_bus` et
  `scheduler` ; contrats armés, manifeste inchangé, aucun `Instant` direct ;
  aucune allocation explicite dans le corps du banc ; la mesure inclut la
  sérialisation et la copie internes à `consigner_audio_hote` (frontière de
  trame).
- **W17-03 :** validateur documenté `tests/tools/sio_trace_format.rs` et pilote
  compilable `tests/w17_sio_format_pilot.rs` ; une trace incomplète est refusée
  sans panique, aucune lecture de `roms/` à l'exécution.
- **W17-04 :** gardes de traçabilité release/LEDGER vertes, sources uniques
  inchangées.
- **W17-05 :** inventaire `tests/w17_video_scope/inventory.txt` : suite Video
  NON EXECUTE, motif, ROM épinglée, rubriques GBATEK et source mGBA.
- **W17-06 à W17-10 :** cadrage, ADR-014, croisements ADR-003/ADR-013 et note
  de suite du backlog W16, plans mGBA et ALSA livrés hors dépôt ; aucun plan
  n'a modifié le dépôt.

### Verdict et LEDGER

Le verdict 14 suites est strictement identique entre
`/tmp/opencode/verdict-w17-avant.log` et
`/tmp/opencode/verdict-w17-final.log` : aucune divergence de suite, de total ni
de PC final. Aucun compteur de gate, aucune valeur de verdict, ancre de score
ni gain n'est recopié ici, en particulier dans un libellé de contrôle. La
section LEDGER de `tests/README.md` a été générée une seule fois par
l'orchestrateur depuis ces deux journaux réels ; marqueur `VERDICT:SHA256`
`80834478…`, sans édition manuelle de la zone générée.

### Dettes et mode de fusion

Les dettes W16 restent ouvertes : SIO Normal demeure NO-GO sans divergence
démontrée, et `cpal` n'est pas installé dans l'environnement ; aucun manifeste
ni paquet n'a été modifié. **Zéro ticket de cycles** : aucun modèle de cycles,
aucune table `1S+nI`, aucune colonne `expected`, aucun ajustement empirique ni
aucune assertion existante modifiée. Aucun gain n'est annoncé. Le mode de
fusion conservé reste **Pull request / merge-commit** avec ses deux portes
humaines ; ce document ne pousse pas, n'ouvre pas de PR et ne fusionne pas.

## Note de suite (W18)

La vague W18 reprend ce cadrage sans modifier ses décisions. Elle est une
phase de **mesure SIO sous provisionnement contrôlé** : outillage externe
(`DEVKITARM`, `mgba` et, optionnellement, ALSA) installé uniquement dans un
bac à sable isolé hors dépôt, sous autorisation humaine déjà accordée, sans
installation système globale, sans `sudo` interactif et sans modification du
dépôt, du manifeste, de `Cargo.lock`, de la CI ni des ROMs. Après au plus
trois tentatives documentées, l'absence d'outillage conduit à un NO-GO motivé
et à une escalade, sans contournement ni calage. La sonde constate
l'environnement (ADR-014), la mesure suit la méthode de l'ADR-013, et le
verdict de référence est rejoué par l'orchestrateur seul : aucune valeur n'est
recopiée ici (ADR-003, ADR-014).

**Zéro ticket de cycles dans W18.** Un ticket SIO conditionnel (ADR-015)
n'est ouvert que sur divergence instruction par instruction démontrée :
trace reproductible ×2, première divergence structurée, cause matérielle
localisée depuis GBATEK, contrat RED, puis porte humaine dédiée avant tout
code. Aucun correctif par écart agrégé, offset plat, `+22`, ancre de score,
colonne `expected` ni special-casing de suite, de PC ou de touche ; la table
`1S+nI` et `tests/cpu_halt_irq.rs` restent immuables.

Les dettes restent conservées : SIO Normal demeure NO-GO sans divergence
démontrée et `cpal` n'est pas installé dans l'environnement ; aucun manifeste
ni paquet n'est modifié sans porte humaine. Cette note ne change aucun statut
de ticket, aucun verdict, aucun gain annoncé ni aucune colonne du tableau
ci-dessus ; elle n'ajoute ni décision, ni assertion, ni lecture de `roms/` à
l'exécution des tests ou des benches. GBATEK reste la source de vérité
matérielle et le mode de fusion reste **Pull request / merge-commit** avec
ses deux portes humaines.
