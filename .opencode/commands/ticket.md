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

## 3. Implémentation

- Branche `feat/<crate>-<sujet>` (ou `fix/…`) depuis `main`, dans son propre
  **worktree** — c'est ce qui évite les collisions de branche.
- Lance le sous-agent du rôle concerné : **`@dev-core`**, **`@dev-media`** ou
  **`@dev-mcp`**. Il ne fait que retirer les `#[ignore]` des tests ciblés ; en
  ajouter reste bloqué en CI.

## 4. Vérification

- `./scripts/gate.sh` (fmt, clippy, check, tests) : **code de sortie 0 exigé**
  avant toute PR.
- Échec → retour en étape 3. **Après 3 tentatives sans progrès**, applique le
  protocole d'escalade de `docs/AGENTS.md` : tu documentes le symptôme et tu
  remontes à `@architect`, tu n'essaies pas un quatrième contournement.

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
