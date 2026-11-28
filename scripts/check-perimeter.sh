#!/usr/bin/env bash
# Contrôle d'intégrité des périmètres en CI (docs/workflow/quality-gates.md §3).
#
# Règles :
#   1. Une branche feat/ ou fix/ ne touche JAMAIS aux contrats de gba-core
#      (évolution via arch/* uniquement, voir docs/AGENTS.md).
#   2. Une branche feat/ ou fix/ ne peut pas AFFAIBLIR les tests de
#      @qa-reviewer : ajouter un #[ignore] est interdit. En revanche, retirer
#      un #[ignore] après livraison de l'implémentation est explicitement
#      autorisé par docs/workflow/git-workflow.md §3, étape 3.
set -euo pipefail

BRANCH_NAME="${GITHUB_HEAD_REF:-$(git rev-parse --abbrev-ref HEAD)}"
CHANGED_FILES=$(git diff --name-only origin/main...HEAD)

if [[ "$BRANCH_NAME" != feat/* && "$BRANCH_NAME" != fix/* ]]; then
  echo "Périmètres : branche '$BRANCH_NAME', aucun contrôle spécifique."
  exit 0
fi

if echo "$CHANGED_FILES" | grep -qE "^crates/gba-core/"; then
  echo "ERREUR : une branche feat/ ou fix/ ne peut pas modifier crates/gba-core/."
  exit 1
fi

if git diff origin/main...HEAD -- tests/ | grep -qE "^\+[[:space:]]*#\[ignore"; then
  echo "ERREUR : une branche feat/ ou fix/ ne peut pas ajouter #[ignore] dans tests/."
  exit 1
fi

echo "Périmètres respectés (branche : $BRANCH_NAME)."
