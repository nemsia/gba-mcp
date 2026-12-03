#!/usr/bin/env bash
# Contrôle d'intégrité des branches feat/*, fix/* et integ/* (docs/AGENTS.md §Implémentation).
#
# Ce garde-fou complète `check-perimeter.sh` sur les deux angles morts
# révélés par le pilote S2-17 :
#   1. un ajustement empirique destiné à reconstituer un score peut être
#      commité avec un `gate.sh` vert (`calibre_ldm_interne`, commit 8b5d56a) ;
#   2. une assertion QA peut être supprimée ou reformulée dans `tests/` ;
#   3. une sonde de debug peut survivre sur une branche feat/*, fix/* ou
#      integ/* (`zz_probe*`, `dbg!(`, `println!(` hors gba-cli et benches).
#
# Il ne se substitue pas à l'audit humain : la détection des ancres de score
# est une heuristique (liste des valeurs connues), pas une preuve d'absence
# de calibration. Les commentaires de prohibition (« sans ajustement
# empirique », « calibré sur mGBA ») ne sont pas des définitions et ne
# déclenchent pas le contrôle.
#
# GBA_DIFF_BASE (défaut origin/main) est la base du diff : l'orchestrateur la
# positionne à integ/<vague> pour contrôler une branche de ticket (ADR-006).
set -euo pipefail

DIFF_BASE="${GBA_DIFF_BASE:-origin/main}"
BRANCH_NAME="${GITHUB_HEAD_REF:-$(git rev-parse --abbrev-ref HEAD)}"

if [[ "$BRANCH_NAME" != feat/* && "$BRANCH_NAME" != fix/* && "$BRANCH_NAME" != integ/* ]]; then
  echo "Intégrité branches : branche '$BRANCH_NAME', aucun contrôle spécifique."
  exit 0
fi

DIFF_CRATES=$(git diff "$DIFF_BASE...HEAD" -- crates/ || true)
DIFF_TESTS=$(git diff "$DIFF_BASE...HEAD" -- tests/ || true)
AJOUTS_CRATES=$(printf '%s\n' "$DIFF_CRATES" | grep -E '^\+[^+]' || true)
AJOUTS_CODE=$(printf '%s\n' "$AJOUTS_CRATES" | grep -vE '^\+[[:space:]]*(//|/\*|\*)' || true)

# 1. Définition d'un helper de calibration empirique.
if printf '%s\n' "$AJOUTS_CRATES" | grep -qiE '(fn|const|static|let|struct|enum|mod|type)[[:space:]]+[A-Za-z0-9_]*(calibr|empirique|empirical)'; then
  echo "ERREUR : définition de calibration empirique ajoutée dans crates/ (décision CP S2-17)."
  exit 1
fi

# 2. Ancres de score connues, en code uniquement (jamais dans un commentaire).
if printf '%s\n' "$AJOUTS_CODE" | grep -qE '(^|[^0-9])(528|5951|5907)([^0-9]|$)'; then
  echo "ERREUR : ancre de score de la suite de référence (528/5951/5907) ajoutée en code dans crates/."
  exit 1
fi

# 3. Aucune assertion QA affaiblie dans tests/.
if printf '%s\n' "$DIFF_TESTS" | grep -qE '^\+[[:space:]]*#\[ignore'; then
  echo "ERREUR : une branche feat/, fix/ ou integ/ ne peut pas ajouter #[ignore] dans tests/."
  exit 1
fi
if printf '%s\n' "$DIFF_TESTS" | grep -qE '^-[^-].*assert(_eq|_ne|_matches|_ok|_err)?!'; then
  echo "ERREUR : une branche feat/, fix/ ou integ/ ne peut pas supprimer ni reformuler une assertion dans tests/."
  exit 1
fi

# 4. Aucune sonde de debug dans le diff (benches hors de crates/, gba-cli exclu).
NOUVEAUX_FICHIERS=$(git diff --name-only --diff-filter=A "$DIFF_BASE...HEAD" || true)
if printf '%s\n' "$NOUVEAUX_FICHIERS" | grep -qE '(^|/)zz_probe'; then
  fichier_sonde=$(printf '%s\n' "$NOUVEAUX_FICHIERS" | grep -m1 -E '(^|/)zz_probe')
  echo "Intégrité des branches — sonde de debug : ERREUR : fichier '$fichier_sonde' ajouté."
  exit 1
fi

SONDES=$(git diff -U0 "$DIFF_BASE...HEAD" -- crates/ | awk '
  /^\+\+\+ b\// { fichier=substr($0,7); next }
  /^@@/ { if (match($0,/\+[0-9]+/)) ligne=substr($0,RSTART+1,RLENGTH-1)+0; next }
  /^\+/ && $0 !~ /^\+\+\+/ {
    texte=substr($0,2)
    if (texte !~ /^[[:space:]]*(\/\/|\/\*|\*)/) {
      if (texte ~ /dbg!\(/ || (texte ~ /println!\(/ && fichier !~ /^crates\/gba-cli\//)) {
        printf "%s:%s: %s\n", fichier, ligne, texte
      }
    }
    ligne++
    next
  }
')
if [[ -n "$SONDES" ]]; then
  premiere=$(printf '%s\n' "$SONDES" | head -1)
  echo "Intégrité des branches — sonde de debug : ERREUR : $premiere"
  exit 1
fi

echo "Intégrité branches respectée (branche : $BRANCH_NAME)."
