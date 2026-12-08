#!/usr/bin/env bash
# Dérive doc ↔ code : un fait n'existe que dans un endroit.
#
# Ce contrôle ne duplique AUCUN garde-fou existant :
#   - les commandes, libellés et décompte de gate.sh restent la source unique
#     des contrôles de code (scripts/gate.sh) ;
#   - l'intégrité des branches feat/* / fix/* reste dans
#     scripts/check-branch-integrity.sh et scripts/check-perimeter.sh.
# Il protège uniquement la documentation normative :
#   1. aucun compteur `N/M` recopié près de gate/check/vérif (les libellés
#      appartiennent au script, jamais à la doc) ;
#   2. un seul mode de fusion documenté (Pull request / merge-commit),
#      décision humaine enregistrée dans docs/workflow/git-workflow.md.
#
# Exclus du contrôle 1 : docs/architecture/adr/ et docs/roadmap/ enregistrent
# des mesures historiques datées (verdicts 5910/7002, waitstates 4/2/3/2…).
# Ce ne sont pas des libellés de gate : les recopier serait faux, les effacer
# serait détruire l'historique. Les documents normatifs, eux, ne doivent
# contenir aucun compteur de gate.
set -uo pipefail

OK=0
FAIL=0

check() {
  local nom="$1"
  shift
  printf 'Contrôle : %s\n' "$nom"
  if "$@"; then
    printf '%s : OK\n' "$nom"
    OK=$((OK + 1))
  else
    local code=$?
    printf '%s : FAIL (code %s)\n' "$nom" "$code"
    FAIL=$((FAIL + 1))
  fi
}

fichiers_normatifs() {
  git ls-files -- docs .opencode/commands
}

# 1. Compteurs périmés : recherche d'un ratio N/M, puis contrôle de sa
#    proximité (ligne Courante et voisines) avec gate / check / vérif.
compteurs_perimes() {
  local fichier numero ligne contexte ratio faux=0
  while IFS= read -r fichier; do
    [[ -z "$fichier" ]] && continue
    case "$fichier" in
      docs/architecture/adr/*|docs/roadmap/*) continue ;;
    esac
    while IFS=: read -r numero ligne; do
      [[ -z "$numero" ]] && continue
      ratio=$(printf '%s\n' "$ligne" | grep -oE '[0-9]+[[:space:]]*/[[:space:]]*[0-9]+' | head -1)
      contexte=$(sed -n "$((numero > 1 ? numero - 1 : 1)),$((numero + 1))p" "$fichier")
      # here-string + lecture intégrale : un `printf … | grep -q` peut mourir
      # de SIGPIPE (141) sous pipefail et laisser passer un compteur périmé.
      if grep -iE 'gate|check|vérif' >/dev/null <<< "$contexte"; then
        printf 'ERREUR : %s:%s : compteur « %s » près de gate/check/vérif ; la source unique est scripts/gate.sh.\n' \
          "$fichier" "$numero" "$ratio"
        faux=1
      fi
    done < <(grep -nE '[0-9]+[[:space:]]*/[[:space:]]*[0-9]+' "$fichier" || true)
  done < <(fichiers_normatifs)
  return "$faux"
}

# 2. Mode de fusion retenu : Pull request fusionnée en merge-commit.
#    Les fichiers qui énoncent la règle doivent tous la dire ; aucune mention
#    de squash ne peut subsister dans docs/ ni .opencode/commands/.
mode_fusion() {
  local fichier numero ligne faux=0
  while IFS= read -r fichier; do
    [[ -z "$fichier" ]] && continue
    while IFS=: read -r numero ligne; do
      printf 'ERREUR : %s:%s : mention « squash » périmée ; mode retenu = Pull request / merge-commit.\n' \
        "$fichier" "$numero"
      faux=1
    done < <(grep -niE 'squash' "$fichier" || true)
  done < <(fichiers_normatifs)

  for fichier in \
    docs/workflow/git-workflow.md \
    .opencode/commands/ticket.md \
    docs/AGENTS.md \
    docs/agents/README.md \
    docs/roadmap/backlog-sprint1.md \
    docs/roadmap/backlog-sprint2.md
  do
    if ! grep -q 'merge-commit' "$fichier"; then
      # ligne 0 = règle absente du fichier (pas une ligne fautive identifiable).
      printf 'ERREUR : %s:0 : règle « merge-commit » absente ; mode de fusion incohérent.\n' "$fichier"
      faux=1
    fi
  done
  return "$faux"
}

check "Compteurs de gate recopiés dans la documentation" compteurs_perimes
check "Mode de fusion (Pull request / merge-commit)" mode_fusion

printf 'Décompte calculé : %s OK, %s FAIL\n' "$OK" "$FAIL"
if (( FAIL > 0 )); then
  exit 1
fi
printf 'SUCCÈS : aucune dérive doc ↔ code détectée.\n'
