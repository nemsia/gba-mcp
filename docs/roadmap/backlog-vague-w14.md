# Backlog — Vague W14 (contrats de support, dettes W13 et préparation SIO Normal)

Base au cadrage : `origin/main = 1e6e8ca` (fin W13 + configuration des
worktrees). Les dix worktrees sont créés sous `.worktree/<nom>` (répertoire ignoré
par git) ; chaque ticket a sa branche et son sous-agent neuf. Règles applicables :
ADR-006 amendée (concurrence par périmètres disjoints), ADR-001 (Time-Travel),
ADR-002 (CLI headless), ADR-004 (Scheduler), ADR-007 (pont d'écritures audio),
ADR-008/009/010 (SIO, IRQ, lecture I/O), ADR-011 (accès mémoire partagé), GBATEK
comme source de vérité matérielle.

**Au cadrage**, cette vague était une phase **TDD/cadrage** : aucun contrat
n'était encore armé définitivement, aucune implémentation métier n'était écrite
dans `gba-cpu`, `gba-mem`, `gba-ppu`,
`gba-apu`, `gba-app`, `gba-cli` ni `gba-mcp`. Le mode de fusion retenu reste
**Pull request / merge-commit**, avec deux portes humaines ; aucun sous-agent ne
pousse, n'ouvre de PR et ne fusionne.

## Admissibilité et état d'entrée

- **Livré avant la vague :** ADR-011 et le chemin bus-backed `render_scanline_from`
  issu de W13, pont ADR-007 étendu vers les FIFO Direct Sound, contrats W13 de
  count-up, de CLI, de MCP et de bus vidéo, amendement ADR-006, configuration des
  worktrees. Aucune branche W13 n'est réactivée : les tickets partent de
  `origin/main`, pas d'un worktree ou d'un commit de W13.
- **Dettes W13 reprises comme entrées de cadrage, non comme valeurs :** câblage
  hôte différé du rendu bus-backed (`App::on_hblank` sans appelant, chemin de
  production sur bus privé) ; file d'écritures audio non pré-allouée ; déficit de
  la suite SIO Normal toujours ouvert ; `cpal` bloqué par l'environnement système
  avec sortie silencieuse recommandée. Ces constats sont des diagnostics : aucune
  valeur d'oracle, ancre de score, offset plat ni gain n'en est déduit ici.
- **Invariant de cycles :** **W14-03 est le seul ticket habilité à toucher au
  modèle de cycles** de `gba-cpu`/`gba-mem`, et uniquement en préparation pendant
  cette phase (dérivation matérielle, puis contrats WIP si la dérive aboutit).
  Les neuf autres tickets restent hors cycles : contrats de support,
  documentation, commentaires, étude et plan, sans code dans les crates
  d'émulation. La dérivation de W14-03 est **infirmée** (§« Infirmation W14-03 ») :
  le ticket est NO-GO / ESCALADE au Chef de Projet ; aucun autre ticket de cycles
  n'est ouvert avant une dérivation neuve et une porte humaine.
- **Concurrence :** les worktrees sont distincts et les périmètres d'écriture
  disjoints ; plusieurs tickets peuvent avancer en parallèle avec un sous-agent
  neuf et un brief prescriptif par ticket. La concurrence ne dispense ni du
  re-run des contrôles par l'orchestrateur, ni de l'attribution par ticket, ni
  des deux portes humaines.

## Tickets

| ID | Vague | Ticket | Agent | Branche · worktree | Périmètre d'écriture exclusif | Dépendances / entrées | Livrable attendu et preuve |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **W14-01** | W14 | **Contrats RED de la file d'écritures audio** : verrouiller l'ordre FIFO des écritures, le drain déterministe avant l'avancement APU et la sérialisabilité de l'état, d'après la dette F2 de l'audit W13 | `@qa-reviewer` | `test/w14-audio-queue-contracts` · `.worktree/test-w14-audio-queue` | `tests/w14_audio_queue.rs` (nouveau) | ADR-007, ADR-001, dette F2 de `docs/roadmap/backlog-vague-w13.md`, `tests/w13_apu_fifo.rs` en lecture seule ; implémentation ultérieure `@dev-media`, hors cycles | ✅ LIVRÉ — file `audio_writes` pré-allouée et bornée (15 miroirs) ; 5 contrats armés ; dette F2 résolue |
| **W14-02** | W14 | **Contrats RED de cohérence documentaire** : faire respecter les règles normatives de dérive doc ↔ code (mode de fusion, compteurs de gate, références ADR/backlog) sans modifier les scripts | `@qa-reviewer` | `test/w14-doc-consistency-contracts` · `.worktree/test-w14-doc-consistency` | `tests/w14_doc_consistency.rs` (nouveau) | ADR-006 amendée, `scripts/check-doc-drift.sh`, `docs/AGENTS.md`, `docs/roadmap/backlog-vague-w13.md` ; lecture seule des scripts | ✅ LIVRÉ — 4 contrats de cohérence doc armés ; ADR-009/010/011 et commentaires de `bus.rs` alignés |
| **W14-03** | W14 | **Contrats RED de re-dérivation du déficit SIO Normal** — **seul ticket de cycles de la vague, arrêté** : repartir de GBATEK et des sources mGBA épinglées pour borner la fenêtre d'achèvement/IRQ, sans présumer de correctif ni de coût | `@qa-reviewer` | `test/w14-sio-rederive-contracts` · `.worktree/test-w14-sio-rederive` | `tests/w14_sio_rederive.rs` **non créé** ; **aucun** fichier de `crates/gba-cpu/` ni `crates/gba-mem/` | ADR-008, ADR-009, ADR-010, `tests/w12_sio_normal.rs`, `tests/w12_sio_rederive.rs`, `tests/mem_sio_timing.rs` en lecture seule, infirmation `IntrRet` de W12 | ⛔ **NO-GO / ESCALADE conservé — aucune dérive, aucun contrat ni code, dette ouverte ; toute reprise exigera une dérive neuve et une porte humaine**. Rapport hors dépôt `/tmp/opencode/w14-sio-infirmation.md` ; voir §« Infirmation W14-03 » |
| **W14-04** | W14 | **Contrats RED du câblage hôte du rendu bus-backed** : exiger que le hook `on_hblank` soit effectivement servi et que la ligne affichée provienne du bus partagé, et non des copies privées | `@qa-reviewer` | `test/w14-host-render-contracts` · `.worktree/test-w14-host-render` | `tests/w14_host_render.rs` (nouveau) | ADR-011 et `tests/w13_ppu_vram.rs` en lecture seule, dette F1 de l'audit W13, plan W14-10 pour l'implémentation ultérieure ; aucun code `gba-app` ici | ✅ LIVRÉ — câblage hôte du rendu bus-backed : `gba-app` draine les événements via `MemoryMap::pour_chaque_evenement`, appelle `on_event`/`on_hblank` → `render_scanline_from` ; 3 contrats armés ; helper minimal `render_scanline_local` ajouté à `gba-ppu` (périmètre `@dev-media`, sans cycle, sans copie de régions) ; dette F1 résolue |
| **W14-05** | W14 | **Contrats RED Time-Travel MCP** : aller-retour de savestate riche, déterminisme du rejeu et garde-fous du RingBuffer côté serveur | `@qa-reviewer` | `test/w14-mcp-time-travel-contracts` · `.worktree/test-w14-mcp-time-travel` | `tests/w14_mcp_time_travel.rs` (nouveau) | ADR-001, `tests/mcp_rewind_state.rs`, `tests/mcp_ring_buffer.rs`, `tests/w13_mcp_extra.rs` en lecture seule | ✅ LIVRÉ — `Session`/`Snapshot` consignent `IrqWindow`, l'observation vidéo et les écritures audio en attente ; 3 contrats armés |
| **W14-06** | W14 | **Cadrage de la vague** : tableau des dix tickets, agents, branches, worktrees, périmètres disjoints, dépendances, portes et mode de fusion | `@architect` | `arch/w14-cadrage` · `.worktree/arch-w14-cadrage` | `docs/roadmap/backlog-vague-w14.md` (ce document) | Brief commun W14, ADR-006 amendée, base `origin/main = 1e6e8ca`, audit final W13 | ✅ LIVRÉ — cadrage livré avant la porte A ; aucun autre fichier du dépôt modifié |
| **W14-07** | W14 | **Nettoyage des ADR** : retirer les notes temporelles périmées et corriger les renvois croisés, sans changer de décision normative ni de mode de fusion | `@architect` | `arch/w14-adr-cleanup` · `.worktree/arch-w14-adr-cleanup` | `docs/architecture/adr/009-fenetre-irq-halt.md`, `docs/architecture/adr/010-attribution-cycle-lecture-io.md` et, si nécessaire, les autres ADR **sauf** `docs/architecture/adr/011-acces-memoire-ppu-apu.md` (livré W13) | ADR-006 amendée, `docs/roadmap/backlog-vague-w9.md`, `docs/roadmap/backlog-vague-w10.md`, `docs/roadmap/backlog-vague-w13.md` en lecture seule ; `docs/roadmap/backlog-vague-w14.md` en lecture seule après la porte A | ✅ LIVRÉ — ADR corrigés, décisions et sources matérielles conservées ; aucune nouvelle règle, aucun compteur de verdict recopié |
| **W14-08** | W14 | **Commentaires contractuels de `gba-core`** : expliciter les invariants déjà vrais (dispatch statique, Scheduler central, sérialisation, aucun cycle encodé dans les traits) | `@architect` | `arch/w14-core-comments` · `.worktree/arch-w14-core-comments` | `crates/gba-core/src/lib.rs`, `crates/gba-core/src/bus.rs`, `crates/gba-core/src/scheduler.rs`, `crates/gba-core/src/audio.rs`, `crates/gba-core/src/constants.rs` | ADR-001, ADR-004, ADR-007, ADR-011, contrat W13-08 ; documentation des contrats existants uniquement | ✅ LIVRÉ — commentaires seuls : aucune signature, variante d'événement, constante ni implémentation modifiée ; aucun cycle ajouté |
| **W14-09** | W14 | **Étude de provisionnement `cpal`** : suite de l'étude W13, préciser les préalables système et contractuels d'un futur ticket audio sans rien installer | `@architect` | `arch/w14-cpal-provision` · `.worktree/arch-w14-cpal-provision` | `docs/roadmap/w14-cpal-provision.md` (nouveau) ; lecture seule du reste du dépôt | `docs/roadmap/w13-cpal-faisabilite.md`, gardes de `tests/app_gui.rs`, `tests/app_desktop.rs`, `tests/cli_audio_loop.rs`, ADR-007 | ✅ LIVRÉ — étude en lecture seule : aucun manifeste, aucun `Cargo.lock`, aucun paquet installé ; recommandation sans code et sans effets sur les cycles |
| **W14-10** | W14 | **Plan de câblage du rendu hôte** : fichiers concernés, séquence TDD, risques de régression et critères de non-calage pour la dette F1 | `@dev-media` | `fix/w14-host-render-plan` · `.worktree/devmedia-w14-render-plan` | `/tmp/opencode/w14-host-render-plan.md` (**hors dépôt**, worktree laissé propre) | W14-04 en lecture seule (brief), ADR-001, ADR-004, ADR-011, `tests/w13_ppu_vram.rs`, dette F1 de l'audit W13 | ✅ LIVRÉ — plan livré hors dépôt ; aucun fichier du dépôt modifié ; ne constitue pas une autorisation d'écrire `crates/gba-app/` ni `crates/gba-ppu/` dans cette phase |

Note d'attribution : la numérotation de la colonne ID fait foi pour rattacher chaque livrable à son ticket ; elle prévaut sur les libellés de branches de fusion qui l'auraient décalée.

Les livrables sont saisis comme attendus au cadrage ; leur état réel est consolidé
par l'orchestrateur aux portes. Aucun statut de livraison n'est implicite dans ce
tableau, hormis l'arrêt explicite de W14-03 ci-dessous.

## Infirmation W14-03

Rapport hors dépôt : `/tmp/opencode/w14-sio-infirmation.md` (`@qa-reviewer`,
base `origin/main = 1e6e8ca`). La fenêtre tracée du chemin SIO Normal sans handler
(`IF=0x0080`) a été alignée mot pour mot sur la table `1S+nI` immuable de
`tests/cpu_halt_irq.rs` : **34 étapes concordantes instruction par instruction**,
pour un total de **87 cycles identique dans la trace et dans la table**. Ces deux
nombres décrivent l'alignement observé du chemin tracé : ils ne fixent aucun
attendu matériel et ne sont ni une valeur d'oracle ni une cible de score. Le
détail par phases (`ENTREE`, `IRQBASE`, `INTR_MAIN_PROLOGUE`, `FIND_MISS`,
`FIND_FINAL`, `NO_HANDLER`, retour `IRQBASE`) concorde ; le désassemblage du BIOS
épinglé confirme les PC de la trace et le retour par `0x138`/`0x13C` sans
`IntrRet`. La fenêtre avec handler (`IF=0x0010`) est conforme sur la même table.

L'écart uniforme du journal SRAM reste, par construction, la différence entre la
colonne « Got » du harnais et la colonne « expected » de `sio-timing.c` : c'est un
diagnostic, non une somme d'étapes matérielles. Les trois hypothèses déjà
infirmées — `IntrRet` sur `no_handler`, miroir IWRAM `0x10000000`, offset plat —
le restent. Le seul résidu non tracé est l'approximation de modélisation
documentée du SWI `Halt` (ADR-004 §3) : lui attribuer un coût reconstitué serait
un calage interdit ; l'ouvrir relève d'un nouveau modèle matériel et d'une porte
humaine.

**⛔ NO-GO / ESCALADE — aucune dérive, aucun contrat ni code, dette ouverte ;
toute reprise exigera une dérive neuve et une porte humaine.** Aucun contrat
d'ajustement n'est écrit : `tests/w14_sio_rederive.rs` n'existe pas, aucun
`#[ignore]` n'est ajouté, aucune assertion existante n'est touchée et le diff du
dépôt est vide pour ce ticket. Escalade au Chef de Projet avant toute porte ; le
déficit SIO Normal reste une dette ouverte et le seul ticket de cycles de W14 est
arrêté.

## Propriété des écritures

- **Contrats QA :** quatre fichiers disjoints effectivement créés —
  `tests/w14_audio_queue.rs`, `tests/w14_doc_consistency.rs`,
  `tests/w14_host_render.rs` et `tests/w14_mcp_time_travel.rs` —, un seul
  écrivain par fichier. `tests/w14_sio_rederive.rs` reste réservé mais n'a pas
  été créé (W14-03 NO-GO). Aucun de ces agents ne touche aux suites W12/W13 ni à
  `tests/README.md`.
- **Documentation :** `docs/roadmap/backlog-vague-w14.md` appartient à W14-06 ;
  les ADR de `docs/architecture/adr/` appartiennent à W14-07 ;
  `docs/roadmap/w14-cpal-provision.md` appartient à W14-09 ; le plan de W14-10
  est hors dépôt. Ces quatre surfaces ne se recouvrent pas, y compris en
  lecture-écriture différée sur une même branche.
- **Contrats Rust :** `crates/gba-core/src/` est réservé à W14-08 pendant la
  phase ; aucun autre agent n'écrit dans ce crate. Les crates `gba-cpu`,
  `gba-mem`, `gba-ppu`, `gba-apu`, `gba-app`, `gba-cli`, `gba-mcp`, les
  manifestes, `Cargo.lock` et `scripts/` ne sont écrits par aucun agent W14
  pendant la phase TDD/cadrage.
- **Réservations pour l'intégration (après la porte A, tickets neufs) :**
  `crates/gba-app/src/lib.rs` et `crates/gba-ppu/src/lib.rs` à `@dev-media` ;
  `crates/gba-mem/src/map.rs` à `@dev-core` pour toute suite éventuelle de
  W14-03, suspendue tant que la dérive n'est pas refaite et la porte humaine
  franchie ; `crates/gba-cli/` à `@dev-core` ; `crates/gba-mcp/` à `@dev-mcp`.
  Ces attributions sont distinctes et ne sont pas activées par le présent backlog.
- **Garde-fous :** retrait des `#[ignore]` ciblés uniquement après livraison et
  décision humaine ; `tests/README.md` régénéré une seule fois par la vague depuis
  les deux journaux de verdict réels ; `GBA_DIFF_BASE=integ/w14` sur chaque branche
  d'implémentation pour que le diff ne contienne que son ticket.

## Dépendances et points de go/no-go

- **W14-03 → NO-GO / ESCALADE au Chef de Projet.** La dérivation est infirmée :
  la fenêtre tracée consomme exactement la table immuable, sans écart instruction
  par instruction. Aucun contrat n'est écrit, aucune modification de
  `gba-cpu`/`gba-mem` n'est engagée et aucune implémentation n'est cadrée. Une
  reprise exigera une dérivation matérielle neuve, la porte humaine de contrats,
  puis un verdict rejoué avant/après avec attribution par ticket. C'est le seul
  ticket de cycles de W14 : l'invariant ADR-006 n'est pas levé par la concurrence
  des autres tickets.
- **W14-01 / W14-04 → porte A et plan.** Les contrats sont indépendants et
  écrits avant tout code. Le drain audio et le câblage hôte ne sont implémentés
  qu'après la porte A ; pour le rendu, le plan W14-10 est l'entrée de la séquence
  TDD, pas un droit d'écrire les crates média. Aucun cycle n'est encodé dans ces
  contrats.
- **W14-05 → ADR-001.** Les verrous existants de MCP sont conservés tels quels ;
  toute levée d'assertion passe par un contrat nouveau et une porte humaine,
  jamais par une réécriture des suites présentes.
- **W14-02 / W14-06 / W14-07 / W14-08 / W14-09 → porte A.** Ce sont des
  livrables de cadrage ou de documentation : aucun ne modifie d'implémentation,
  de manifeste ni de comportement matériel. W14-07 ne déplace aucune décision
  d'ADR ; si un choix structurant apparaît, il relève d'une nouvelle ADR écrite
  par `@architect` dans un ticket distinct.
- **Escalade.** Une surface contractuelle non couverte, révélée par un RED
  invalide ou un blocage de contrat, suit la règle des trois tentatives puis
  ouvre, si le Chef de Projet le décide, une PR de contrats complémentaire
  `test/w14-support-contracts` fusionnée avant l'implémentation concernée. Cela
  n'ajoute pas de porte ordinaire à la vague.

## Portes humaines et séquence

1. **PR A de contrats — `test/w14-contracts`.** Elle regroupe les suites WIP de
   W14-01, W14-02, W14-04 et W14-05 (W14-03 NO-GO, aucune suite), le cadrage
   W14-06, les ADR nettoyées W14-07, les
   commentaires W14-08 et l'étude W14-09. Chaque contrat QA porte son journal RED
   `--ignored --nocapture` ; le plan hors dépôt W14-10 est fourni comme preuve
   sans être commité. Portes exigées avant la PR : `cargo fmt --all -- --check`,
   `./scripts/gate.sh`, `./scripts/check-doc-drift.sh`, `git diff --check`, toutes
   rejouées par l'orchestrateur. Le Chef de Projet fusionne sur `main` avant tout
   code ; aucun sous-agent ne franchit cette porte.
2. **Branche d'intégration — `integ/w14`.** Créée depuis `origin/main` après la
   PR A. Chaque implémentation ultérieure part d'une branche `feat/*` ou `fix/*`
   propre, avec un sous-agent neuf et un brief répétant les interdictions, en
   particulier l'invariant d'un seul ticket de cycles. Avant chaque fusion dans
   `integ/w14`, l'orchestrateur rejoue `gate.sh`, le contrôle de périmètre et le
   verdict matériel avant/après, puis effectue un commit de fusion dédié
   (`--no-ff`) en consignant l'attribution par ticket. Le verdict reste mesuré
   par ticket, jamais agrégé ; aucun gain n'est annoncé dans un message de fusion.
3. **PR B d'intégration — `integ/w14` vers `main`.** Audit `@qa-reviewer` sur le
   diff complet, LEDGER régénéré depuis les deux journaux de verdict réels, puis
   fusion humaine en **Pull request / merge-commit** : c'est la deuxième porte.
   Aucun `push`, aucune PR et aucun merge depuis un sous-agent ; un gate vert ne
   vaut pas autorisation de fusionner. Les worktrees de ticket sont supprimés par
   l'orchestrateur après leur fusion, jamais par les agents.

## Critères d'acceptation de la vague W14

- Deux portes humaines franchies uniquement par le Chef de Projet ; mode de fusion
  conservé : **Pull request / merge-commit**.
- Un seul écrivain par fichier ou par crate ; dix worktrees distincts sous
  `.worktree/` ; **W14-03 unique ticket de cycles, désormais NO-GO / ESCALADE**,
  aucun code de cycles écrit dans cette phase.
- `cargo fmt --all -- --check`, `./scripts/gate.sh`, `./scripts/check-doc-drift.sh`
  et `git diff --check` verts ; re-run orchestrateur sur chaque branche, contrôle
  de périmètre avec `GBA_DIFF_BASE=integ/w14`, verdict matériel mesuré par ticket.
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté hors WIP, aucune
  calibration, aucune valeur d'oracle, aucune ancre de score, aucun offset plat,
  aucun special-casing de ROM/PC/touche, aucun compteur recopié dans la prose et
  aucun gain annoncé.
- Zéro `.unwrap()`, `.expect()`, `panic!()`, `unsafe`, `Instant` ni aléatoire
  ajouté dans `crates/*` ; dispatch statique et ordonnanceur central conservés ;
  GBATEK reste la source de vérité matérielle.

## Livraison W14

Le verdict 14 suites a été rejoué avant/après sur `integ/w14` : strictement
identique, aucun gain, aucune régression, PC final stable. Aucune valeur de
score n'est recopiée ici ni dans un libellé de gate : la table avant/après et
le marqueur `VERDICT:SHA256` sont générés une seule fois depuis les deux
journaux réels, dans la section LEDGER de `tests/README.md` (source unique).
Aucun calage, aucune ancre de score, aucun offset plat, aucun special-casing
et aucun ajustement empirique ; les contrats armés ne modifient aucune
assertion existante.

Dettes ouvertes, reproduites telles quelles : déficit de la suite SIO Normal
(timing — W14-03 reste NO-GO / ESCALADE, sans dérive ni contrat, reprise
subordonnée à une dérive neuve et à une porte humaine) et `cpal` non disponible
(sortie silencieuse recommandée, aucun manifeste touché). Dette de suivi
(information de l'audit final) : les champs Time-Travel consignables de
`Session`/`Snapshot` — `IrqWindow`, observation vidéo `raw_read16` et écritures
audio en attente — n'ont pas encore de producteur automate pendant
l'exécution ; leur alimentation relève d'un ticket ultérieur, sans patch dans
W14. Le mode de fusion
reste **Pull request / merge-commit** : les livraisons passent par `integ/w14`
et les portes humaines, sans `push`, PR ni merge depuis un sous-agent.

**Phrase de cadrage :** écrire d'abord les contrats et les livrables de cadrage
sur des périmètres disjoints, W14-03 restant NO-GO / ESCALADE jusqu'à une dérive
neuve et une porte humaine, et laisser les portes humaines décider de toute
implémentation.
