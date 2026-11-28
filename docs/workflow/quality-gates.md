# Garde-fous automatisés (Compilateur & CI)

## 1. Verrouillage des lints dans le `Cargo.toml` racine

Chaque crate du workspace hérite de ces règles via `[lints] workspace = true` afin de transformer les règles d'architecture en erreurs de compilation :

```toml
[workspace.lints.rust]
unsafe_code = "forbid"
missing_debug_implementations = "warn"
unreachable_pub = "warn"

[workspace.lints.clippy]
# Interdit les crashs brutaux dans le code des agents
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
todo = "deny"
unimplemented = "deny"
# Impose une gestion propre des conversions numériques (critique sur émulateur 8/16/32-bit)
cast_lossless = "warn"
cast_possible_truncation = "warn"
cast_sign_loss = "warn"
```

---

## 2. Script de validation pré-PR (`scripts/gate.sh`)

Tout agent doit exécuter ce script et obtenir un code de sortie `0` avant de soumettre une Pull Request :

```bash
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
```

---

## 3. Contrôle d'intégrité des périmètres en CI

Pour empêcher qu'une branche `feat/*` ou `fix/*` ne modifie les contrats de `gba-core` ou les tests de `@qa-reviewer`, le pipeline CI exécute le contrôle suivant :

```bash
#!/usr/bin/env bash
set -euo pipefail

BRANCH_NAME="${GITHUB_HEAD_REF:-$(git rev-parse --abbrev-ref HEAD)}"
CHANGED_FILES=$(git diff --name-only origin/main...HEAD)

if [[ "$BRANCH_NAME" == feat/* || "$BRANCH_NAME" == fix/* ]]; then
  if echo "$CHANGED_FILES" | grep -qE "^(crates/gba-core/|tests/)"; then
    echo "ERREUR : Une branche feat/ ou fix/ ne peut pas modifier crates/gba-core/ ou tests/."
    exit 1
  fi
fi
```
