#!/usr/bin/env bash
# Inventaire des liens Markdown relatifs sous docs/ et .opencode/commands/.
#
# Mode consultatif par construction : un lien mort est signalé avec sa ligne,
# mais le passif historique n'est ni corrigé ici ni transformé en échec de CI.
# Aucun compteur attendu n'est codé en dur : le décompte est calculé à chaque
# exécution. Ce script ne duplique ni les libellés de gate.sh ni son rôle :
# il n'est pas un garde-fou de code et n'est pas appelé par gate.sh.
set -uo pipefail

usage() {
  cat <<'USAGE'
Usage : scripts/check-doc-links.sh [--help|-h]

Inventaire consultatif des liens Markdown relatifs des fichiers suivis sous
docs/ et .opencode/commands/ (liens en ligne, images et définitions de
référence). Pour chaque cible introuvable, affiche :
  <fichier>:<ligne> : cible introuvable : <lien>

Sont écartés : les liens externes (http, https, mailto, …), les ancres seules
(#…) et les extraits entre fences ``` (exemples, pas des liens à valider).
Le décompte affiché est calculé ; aucun résultat n'est figé dans le script.
Lien mort ou non, la commande se termine avec le code 0 : la décision de
solder le passif historique reste humaine.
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

RACINE=$(git rev-parse --show-toplevel 2>/dev/null) || {
  printf 'ERREUR : dépôt introuvable (git rev-parse --show-toplevel a échoué).\n' >&2
  exit 1
}
cd -- "$RACINE" || {
  printf 'ERREUR : impossible d'"'"'entrer dans %s.\n' "$RACINE" >&2
  exit 1
}

EXAMINES=0
MORTS=0

# Extraction en une passe par fichier : chaque occurrence conserve son numéro
# de ligne. Chaque enregistrement awk est « numero<TAB>cible » (le fichier est
# déjà connu de la boucle) ; un chemin Markdown ne contient pas de tabulation.
# La lecture intégrale du flux awk évite tout SIGPIPE dû à un `head`/`grep -q`
# prématuré sous pipefail.
while IFS= read -r -d '' fichier; do
  case "$fichier" in
    *.md) ;;
    *) continue ;;
  esac

  while IFS=$'\t' read -r ligne cible; do
    [[ -z "$ligne" || -z "$cible" ]] && continue

    case "$cible" in
      '#'*) continue ;;
      http://*|https://*|mailto:*|ftp://*|data:*|tel:*) continue ;;
    esac

    EXAMINES=$((EXAMINES + 1))

    # Fragment et requête ne font pas partie du chemin à résoudre.
    chemin=${cible%%#*}
    chemin=${chemin%%\?*}
    chemin=${chemin//%20/ }
    [[ -z "$chemin" ]] && continue

    case "$chemin" in
      /*) resolu="${RACINE}${chemin}" ;;
      *) resolu="$(dirname -- "$fichier")/${chemin}" ;;
    esac

    if [[ ! -e "$resolu" ]]; then
      MORTS=$((MORTS + 1))
      printf '%s:%s : cible introuvable : %s\n' "$fichier" "$ligne" "$cible"
    fi
  done < <(
    awk '
      /^[[:space:]]*```/ { fence = !fence; next }
      fence { next }
      {
        reste = $0
        while (match(reste, /!?\[[^]]*\]\([^)]*\)/)) {
          jeton = substr(reste, RSTART, RLENGTH)
          reste = substr(reste, RSTART + RLENGTH)
          p = index(jeton, "](")
          cible = substr(jeton, p + 2, length(jeton) - p - 2)
          if (cible ~ /^<[^>]*>$/) cible = substr(cible, 2, length(cible) - 2)
          sub(/[[:space:]]+"[^"]*"$/, "", cible)
          sub(/[[:space:]]+\([^)]*\)$/, "", cible)
          gsub(/^[[:space:]]+|[[:space:]]+$/, "", cible)
          if (cible != "") printf "%d\t%s\n", NR, cible
        }
        # Définitions de référence : [id]: ../chemin.md
        if (match($0, /^[[:space:]]*\[[^]]+\]:[[:space:]]+[^[:space:]]+/)) {
          jeton = substr($0, RSTART, RLENGTH)
          p = index(jeton, "]:")
          cible = substr(jeton, p + 2)
          gsub(/^[[:space:]]+|[[:space:]]+$/, "", cible)
          if (cible != "") printf "%d\t%s\n", NR, cible
        }
      }
    ' "$fichier"
  )
done < <(git ls-files -z -- docs .opencode/commands)

printf 'Inventaire : %s lien(s) relatif(s) examiné(s), %s cible(s) introuvable(s).\n' \
  "$EXAMINES" "$MORTS"
printf 'Avis : contrôle non bloquant ; tout passif historique est signalé, pas corrigé ici.\n'
exit 0
