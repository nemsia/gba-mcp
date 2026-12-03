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

Tout agent doit exécuter ce script et obtenir un code de sortie `0` avant de soumettre une Pull Request. **`scripts/gate.sh` est la source unique** : ce document ne recopie pas ses commandes ni ses libellés, afin d'éviter toute dérive. Il enchaîne, dans l'ordre défini par le script, le formatage, Clippy, la compilation sans fonctionnalités par défaut, les tests du workspace et le contrôle d'intégrité des branches `feat/*` / `fix/*`.

Ce document ne fige aucun libellé numéroté : la dénomination des contrôles et leur décompte appartiennent au script. Toute modification des commandes ou de leur ordre se fait dans `scripts/gate.sh`, puis se propage ici par référence.

> **Note — étapes 3-4 :** `gate.sh` et la CI restent la
> **seule vérité**. Le rapport du sous-agent `@dev-*` n'est qu'un **pilote** :
> il ne remplace aucun garde-fou et ne vaut jamais validation d'une PR. En
> particulier, il ne remplace pas le re-run indépendant de `gate.sh` par
> l'orchestrateur.
>
> **`gate.sh` ne couvre pas la suite de référence** (`ref_mgba_suite`,
> `GBA_REF_ROMS=1`) : c'est elle qui mesure les cycles matériels. Le pilote
> S2-17 a montré qu'un gate vert peut coexister avec une régression de −44 au
> verdict 14 suites. L'orchestrateur lance donc aussi ce verdict à l'étape 4,
> et l'audit exige son tableau avant/après (voir `git-workflow.md` §3.4).

---

## 3. Contrôle d'intégrité des périmètres en CI

Pour empêcher qu'une branche `feat/*` ou `fix/*` ne modifie les contrats de `gba-core`
ou n'**affaiblisse** les tests de `@qa-reviewer`, le pipeline CI exécute
`scripts/check-perimeter.sh` :

```bash
#!/usr/bin/env bash
set -euo pipefail

BRANCH_NAME="${GITHUB_HEAD_REF:-$(git rev-parse --abbrev-ref HEAD)}"
CHANGED_FILES=$(git diff --name-only origin/main...HEAD)

# Hors feat/fix : aucun contrôle spécifique.
if [[ "$BRANCH_NAME" != feat/* && "$BRANCH_NAME" != fix/* ]]; then
  exit 0
fi

# 1. Les contrats de gba-core évoluent uniquement sur arch/*.
if echo "$CHANGED_FILES" | grep -qE "^crates/gba-core/"; then
  echo "ERREUR : une branche feat/ ou fix/ ne peut pas modifier crates/gba-core/."
  exit 1
fi

# 2. Ajouter un #[ignore] dans tests/ revient à masquer un échec : interdit.
#    Le RETRAIT d'un #[ignore] après livraison est autorisé (git-workflow §3.3).
#    (L'expression n'apparie que les lignes d'attribut, jamais un commentaire.)
if git diff origin/main...HEAD -- tests/ | grep -qE "^\+[[:space:]]*#\[ignore"; then
  echo "ERREUR : une branche feat/ ou fix/ ne peut pas ajouter #[ignore] dans tests/."
  exit 1
fi
```

> **Pourquoi ce contrôle asymétrique ?** Le pipeline en 5 étapes
> (`git-workflow.md` §3) demande à l'agent développeur de retirer les
> `#[ignore = "WIP"]` des tests ciblés sur sa propre branche `feat/*` : c'est
> ce qui prouve que l'implémentation les fait passer. Le garde-fou empêche
> l'inverse — cacher un test qui échoue. La revue finale de `@qa-reviewer`
> (checklist de `agents/qa-reviewer.md`) vérifie en dernier ressort que seuls
> les `#[ignore]` des tests livrés ont été retirés.

### 3.1 Intégrité des branches `feat/*` / `fix/*`

`scripts/gate.sh` joue aussi `scripts/check-branch-integrity.sh` (dernier
contrôle du script), et la CI l'exécute donc avec les autres garde-fous. Sur `feat/*` / `fix/*`, il
refuse :

- une **définition** de helper de calibration empirique dans `crates/*`
  (`fn calibre…`, `const CALIBRAGE…`, etc.) — retour du commit `8b5d56a` de
  S2-17, qui gardait un `gate.sh` vert ;
- une **ancre de score** connue (`528`, `5951`, `5907`) écrite en code
  (les commentaires de prohibition ne déclenchent pas le contrôle) ;
- l'ajout d'un `#[ignore]` ou la **suppression / reformulation d'une
  assertion** (`assert!`, `assert_eq!`, …) dans `tests/`.

> **Limite assumée :** la détection des ancres est une heuristique sur des
> valeurs connues, pas une preuve d'absence de calibration. Le garde-fou ne
> remplace ni l'audit `@qa-reviewer`, ni le tableau avant/après du verdict
> 14 suites, ni la porte humaine de fusion.
