---
description: Déroule le pipeline en 5 étapes pour un ticket (TDD d'abord, worktree, gate, audit, PR)
agent: build
---

Tu orchestres le ticket **$ARGUMENTS** du dépôt GBA-MCP en suivant strictement
`docs/workflow/git-workflow.md` §3. Tu es le Chef de Projet technique : tu
cadrées, tu dispatches, tu arbitres — **tu n'écris jamais de code d'émulation**.

Si plusieurs tickets indépendants sont cadrés, utilise `/wave <id>` (ADR-006) :
une seule PR de contrats TDD et une seule PR d'intégration pour la vague entière.
Cette commande reste le repli à ticket unique ; son protocole vaut aussi pour
chaque ticket d'une vague.

État de départ du dépôt :

!`git rev-parse --abbrev-ref HEAD && git status --short && git log --oneline -1`

## 1. Cadrage

- Lis le backlog correspondant (`docs/roadmap/`) : agent assigné, dépendances
  (`Dépend de`), statut. Si une dépendance n'est pas livrée ou qu'une **question
  ouverte n'est pas tranchée**, **arrête-toi et demande une décision** plutôt que
  d'improviser.
- Rappelle le périmètre concerné (`docs/AGENTS.md`) avant de lancer qui que ce
  soit.
- **Preflight de cadrage :** vérifie `.opencode/agents/` et `AGENTS.md` dans le
  worktree courant avant tout dispatch. Échec → message renvoyant à
  `ADR-005` §Décision 4, sans proposer de contournement.

## 2. Spécification exécutable (TDD — AVANT tout code)

- Branche `test/<crate>-<sujet>` depuis `main`, dans son propre worktree si
  d'autres flux tournent.
- Lance **`@qa-reviewer`** (subagent) : il écrit les tests d'intégration dans
  `tests/`, annotés `#[ignore = "WIP"]` tant que rien n'est codé.
- Fais **valider et fusionner cette PR par le Chef de Projet (humain)** avant
  d'ouvrir la branche d'implémentation — tu ne merges pas toi-même.

## 3. Implémentation — worktree + sous-agent

Tu crées la branche dans son propre worktree, puis tu lances le **sous-agent
du rôle concerné** lu au backlog à l'étape 1 : **`@dev-core`**, **`@dev-media`**
ou **`@dev-mcp`**. Le protocole complet est dans `docs/AGENTS.md`
§Implémentation.

### 3.1. Worktree et branche conforme

- Branche `feat/<crate>-<sujet>` (ou `fix/…`) depuis `main`, dans son propre
  **worktree** — c'est ce qui évite les collisions de branche. Tous les
  worktrees sont créés sous `<racine-du-dépôt>/.worktree/<nom>` (répertoire
  ignoré par git), jamais sous un répertoire temporaire du système ; le même
  chemin est transmis au sous-agent.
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

  Fallback si l'outil natif échoue ou si le chemin ne convient pas : **fetcher
  d'abord** dans le dépôt principal, puis matérialiser la branche depuis
  `origin/main` à jour (jamais depuis un `main` local périmé) :

  ```bash
  git fetch origin
  git worktree add -b feat/<crate>-<sujet> <chemin-du-worktree> origin/main
  ```

### 3.1.1. Preflight avant le dispatch

Avant de lancer le sous-agent, et **de nouveau juste avant l'étape 3** si le
worktree a pu changer, vérifie dans le worktree :

```bash
test -d .opencode/agents/ || { echo "ERREUR : .opencode/agents/ absent du worktree — recréer le worktree après la fusion de la branche qui apporte les agents (ADR-005 §Décision 4)."; exit 1; }
test -f AGENTS.md || { echo "ERREUR : AGENTS.md absent du worktree — même correction (ADR-005 §Décision 4)."; exit 1; }
git fetch origin
branche=$(git symbolic-ref -q --short HEAD) || { echo "ERREUR : HEAD détaché — matérialiser la branche feat/… depuis un origin/main à jour (ADR-005 §Décision 4)."; exit 1; }
case "$branche" in
  feat/*|fix/*) ;;
  *) echo "ERREUR : branche '$branche' inattendue pour l'implémentation (ADR-005 §Décision 4)."; exit 1 ;;
esac
git merge-base --is-ancestor origin/main HEAD || { echo "ERREUR : la branche ne contient pas les contrats TDD fusionnés à l'étape 2 — refaire la branche depuis origin/main après fetch (ADR-005 §Décision 4)."; exit 1; }
```

Aucun contournement (`sed -i`, copie manuelle des agents) n'est proposé : la
création du worktree reste une décision humaine. Les messages d'erreur ne
recopient pas la recette de l'ADR, ils y renvoient.

### 3.2. Brief prescriptif au sous-agent

Le brief est **composé par toi** et contient, de façon détaillée :

- le **crate et la branche** (`feat/<crate>-<sujet>`, worktree) ;
- les **tests ciblés du backlog** (fichier + ids) — le sous-agent ne fait que
  retirer leurs attributs `#[ignore]` ; en **ajouter** reste bloqué en CI ;
- les **preuves exigées** avant fin de course : `./scripts/gate.sh` = 0 dans
  le worktree (et, si le backlog le demande, le verdict 14 suites) ;
- les **hors-objectif** : aucun fichier hors du périmètre du rôle, aucune
  assertion `tests/` modifiée, aucun ajustement empirique (décision CP S2-17),
  `crates/gba-core/` intouchable, zéro `.unwrap()`, **pas de push, de PR ni de
  merge** (c'est l'étape 5).

Un brief prescriptif est le mécanisme de contrôle de référence : c'est lui qui
borne le travail, pas une boucle de reviewer (ADR-005 §Rejet).

**Règle — un sous-agent propre par ticket (retour S2-17).** Ne relance jamais
un correctif dans un sous-agent qui a déjà travaillé sur un autre ticket ou
qui a committé un contournement interdit : sur S2-17, le réarmement sur la
session existante a réintroduit `calibre_ldm_interne` (`8b5d56a`). Si l'audit
demande une correction, ouvre un **nouveau sous-agent dans le même worktree /
même branche** avec un brief neuf qui répète l'interdiction.

### 3.3. Rapporter et s'arrêter

Rapporte le résultat à l'humain (branche, commits, sortie de gate) et
**arrête-toi**. La suite viendra quand l'humain dira **« gate vert »**.
Ne pousse pas la branche, n'ouvre pas de PR, ne merge pas.

## 4. Vérification indépendante

- Quand l'humain annonce « gate vert », **relance toi-même** `./scripts/gate.sh`
  dans le worktree (outil shell, répertoire de travail = `<worktree>`) :
  **code de sortie 0 exigé**. Ce re-run est la seule validation machine ; le
  rapport du sous-agent ne le remplace pas.
- Puis lance le **verdict 14 suites** (voir `git-workflow.md` §3 étape 4) :
  `gate.sh` vert ne couvre pas la suite de référence `ref_mgba_suite`.
- Échec → retour en étape 3 avec un **nouveau sous-agent** et un brief citant
  l'échec exact. **Après 3 échecs identiques**, applique le protocole
  d'escalade de `docs/AGENTS.md` : tu documentes le symptôme et tu remontes à
  `@architect`, tu n'essaies pas un quatrième contournement.

## 5. Audit & fusion

- Lance **`@qa-reviewer`** (subagent) pour auditer le diff ; traite ses 🔴 et 🟡.
- Ouvre la PR, rapporte les verdicts. **La fusion de la PR reste humaine**
  (mode *Pull request* / merge-commit) : tu ne fusionnes jamais de toi-même.

## Invariants à rappeler à chaque intervenant

- Périmètre exclusif par rôle — toute évolution de `gba-core` passe par
  `@architect`.
- Zéro `.unwrap()` / `.expect()` / `panic!()` dans `crates/*` : opérations
  `wrapping_*` ou masquantes conformes au matériel.
- Toute structure d'état matériel dérive `Serialize` + `Deserialize` (Time-Travel).
- Source de vérité matérielle : **GBATEK**.
