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

Tout agent doit exécuter ce script et obtenir un code de sortie `0` avant de soumettre une Pull Request. **`scripts/gate.sh` est la source unique** : ce document ne recopie pas ses commandes ni ses libellés, afin d'éviter toute dérive. Il enchaîne, dans l'ordre défini par le script, le formatage, Clippy, la compilation sans fonctionnalités par défaut, les tests du workspace et le contrôle d'intégrité des branches `feat/*`, `fix/*` et `integ/*`.

Ce document ne fige aucun libellé numéroté : la dénomination des contrôles et leur décompte appartiennent au script. Toute modification des commandes ou de leur ordre se fait dans `scripts/gate.sh`, puis se propage ici par référence.

> **Note — étapes 3-4 :** `gate.sh` et la CI restent la
> **seule vérité**. Le rapport du sous-agent `@dev-*` n'est qu'un **pilote** :
> il ne remplace aucun garde-fou et ne vaut jamais validation d'une PR. En
> particulier, il ne remplace pas le re-run indépendant de `gate.sh` par
> l'orchestrateur.
>
> **`gate.sh` ne couvre pas la suite de référence** (`ref_mgba_suite`,
> `GBA_REF_ROMS=1`) : c'est elle qui mesure les cycles matériels. Le pilote
> S2-17 a montré qu'un gate vert peut coexister avec une régression au verdict
> 14 suites, dont les valeurs sont consignées dans les journaux historiques et
> dans la section LEDGER générée dans `tests/README.md`. L'orchestrateur lance
> donc aussi ce verdict à l'étape 4, et l'audit exige son tableau avant/après
> (voir `git-workflow.md` §3 étape 4).

---

## 3. Contrôle d'intégrité des périmètres en CI

Pour empêcher qu'une branche `feat/*`, `fix/*` ou `integ/*` ne modifie les contrats de `gba-core`, n'**affaiblisse** les tests de `@qa-reviewer` ou sorte du périmètre de son rôle, la CI exécute `scripts/check-perimeter.sh` — **source unique** (ce document ne recopie pas son code). Sur ces branches, le script applique :

- les deux contraintes historiques : pas de modification de `crates/gba-core/`, pas d'ajout de `#[ignore]` dans `tests/` ;
- sur `feat/*` et `fix/*`, la comparaison du diff `<base>...HEAD` avec le champ `perimeter:` du frontmatter du rôle déduit du nom de branche (`cpu`/`mem`/`cli` → `@dev-core`, `ppu`/`apu`/`app` → `@dev-media`, `mcp` → `@dev-mcp`, `qa` → `@qa-reviewer`) ;
- sur `integ/*`, les contrôles globaux uniquement : la déduction de rôle n'a pas de sens sur une branche de vague (ADR-006).

`tests/` est déclaré chez les rôles `@dev-*` uniquement pour le retrait autorisé des `#[ignore]` ; l'ajout d'attribut et la modification d'assertions restent bloqués par `scripts/check-branch-integrity.sh`, dont les contrôles ne sont pas dupliqués ici. Les branches `arch/*`, `docs/*` et `test/*` ne sont pas soumises au contrôle de périmètre déclaratif. Les permissions OpenCode restent un garde-fou de courtoisie local : c'est la CI qui applique mécaniquement la règle.

> **Pourquoi ce contrôle asymétrique ?** Le pipeline en 5 étapes
> (`git-workflow.md` §3) demande à l'agent développeur de retirer les
> `#[ignore = "WIP"]` des tests ciblés sur sa propre branche `feat/*` : c'est
> ce qui prouve que l'implémentation les fait passer. Le garde-fou empêche
> l'inverse — cacher un test qui échoue. La revue finale de `@qa-reviewer`
> (checklist de `../agents/qa-reviewer.md`) vérifie en dernier ressort que seuls
> les `#[ignore]` des tests livrés ont été retirés.

### 3.1 Intégrité des branches `feat/*` / `fix/*`

`scripts/gate.sh` joue aussi `scripts/check-branch-integrity.sh` (dernier
contrôle du script), et la CI l'exécute donc avec les autres garde-fous. Sur `feat/*`, `fix/*` et `integ/*`, il
refuse :

- une **définition** de helper de calibration empirique dans `crates/*`
  (`fn calibre…`, `const CALIBRAGE…`, etc.) — retour du commit `8b5d56a` de
  S2-17, qui gardait un `gate.sh` vert ;
- une **ancre de score** connue, dont la liste est détenue par
  `scripts/check-branch-integrity.sh`, écrite en code (les commentaires de
  prohibition ne déclenchent pas le contrôle) ;
- l'ajout d'un `#[ignore]` ou la **suppression / reformulation d'une
  assertion** (`assert!`, `assert_eq!`, …) dans `tests/` ;
- une **sonde de debug** ajoutée sur la branche (`zz_probe*`, `dbg!(`,
  `println!(` hors `gba-cli` et benches) — motifs détaillés dans le script,
  non dupliqués ici.

> **Limite assumée :** la détection des ancres est une heuristique sur des
> valeurs connues, pas une preuve d'absence de calibration. Le garde-fou ne
> remplace ni l'audit `@qa-reviewer`, ni le tableau avant/après du verdict
> 14 suites, ni la porte humaine de fusion.

### 3.2 Base de diff des vagues (`GBA_DIFF_BASE`)

`check-perimeter.sh` et `check-branch-integrity.sh` prennent leur base de
diff dans `GBA_DIFF_BASE`, dont la valeur par défaut est `origin/main`. Sur une
branche de ticket appartenant à une vague, l'orchestrateur positionne cette
variable à `integ/<vague>` : sans cela, le diff du ticket inclurait les tickets
déjà fusionnés dans la vague et déclencherait des faux positifs (ajout d'un
`#[ignore]`, ancre de score). Sur la PR finale `integ/<vague>` vers `main`, le
défaut reste correct puisque le diff couvre toute la vague.

Les branches de ticket ne font pas l'objet d'une PR : l'orchestrateur doit
donc exécuter lui-même `gate.sh` **et** `check-perimeter.sh` dans chaque
worktree avant la fusion dans `integ/<vague>`, et en laisser la trace. Sur la
PR finale, la CI rejoue les deux scripts avec la base par défaut. Les contrôles
d'intégrité, l'audit `@qa-reviewer` et le verdict mesuré par ticket restent
exigés (ADR-006).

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

### 4.1 Arbitrage humain du 2026-12-09 — état nominal de la gate de release W20

La décision humaine enregistrée le 2026-12-09 porte sur l'interprétation du
résultat de `scripts/release_check.sh` à l'issue de la vague W20 ; la vague W21
la confirme sans la modifier. Elle ne modifie ni le script, ni ses contrôles,
ni leur ordre, ni leur décompte : aucune liste d'exceptions, aucun
assouplissement et aucun retrait d'attribut n'est introduit. Aucun changement
n'est apporté au script lui-même.

L'option `--explain-nominal` rejoue les mêmes contrôles et affiche, après le
décompte calculé, un bloc read-only qui énumère les sondes présentes et rappelle
l'état nominal arbitré — rouge de la sonde WIP résiduelle, aucune exception
acceptée, aucun assouplissement, aucun retrait d'attribut, release non déclarée
prête — sans modifier l'arbitrage, ses conditions de sortie ni le comportement
par défaut.

**État nominal.** Le contrôle rouge porte sur la sonde WIP résiduelle du contrat
RED W20 de
`tests/w20_cause_sourcee.rs`, rejointe en W21 par les sondes du contrat RED W21
de `tests/w21_evenements_hle.rs` : six sondes au total, maintenues par
construction faute de cause sourcée, réparties entre les deux vagues. Tant que
la divergence HLE reste `unclassified` et qu'aucune cause sourcée n'est
constatée au sens de l'ADR-017, ces six sondes restent `#[ignore = "WIP"]` :
le rouge constate un état matériel documenté, ce n'est ni un défaut de script ni
un signal à masquer. La release **n'est pas déclarée prête** ; à l'issue de la
vague W21, elle n'est toujours pas déclarée prête. Il est interdit de présenter
cet état comme une validation, une exception acceptée ou une porte franchie ;
un contrôle vert, même répété, ne vaut pas autorisation de fusion. Aucun
compteur chiffré n'est recopié près d'un libellé de gate, de check ou de
vérification : le décompte calculé par le script reste la source unique.

Condition de sortie de cet état nominal : une cause matérielle sourcée qualifiée
au sens de l'ADR-017, le rapport d'investigation qui l'établit, le contrat RED
W20 armé sur cette cause, ainsi que le contrat RED W21 armé sur la même cause —
l'attribut WIP n'étant retiré qu'après preuve, jamais pour masquer le contrôle —
puis une porte humaine dédiée, distincte des deux portes de la vague. Tant que
ces éléments ne sont pas réunis, le NO-GO HLE est maintenu ; aucun correctif,
aucun calage et aucun gain n'est annoncé. La levée de l'état nominal est une
décision du Chef de Projet, pas un automatisme de script ni un effet de
documentation.

**Précédent documenté — normalisation symétrique du contrat WIP W21-06 (phase A).**
Dans `tests/w21_doc_consistency.rs`, alors que le contrat était encore WIP, le
helper `sans_espace_multiplication` a été appliqué au document lu **et** à
chaque marqueur attendu (fusion `44e0830`) : les deux typographies du rejeu
(`×2` et `× 2`) sont tolérées des deux côtés, sans modifier la propriété visée.
Les dix marqueurs exigés par le contrat restent exigés, aucune propriété n'a été
retirée et aucun contrat armé n'a été modifié. Ce précédent ne s'applique qu'à
une correction de lecture symétrique avant armement : il n'autorise ni la
reformulation d'une assertion sur un contrat armé, ni l'assouplissement d'un
contrat RED, ni le retrait d'un `#[ignore = "WIP"]` sans cause sourcée.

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
