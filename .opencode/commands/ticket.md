---
description: Déroule le pipeline en 5 étapes pour un ticket (TDD d'abord, worktree, gate, audit, PR)
agent: build
---

Tu orchestres le ticket **$ARGUMENTS** du dépôt GBA-MCP en suivant strictement
`docs/workflow/git-workflow.md` §3. Tu es le Chef de Projet technique : tu
cadrées, tu dispatches, tu arbitres — **tu n'écris jamais de code d'émulation**.

État de départ du dépôt :

!`git rev-parse --abbrev-ref HEAD && git status --short && git log --oneline -1`

## 1. Cadrage

- Lis le backlog correspondant (`docs/roadmap/`) : agent assigné, dépendances
  (`Dépend de`), statut. Si une dépendance n'est pas livrée ou qu'une **question
  ouverte n'est pas tranchée**, **arrête-toi et demande une décision** plutôt que
  d'improviser.
- Rappelle le périmètre concerné (`docs/AGENTS.md`) avant de lancer qui que ce
  soit.

## 2. Spécification exécutable (TDD — AVANT tout code)

- Branche `test/<crate>-<sujet>` depuis `main`, dans son propre worktree si
  d'autres flux tournent.
- Lance **`@qa-reviewer`** (subagent) : il écrit les tests d'intégration dans
  `tests/`, annotés `#[ignore = "WIP"]` tant que rien n'est codé.
- Fais **valider et fusionner cette PR par le Chef de Projet (humain)** avant
  d'ouvrir la branche d'implémentation — tu ne merges pas toi-même.

## 3. Implémentation — worktree + session dev + `/goal`

Tu n'ouvres **pas** de sous-agent pour le développement : tu crées une session
dédiée dans son propre worktree et tu l'armes avec la commande native `/goal`
(OpenCode ≥ 2.2.1 ; indisponible dans `opencode run`). Le protocole complet est
dans `docs/AGENTS.md` §Boucle goal.

### 3.1. Worktree et branche conforme

- Branche `feat/<crate>-<sujet>` (ou `fix/…`) depuis `main`, dans son propre
  **worktree** — c'est ce qui évite les collisions de branche.
- L'outil natif `worktree_create({name:"feat/<crate>-<sujet>"})` crée le
  répertoire (retourné dans `directory`) mais **pas de branche** (HEAD détaché,
  vérifié sur OpenCode v2.4.2). **Fais d'abord un `fetch`** : juste après la
  fusion humaine de l'étape 2, le `origin/main` local est encore périmé — sans
  fetch, la branche `feat/*` partirait d'un `main` **sans les contrats TDD**
  fraîchement fusionnés. Matérialise ensuite la branche **depuis `origin/main`** :

  ```bash
  git -C <worktree> fetch origin
  git -C <worktree> switch -c feat/<crate>-<sujet> origin/main
  ```

  Fallback si l'outil natif échoue ou si le chemin ne convient pas :

  ```bash
  git worktree add -b feat/<crate>-<sujet> <worktree> main
  ```

### 3.2. Session dev au bon endroit

Crée la session dans le worktree avec l'agent lu au backlog à l'étape 1
(`dev-core`, `dev-media` ou `dev-mcp`) et **un modèle explicitement choisi** :

```bash
opencode api post /api/session --data '{"location":{"directory":"<worktree>"},"agent":"dev-core","model":{"id":"<modelID>","providerID":"<providerID>"},"title":"impl <id>"}'
```

**Pourquoi le champ `model` est obligatoire dans cette recette :**
`POST /api/session` ne hérite **pas** du modèle de la session orchestratrice.
Sans `model`, la session prend `GET /api/model/default` (ici
`beam-contributor` / `opencode-go`), qui peut être **refusé par la politique de
confidentialité de l'organisation** (`provider.invalid-request`, HTTP 400) —
le goal est alors armé mais le premier tour meurt. Choisis un modèle autorisé
(ex. `opencode-go` / `hy4-flash` au moment de cette correction), vérifiable via
`GET /api/model` ; la réponse de création doit confirmer
`"model":{"id":…,"providerID":…}`.

**Règle — une session propre par ticket.** Le goal est une propriété de
**session** (reviewer à chaque tour, `blocked`, `resume`), pas de sous-agent :
les sous-agents restent réservés aux tâches bornées de l'orchestrateur (spec
TDD, audit, exploration). Ne réutilise jamais une session d'un autre ticket,
et ne réarme **pas** un goal correctif sur une session qui a déjà committé un
contournement interdit : sur S2-17, le réarmement A6 sur la session existante
a réintroduit `calibre_ldm_interne` (`8b5d56a`). Si l'audit demande une
correction, crée une **session neuve dans le même worktree / même branche**
avec un objectif neuf qui répète l'interdiction.

Relève **`data.id`** dans la réponse : c'est l'ID de session (`ses_…`).

### 3.3. Armer le goal

L'objectif est **composé par toi** (crate, branche, tests ciblés du backlog) et
reste **court** — les contraintes détaillées vivent dans `AGENTS.md §Boucle
goal`. Le nom exact de la commande est **`goal`**, sans slash :

```bash
opencode api post /api/session/<ID>/command --data "{\"name\":\"goal\",\"text\":\"Implémenter <id> sur feat/<crate>-<sujet> jusqu'à ./scripts/gate.sh = 0. Contrats : tests/<fichier> <ids> (retirer uniquement les attributs ignore). Interdiction : aucun ajustement empirique (décision CP S2-17), aucune assertion QA modifiée, pas de push/PR/merge. Protocole complet : AGENTS.md §Boucle goal. Quand gate = 0, rédige le résumé final.\"}"
```

- L'objectif reste **court** mais répète explicitement les interdictions : le
  reviewer du goal n'hérite pas du contexte de l'orchestrateur et une session
  réarmée peut encore porter un historique contaminé (S2-17).
- Utilise des **guillemets doubles** autour du JSON et échappe les guillemets
  internes : l'objectif peut contenir une apostrophe (`jusqu'à`, `n'est`…).
- Chaque appel `opencode api …` doit être une commande **isolée** : pas de
  `cd … &&`, pas de pipe, sinon la permission shell `opencode api *` de
  `opencode.json` ne matche pas le texte brut.
- **Contrôle de démarrage :** lis `opencode api get /api/session/<ID>/context`.
  La réponse doit contenir un message dont `metadata.source` vaut `goal`. Si
  elle est vide (démarrage à froid de la location), renvoie **une fois** la
  commande `goal` ; ne réessaie pas en boucle.

### 3.4. Rapporter et s'arrêter

Rapporte l'ID de session à l'humain (« ouvre-la via `/sessions` pour suivre »)
et **arrête-toi**. La suite viendra quand l'humain dira **« gate vert »**.
Ne pousse pas la branche, n'ouvre pas de PR, ne merge pas.

## 4. Vérification indépendante

- Quand l'humain annonce « gate vert », **relance toi-même** `./scripts/gate.sh`
  dans le worktree (outil shell, répertoire de travail = `<worktree>`) :
  **code de sortie 0 exigé**. Ce re-run est la validation machine ; le verdict
  du reviewer du goal ne le remplace pas.
- Échec → retour en étape 3 avec un **nouvel objectif goal court** citant
  l'échec exact. **Après 3 échecs identiques**, applique le protocole
  d'escalade de `docs/AGENTS.md` : documente le symptôme, laisse le reviewer
  rendre `blocked` (goal en pause) et remonte à `@architect` ; tu n'essaies pas
  un quatrième contournement.

## 5. Audit & fusion

- Lance **`@qa-reviewer`** (subagent) pour auditer le diff ; traite ses 🔴 et 🟡.
- Ouvre la PR, rapporte les verdicts. **La fusion (squash and merge) reste
  humaine** : tu ne merges jamais de toi-même.

## Invariants à rappeler à chaque intervenant

- Périmètre exclusif par rôle — toute évolution de `gba-core` passe par
  `@architect`.
- Zéro `.unwrap()` / `.expect()` / `panic!()` dans `crates/*` : opérations
  `wrapping_*` ou masquantes conformes au matériel.
- Toute structure d'état matériel dérive `Serialize` + `Deserialize` (Time-Travel).
- Source de vérité matérielle : **GBATEK**.
