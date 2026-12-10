# ADR-005 : Boucle `/goal` pour les étapes 3-4 du pipeline

- **Date :** 2026-12-02
- **Statut :** **Rejeté le 2026-12-03** — la boucle `/goal` est retirée du
  pipeline ; l'étape 3 revient au sous-agent `@dev-*` + brief prescriptif.
  (Historique : accepté le 2026-12-02, §Décision révisé le 2026-12-03 avant
  rejet.)
- **Auteur :** `@architect`
- **Périmètre :** `.opencode/commands/ticket.md`, `.opencode/agents/qa-reviewer.md`,
  `docs/AGENTS.md`, `docs/workflow/`, `README.md`, `opencode.json` — **aucun
  crate Rust**.

## Rejet (2026-12-03)

**Décision :** la boucle `/goal` ne pilote plus les étapes 3-4. L'orchestrateur
`/ticket` reprend le **sous-agent `@dev-*`** avec un **brief prescriptif**
(crate, branche, tests ciblés du backlog, preuves exigées, hors-objectif) — le
mécanisme de référence identifié par les audits nexus.

**Motifs :**

1. **NO-GO nexus (coût).** Second pilote A/B sur le même lot et le même modèle
   (`nexus_project/architecture/AUDIT-2026-12-03-goal-pilote-2.md`) :
   **+133 % de coût**, **+138 % de durée**, **+239 % de cache lu** (le reviewer
   relit la commande, l'objectif puis le travail à chaque tour) — pour
   **0 prompt humain gagné** (le brief prescriptif suffisait) et un livrable
   **meilleur sans `/goal`** (11 tests contre 4). Seuil convenu : +20 % ;
   constat : facteur ~6.
2. **Incidents gba-mcp.** Session créée sans modèle explicite → morte au
   premier tour (`provider.invalid-request`, modèle par défaut
   `beam-contributor`) ; réarmement sur une session souillée → réintroduction
   du contournement interdit (`calibre_ldm_interne`, `8b5d56a`) ; erreurs
   `No goal is set` au pause/resume/clear ; **l'état du goal est clé par
   session** dans `opencode.db` — aucune continuité d'une session à l'autre,
   chaque réarmement réécrit tout le contexte dans l'objectif (le « passé à
   plat » constaté entre les sessions).
3. **Redondance avec le gate.** Le reviewer ne fait que redécider ce que
   `gate.sh` décide déjà, au prix d'un tour de modèle supplémentaire par
   itération.

**Principe retenu :** la continuité d'un ticket vit dans **git** (branche,
commits, backlog, PR) — jamais dans l'état d'une session.

**Ce qui survit de cet ADR** (valable sans `/goal`) : le fetch avant de créer
la branche `feat/*`, le worktree en HEAD détaché de l'outil natif,
`gate.sh` + CI seuls juges, l'escalade après 3 échecs identiques et les portes
humaines. Le garde-fou `scripts/check-branch-integrity.sh`
(ex-`check-goal-integrity.sh`) est renommé et conservé dans `gate.sh`.

## Contexte

> *Section historique — décrit le dispositif tel qu'il a été installé le
> 2026-12-02, avant le rejet ci-dessus.*

OpenCode **≥ 2.2.1** fournit une commande native **`/goal`** qui fait tourner une
session jusqu'à ce qu'un reviewer juge l'objectif atteint (`done` / `continue` /
`blocked`). Le pipeline en 5 étapes ([`git-workflow.md`](../../workflow/git-workflow.md) §3)
impose que l'humain ne lance que **`/ticket <id>`** ; l'orchestrateur doit créer
le worktree, la session dev et armer le goal **sans copier-coller**.

## Décision

> **Statut des décisions au 2026-12-03 :** 1, 2, 3, 5 **caduques** (supprimées
> avec le rejet) ; 4, 6, 7, 8 **conservées** — reformulées sans goal, elles
> encadrent le sous-agent `@dev-*`.

1. ~~**Option A — l'orchestrateur arme le goal via l'API.**~~ **caduc.**
2. ~~**Nom de commande : `goal`, sans slash.**~~ **caduc.**
3. ~~**Kickoff sur session neuve : oui.**~~ **caduc.**
4. **Worktree : `worktree_create` ne crée pas de branche.** Vérifié sur v2.4.2 :
   l'outil natif crée un worktree en **HEAD détaché** (il ne passe que `name` à
   `POST /api/worktree`, jamais `branch`). Pour respecter
   `feat/<crate>-<sujet>`, **fetcher d'abord** (`origin/main` local est périmé
   juste après la fusion humaine de l'étape 2 — sans fetch, la branche feat
   partirait sans les contrats TDD), puis matérialiser la branche avec
   `git -C <dir> switch -c feat/<crate>-<sujet> origin/main`, ou, si l'outil
   natif échoue, faire `git fetch origin` puis utiliser le fallback
   `git worktree add -b feat/<crate>-<sujet> <dir> origin/main` — jamais
   `main`, qui peut être périmé juste après la porte humaine de l'étape 2.
5. ~~**Modèle explicite à la création de session.**~~ **caduc** (recette API
   supprimée ; le sous-agent hérite du modèle de sa session mère).
6. **Invariant : un sous-agent ne franchit jamais une porte humaine.** Les
   merges des étapes 2 et 5 restent humains ; le sous-agent s'arrête avant la
   porte.
7. **Le verdict d'un agent n'est qu'un pilote.** `gate.sh` (re-run
   indépendant par l'orchestrateur à l'étape 4) et la CI restent les seuls
   juges.
8. **Escalade :** même échec gate **3 fois de suite** → arrêt → escalade
   `@architect` (contrat `gba-core`) ou Chef de Projet (jamais de 4ᵉ
   contournement).

## Conséquences

- ~~**Prérequis :** OpenCode ≥ 2.2.1 / API pour armer le goal.~~ **caduc.**
- ~~**Permission :** `opencode.json` autorise `opencode api *` pour `build`.~~
  **caduc** — la permission est retirée avec le rejet.
- **Traçabilité :** le rapport final du sous-agent (tentatives, échecs,
  décisions, fichiers touchés) reste la trace laissée à l'audit — un
  sous-agent rend un rapport à la fin de sa course, pas de continuation cachée
  à reconstruire.
- **Un sous-agent propre par ticket (retour S2-17) :** ne jamais relancer un
  correctif dans un sous-agent qui a déjà committé un contournement interdit —
  sur S2-17, le réarmement sur la session existante a réintroduit
  `calibre_ldm_interne` (`8b5d56a`). Un correctif après audit = **nouveau
  sous-agent dans le même worktree / même branche**, brief neuf qui répète
  l'interdiction.
- **Garde-fou d'intégrité dans `gate.sh` :** `scripts/check-branch-integrity.sh`
  (ex-`check-goal-integrity.sh`, renommé lors du rejet) bloque, sur
  `feat/*`/`fix/*`, les définitions de calibration empirique, les ancres de
  score connues en code et toute suppression de `assert!` dans `tests/`. Il
  complète `check-perimeter.sh` et est joué par la CI via `gate.sh` — sans se
  substituer à l'audit humain ni au verdict 14 suites.
- **Verdict ROM hors du gate (retour S2-17) :** `gate.sh` ne lance pas
  `ref_mgba_suite` ; un gate vert peut masquer une régression matérielle
  (S2-17 : +34 Timing mais −78 count-up). L'étape 4 impose le verdict 14
  suites à l'orchestrateur et l'audit l'exige ; c'est un contrôle
  **humain/orchestrateur**.
- **Aucun impact Rust :** contrats, crates et CI inchangés ; `gate.sh` reste
  vert par construction (éditions docs/config).
