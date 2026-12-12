#!/usr/bin/env bash
# Convention #205 : les worktrees associés à ce dépôt vivent sous <racine>/.worktree/.
#
# Lecture seule : ce script ne crée ni ne supprime de worktree. La seule
# commande git utilisée est `git worktree list --porcelain` (aucune forme en
# écriture). Le worktree principal, à la racine du dépôt, est autorisé ; tout
# autre emplacement — y compris un dossier frère de .worktree/ — est refusé.
set -uo pipefail

usage() {
  cat <<'USAGE'
Usage : scripts/check-worktree.sh [--help|-h]

Contrôle la convention #205 à partir de `git worktree list --porcelain` :
  - le worktree principal (racine du dépôt) est autorisé ;
  - les worktrees rattachés doivent être sous <racine>/.worktree/ ;
  - tout autre emplacement est signalé comme ERREUR (code 1).

Aucune création, suppression ou modification de worktree n'est effectuée.
La racine est déduite du common git dir, si bien que le contrôle fonctionne
aussi depuis un worktree rattaché.
USAGE
}

case "${1:-}" in
  --help|-h)
    usage
    exit 0
    ;;
  '')
    ;;
  *)
    printf 'ERREUR : argument inconnu : %s\n' "$1" >&2
    usage >&2
    exit 2
    ;;
esac

COMMON_DIR=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || {
  printf 'ERREUR : common git dir introuvable (ce script exige un dépôt git).\n' >&2
  exit 1
}
if [[ $(git rev-parse --is-bare-repository 2>/dev/null) == 'true' ]]; then
  RACINE=$COMMON_DIR
else
  RACINE=$(dirname -- "$COMMON_DIR")
fi
RACINE=$(cd -- "$RACINE" 2>/dev/null && pwd -P) || {
  printf 'ERREUR : racine du dépôt inaccessible : %s.\n' "$RACINE" >&2
  exit 1
}
WORKTREES="$RACINE/.worktree"

LISTE=$(git worktree list --porcelain) || {
  printf 'ERREUR : `git worktree list --porcelain` a échoué.\n' >&2
  exit 1
}

EXAMINES=0
HORS_CONVENTION=0

while IFS= read -r ligne; do
  case "$ligne" in
    'worktree '*) chemin=${ligne#worktree } ;;
    *) continue ;;
  esac

  EXAMINES=$((EXAMINES + 1))
  while [[ ${#chemin} -gt 1 && "$chemin" == */ ]]; do
    chemin=${chemin%/}
  done

  if [[ "$chemin" == "$RACINE" ]]; then
    printf 'Conforme : worktree principal %s\n' "$chemin"
    continue
  fi
  if [[ "$chemin" == "$WORKTREES"/* ]]; then
    printf 'Conforme : %s\n' "$chemin"
    continue
  fi

  HORS_CONVENTION=$((HORS_CONVENTION + 1))
  printf 'ERREUR : worktree hors convention #205 : %s (attendu : %s ou sous %s/).\n' \
    "$chemin" "$RACINE" "$WORKTREES"
done <<< "$LISTE"

printf 'Inventaire : %s worktree(s) examiné(s), %s hors convention.\n' \
  "$EXAMINES" "$HORS_CONVENTION"
if (( HORS_CONVENTION > 0 )); then
  printf 'Convention #205 non respectée.\n' >&2
  exit 1
fi
printf 'Convention #205 respectée.\n'
exit 0
