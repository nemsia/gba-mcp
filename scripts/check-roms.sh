#!/usr/bin/env bash
# Pré-check ROM/BIOS avant tout verdict (piste 5).
#
# Read-only : aucun téléchargement, aucune écriture dans roms/, aucune lecture
# de ROM à l'exécution des tests (ADR-003, ADR-014/015). Contrôle exclusivement
# les deux binaires requis par le verdict de référence :
#   - roms/suite.gba     : somme SHA-256 déléguée à scripts/fetch-roms.sh
#                          (mode vérification, sans --yes ni --suite) — ce
#                          script est le seul lecteur de roms/checksums.txt ;
#   - roms/gba_bios.bin  : MD5 attendu fourni manuellement par l'utilisateur,
#                          non versionné dans roms/checksums.txt (ADR-003).
#
# Diagnostic de refus : `<fichier> : <raison>` sur stderr, code 1. Code 0
# uniquement si les deux fichiers sont présents et conformes. Aucun compteur
# ni résultat de verdict n'est lu, recopié ou modifié.
set -uo pipefail

SUITE="roms/suite.gba"
BIOS="roms/gba_bios.bin"
FETCH="scripts/fetch-roms.sh"
BIOS_MD5="a860e8c0b6d573d191e4ec7db1b1e4f6"

usage() {
  printf 'Usage : %s [--help]\n\n' "$0"
  printf 'Vérifie avant verdict que %s et %s sont présents et conformes.\n' \
    "$SUITE" "$BIOS"
  printf '  %s        somme SHA-256 vérifiée par %s (mode vérification)\n' \
    "$SUITE" "$FETCH"
  printf '  %s     MD5 attendu %s (fourniture manuelle, hors checksums.txt)\n' \
    "$BIOS" "$BIOS_MD5"
  printf '\nRead-only : aucun téléchargement, aucune écriture dans roms/.\n'
  printf 'Sortie : 0 si les deux fichiers sont conformes, 1 sinon\n'
  printf '         (diagnostic `<fichier> : <raison>` sur stderr), 2 si l appel est invalide.\n'
  printf '\nExécution depuis la racine du dépôt recommandée ; la racine git est\n'
  printf 'résolue automatiquement. Aucun verdict n est déclenché par ce script.\n'
}

while (( $# > 0 )); do
  case "$1" in
    -h|--help)
      usage
      exit 0
      ;;
    *)
      printf 'check-roms : argument inconnu : %s (voir --help)\n' "$1" >&2
      exit 2
      ;;
  esac
done

refuser() { # $1 = fichier, $2 = raison
  printf '%s : %s\n' "$1" "$2" >&2
}

if ! RACINE=$(git rev-parse --show-toplevel 2>/dev/null); then
  refuser "scripts/check-roms.sh" "racine git introuvable depuis $PWD"
  exit 2
fi
cd "$RACINE" || {
  refuser "scripts/check-roms.sh" "impossible d entrer dans $RACINE"
  exit 2
}

if ! ETAT_AVANT=$(git status --porcelain 2>/dev/null); then
  refuser "scripts/check-roms.sh" "git status --porcelain indisponible"
  exit 2
fi

verifier_suite() {
  local sortie code ligne nom verifie=0

  if [[ ! -f "$SUITE" ]]; then
    refuser "$SUITE" "fichier manquant (scripts/fetch-roms.sh --suite)"
    return 1
  fi
  if [[ ! -x "$FETCH" ]]; then
    refuser "$FETCH" "script de vérification absent ou non exécutable"
    return 1
  fi

  sortie=$("$FETCH" 2>&1)
  code=$?
  if (( code != 0 )); then
    printf '%s\n' "$sortie" >&2
    while IFS= read -r ligne; do
      [[ "$ligne" == ERREUR* ]] || continue
      read -r _ nom _ <<<"$ligne"
      [[ "$nom" == *.gba ]] || continue
      refuser "roms/$nom" "somme SHA-256 invalide (scripts/fetch-roms.sh)"
      [[ "$nom" == "suite.gba" ]] && verifie=1
    done <<<"$sortie"
    if (( verifie == 0 )); then
      refuser "$SUITE" "vérification refusée par scripts/fetch-roms.sh (code $code)"
    fi
    return 1
  fi

  if ! grep -Eq '^OK[[:space:]]+suite\.gba([[:space:]]|$)' <<<"$sortie"; then
    refuser "$SUITE" "somme SHA-256 non vérifiée (roms/checksums.txt)"
    return 1
  fi
  printf '%s : OK (SHA-256 vérifié par %s)\n' "$SUITE" "$FETCH"
  return 0
}

verifier_bios() {
  local somme code

  if [[ ! -f "$BIOS" ]]; then
    refuser "$BIOS" "fichier manquant (BIOS GBA 16 Ko, MD5 $BIOS_MD5 — placement manuel)"
    return 1
  fi
  if ! command -v md5sum >/dev/null 2>&1; then
    refuser "$BIOS" "md5sum indisponible (MD5 attendu : $BIOS_MD5)"
    return 1
  fi
  somme=$(md5sum -- "$BIOS" 2>/dev/null)
  code=$?
  if (( code != 0 )) || [[ -z "$somme" ]]; then
    refuser "$BIOS" "somme MD5 illisible"
    return 1
  fi
  somme=${somme%% *}
  if [[ "$somme" != "$BIOS_MD5" ]]; then
    refuser "$BIOS" "somme MD5 invalide (attendu $BIOS_MD5, obtenu $somme)"
    return 1
  fi
  printf '%s : OK (MD5 %s)\n' "$BIOS" "$BIOS_MD5"
  return 0
}

STATUT=0
verifier_suite || STATUT=1
verifier_bios || STATUT=1

if ! ETAT_APRES=$(git status --porcelain 2>/dev/null) || \
   [[ "$ETAT_APRES" != "$ETAT_AVANT" ]]; then
  refuser "scripts/check-roms.sh" "arbre git modifié par la vérification"
  STATUT=1
fi

if (( STATUT != 0 )); then
  printf 'check-roms : pré-check ROM/BIOS : REFUS\n' >&2
  exit 1
fi
printf 'check-roms : pré-check ROM/BIOS : OK\n'
exit 0
