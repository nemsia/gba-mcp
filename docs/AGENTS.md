# Règles globales du projet GBA-MCP (Rust)

Ce document constitue le socle commun chargé par l'ensemble des agents intervenant sur le dépôt.

## Principes directeurs

- **Source de vérité matérielle :** Spécification technique **GBATEK** (`ARM7TDMI`, horloge maître 16,78 MHz, résolution native 240×160).
- **Contrat d'abord :** Les contrats matériels (traits, types publics, constantes GBATEK) sont définis dans `crates/gba-core/`. Les dépendances concrètes entre crates sont autorisées par la matrice du `Cargo.toml` (par exemple `gba-mcp` vers `gba-cpu`/`gba-mem`, `gba-app` vers `gba-apu`/`gba-ppu`/`gba-mcp`) ; aucune dépendance circulaire n'est tolérée.
- **Sérialisation universelle :** Toute structure représentant l'état matériel d'un composant DOIT dériver `serde::Serialize` et `serde::Deserialize` afin de garantir le fonctionnement du mode Time-Travel.
- **Zéro panique en production :** Interdiction formelle d'utiliser `.unwrap()`, `.expect()` ou `panic!()` dans le code des bibliothèques (`crates/*`). Utilise des types explicites ou des opérations arithmétiques saturantes/masquantes (`wrapping_add`, etc.) conformes au comportement matériel.
- **Déterminisme strict :** Aucun accès à l'horloge système (`std::time::Instant`) ni génération aléatoire dans les crates d'émulation (`gba-cpu`, `gba-mem`, `gba-ppu`, `gba-apu`). Tout est cadencé par les cycles du `Scheduler`.

## Équipe et cloisonnement

Chaque agent agit uniquement dans son périmètre assigné (voir [`agents/README.md`](./agents/README.md)) :

- `@architect` : `Cargo.toml`, `docs/`, `.opencode/`, `crates/gba-core/`, **outillage du dépôt** (`scripts/`, `.github/`, `clippy.toml`, `rust-toolchain.toml`, `README.md`, `.gitignore`, `AGENTS.md`, `Cargo.lock`)
- `@dev-core` : `crates/gba-cpu/`, `crates/gba-mem/`, `crates/gba-cli/`
- `@dev-media` : `crates/gba-ppu/`, `crates/gba-apu/`, `crates/gba-app/`
- `@dev-mcp` : `crates/gba-mcp/`
- `@qa-reviewer` : `tests/`, `benches/`, `src/` (crate racine, ADR-002), `roms/checksums.txt`, revues de Pull Requests

**Règle de repli :** `@architect` est responsable **par défaut** de tout fichier
du dépôt qui ne tomberait dans aucun périmètre déclaré ci-dessus — il est le point
d'escalade unique, ce qui évite tout fichier « orphelin ». Seule exception
déclarée : `roms/checksums.txt` → `@qa-reviewer` (ADR-003).

Sa configuration porte, en **dernière règle d'édition**, une règle `edit * → allow` : c'est
la matérialisation de ce repli, et elle fait de `@architect` le **seul** rôle
capable d'intervenir hors de son propre périmètre. C'est voulu (point
d'escalade) ; les quatre autres rôles, eux, restent bloqués hors périmètre par
leur propre configuration.

**Matérialisation :** les `permissions` des agents OpenCode
(`.opencode/agents/`) refusent l'édition hors périmètre pour les quatre rôles
`@dev-*` et `@qa-reviewer` ; `@architect` garde sa règle de repli
`edit * → allow` et sa borne `external_directory * → ask`. Chaque fiche porte
aussi un champ `perimeter:` (liste de fichiers/dossiers, jamais de motif
global), source utilisée par `scripts/check-perimeter.sh` en CI sur
`feat/*`/`fix/*`, **en plus** des deux règles historiques (pas de
`crates/gba-core/`, pas d'ajout de `#[ignore]`). Les permissions restent un
garde-fou de **courtoisie** local — une commande shell les contourne — mais la
CI applique désormais mécaniquement le périmètre déclaré. Pour approfondir :
[`workflow/quality-gates.md`](./workflow/quality-gates.md).

## Protocole d'escalade (Règle des 3 tentatives)

Si une erreur de compilation, un avertissement Clippy ou un échec de test persiste après **3 itérations** :

1. Arrête immédiatement de modifier le code.
2. Documente le symptôme exact, l'hypothèse d'origine et le blocage rencontré dans un commentaire sur la tâche ou la Pull Request.
3. Escalade vers `@architect` (si le blocage vient d'un contrat dans `gba-core`) ou vers le Chef de Projet.

## Implémentation (étapes 3-4 du pipeline)

L'étape 3 est portée par un **sous-agent `@dev-*`** (`dev-core`, `dev-media`,
`dev-mcp`) lancé par l'orchestrateur `/ticket` depuis son propre worktree, avec
un **brief prescriptif** (crate, branche, tests ciblés du backlog, preuves
exigées, hors-objectif). Ce brief est le mécanisme de contrôle de référence :
c'est lui qui borne le travail (retour d'expérience ADR-005 §Rejet — la
boucle `/goal` a été rejetée : +133 % de coût et aucune réduction de prompts
pour un livrable meilleur sans elle).

> **Un sous-agent propre par ticket (retour S2-17) :** ne relance jamais un
> correctif dans un sous-agent qui a déjà travaillé sur un autre ticket ou qui
> a committé un contournement interdit. Sur S2-17, le réarmement sur la session
> existante a réintroduit `calibre_ldm_interne` (`8b5d56a`). Un correctif après
> audit = **nouveau sous-agent dans le même worktree / même branche**, brief
> neuf qui répète l'interdiction.

### Mode par vagues (ADR-006)

Plusieurs tickets indépendants peuvent être regroupés dans une vague sur une
branche `integ/<vague>` : une seule PR de contrats TDD et une seule PR
d'intégration vers `main`, fusionnée en *merge-commit* par l'humain. Les
fusions des tickets dans `integ/<vague>` sont faites par l'orchestrateur avec
un commit de fusion, chacune précédée du re-run de `gate.sh`, du contrôle de
périmètre et du verdict 14 suites — le verdict reste mesuré par ticket.
`scripts/check-perimeter.sh` et `scripts/check-branch-integrity.sh` acceptent
`integ/*` et prennent leur base dans `GBA_DIFF_BASE` (défaut `origin/main`) ;
sur une branche de ticket, l'orchestrateur positionne cette variable à
`integ/<vague>`. Les tickets de périmètres disjoints peuvent avancer en
parallèle, avec un seul agent écrivain par fichier/crate et au plus un ticket
de cycles `gba-cpu`/`gba-mem` par vague sauf décision explicite du Chef de
Projet (ADR-006 amendée). Le sous-agent propre par ticket, le brief
prescriptif et les portes humaines restent inchangés.

### Critère de livraison

`./scripts/gate.sh` = 0 (fmt, clippy `-D warnings`, check
`--no-default-features`, tests, **contrôle d'intégrité des branches**), exécuté
**de nouveau par l'orchestrateur** à l'étape 4 — le rapport du sous-agent ne
remplace jamais ce re-run. `gate.sh` et la CI restent les **seuls juges**. La
gate de release `scripts/release_check.sh` consolide ces preuves avant la porte
humaine (`workflow/quality-gates.md` §4). Ce gate exige les deux journaux de
verdict dès qu'un verdict est fourni et renvoie à la section LEDGER générée dans
`tests/README.md`, sans recopier de valeurs dans la prose.

> **Angle mort (retour du pilote S2-17) :** `gate.sh` ne lance **pas** la suite
> de référence `ref_mgba_suite` (`GBA_REF_ROMS=1`), qui est la seule à mesurer
> les cycles matériels. Un gate vert peut coexister avec une **régression de
> verdict** : le pilote S2-17 l'a constatée. Ses valeurs figurent dans les
> journaux historiques et dans la section LEDGER générée dans `tests/README.md`,
> non dans cette prose. L'orchestrateur ajoute systématiquement le verdict 14
> suites à sa vérification indépendante (§3 étape 4 du workflow), et l'audit
> l'exige dans son rapport.

### Interdictions

- Ne modifier, supprimer ou reformuler **aucune assertion** dans `tests/` ; seul
  le retrait d'un `#[ignore]` des tests ciblés est autorisé.
- Aucun fichier hors du périmètre du rôle (voir « Équipe et cloisonnement »).
- `crates/gba-core/` intouchable (évolution par `@architect` sur `arch/*`).
- Zéro `.unwrap()` / `.expect()` / `panic!()` dans `crates/*`.
- **Aucun ajustement empirique** destiné à reconstituer un score (décision CP
  S2-17) : `scripts/check-branch-integrity.sh` bloque les définitions de
  calibration, les ancres connues et toute suppression d'`assert!`, sans
  remplacer l'audit humain.
- GBATEK reste la source de vérité matérielle.
- Pas de `push`, de PR ni de merge depuis l'étape 3 : l'orchestrateur ouvre la
  PR à l'étape 5, la fusion reste humaine.

### Escalade (3 échecs identiques)

Si le **même** échec de `gate.sh` persiste **3 fois de suite** :

1. Arrête le dispatch (pas de 4ᵉ contournement).
2. Documente le symptôme exact, l'hypothèse d'origine et le blocage.
3. Escalade vers `@architect` (contrat `gba-core`) ou vers le Chef de Projet.

### Portes humaines

Une étape à merge humain ne franchit **jamais** par un sous-agent :

- étape 2 (validation et fusion des tests TDD sur `main`) ;
- étape 5 (fusion de la PR en *merge-commit*).

Le sous-agent s'arrête **avant** la porte ; la reprise est humaine.
`gate.sh` vert ne vaut pas autorisation de merge.
