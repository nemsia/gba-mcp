#!/usr/bin/env bash
# Gate de release — contrôles de l'état du dépôt à la livraison.
# Read-only : aucune modification, aucun push, aucun tag, aucune fusion.
set -uo pipefail

VERDICT_FILE=""
VERDICT_AVANT=""
LEDGER_FILE="tests/README.md"
EXPLAIN_NOMINAL=0
while (( $# > 0 )); do
  case "$1" in
    --explain-nominal) EXPLAIN_NOMINAL=1; shift ;;
    --verdict) VERDICT_FILE="${2:-}"; shift 2 ;;
    --verdict=*) VERDICT_FILE="${1#*=}"; shift ;;
    --verdict-avant) VERDICT_AVANT="${2:-}"; shift 2 ;;
    --verdict-avant=*) VERDICT_AVANT="${1#*=}"; shift ;;
    --ledger) LEDGER_FILE="${2:-}"; shift 2 ;;
    --ledger=*) LEDGER_FILE="${1#*=}"; shift ;;
    -h|--help)
      printf 'Usage : %s [--verdict <fichier> --verdict-avant <fichier> [--ledger <artefact>]]\n' "$0"
      printf 'Les deux journaux de verdict (avant, après) sont exigés dès que --verdict est fourni.\n'
      printf 'L artefact est contrôlé par tests/tools/update_ledger.py --check (défaut : tests/README.md).\n'
      exit 0
      ;;
    *)
      printf 'Argument inconnu : %s\n' "$1" >&2
      exit 2
      ;;
  esac
done

BRANCH="${GITHUB_HEAD_REF:-$(git rev-parse --abbrev-ref HEAD)}"
AVANT=$(git status --porcelain)

chk_arbre_propre() {
  if [[ -z "$AVANT" ]]; then
    return 0
  fi
  printf 'arbre non propre : %s' "$(printf '%s\n' "$AVANT" | head -1)"
  return 1
}

chk_branche_main() {
  if [[ "$BRANCH" == "main" ]]; then
    return 0
  fi
  printf "branche '%s' (attendu : main)" "$BRANCH"
  return 1
}

chk_gate() {
  local journal code
  journal=$(mktemp)
  if ./scripts/gate.sh >"$journal" 2>&1; then
    rm -f "$journal"
    return 0
  else
    code=$?
    printf 'gate.sh code %s : %s' "$code" "$(tail -1 "$journal")"
    rm -f "$journal"
    return 1
  fi
}

chk_sondes_wip() {
  local restes
  restes=$(grep -R -n '^#\[ignore = "WIP"\]' tests/ --include='*.rs' || true)
  if [[ -z "$restes" ]]; then
    return 0
  fi
  printf 'lignes résiduelles : %s (première : %s)' \
    "$(printf '%s\n' "$restes" | wc -l)" \
    "$(printf '%s\n' "$restes" | head -1)"
  return 1
}

chk_liens_adr() {
  local fichier lien cible mauvais=""
  while IFS= read -r fichier; do
    while IFS= read -r lien; do
      cible="${lien#](}"; cible="${cible%)}"
      [[ "$cible" == *adr/* && "$cible" == *.md ]] || continue
      cible="${cible%%#*}"
      if [[ ! -f "$(dirname "$fichier")/$cible" ]]; then
        mauvais="$mauvais $fichier:$cible"
      fi
    done < <(grep -oE '\]\([^)]+\)' "$fichier" || true)
  done < <(find docs -name '*.md' -print; printf '%s\n' README.md)
  if [[ -z "$mauvais" ]]; then
    return 0
  fi
  printf 'liens ADR introuvables :%s' "$mauvais"
  return 1
}

chk_verdict() {
  if [[ -z "$VERDICT_FILE" ]]; then
    printf 'aucun fichier de verdict fourni (--verdict <fichier>)'
    return 2
  fi
  local sortie code diagnostic
  sortie=$(python3 tests/tools/update_ledger.py --check \
    --verdict "$VERDICT_FILE" --verdict-avant "$VERDICT_AVANT" \
    --readme "$LEDGER_FILE" 2>&1)
  code=$?
  if (( code == 0 )); then
    return 0
  fi
  diagnostic=$(printf '%s\n' "$sortie" | grep -m1 -E ':[0-9]+ : ' || true)
  if [[ -z "$diagnostic" ]]; then
    printf '%s:0 : contrôle de provenance indisponible (code %s)' \
      "${LEDGER_FILE##*/}" "$code"
  else
    printf '%s' "$diagnostic"
  fi
  return 1
}

chk_tag_collision() {
  local tags
  tags=$(git tag --points-at HEAD || true)
  if [[ -z "$tags" ]]; then
    return 0
  fi
  printf 'tag(s) déjà posé(s) sur HEAD : %s' "$(printf '%s\n' "$tags" | tr '\n' ' ')"
  return 1
}

chk_version() {
  local pkg ws racine
  pkg=$(awk '/^\[package\]/{p=1;next} p&&/^version[[:space:]]*=/{gsub(/[" ]/,"",$3); print $3; exit}' Cargo.toml)
  ws=$(awk '/^\[workspace.package\]/{p=1;next} p&&/^version[[:space:]]*=/{gsub(/[" ]/,"",$3); print $3; exit}' Cargo.toml)
  if [[ -z "$pkg" || "$pkg" != "$ws" ]]; then
    printf 'versions racine divergentes : package=%s workspace=%s' "$pkg" "$ws"
    return 1
  fi
  for racine in crates/*/Cargo.toml; do
    if ! grep -q '^version.workspace = true' "$racine"; then
      printf '%s : version locale au lieu de version.workspace' "$racine"
      return 1
    fi
  done
  return 0
}

# Affichage pur, ajouté APRÈS le décompte : il ne participe à aucun contrôle,
# ne change aucun nom, aucun code de retour ni le décompte calculé, et ne force
# jamais la sortie à 0. Les sondes sont lues telles qu'elles sont réellement
# présentes dans tests/ ; ce bloc n'est donc pas une liste d'exceptions.
expliquer_nominal() {
  local sondes
  sondes=$(find tests -name '*.rs' -print0 | sort -z | xargs -0 awk '
    FNR == 1 { attente = 0 }
    /^#\[ignore = "WIP"\]/ { attente = FNR; next }
    attente && /^fn [A-Za-z_][A-Za-z0-9_]*\(/ {
      nom = $2
      sub(/\(.*/, "", nom)
      printf "%s:%d : %s\n", FILENAME, attente, nom
      attente = 0
    }
  ')
  printf '\n%s\n' '--- Explication nominale (read-only, aucun contrôle modifié) ---'
  printf '%s\n' "Le rouge éventuel de « aucune sonde WIP résiduelle » est l'état nominal arbitré, décrit dans docs/workflow/quality-gates.md §4.1."
  printf '%s\n' 'Sondes #[ignore = "WIP"] réellement présentes :'
  if [[ -n "$sondes" ]]; then
    while IFS= read -r sonde; do
      printf '  - %s\n' "$sonde"
    done <<< "$sondes"
  fi
  printf '%s\n' "Aucune exception acceptée, aucun assouplissement, aucun retrait d'attribut : la release n'est pas déclarée prête."
  printf '%s\n' "Ce bloc n'autorise ni la fusion ni un code de sortie forcé à 0 ; la levée de l'état nominal reste une décision humaine."
  printf '%s\n' '--- Fin de l explication nominale (read-only) ---'
}

NOMS=(
  "arbre git propre"
  "branche main"
  "gate.sh"
  "aucune sonde WIP résiduelle"
  "liens ADR résolus"
  "verdict 14 suites consigné"
  "absence de collision de tag"
  "cohérence des versions"
)
FONCTIONS=(
  chk_arbre_propre
  chk_branche_main
  chk_gate
  chk_sondes_wip
  chk_liens_adr
  chk_verdict
  chk_tag_collision
  chk_version
)

OK=0
FAIL=0
NA=0

for indice in "${!NOMS[@]}"; do
  sortie=$(${FONCTIONS[$indice]})
  code=$?
  case "$code" in
    0)
      printf '%s : OK\n' "${NOMS[$indice]}"
      OK=$((OK + 1))
      ;;
    2)
      printf '%s : N/A (%s)\n' "${NOMS[$indice]}" "$sortie"
      NA=$((NA + 1))
      ;;
    *)
      printf '%s : FAIL (%s)\n' "${NOMS[$indice]}" "$sortie"
      FAIL=$((FAIL + 1))
      ;;
  esac
done

APRES=$(git status --porcelain)
if [[ "$APRES" != "$AVANT" ]]; then
  printf 'exécution read-only : FAIL (arbre modifié par le script)'
  FAIL=$((FAIL + 1))
fi

printf 'Décompte calculé : %s OK, %s FAIL, %s N/A\n' "$OK" "$FAIL" "$NA"
if (( EXPLAIN_NOMINAL == 1 )); then
  expliquer_nominal
fi
if (( FAIL > 0 )); then
  exit 1
fi
printf 'Release prête pour la porte humaine.\n'
