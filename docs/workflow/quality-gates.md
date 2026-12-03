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

Pour empêcher qu'une branche `feat/*` ou `fix/*` ne modifie les contrats de `gba-core`, n'**affaiblisse** les tests de `@qa-reviewer` ou sorte du périmètre de son rôle, la CI exécute `scripts/check-perimeter.sh` — **source unique** (ce document ne recopie pas son code). Sur ces branches, le script applique :

- les deux contraintes historiques : pas de modification de `crates/gba-core/`, pas d'ajout de `#[ignore]` dans `tests/` ;
- la comparaison du diff `origin/main...HEAD` avec le champ `perimeter:` du frontmatter du rôle déduit du nom de branche (`cpu`/`mem`/`cli` → `@dev-core`, `ppu`/`apu`/`app` → `@dev-media`, `mcp` → `@dev-mcp`).

`tests/` est déclaré chez les rôles `@dev-*` uniquement pour le retrait autorisé des `#[ignore]` ; l'ajout d'attribut et la modification d'assertions restent bloqués par `scripts/check-branch-integrity.sh`, dont les contrôles ne sont pas dupliqués ici. Les branches `arch/*`, `docs/*` et `test/*` ne sont pas soumises au contrôle de périmètre déclaratif. Les permissions OpenCode restent un garde-fou de courtoisie local : c'est la CI qui applique mécaniquement la règle.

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
  assertion** (`assert!`, `assert_eq!`, …) dans `tests/` ;
- une **sonde de debug** ajoutée sur la branche (`zz_probe*`, `dbg!(`,
  `println!(` hors `gba-cli` et benches) — motifs détaillés dans le script,
  non dupliqués ici.

> **Limite assumée :** la détection des ancres est une heuristique sur des
> valeurs connues, pas une preuve d'absence de calibration. Le garde-fou ne
> remplace ni l'audit `@qa-reviewer`, ni le tableau avant/après du verdict
> 14 suites, ni la porte humaine de fusion.

---

## 4. Gate de release (`scripts/release_check.sh`)

Avant la porte humaine de fusion, `scripts/release_check.sh` consolide l'état
du dépôt :

```bash
./scripts/release_check.sh [--verdict <journal_apres> --verdict-avant <journal_avant> [--ledger <artefact>]]
```

Sans `--verdict`, le contrôle de verdict rend `N/A`. Dès que `--verdict` est
fourni, `--verdict-avant` est exigé : un journal unique ne prouve pas
l'authenticité du tableau. `--ledger` défaut : `tests/README.md`.

Le script est **read-only** : aucune modification, aucun push, aucun tag, aucune
fusion. Chaque contrôle est affiché par son **nom** avec `OK`, `FAIL` ou `N/A`
(raison), puis un **décompte calculé** — aucun compteur littéral. Il sort `0`
uniquement lorsqu'aucun contrôle n'est en `FAIL`.

Contrôles : arbre git propre · branche `main` · `scripts/gate.sh` à 0 (le
script est consommé, ses contrôles ne sont pas dupliqués) · absence de
`#[ignore = "WIP"]` résiduel · liens ADR résolus · **verdict 14 suites
consigné** · absence de collision de tag · cohérence des versions. Ce dernier
contrôle délègue à `python3 tests/tools/update_ledger.py --check` : la
dérivation du tableau, du `TOTAL`, du `PC final` et la comparaison à l'artefact
ont une source unique, sans tableau recopié ni compteur codé en dur ici. Tout
diagnostic suit `<fichier>:<ligne> : <raison>` et est propagé sous la forme
`verdict 14 suites consigné : FAIL (<fichier>:<ligne> : <raison>)`.

Le générateur insère un marqueur `<!-- VERDICT:SHA256 ... -->` calculé sur les
**octets bruts** des deux journaux, dans l'ordre avant puis après, avec
longueurs préfixées : mêmes journaux ⇒ sortie octet pour octet identique, un
seul octet modifié ⇒ marqueur différent. Le bloc des statuts de tests n'est
comparé que si `--tests-log` est fourni ; sans preuve, l'artefact porte
`UNKNOWN`. Le mode sans `--check` régénère la section délimitée de
`tests/README.md` en préservant la zone humaine.

---

## 5. Dérive doc ↔ code

`./scripts/check-doc-drift.sh` est la **source unique** de ce contrôle, joué par
la CI sur toutes les branches. Dans les documents normatifs (`docs/` hors
historique, `.opencode/commands/`), il interdit tout compteur recopié près de
`gate`, `check` ou `vérif` : les libellés et le décompte appartiennent à
`scripts/gate.sh`, jamais à la prose. Il vérifie aussi que le mode de fusion
reste **Pull request / merge-commit**, tel qu'énoncé dans
`git-workflow.md` §3 étape 5. Chaque erreur nomme le fichier et la ligne.

Les mesures datées de `docs/architecture/adr/` et `docs/roadmap/` sont exclues
du contrôle de compteurs : elles consignent des verdicts historiques, pas des
libellés de gate. Ce script ne duplique ni les commandes de `gate.sh`, ni les
contrôles de `check-branch-integrity.sh` et `check-perimeter.sh`.
