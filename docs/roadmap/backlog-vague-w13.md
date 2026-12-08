# Backlog — Vague W13 (bus mémoire partagé, dettes ciblées et contrats de support)

Base au cadrage : `origin/main = c76f013` (PR #128, amendement W12 fusionné).
Règles : ADR-006 amendée le 2026-12-08, ADR-001 (Time-Travel), ADR-002 (CLI
headless), ADR-004 (Scheduler), ADR-007 (pont d'écritures audio), GBATEK comme
source de vérité matérielle. Les tickets de périmètres disjoints avancent en
**parallèle** dans leur propre worktree, avec un sous-agent neuf et un brief
prescriptif ; un seul écrivain par fichier ou par crate, y compris en
lecture-écriture différée sur une même branche. Les contrats TDD sont écrits
avant tout code, annotés `#[ignore = "WIP"]`, et leur échec est prouvé par un
journal `--ignored --nocapture`. Aucune assertion existante n'est modifiée ;
aucune valeur d'oracle, ancre de score, offset plat ni special-casing
`suite.gba`/PC/`KEY_A` n'est introduit ; aucun ajustement empirique ne
reconstitue un verdict. Le mode de fusion retenu reste **Pull request /
merge-commit**.

## Admissibilité

- **Livré avant la vague :** amendement ADR-006 (concurrence et attribution par
  ticket), infirmation de l'hypothèse `IntrRet`, contrats W12 de rewind MCP et
  de garde-fous fusionnés par la porte humaine, ADR-009 et ADR-010. Aucune
  branche `gba-cpu` de W12 n'est réactivée.
- **Observations à l'origine des tickets :** audit W12 — `Ppu` détient ses
  propres copies de VRAM/palette/OAM et aucune écriture CPU n'atteint le
  framebuffer ; seul le pont timer de l'ADR-007 est notifié, `write_fifo`
  n'a aucun appelant de production. Ces deux constats sont des diagnostics,
  pas des valeurs d'implémentation.
- **Dettes matérielles :** Timer count-up de la suite de timings, cas limites
  de la suite Misc edge case, robustesse des arguments CLI, cas MCP non couverts
  par `tests/mcp_rewind_state.rs`. Chaque attente est dérivée de GBATEK, des
  sources mGBA épinglées ou du harnais local, jamais d'une colonne `expected`.
- **Invariant de cycles :** au plus un ticket de la vague modifie le modèle de
  cycles de `gba-cpu` ou `gba-mem`. C'est **W13-03** ; tous les autres tickets
  restent hors cycles (garde-fous, contrats, documentation, MCP, CLI). Si la
  dérivation de W13-03 est infirmée, le ticket est arrêté et aucun autre ticket
  de cycles n'est ouvert avant une nouvelle dérivation et une porte humaine.
- **Concurrence :** les dix worktrees sont distincts ; les six contrats QA, le
  cadrage, le contrat `gba-core`, l'étude cpal et le plan PPU peuvent avancer
  simultanément dès lors qu'ils restent dans leur fichier attribué. La
  concurrence ne dispense ni du re-run des contrôles par l'orchestrateur, ni de
  l'attribution par ticket, ni des deux portes humaines.

## Tickets

| ID | Vague | Ticket | Agent | Branche / worktree | Périmètre d'écriture exclusif | Dépend de | Statut au cadrage |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **W13-01** | W13 | **Contrats RED bus vidéo partagé PPU** : prouver que le rendu doit lire VRAM/palette/OAM depuis le bus au lieu des copies privées de `Ppu` | `@qa-reviewer` | `test/w13-ppu-contracts` · `test-w13-ppu` | `tests/w13_ppu_vram.rs` | audit W12, GBATEK, `tests/ppu_sprites.rs` ; implémentation : W13-08 + W13-10 | ✅ chemin bus-backed fourni et testé (3 contrats armés, `raw_read16`, `B: Bus`) ; câblage de l'hôte `gba-app` **différé**, hook `on_hblank` non appelé — dette W14 |
| **W13-02** | W13 | **Contrats RED pont ADR-007 vers FIFO Direct Sound** : écritures `SOUND1CNT_*` et données `0x040000A0`/`0x040000A4`, y compris via DMA, jusqu'à `Apu::write_fifo` | `@qa-reviewer` | `test/w13-apu-contracts` · `test-w13-apu` | `tests/w13_apu_fifo.rs` | GBATEK, ADR-007 ; implémentation : pont étendu cadré après la porte A | ✅ LIVRÉ — 8 contrats armés ; pont ADR-007 étendu et routage `write_fifo` Direct Sound, neutre en cycles |
| **W13-03** | W13 | **Contrats RED dette Timer count-up** : dériver instruction par instruction le comportement manquant depuis GBATEK/mGBA et `tests/mem_timer_granularity.rs` | `@qa-reviewer` | `test/w13-countup-contracts` · `test-w13-countup` | `tests/w13_timer_countup.rs` | GBATEK, sources mGBA, harnais de timings ; aucun code avant la porte A | ✅ LIVRÉ — dérive mGBA horodatage début d'instruction, premier correctif rejeté (−12), contrats re-dérivés, verdict restauré sans gain ni régression |
| **W13-04** | W13 | **Contrats RED cas limites Misc edge case** : verrouiller les cas de la suite Misc, dérivés de GBATEK et du harnais `roms/mgba-suite/src/misc.c` si présent | `@qa-reviewer` | `test/w13-misc-contracts` · `test-w13-misc` | ex-`tests/w13_misc_edge.rs` (supprimé par la révision QA `test/w13-misc-retract`) | GBATEK, sources mGBA épinglées ; reste hors cycles | ⛔ INFIRMÉ / RETIRÉ — aucun code intégré, 4 contrats retirés par révision QA, dette classée sans calage |
| **W13-05** | W13 | **Contrats RED robustesse CLI** : refuser `--rom --trace` comme nom de ROM et signaler une erreur d'écriture par un code de retour non nul | `@qa-reviewer` | `test/w13-cli-contracts` · `test-w13-cli` | `tests/w13_cli_args.rs` | ADR-002, `crates/gba-cli/src/lib.rs` ; implémentation ultérieure `@dev-core` | ✅ LIVRÉ — 2 contrats armés ; code de retour 2 pour `--rom --trace` et erreurs d'écriture remontées, sans cycles |
| **W13-06** | W13 | **Contrats RED cas MCP supplémentaires** : débordement du RingBuffer, désassemblage d'opcodes inconnus, aller-retour de sérialisation d'une session riche | `@qa-reviewer` | `test/w13-mcp-extra-contracts` · `test-w13-mcp-extra` | `tests/w13_mcp_extra.rs` | ADR-001, gardes de `tests/mcp_server.rs` et `tests/mcp_disassembler.rs` | ✅ LIVRÉ — 3 contrats armés, déjà verts grâce au correctif W12 ; aucun code supplémentaire |
| **W13-07** | W13 | **Cadrage de la vague** : tableau des dix tickets, périmètres disjoints, dépendances, portes et mode de fusion | `@architect` | `arch/w13-cadrage` · `arch-w13-cadrage` | `docs/roadmap/backlog-vague-w13.md` | ADR-006 amendée, audit W12, brief commun | ✅ LIVRÉ — ce document, livré avant la porte A |
| **W13-08** | W13 | **Contrat inter-crates Bus mémoire partagé PPU/APU** : méthode neutre à implémentation par défaut dans `gba-core`, sans cycle encodé, et ADR dédiée | `@architect` | `arch/w13-memory-contract` · `arch-w13-memory` | `crates/gba-core/src/bus.rs`, `docs/architecture/adr/011-acces-memoire-ppu-apu.md` | GBATEK, ADR-001, ADR-007 ; go/no-go pour W13-01, W13-02, W13-10 | ✅ LIVRÉ — `raw_read16` et ADR-011 ; surcharge dans `gba-mem` sans cycle encodé |
| **W13-09** | W13 | **Étude de faisabilité cpal** : blocage `pkg-config`/headers ALSA, options (dépendances système, backend alternatif, sortie silencieuse), impact `gba-app`, recommandation sans code | `@architect` | `arch/w13-cpal-faisabilite` · `arch-w13-cpal` | `docs/roadmap/w13-cpal-faisabilite.md` (lecture seule du reste du dépôt) | état du workspace et de la toolchain ; aucune installation, aucun `Cargo.toml` | ✅ LIVRÉ — étude livrée, sortie silencieuse recommandée ; aucun manifeste touché, aucun effet sur les cycles |
| **W13-10** | W13 | **Plan d'implémentation PPU VRAM/palette/OAM** : fichiers concernés, dépendance au contrat `gba-core`, étapes TDD, risques de régression et critères de non-calage | `@dev-media` | `fix/w13-ppu-plan` · `devmedia-w13-ppu-plan` | `/tmp/opencode/w13-ppu-plan.md` (**hors dépôt**, worktree laissé propre) | W13-08 (go/no-go), ADR-001, ADR-004, ADR-007, audit W12 | ✅ LIVRÉ — plan livré hors dépôt ; aucun fichier du dépôt modifié |

Les statuts saisis au cadrage sont consolidés par l'orchestrateur aux portes ;
ils ne valent ni livraison ni fusion.

## Dépendances et points de go/no-go

- **W13-01 → W13-08 / W13-10.** Les contrats QA peuvent être écrits aujourd'hui
  contre l'état matériel observé. Aucune implémentation PPU ne démarre avant la
  livraison du contrat neutre de W13-08 et la lecture du plan de W13-10. Si
  W13-08 livre un pont par miroir d'écritures plutôt qu'un accès en lecture
  pure, l'adaptation est arbitrée dans le plan ; si aucun contrat n'est livré,
  arrêt et escalade, sans ajout local dans `gba-core`.
- **W13-02 → W13-08 (facultatif).** Le pont ADR-007 est la base du contrat ;
  toute extension doit rester neutre en cycles et sérialisable. W13-08 fournit
  la frontière d'adaptation si le bus doit être partagé avec le PPU.
- **W13-03 → porte A.** La dérivation matérielle est la seule source de
  l'attendu. Aucun code de `gba-cpu`/`gba-mem` n'est ouvert sur la foi du seul
  écart observé ; le verdict avant/après est rejoué et consigné sans gain
  annoncé. Les autres tickets n'ouvrent aucune branche de cycles.
- **W13-04 → GBATEK/harnais.** Si les cas limites exigent un changement de
  cycles, W13-04 reste un contrat : un ticket de cycles neuf sera cadré après
  W13-03, jamais une modification implicite.
- **W13-05 / W13-06 → porte A.** Leurs implémentations futures appartiennent
  respectivement à `@dev-core` et `@dev-mcp`, sans cycles matériels. W13-06 ne
  touche pas `tests/mcp_rewind_state.rs` (périmètre W12).
- **W13-07 / W13-09 / W13-10 → porte A.** Ce sont des livrables de cadrage :
  aucun ne modifie d'implémentation. Le plan de W13-10 est une entrée de la
  séquence TDD, pas un droit d'écrire `crates/gba-ppu/` dès cette phase.

## Infirmation W13-04

La dérivation GBATEK/mGBA infirme l'hypothèse d'un miroir IWRAM à
`0x10000000` : `10000000-FFFFFFFF` est « Not used » et ses lectures renvoient le
pré-fetch ; le miroir IWRAM n'existe qu'à `3XXXXXXh`. Le mapping fondé sur cette
hypothèse a fait perdre 1 point sur `Read` (`dmaPrefetch`) dans Misc. edge : le
journal épinglé passe de `4/12` à `3/12`. Cet écart est un fait historique de
diagnostic, **pas un score à reconstituer** : ni calage, ni ancre, ni
special-casing, ni ajustement empirique.

Aucun code issu de W13-04 n'a été intégré. La révision QA `test/w13-misc-retract`
supprime `tests/w13_misc_edge.rs` (4 contrats) ; `tests/mem_map.rs` reste intact.
La dette est classée sans calage : le point « W13-04 → GBATEK/harnais » ci-dessus
est caduc, aucun ticket de cycles n'est ouvert et W13-03 reste le seul ticket
habilité à toucher aux cycles. Toute reprise exigerait une nouvelle dérivation
matérielle et la porte humaine, sans réintroduire le miroir `0x10000000`.

## Propriété des écritures

- **Phase TDD/cadrage :** chaque fichier du tableau n'a qu'un écrivain. Les six
  suites `tests/w13_*.rs` sont disjointes ; `docs/roadmap/backlog-vague-w13.md`,
  `docs/roadmap/w13-cpal-faisabilite.md` et
  `docs/architecture/adr/011-acces-memoire-ppu-apu.md` sont trois fichiers
  distincts ; `crates/gba-core/` est réservé à W13-08 ; le plan de W13-10 est
  hors dépôt. Aucun agent ne touche à `scripts/`, à `crates/gba-mcp/` ni aux
  fichiers W12 déjà livrés.
- **Réservations pour l'intégration (après la porte A, tickets neufs) :**
  `crates/gba-ppu/src/lib.rs` et `crates/gba-app/src/lib.rs` à `@dev-media` ;
  `crates/gba-mem/src/map.rs` à `@dev-core` ; `crates/gba-apu/` à `@dev-media` ;
  `crates/gba-cli/` à `@dev-core` ; `crates/gba-mcp/` à `@dev-mcp`. Ces crates
  ne sont écrits par aucun agent pendant la phase TDD. La frontière
  `gba-app` reste l'unique point de composition : `gba-ppu` et `gba-apu` ne
  dépendent pas de `gba-mem`, aucun `dyn Bus`, aucun `Arc<Mutex<…>>` croisé,
  aucun `Instant` ni aléatoire.
- **Garde-fous :** retrait des `#[ignore]` ciblés uniquement après livraison ;
  `tests/README.md` régénéré une seule fois par la vague depuis les deux
  journaux de verdict réels ; `GBA_DIFF_BASE=integ/w13` sur chaque branche de
  ticket pour que le diff ne contienne que ce ticket.

## Portes humaines et séquence

1. **PR A de contrats — `test/w13-contracts`.** Elle regroupe les six suites
   WIP de W13-01 à W13-06, le cadrage W13-07, le contrat et l'ADR W13-08 et
   l'étude W13-09. Chaque contrat QA porte sa preuve RED journalisée ; les
   portes du brief sont vertes (`cargo fmt --all -- --check`, `./scripts/gate.sh`,
   `./scripts/check-doc-drift.sh`, `git diff --check`). Le Chef de Projet la
   fusionne sur `main` **avant tout code**. Aucun sous-agent ne franchit cette
   porte.
2. **Branche d'intégration — `integ/w13`.** Créée depuis `origin/main` après la
   PR A. Chaque implémentation ultérieure part d'une branche `feat/*` ou
   `fix/*` propre, avec un sous-agent neuf et un brief qui répète les
   interdictions. L'orchestrateur rejoue `gate.sh`, `check-perimeter.sh` et le
   verdict 14 suites **avant/après**, puis fusionne le ticket dans
   `integ/w13` par un commit de fusion dédié (`--no-ff`) en consignant le
   tableau dans le message. L'attribution et `git bisect` restent possibles
   malgré l'exécution parallèle ; le verdict d'un ticket hors cycles est
   consigné comme observé, sans gain supposé.
3. **PR B d'intégration — `integ/w13` vers `main`.** Audit `@qa-reviewer` sur
   le diff complet, LEDGER régénéré depuis les journaux réels, puis fusion
   humaine en **Pull request / merge-commit** : c'est la deuxième porte. Aucun
   `push`, aucune PR et aucun merge depuis un sous-agent. Une escalade peut
   ouvrir une PR de contrats complémentaire, fusionnée par l'humain avant
   l'implémentation des tickets concernés, sans troisième porte ordinaire.

## Critères d'acceptation de la vague W13

- Deux portes humaines franchies uniquement par le Chef de Projet ; mode de
  fusion conservé : **Pull request / merge-commit** (`check-doc-drift.sh`).
- Un seul écrivain par fichier/crate, aucun chevauchement même différé, au
  plus un ticket de cycles (W13-03) ; plusieurs tickets parallèles autorisés.
- `gate.sh` rejoué par l'orchestrateur sur chaque branche, contrôle de
  périmètre avec `GBA_DIFF_BASE=integ/w13`, verdict 14 suites mesuré par
  ticket, `release_check.sh` sans `FAIL` sur `main`.
- Aucune assertion modifiée, aucun `#[ignore]` ajouté hors WIP, aucune
  calibration, aucune valeur d'oracle, aucun compteur recopié dans la prose et
  aucun gain annoncé ; tous les livrables de cadrage citent leurs sources
  matérielles.
- Worktrees et branches de ticket supprimés juste après leur fusion dans la
  vague ; aucune branche arrêtée n'est fusionnée.

## Livraison W13

Le verdict 14 suites a été rejoué avant/après sur `integ/w13` : strictement
identique, aucun gain, aucune régression, PC final stable. Aucune valeur de
score n'est recopiée ici ni dans un libellé de gate : la table avant/après et
le marqueur `VERDICT:SHA256` sont générés une seule fois depuis les deux
journaux réels, dans la section LEDGER de `tests/README.md` (source unique).
Aucun calage, aucune ancre de score, aucun offset plat, aucun special-casing
et aucun ajustement empirique ; les contrats armés ne modifient aucune
assertion existante.

Dettes ouvertes, reproduites telles quelles : déficit de la suite SIO Normal
(timing), timer count-up non gagné (verdict restauré, sans amélioration),
cpal non disponible (sortie silencieuse recommandée, aucun manifeste touché).
Le mode de fusion reste **Pull request / merge-commit** : les livraisons
passent par `integ/w13` et les portes humaines, sans `push`, PR ni merge
depuis un sous-agent.

## Commentaires de l'audit final W13

L'audit final W13 est approuvé avec commentaires, non bloquant. Les deux
constats ci-dessous sont enregistrés comme dettes : aucun patch ni changement
de code n'est livré ici, aucun gain n'est annoncé et le mode de fusion reste
**Pull request / merge-commit**.

- **F1 (moyen) — câblage de l'hôte différé pour le rendu bus-backed.**
  `App::on_event` / `App::on_hblank` (`crates/gba-app/src/lib.rs:167-183`)
  portent `#[allow(dead_code)]` et n'ont aucun appelant : le hook `on_hblank`
  n'est pas appelé. Le chemin exécuté reste
  `advance_cycles → rendre_ligne → Ppu::render_scanline` sur le bus privé
  `BusVideoLocal`, avec allocation par scanline. Le chemin bus-backed
  `render_scanline_from` est fourni et couvert par les 3 contrats armés
  (`raw_read16`, `B: Bus`) ; il n'est pas le chemin de rendu de production.
  Câblage hôte différé en dette W14.
- **F2 (faible) — `audio_writes` non pré-allouée.** `VecDeque::new()` sur le
  chemin d'écriture I/O entraîne une allocation amortie. Dette classée pour
  W14, sans patch ni mesure de gain ici.

## Count-up W13-03

Le premier correctif comptait tout le chunk avec l'ancien contrôle
`timer_disable_pending` : le verdict a régressé sur count-up et Timer IRQ, et
ce correctif a été rejeté sans ajustement empirique. La dérive mGBA a établi
que `GBATimerWriteTMCNT_HI` met le compteur à jour avant de modifier les flags,
et que l'écriture est horodatée au début de l'instruction : le timer est
désarmé avant facturation. Les contrats D1/D2/D3 ont alors été re-dérivés —
compteur figé, aucun `IF`, aucune cascade — et l'implémentation corrigée en
conséquence.

L'orchestrateur a rejoué le verdict : état restauré, sans gain ni régression,
PC stable. W13-03 reste le seul ticket de cycles de la vague ; aucun score
n'est annoncé ici, ni dans un libellé de gate.

**Phrase de cadrage pour la suite :** poser d'abord le contrat neutre de
W13-08, puis arbitrer W13-01/W13-02/W13-10 sur ce contrat avant toute
implémentation, W13-03 restant le seul ticket habilité à toucher aux cycles.
