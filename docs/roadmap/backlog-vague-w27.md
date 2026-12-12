# Backlog — Vague W27 (réouverture SIO Normal : phase A sans cycles, phase B conditionnelle)

Base au cadrage : `main = 5641992`, arbre propre. Le cadrage vit dans le worktree
`.worktree/w27-arch`, sur la branche `arch/w27-sio-reouverture` ; aucun push,
aucune PR ni fusion n'est effectué depuis ce worktree. La numérotation du tableau
ci-dessous est **normative** : elle fait foi pour rattacher chaque livrable à son
ticket, indépendamment des libellés de branches de fusion.

Le Chef de Projet a explicitement autorisé la réouverture du dossier SIO Normal
et retenu la **phase A** : dérivation neuve, sans modification de cycles. La
phase B est conditionnelle et n'est pas ouverte par ce cadrage. Les deux phases
sont décrites ici pour borner les briefs futurs ; aucune cause n'est préjugée et
la dérive `@dev-core` lancée en parallèle n'avait pas encore rendu de conclusion
à la date du cadrage.

Règles applicables : GBATEK comme source de vérité matérielle, ADR-003 (ROM non
versionnées, verdict non recopié), ADR-006 amendée (vagues, concurrence par
périmètres disjoints, un seul ticket de cycles), ADR-013, ADR-014, ADR-017 et ADR-018 (mesure,
reproductibilité, qualification d'une cause) et ADR-015 (ticket de cycles
conditionnel). Le cadre proposé est enregistré dans
[`docs/architecture/adr/019-reouverture-sio-normal.md`](../architecture/adr/019-reouverture-sio-normal.md),
au statut **Proposé** : il ne modifie aucune décision antérieure et ne franchit
aucune porte. Le mode de fusion reste **Pull request / merge-commit**, avec les
portes humaines détaillées plus bas ; aucun sous-agent ne les franchit.

## Admissibilité et état d'entrée

- **Dette conservée :** W14-03 reste NO-GO / ESCALADE au Chef de Projet. Les
  infirmations W12 (`IntrRet` sur le chemin sans handler) et W14-03 (fenêtre
  tracée alignée sur la table `1S+nI` immuable de `tests/cpu_halt_irq.rs`) sont
  conservées comme entrées de cadrage, non comme valeurs : le miroir IWRAM et
  l'offset plat restent infirmés, et la colonne `expected` de
  `roms/mgba-suite/src/sio-timing.c` n'est pas une provenance matérielle.
- **Phase A :** dérivation depuis GBATEK et les sources mGBA épinglées, sans
  modification de cycles. Aucune reprise d'une hypothèse infirmée, aucun
  correctif, aucun contrat armé avant qualification de cause, aucun code dans
  `crates/gba-cpu/` ni `crates/gba-mem/`.
- **Phase B :** conditionnelle et différée. Elle ne démarre qu'après cause
  sourcée et reproductible, contrat QA RED fusionné par le Chef de Projet et
  porte humaine dédiée à l'ouverture du ticket de cycles.
- **NO-GO maintenu :** au cadrage, preuves de cause et contrat RED de l'ADR-015
  absents ; l'écart HLE restait `unclassified` (ADR-016). L'état postérieur est
  consigné en fin de document. Un gate vert ne remplace aucune preuve, aucune
  porte ni le verdict de référence.
- **Immuabilité :** `crates/gba-core/`, la table `1S+nI`, `tests/cpu_halt_irq.rs`,
  les assertions existantes, les sondes WIP existantes, les scripts, les
  manifestes, `Cargo.lock`, la CI, les ROM et le LEDGER ne sont pas modifiés par
  ce cadrage. Aucun `#[ignore]` n'est ajouté ni retiré. Le `Scheduler` reste
  l'unique horloge et le dispatch reste statique `<B: Bus>`.
- **Verdict :** l'orchestrateur seul rejoue le verdict de référence avant et
  après toute implémentation et le consigne dans la section LEDGER générée depuis
  les deux journaux réels. Aucun agent de ticket ne recopie une valeur de verdict,
  de score, de cycle d'oracle, d'ancre, de PC ou de gain dans une assertion, un
  libellé de contrôle ou une prose.
- **Concurrence :** worktrees distincts, un sous-agent propre par ticket, brief
  prescriptif, un seul écrivain par fichier ou artefact, y compris en
  lecture-écriture différée sur une même branche. Les périmètres du tableau sont
  disjoints ; si la cause qualifiée ne touche pas une surface réservée, le ticket
  correspondant reste vide, sans bascule de périmètre vers un autre agent.
- **Sortie de cadrage :** aucune ROM lue à l'exécution des tests (ADR-003), aucun
  ajustement empirique destiné à reconstituer un score (décision CP S2-17), aucun
  special-case de suite, de PC ou de touche, aucun `.unwrap()`, `.expect()`,
  `panic!`, `unsafe`, accès à l'horloge système ni tirage aléatoire introduit
  dans `crates/*`.

## Tickets

| ID | Phase | Ticket | Agent | Branche · worktree | Périmètre d'écriture exclusif | Dépendances / entrées | Preuves exigées | Porte humaine · statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **W27-01** | A | **Cadrage de la réouverture** : ADR-019 au statut Proposé et backlog des deux phases, sans décision normative nouvelle | `@architect` | `arch/w27-sio-reouverture` · `.worktree/w27-arch` | Les deux documents nouveaux seulement : `docs/architecture/adr/019-reouverture-sio-normal.md` et `docs/roadmap/backlog-vague-w27.md` | Autorisation CP de réouverture en phase A, base `main = 5641992`, infirmations W12/W14-03 et ADR-003, ADR-006, ADR-008, ADR-009, ADR-013, ADR-014, ADR-015, ADR-016, ADR-017 et ADR-018 en lecture seule | ADR Proposé rappelant les infirmations, la dérive neuve depuis GBATEK et `roms/mgba-suite/src/sio-timing.c`, la table immuable, les cinq critères ordonnés et les interdictions ; backlog à périmètres disjoints, agents, branches, preuves et portes ; `gate.sh` = 0, scripts de branche et de périmètre = 0, dérive doc = 0, LEDGER `--check` = 0 sur les journaux archivés, `git diff --check` = 0, formatage et Clippy = 0, diff limité aux deux documents, sondes WIP inchangées, arbre propre | Aucune porte franchie ; **Livré** au cadrage, sans push, PR ni merge |
| **W27-02** | A | **Dérive matérielle neuve hors dépôt** : repartir de GBATEK et des sources mGBA épinglées pour qualifier une cause éventuelle, sans préjuger du résultat de la dérive en cours | `@dev-core` (sous-agent neuf) | `fix/cpu-w27-derivation` · `.worktree/devcore-w27-derivation` | Aucun fichier du dépôt ; artefacts sous `/tmp/opencode/w27-sio-derivation/` et worktree laissé propre | Rubrique GBATEK épinglée énonçant le comportement, `roms/mgba-suite/src/sio-timing.c` et ses sources associées épinglées, ADR-013, ADR-014, ADR-017 et ADR-018, trace L3 reproductible en lecture seule, table `1S+nI` immuable | Rapport hors dépôt : rubrique GBATEK et comportement qu'elle établit, ligne de source décrivant le chemin réellement exécuté, appariement d'événements reproductible ×2 et première divergence structurée ; absence de calage, offset plat, ancre, colonne `expected`, special-case et valeur de cycle ou de verdict ; aucun chiffre de cycle, aucun verdict, aucun correctif, aucun code ; arrêt et escalade après trois tentatives infructueuses | Aucune porte ; **À ouvrir** — dérive parallèle en cours, sans conclusion à ce cadrage |
| **W27-03** | A | **Contrat QA RED portant la cause qualifiée** : verrouiller la cause sourcée avant toute modification de cycles | `@qa-reviewer` | `test/w27-sio-cause-contract` · `.worktree/test-w27-sio-cause` | `tests/w27_sio_cause.rs` (nouveau) et son répertoire de rapport, aucun autre fichier de `tests/` | Résultat de W27-02, critères ADR-017, quatre preuves ADR-015 et table `1S+nI` en lecture seule ; colonne `expected` jamais lue | Contrat `#[ignore = "WIP"]` RED sur la cause par sa rubrique GBATEK et sa source épinglée, journal `--ignored --nocapture` (code 101) montrant l'échec sur cette cause, compilation intacte et fixture présente ; aucune assertion existante modifiée ni supprimée, aucun `#[ignore]` hors WIP, aucune ROM lue à l'exécution, aucun verdict lancé ni valeur recopiée | **Fusion humaine du contrat RED par le Chef de Projet** (avant tout ticket de cycles) ; **conditionnel** — armable seulement après cause qualifiée |
| **W27-04** | B | **Implémentation non cyclique de la cause qualifiée** : câblage matériel sans toucher au modèle de cycles | `@dev-core` (sous-agent neuf) | `feat/cpu-w27-cablage` · `.worktree/devcore-w27-cablage` | `crates/gba-mem/src/map.rs` réservé ; aucune écriture dans `crates/gba-cpu/src/exec.rs` | Contrat RED fusionné par le Chef de Projet, ADR-008 et ADR-010 en lecture seule, brief prescriptif | `gate.sh` = 0 rejoué par l'orchestrateur, diff périmétré avec `GBA_DIFF_BASE=integ/w27`, aucun cycle, offset, ancre, special-case ni valeur d'oracle dans le diff, aucune assertion modifiée, aucun `#[ignore]` ajouté ni retiré | **Porte humaine de fusion en merge-commit** ; **conditionnel** — non ouvert à ce cadrage |
| **W27-05** | B | **Seul ticket de cycles de la vague** : traduire la cause qualifiée dans le modèle de cycles, sous brief neuf | `@dev-core` (sous-agent neuf, distinct de W27-04) | `feat/cpu-w27-cycles` · `.worktree/devcore-w27-cycles` | `crates/gba-cpu/src/exec.rs` réservé ; aucune écriture dans `crates/gba-mem/src/map.rs` ni dans `crates/gba-core/` | W27-04 livré, contrat RED fusionné, porte humaine dédiée à l'ouverture du ticket (ADR-015 et ADR-017), invariant ADR-006 (un seul ticket modifie les cycles) | Brief prescriptif avec tests ciblés et hors-objectif ; `gate.sh` = 0 rejoué par l'orchestrateur ; verdict de référence rejoué avant et après avec attribution par ticket et deux journaux archivés dans le LEDGER ; aucun calage, offset plat, ancre, colonne `expected`, special-case de suite, de PC ou de touche, aucun gain annoncé | **Porte humaine dédiée d'ouverture, rejeu du verdict avant/après, puis fusion humaine en merge-commit** ; **conditionnel** — non ouvert à ce cadrage |

Note d'attribution : les surfaces réservées de W27-04 et W27-05 sont disjointes
par construction. Elles ne désignent aucune cause : le brief est rédigé après la
qualification, et un ticket dont la surface ne serait pas concernée reste vide
plutôt que de déplacer un périmètre vers un autre agent.

## Portes humaines et séquence de levée du NO-GO

1. **Autorisation CP de réouverture en phase A** — déjà franchie : ce cadrage
   en est l'enregistrement ; aucune cause ni aucun droit de correctif n'en
   découle.
2. **Cause matérielle sourcée et reproductible ×2** — preuve de dérive, pas une
   porte de fusion : à défaut, le dossier reste `unclassified` et le NO-GO tient.
3. **Contrat QA RED fusionné par le Chef de Projet** — porte humaine distincte de
   la fusion finale ; le contrat reste WIP jusqu'à cette décision.
4. **Porte humaine dédiée d'ouverture du ticket de cycles** — avant tout code
   dans `crates/gba-cpu/` ou `crates/gba-mem/` ; aucun sous-agent ne la franchit.
5. **Verdict de référence rejoué avant et après, attribué par ticket** —
   l'orchestrateur seul le lance et le consigne dans le LEDGER généré.
6. **Fusion finale en merge-commit** — décision humaine ; `gate.sh` vert ne vaut
   pas autorisation de fusion.

La séquence est cumulative : l'absence d'une seule étape maintient le NO-GO /
ESCALADE W14-03. En cas d'échec identique répété trois fois, la règle
d'escalade de `docs/AGENTS.md` s'applique : arrêt des contournements,
documentation du symptôme et de l'hypothèse d'origine, escalade vers
`@architect` pour un contrat `gba-core` ou vers le Chef de Projet. Aucun
quatrième contournement ni calage n'est admis.

## État des suites — W30/W31 (constats, sans levée de porte)

Les statuts du tableau et la séquence ci-dessus restent ceux du cadrage W27 ;
les constats suivants ne promeuvent aucun ticket et ne franchissent aucune
porte.

- **SIO Normal — NO-GO maintenu pour la clôture.** La divergence historique du
  `subs pc,lr,#4` a disparu après PR #191 : du vecteur IRQ au `subs` inclus, le
  préfixe commun est de 80 instructions / 160 cycles des deux côtés. La
  première divergence s'est déplacée vers l'épilogue BIOS agrégé, non
  appariable en HLE (ADR-016/018) ; ce n'est pas une cause matérielle nouvelle.
  L'écart final `r6` passe de 7 à 13, non attribué, sans compensation ni cycle
  ajouté. La preuve de conformité sur toute la fenêtre mesurée fait défaut :
  classement `unclassified` conservé, aucun ticket de cycles ni contrat QA
  sollicité.

- **HLE `swi 0x20000` — cause qualifiée, arbitrage en attente.** Les quatre
  critères de l'ADR-017 sont réunis, avec deux réserves : artefact W18 original
  perdu (fenêtre reconstruite depuis `roms/suite.gba`) et étiquetage `STRH` /
  `str` différent aux rangs 12–13 de l'instrumentation. Au rang 14, la
  référence mesure 3 cycles contre 625 après #191 (607 avant #191). Aucun
  ticket de cycles n'est ouvert, aucun NO-GO levé et aucune porte humaine
  dédiée franchie ; voir l'ADR-016.

- **VBlank (issue #193, point 2) — CONFORME sur `roms/sky.gba`.** Un appel
  `SWI 0x05` par frame active, retour calé sur le VBlank suivant, une itération
  de boucle par frame. L'affirmation « ~4 600 cycles / 1–4 itérations » de
  l'issue #193 n'est pas reproduite. Deux écarts résiduels sont documentés :
  le budget `step_frames` est dépassé d'une instruction et environ 14 frames
  d'amorçage n'appellent pas le SWI. Aucun correctif proposé.

- **Issue #193 — avancement à ne pas confondre avec une livraison.** Multi-BG
  P0 : contrats fusionnés #197, implémentation lancée, non livrée.
  `tap_keys` / `read_bg_tile` : contrats #196, implémentation lancée, non
  livrée. L'alias de capture est livré (#195). Le cadrage `load_rom` est livré
  (#194) au statut **Proposé** ; aucune implémentation de chargement en session
  n'est annoncée.

Les deux travaux d'implémentation cités ci-dessus restent à preuve ; un gate
vert ou des contrats fusionnés ne valent pas livraison ni porte de fusion.

## Mise à jour factuelle W33/W34/W27 — sans décision nouvelle

Registre factuel : [`docs/roadmap/statut-livraisons.md`](./statut-livraisons.md) — renvoi unique aux livraisons déjà consignées, sans décision nouvelle.

Le tableau de cadrage, la séquence de portes et la section W30/W31 ci-dessus
conservent leur état historique : ils datent un état antérieur et ne sont ni
supprimés ni reformulés. Les constats postérieurs ne promeuvent aucun ticket,
ne franchissent aucune porte et ne modifient ni le NO-GO / ESCALADE W14-03 ni
les six sondes WIP maintenues. Aucune valeur de verdict, de score, de PC, de
cycle, d'ancre ni de compteur de contrôle n'est recopiée ; la release n'est pas
déclarée prête.

- **Issue #193 — fermée le 2026-12-11.** Les états « lancée, non livrée » du
  texte historique sont ceux de leur date, non une description de l'état courant.
- **Multi-BG P0 — livré.** Contrats #197, puis implémentation #198 fusionnés.
- **`tap_keys` / `read_bg_tile` — livré.** Contrats #196, puis implémentation
  #199 fusionnés.
- **`load_rom(path)` — livré.** Cadrage #194, contrat T2 #203 et
  implémentation #204 fusionnés : capacité fournie par un `ChargeurRom`
  injecté, avec refus par défaut hors capacité. Le code est dans
  `crates/gba-mcp/src/lib.rs`, la résolution de chemin dans
  `crates/gba-app/src/main.rs` ; `docs/proposition/load-rom-hote.md` garde son
  statut historique **Proposé**.
- **Vague W34 — livré.** Contrats #206, investigation HLE #207 et intégration
  #208 : reset effectif de l'App hôte, chemin ROM refusé vide et lecture
  bornée. L'arbitrage HLE reste en attente, sans ticket de cycles.
- **Vague W27 — synthèse des artefacts de mesure livrée.** La synthèse #209 est
  fusionnée ; classement `unclassified` et NO-GO maintenus, sans levée de porte.
- **Convention des worktrees — #205.** Les worktrees sont sous
  `.worktree/<nom>` ; le chemin de cadrage de W27-01 est aligné sur cette
  convention. Les autres chemins du document qui désignent des artefacts hors
  dépôt historiques sont conservés tels quels.
