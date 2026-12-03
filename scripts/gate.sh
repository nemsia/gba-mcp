#!/usr/bin/env bash
set -euo pipefail

echo "1/5 Vérification du formatage..."
cargo fmt --all -- --check

echo "2/5 Vérification statique stricte (Clippy)..."
cargo clippy --workspace --all-targets -- -D warnings

echo "3/5 Vérification de la compilation sans fonctionnalités par défaut..."
cargo check --workspace --no-default-features

echo "4/5 Exécution des tests unitaires et d'intégration..."
cargo test --workspace -- --nocapture

echo "5/5 Contrôle d'intégrité des branches feat/fix..."
./scripts/check-branch-integrity.sh

echo "SUCCÈS : Tous les garde-fous sont validés."
