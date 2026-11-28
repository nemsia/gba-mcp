#!/usr/bin/env bash
# Contrôle d'intégrité des périmètres en CI (docs/workflow/quality-gates.md §3).
# Empêche une branche feat/ ou fix/ de modifier crates/gba-core/ ou tests/.
set -euo pipefail

BRANCH_NAME="${GITHUB_HEAD_REF:-$(git rev-parse --abbrev-ref HEAD)}"
CHANGED_FILES=$(git diff --name-only origin/main...HEAD)

if [[ "$BRANCH_NAME" == feat/* || "$BRANCH_NAME" == fix/* ]]; then
  if echo "$CHANGED_FILES" | grep -qE "^(crates/gba-core/|tests/)"; then
    echo "ERREUR : Une branche feat/ ou fix/ ne peut pas modifier crates/gba-core/ ou tests/."
    exit 1
  fi
fi

echo "Périmètres respectés (branche : $BRANCH_NAME)."
