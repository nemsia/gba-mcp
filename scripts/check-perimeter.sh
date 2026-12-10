#!/usr/bin/env bash
# Contrôle d'intégrité des périmètres en CI (docs/workflow/quality-gates.md §3).
#
# Règles historiques (contraintes supplémentaires, inchangées) :
#   1. Une branche feat/, fix/ ou integ/ ne touche JAMAIS aux contrats de
#      gba-core (évolution via arch/* uniquement, voir docs/AGENTS.md).
#   2. Une branche feat/, fix/ ou integ/ ne peut pas AFFAIBLIR les tests de
#      @qa-reviewer : ajouter un #[ignore] est interdit. En revanche, retirer
#      un #[ignore] après livraison de l'implémentation est explicitement
#      autorisé par docs/workflow/git-workflow.md §3, étape 3.
#
# Règle déclarative : sur feat/* et fix/* uniquement, le rôle est déduit du
# segment <crate> du nom de branche, puis son champ `perimeter:` (frontmatter
# YAML de .opencode/agents/<role>.md) est comparé au diff <base>...HEAD.
# Sur integ/* (branche d'intégration d'une vague, ADR-006), la déduction de
# rôle n'a pas de sens : les contrôles globaux s'appliquent et le périmètre par
# crate est vérifié localement sur chaque branche de ticket avant sa fusion.
# `tests/` est déclaré chez les rôles @dev-* uniquement pour le retrait autorisé
# des #[ignore] : l'ajout d'ignore est bloqué ici (contrainte historique) ET par
# scripts/check-branch-integrity.sh — duplication volontaire, défense en
# profondeur ; les assertions modifiées sont bloquées par ce dernier script.
# Aucun des deux contrôles ne doit être retiré ni affaibli.
#
# GBA_DIFF_BASE (défaut origin/main) est la base du diff : l'orchestrateur la
# positionne à integ/<vague> pour contrôler une branche de ticket, sinon le
# diff du ticket inclurait ceux déjà fusionnés dans la vague.
set -euo pipefail

DIFF_BASE="${GBA_DIFF_BASE:-origin/main}"
BRANCH_NAME="${GITHUB_HEAD_REF:-$(git rev-parse --abbrev-ref HEAD)}"
CHANGED_FILES=$(git diff --name-only "$DIFF_BASE...HEAD")
DIFF_TESTS=$(git diff "$DIFF_BASE...HEAD" -- tests/)

# Consommation intégrale de l'entrée : `grep -q` ferme le tube dès la première
# correspondance. Sous `set -euo pipefail`, un producteur assez gros (diff de
# tests > 64 Ko) meurt alors de SIGPIPE (141) et le `if` prend la branche
# « pas d'erreur ». Les recherches ci-dessous lisent donc toute l'entrée via
# une here-string et un `grep` sans `-q`, avec sortie vers /dev/null.

if [[ "$BRANCH_NAME" != feat/* && "$BRANCH_NAME" != fix/* && "$BRANCH_NAME" != integ/* ]]; then
  echo "Périmètres : branche '$BRANCH_NAME', aucun contrôle spécifique."
  exit 0
fi

# Contraintes supplémentaires historiques.
if grep -E "^crates/gba-core/" >/dev/null <<< "$CHANGED_FILES"; then
  echo "ERREUR : une branche feat/, fix/ ou integ/ ne peut pas modifier crates/gba-core/."
  exit 1
fi

if grep -E "^\+[[:space:]]*#\[ignore" >/dev/null <<< "$DIFF_TESTS"; then
  echo "ERREUR : une branche feat/, fix/ ou integ/ ne peut pas ajouter #[ignore] dans tests/."
  exit 1
fi

# Rôle déduit de la branche (aucun motif global : un crate = un rôle propriétaire).
case "$BRANCH_NAME" in
  integ/*)
    echo "Périmètres : branche '$BRANCH_NAME' (intégration de vague) — contrôles globaux appliqués, périmètre par ticket vérifié localement."
    exit 0
    ;;
  feat/cpu-*|fix/cpu-*|feat/mem-*|fix/mem-*|feat/cli-*|fix/cli-*) ROLE="dev-core" ;;
  feat/ppu-*|fix/ppu-*|feat/apu-*|fix/apu-*|feat/app-*|fix/app-*) ROLE="dev-media" ;;
  feat/mcp-*|fix/mcp-*) ROLE="dev-mcp" ;;
  feat/qa-*|fix/qa-*) ROLE="qa-reviewer" ;;
  *)
    echo "ERREUR : aucun rôle déclaré pour la branche '$BRANCH_NAME' (crate inconnu)."
    exit 1
    ;;
esac

AGENT_FILE=".opencode/agents/${ROLE}.md"
if [[ ! -f "$AGENT_FILE" ]]; then
  echo "ERREUR : fiche d'agent introuvable : $AGENT_FILE."
  exit 1
fi

PERIM_LINE=$(grep -m1 '^perimeter:' "$AGENT_FILE" || true)
if [[ -z "$PERIM_LINE" ]]; then
  echo "ERREUR : champ 'perimeter:' absent du frontmatter de $AGENT_FILE."
  exit 1
fi

mapfile -t PERIMETER < <(printf '%s\n' "$PERIM_LINE" | grep -oE '"[^"]+"' | tr -d '"')
if (( ${#PERIMETER[@]} == 0 )); then
  echo "ERREUR : périmètre vide dans $AGENT_FILE."
  exit 1
fi

while IFS= read -r file; do
  [[ -z "$file" ]] && continue
  # crates/gba-core/ est déjà couvert par la contrainte historique.
  [[ "$file" == crates/gba-core/* ]] && continue
  autorise=0
  for chemin in "${PERIMETER[@]}"; do
    if [[ "$file" == "$chemin" || "$file" == "$chemin"* ]]; then
      autorise=1
      break
    fi
  done
  if (( autorise == 0 )); then
    echo "ERREUR : '$file' est hors du périmètre déclaré de @$ROLE (branche '$BRANCH_NAME')."
    exit 1
  fi
done <<< "$CHANGED_FILES"

echo "Périmètres respectés (branche : $BRANCH_NAME, rôle : @$ROLE)."
