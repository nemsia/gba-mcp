#!/usr/bin/env bash
# Orchestration locale du verdict de reference : rejouer la suite puis controler
# les journaux avant/apres. Aucun garde-fou existant n'est modifie ou reimplemente.
set -uo pipefail

usage() {
  printf 'Usage : %s --run <journal> [--force]\n' "$0"
  printf '        %s --check <journal-avant> <journal-apres>\n' "$0"
  printf '        %s --help\n\n' "$0"
  printf 'Modes :\n'
  printf '  --run <journal>            Rejoue la suite de reference avec GBA_REF_ROMS=1\n'
  printf '                             (cargo test --release --test ref_mgba_suite,\n'
  printf '                             filtre de test, -- --ignored --nocapture).\n'
  printf '                             Capture la sortie integrale via tee, propage le code\n'
  printf '                             de sortie, exige un journal non vide contenant\n'
  printf '                             "test result: ok.", puis affiche son empreinte SHA-256.\n'
  printf '  --force                    Autorise l ecrasement du journal en mode --run\n'
  printf '                             uniquement (refuse en mode --check).\n'
  printf '  --check <avant> <apres>    Exige les deux journaux lisibles, appelle\n'
  printf '                             tests/tools/update_ledger.py --check puis\n'
  printf '                             scripts/release_check.sh avec eux ; propage les codes.\n'
  printf '  --help                     Affiche cette aide.\n\n'
  printf 'Le script est read-only vis-a-vis du depot : git status --porcelain est compare\n'
  printf 'avant et apres l operation ; tout changement fait echouer le script. Le journal\n'
  printf 'ecrit doit etre hors arbre suivi (ou ignore par git). Aucun diagnostic n est\n'
  printf 'masque et aucune release n est declaree prête pour la porte humaine.\n'
}

erreur_usage() {
  printf 'verdict_run : %s\n\n' "$1" >&2
  usage >&2
  exit 2
}

MODE=""
JOURNAL=""
AVANT=""
APRES=""
FORCE=0

while (( $# > 0 )); do
  case "$1" in
    --run)
      [[ -z "$MODE" ]] || erreur_usage "un seul mode peut etre demande"
      MODE="run"
      shift
      (( $# > 0 )) || erreur_usage "--run exige <journal>"
      JOURNAL="$1"
      shift
      ;;
    --check)
      [[ -z "$MODE" ]] || erreur_usage "un seul mode peut etre demande"
      MODE="check"
      shift
      (( $# >= 2 )) || erreur_usage "--check exige <journal-avant> <journal-apres>"
      AVANT="$1"
      APRES="$2"
      shift 2
      ;;
    --force)
      FORCE=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      erreur_usage "argument inconnu : $1"
      ;;
  esac
done

[[ -n "$MODE" ]] || erreur_usage "mode absent (--run, --check ou --help)"
[[ "$MODE" == "run" || "$FORCE" == 0 ]] || erreur_usage "--force n est valable qu avec --run"

# Les chemins relatifs sont resolus avant le cd vers la racine du depot.
absolutiser() {
  if [[ "$1" == /* ]]; then
    printf '%s\n' "$1"
  else
    printf '%s\n' "$PWD/$1"
  fi
}

if ! RACINE=$(git rev-parse --show-toplevel 2>/dev/null); then
  printf 'verdict_run : racine git introuvable depuis %s\n' "$PWD" >&2
  exit 2
fi

if [[ "$MODE" == "run" ]]; then
  JOURNAL=$(absolutiser "$JOURNAL")
else
  AVANT=$(absolutiser "$AVANT")
  APRES=$(absolutiser "$APRES")
fi

cd "$RACINE" || {
  printf 'verdict_run : impossible d entrer dans %s\n' "$RACINE" >&2
  exit 2
}

if ! ETAT_AVANT=$(git -C "$RACINE" status --porcelain); then
  printf 'verdict_run : git status --porcelain indisponible\n' >&2
  exit 2
fi

verifier_arbre() {
  local etat_apres
  if ! etat_apres=$(git -C "$RACINE" status --porcelain); then
    printf 'exécution read-only : FAIL (git status --porcelain indisponible)\n' >&2
    return 1
  fi
  if [[ "$etat_apres" != "$ETAT_AVANT" ]]; then
    printf 'exécution read-only : FAIL (arbre git modifié par l operation)\n' >&2
    return 1
  fi
  printf 'exécution read-only : OK\n'
  return 0
}

executer_run() {
  local code=0 structure=0 empreinte

  if [[ -e "$JOURNAL" ]]; then
    if [[ "$FORCE" == 0 ]]; then
      printf 'verdict_run : journal existant, refuse d ecraser : %s (utiliser --force)\n' \
        "$JOURNAL" >&2
      return 2
    fi
    printf 'verdict_run : --force : ecrasement du journal %s\n' "$JOURNAL" >&2
  fi

  # Le journal ne doit pas apparaitre dans l'arbre suivi ; un chemin ignore est tolere.
  case "$JOURNAL" in
    "$RACINE"|"$RACINE"/*)
      if ! git -C "$RACINE" check-ignore -q -- "$JOURNAL" 2>/dev/null; then
        printf 'verdict_run : journal dans l arbre suivi, hors arbre requis : %s\n' \
          "$JOURNAL" >&2
        return 2
      fi
      ;;
  esac

  printf 'Verdict de reference : journal %s\n' "$JOURNAL"
  GBA_REF_ROMS=1 cargo test --release --test ref_mgba_suite \
    ref_mgba_suite_demarre_et_avance_sans_panic -- --ignored --nocapture \
    2>&1 | tee -- "$JOURNAL"
  code=$? # pipefail : echec de cargo ou de tee propage.

  if [[ ! -s "$JOURNAL" ]]; then
    printf 'verdict_run : journal vide : %s\n' "$JOURNAL" >&2
    structure=1
  elif ! grep -Fq -- 'test result: ok.' "$JOURNAL"; then
    printf 'verdict_run : trace de succes absente du journal : %s\n' "$JOURNAL" >&2
    structure=1
  fi

  if [[ -s "$JOURNAL" ]]; then
    if ! empreinte=$(sha256sum -- "$JOURNAL" 2>/dev/null); then
      printf 'verdict_run : empreinte SHA-256 indisponible : %s\n' "$JOURNAL" >&2
      structure=1
    else
      printf 'Empreinte SHA-256 du journal : %s\n' "${empreinte%% *}"
    fi
  fi

  if (( code == 0 && structure != 0 )); then
    code=1
  fi
  if ! verifier_arbre && (( code == 0 )); then
    code=1
  fi
  return "$code"
}

verifier_journal() {
  if [[ ! -f "$1" || ! -r "$1" ]]; then
    printf 'verdict_run : journal absent ou illisible : %s\n' "$1" >&2
    return 1
  fi
  return 0
}

executer_check() {
  local code=0 code_cmd

  if ! verifier_journal "$AVANT" || ! verifier_journal "$APRES"; then
    return 2
  fi

  printf 'Controle : update_ledger.py --check (journaux avant et apres)\n'
  python3 tests/tools/update_ledger.py --check \
    --verdict "$APRES" --verdict-avant "$AVANT" --readme tests/README.md
  code_cmd=$?
  if (( code_cmd != 0 )); then
    printf 'update_ledger.py --check : FAIL (code %s)\n' "$code_cmd" >&2
    (( code == 0 )) && code=$code_cmd
  else
    printf 'update_ledger.py --check : OK\n'
  fi

  printf 'Controle : release_check.sh (journaux avant et apres)\n'
  ./scripts/release_check.sh --verdict "$APRES" --verdict-avant "$AVANT"
  code_cmd=$?
  if (( code_cmd != 0 )); then
    printf 'release_check.sh : FAIL (code %s)\n' "$code_cmd" >&2
    (( code == 0 )) && code=$code_cmd
  else
    printf 'release_check.sh : OK\n'
  fi

  if ! verifier_arbre && (( code == 0 )); then
    code=1
  fi
  return "$code"
}

if [[ "$MODE" == "run" ]]; then
  executer_run
else
  executer_check
fi
exit $?
