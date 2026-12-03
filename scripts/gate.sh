#!/usr/bin/env bash
# Garde-fous de code — source unique des commandes et de leur ordre.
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

check "Formatage" cargo fmt --all -- --check
check "Analyse statique Clippy" cargo clippy --workspace --all-targets -- -D warnings
check "Compilation sans fonctionnalités par défaut" cargo check --workspace --no-default-features
check "Tests du workspace" cargo test --workspace -- --nocapture
check "Intégrité des branches" ./scripts/check-branch-integrity.sh

printf 'Décompte calculé : %s OK, %s FAIL\n' "$OK" "$FAIL"
if (( FAIL > 0 )); then
  exit 1
fi
printf 'SUCCÈS : Tous les garde-fous sont validés.\n'
