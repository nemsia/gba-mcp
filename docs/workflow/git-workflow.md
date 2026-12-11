# Workflow Git, branches et cycle de vie des Pull Requests

## 1. Convention de nommage des branches

La branche `main` est **protégée** (aucun commit direct autorisé). Chaque tâche correspond à une branche courte créée depuis `main` :

| Préfixe | Agent autorisé | Usage | Exemple |
| :--- | :--- | :--- | :--- |
| `arch/<sujet>` | `@architect` | Évolution de `gba-core`, `Cargo.toml` ou `docs/` | `arch/dma-scheduler-traits` |
| `docs/<sujet>` | `@architect` | Documentation et outillage du dépôt **seuls** (`docs/`, `.opencode/`, `README.md`, `scripts/`, CI) — sans toucher aux contrats | `docs/opencode-agents` |
| `test/<crate>-<sujet>` | `@qa-reviewer` | Ajout des tests d'acceptation TDD dans `tests/` | `test/cpu-thumb-alu` |
| `feat/<crate>-<sujet>` | `@dev-*` | Implémentation d'une fonctionnalité dans son crate | `feat/cpu-thumb-alu` |
| `fix/<crate>-<sujet>` | `@dev-*` | Correction d'un défaut identifié par un test ou une revue | `fix/mem-ewram-mirror` |
| `integ/<vague>` | orchestrateur | Branche d'intégration d'une vague, fusionnée sur `main` en merge-commit (ADR-006) | `integ/w1-ppu-mcp` |

> **Priorité entre `arch/` et `docs/` :** `arch/<sujet>` quand `crates/gba-core/`
> ou `Cargo.toml` change **aussi** ; `docs/<sujet>` quand **seule** la
> documentation ou l'outillage change. À noter : `scripts/check-perimeter.sh` ne
> contrôle que `feat/*`, `fix/*` et `integ/*` — aucun garde-fou automatisé sur
> les autres préfixes, la revue humaine fait foi.

> **Emplacement des worktrees :** tout worktree créé par l'orchestrateur — ticket, contrats ou intégration — est matérialisé sous `<racine-du-dépôt>/.worktree/<nom>` (répertoire ignoré par git), jamais sous un répertoire temporaire du système. Le nom est court et sans espace, par exemple `.worktree/test-w34-app-suite`, `.worktree/devmedia-w34-reset` ou `.worktree/integ-w34`. Cette convention s'applique aussi aux chemins transmis aux sous-agents et aux journaux de preuve écrits dans le worktree.

---

## 2. Convention des messages de commit (Conventional Commits)

Tous les commits doivent respecter le format `<type>(<scope>): <description impérative>` :

- `arch(core): définir le trait DmaController et les événements VBlank`
- `test(cpu): ajouter les vecteurs de test Thumb formats 1 à 5`
- `feat(cpu): implémenter le décodage et l'exécution Thumb ALU`
- `fix(mem): corriger le masquage d'adresse sur le miroir EWRAM`
- `docs(agents): mettre à jour les invariants de sérialisation`

---

## 3. Cycle de vie d'une fonctionnalité (Pipeline en 5 étapes)

1. **Cadrage (Chef de Projet + `@architect`) :**
   Définition du besoin du ticket. Si de nouveaux traits sont nécessaires, `@architect` met à jour `crates/gba-core/` sur une branche `arch/...`, puis fusionne sur `main`.
2. **Spécification exécutable (`@qa-reviewer`) :**
   `@qa-reviewer` crée une branche `test/<crate>-<ticket>`, écrit les tests d'intégration dans `tests/` et ouvre une PR. Le Chef de Projet valide que les tests reflètent le besoin, puis fusionne sur `main` (les tests sont annotés `#[ignore = "WIP"]` tant que l'implémentation n'est pas livrée).
3. **Implémentation isolée (`@dev-*`) :**
   L'orchestrateur `/ticket` crée `feat/<crate>-<ticket>` (ou `fix/…`) depuis `main`, dans un **worktree** dédié (rappel : l'outil natif crée le worktree en HEAD détaché — **fetcher d'abord** puis `git switch -c … origin/main`), puis lance le **sous-agent** de l'agent lu au backlog (`dev-core`, `dev-media` ou `dev-mcp`) avec un **brief prescriptif** ; le protocole complet est dans [`AGENTS.md` §Implémentation](../AGENTS.md#implémentation-étapes-3-4-du-pipeline).
   Le brief couvre crate, branche, tests ciblés du backlog et preuves exigées ; le sous-agent retire les `#[ignore]` des tests ciblés (seul retrait autorisé : **ajouter** un `#[ignore]` est bloqué en CI par `scripts/check-perimeter.sh`) et travaille jusqu'à `gate.sh` = 0. Son rapport final (tentatives, échecs, décisions, fichiers touchés) est la trace laissée à l'audit.
   L'orchestrateur rapporte le résultat à l'humain et s'arrête ; **il ne pousse pas, n'ouvre pas de PR et ne merge pas** à cette étape.
4. **Vérification indépendante (CI Gate + verdict ROM) :**
   Quand l'humain annonce « gate vert », l'orchestrateur **relance lui-même** `scripts/gate.sh` dans le worktree (validation machine indépendante du rapport du sous-agent) : code de sortie **0 exigé**. Il lance ensuite le **verdict 14 suites**, seul juge des cycles matériels :
   `GBA_REF_ROMS=1 GBA_REF_MAX_STEPS=2000000000 cargo test --release --test ref_mgba_suite ref_mgba_suite_demarre -- --ignored --nocapture` — la PR **renvoie par lien** à la section `<!-- LEDGER:BEGIN/END -->` générée dans `tests/README.md`, sans recopier le tableau ni les compteurs. Cette section est régénérée par `tests/tools/update_ledger.py` depuis les deux journaux réels (avant et après) et contrôlée par `scripts/release_check.sh --verdict … --verdict-avant … [--ledger …]`, qui délègue à `update_ledger.py --check`. `gate.sh` ne couvre pas ce verdict (retour d'expérience S2-17) : aucun rapport d'agent ne dispense de ce re-run. La CI rejoue ensuite ses contrôles sur la PR.
   Échec de l'un ou l'autre → retour en étape 3 avec un **nouveau sous-agent** et un brief citant l'échec exact. **Après 3 échecs identiques** → escalade vers `@architect` ou le Chef de Projet (jamais un 4ᵉ contournement).
5. **Audit & Fusion (`@qa-reviewer` -> Chef de Projet) :**
   `@qa-reviewer` publie un rapport d'audit sur la PR. Le Chef de Projet effectue la **fusion humaine de la PR** (mode *Pull request* avec **merge-commit**) vers `main` et supprime la branche de travail.

> **Règle d'or — un sous-agent ne franchit jamais une porte humaine.**
> Les portes de fusion (étape 2 « tests TDD validés et fusionnés », étape 5
> « fusion de la PR par merge-commit ») restent strictement humaines. Le
> sous-agent s'arrête **avant** la porte ; `gate.sh` vert ne vaut pas
> autorisation de fusion.

> **Mode de fusion — source de vérité :** les tickets passent par une **Pull
> request** fusionnée en **merge-commit** (`Merge pull request #NN`). Ce mode
> est cohérent avec l'historique existant et avec les réglages du dépôt
> (`allow_merge_commit: true`). La prescription précédente d'un mode de fusion
> exclusif était erronée : il n'était ni réglé ni cohérent avec l'historique.
> L'orchestrateur ouvre la PR ; seule la fusion reste humaine.
>
> **Mapping escalade :** même échec gate **3 fois de suite** → arrêt du
> dispatch → escalade `@architect` (contrat `gba-core`) ou Chef de Projet
> (protocole des 3 tentatives de `AGENTS.md`).

---

## 4. Vagues de tickets (ADR-006)

Le mode par vagues regroupe plusieurs tickets indépendants (usuellement deux
ou trois) dans une branche d'intégration `integ/<vague>`, afin de limiter le
nombre de PR et de portes humaines. Il ne remplace pas le pipeline de
l'étape 3 : chaque ticket garde son worktree, son sous-agent neuf et son
brief prescriptif, et les mêmes interdictions s'appliquent. Les tickets de
périmètres disjoints peuvent être exécutés **en parallèle** (ADR-006
§« Amendement du 2026-12-08 ») ; un seul agent écrit un fichier ou un crate
donné, et les fusions restent attribuées ticket par ticket. Une escalade
peut ajouter une PR de contrats complémentaire (`test/<vague>-support-contracts`),
fusionnée par l'humain avant toute implémentation des tickets concernés.

**Admissibilité :** les dépendances du backlog sont déjà livrées ou appartiennent
à la même vague, et **au plus un ticket par vague modifie le modèle de cycles**
dans `gba-cpu` ou `gba-mem`. Les autres tickets viennent de périmètres
disjoints, ce qui évite les conflits et rend le verdict attribuable. Le verdict
14 suites reste mesuré **par ticket** : c'est le seul juge des cycles matériels.

**Deux PR par vague :**

1. `test/<vague>-contracts` : cadrage du backlog et tests TDD `#[ignore = "WIP"]`
   de toute la vague, fusionnés sur `main` par le Chef de Projet **avant** tout
   code. C'est la première porte humaine.
2. `integ/<vague>` vers `main` : les implémentations, fusionnées ticket par
   ticket dans la branche d'intégration avec un commit de fusion. Le Chef de
   Projet fusionne cette PR en **merge-commit** : c'est la deuxième porte
   humaine, précédée de l'audit `@qa-reviewer` sur le diff complet.

Entre les deux, l'orchestrateur crée `integ/<vague>` depuis `origin/main`
après fetch, puis pour chaque ticket : worktree, branche `feat/*` ou `fix/*`
depuis la branche d'intégration, brief prescriptif, re-run de `gate.sh`,
`check-perimeter.sh`, verdict avant/après, puis `git merge --no-ff` dans
`integ/<vague>` avec le tableau de verdict dans le message de fusion. Le
worktree et la branche du ticket sont supprimés juste après. Les garde-fous
prennent leur base dans `GBA_DIFF_BASE` (voir
[`quality-gates.md` §3.2](./quality-gates.md#32-base-de-diff-des-vagues-gba_diff_base)).
Le ledger `tests/README.md` n'est régénéré qu'une fois, aux limites de la
vague, depuis les deux journaux de verdict réels.

`/wave <id>` porte l'orchestration (voir
[`.opencode/commands/wave.md`](../../.opencode/commands/wave.md)) ; `/ticket`
reste le repli à ticket unique.
