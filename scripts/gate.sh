#!/usr/bin/env bash
set -euo pipefail

echo "1/4 Vérification du formatage..."
cargo fmt --all -- --check

echo "2/4 Vérification statique stricte (Clippy)..."
cargo clippy --workspace --all-targets -- -D warnings

echo "3/4 Vérification de la compilation sans fonctionnalités par défaut..."
cargo check --workspace --no-default-features

echo "4/4 Exécution des tests unitaires et d'intégration..."
cargo test --workspace -- --nocapture

echo "SUCCÈS : Tous les garde-fous sont validés."
