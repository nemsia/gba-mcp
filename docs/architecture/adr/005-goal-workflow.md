# ADR-005 : Boucle `/goal` pour les étapes 3-4 du pipeline

- **Date :** 2026-12-02
- **Statut :** Accepté — **§Décision révisé le 2026-12-03** (fetch avant branche feat, modèle explicite à la création de session)
- **Auteur :** `@architect`
- **Périmètre :** `.opencode/commands/ticket.md`, `.opencode/agents/qa-reviewer.md`,
  `docs/AGENTS.md`, `docs/workflow/`, `README.md`, `opencode.json` — **aucun
  crate Rust**.

## Contexte

OpenCode **≥ 2.2.1** fournit une commande native **`/goal`** qui fait tourner une
session jusqu'à ce qu'un reviewer juge l'objectif atteint (`done` / `continue` /
`blocked`). Le pipeline en 5 étapes ([`git-workflow.md`](../../workflow/git-workflow.md) §3)
impose que l'humain ne lance que **`/ticket <id>`** ; l'orchestrateur doit créer
le worktree, la session dev et armer le goal **sans copier-coller**.

## Décision

1. **Option A — l'orchestrateur arme le goal via l'API.** À l'étape 3, `build`
   crée le worktree, ouvre une session `@dev-*` dans ce worktree puis appelle
   `POST /api/session/<ID>/command` avec
   `{"name":"goal","text":"<objectif court>"}`. L'humain ne fait que lire l'ID
   de session et dire « gate vert ».
2. **Nom de commande : `goal`, sans slash.** Vérifié sur OpenCode v2.4.2 :
   `GET /api/command` renvoie `name: "goal"` ; l'UI Desktop envoie elle aussi
   `name: "goal"`. La variante `/goal` n'est qu'un affichage.
3. **Kickoff sur session neuve : oui.** Vérifié sur v2.4.2 : la commande écrit
   un message `synthetic` (`metadata.source = "goal"`), ce qui démarre
   l'exécution sans message préalable. Le `GET /api/session/<ID>/context` sert
   de contrôle ; si la `location` est encore froide, la commande peut être
   acceptée sans effet — renvoyer **une fois** le goal.
4. **Worktree : `worktree_create` ne crée pas de branche.** Vérifié sur v2.4.2 :
   l'outil natif crée un worktree en **HEAD détaché** (il ne passe que `name` à
   `POST /api/worktree`, jamais `branch`). Pour respecter
   `feat/<crate>-<sujet>`, **fetcher d'abord** (`origin/main` local est périmé
   juste après la fusion humaine de l'étape 2 — sans fetch, la branche feat
   partirait sans les contrats TDD), puis matérialiser la branche avec
   `git -C <dir> switch -c feat/<crate>-<sujet> origin/main`, ou utiliser le
   fallback `git worktree add -b feat/<crate>-<sujet> <dir> main`.
5. **Modèle explicite à la création de session.** Vérifié au premier `/ticket`
   (S2-17) : `POST /api/session` **n'hérite pas** du modèle de la session
   orchestratrice ; sans champ `model`, il prend `GET /api/model/default`
   (`beam-contributor` / `opencode-go`), refusé ici par la politique de
   confidentialité de l'org (`provider.invalid-request` 400 — le goal est armé
   mais le premier tour meurt). La recette impose donc
   `"model":{"id":"<modelID>","providerID":"<providerID>"}` (ex.
   `hy4-flash` / `opencode-go`), vérifiable par `GET /api/model` ; la réponse de
   création doit confirmer le modèle retenu.
6. **Invariant : un goal ne franchit jamais une porte humaine.** Les merges des
   étapes 2 et 5 restent humains ; un goal s'arrête ou se met en pause avant.
7. **Le reviewer n'est qu'un pilote.** `gate.sh` (re-run indépendant par
   l'orchestrateur à l'étape 4) et la CI restent les seuls juges.
8. **Escalade :** même échec gate **3 fois de suite** → `blocked` → goal en
   pause → escalade `@architect` (contrat `gba-core`) ou Chef de Projet. Un
   redémarrage du service met les goals actifs en pause ; `/goal resume`.

## Conséquences

- **Prérequis :** OpenCode ≥ 2.2.1. `/goal` n'est **pas** disponible dans
  `opencode run` (mode non interactif) ; l'API est le chemin scriptable.
- **Permission :** `opencode.json` autorise la ressource shell brute
  `opencode api *` pour `build`. Les appels API doivent rester des commandes
  **isolées** (pas de `cd … &&`, pas de pipe), sinon la règle ne matche pas.
- **Traçabilité :** les continuations du goal sont cachées de la timeline ; le
  protocole impose un **résumé final visible** (tentatives, échecs, décisions,
  fichiers touchés).
- **Une session propre par ticket, pas un sous-agent (retour S2-17) :**
  `/goal` attache une boucle de reviewer à une **session** (`done` /
  `continue` / `blocked`, `resume` après redémarrage) ; un sous-agent rend un
  rapport une fois et n'a ni boucle ni état persistant. Réarmer un goal sur
  une session déjà utilisée a réintroduit `calibre_ldm_interne` (`8b5d56a`).
  Règle : **session neuve dans le même worktree** pour tout correctif après
  audit, objectif neuf avec interdiction explicite ; le sous-agent reste
  réservé aux tâches bornées de l'orchestrateur (spec TDD, audit).
- **Garde-fou d'intégrité dans `gate.sh` :** `scripts/check-goal-integrity.sh`
  bloque, sur `feat/*`/`fix/*`, les définitions de calibration empirique, les
  ancres de score connues en code et toute suppression de `assert!` dans
  `tests/`. Il complète `check-perimeter.sh` et est joué par la CI via
  `gate.sh` — sans se substituer à l'audit humain ni au verdict 14 suites.
- **Verdict ROM hors du gate (retour S2-17) :** `gate.sh` ne lance pas
  `ref_mgba_suite` ; le reviewer du goal ne juge que la boucle. Un goal `done`
  peut donc masquer une régression matérielle (S2-17 : +34 Timing mais −78
  count-up). L'étape 4 impose désormais le verdict 14 suites à l'orchestrateur
  et l'audit l'exige ; c'est un contrôle **humain/orchestrateur**, pas une
  modification du critère `done` du goal.
- **Aucun impact Rust :** contrats, crates et CI inchangés ; `gate.sh` reste
  vert par construction (éditions docs/config).
