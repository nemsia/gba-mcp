# Règles globales du projet GBA-MCP (Rust)

Ce document constitue le socle commun chargé par l'ensemble des agents intervenant sur le dépôt.

## Principes directeurs

- **Source de vérité matérielle :** Spécification technique **GBATEK** (`ARM7TDMI`, horloge maître 16,78 MHz, résolution native 240×160).
- **Contrat d'abord :** Tous les échanges entre crates passent exclusivement par les `traits` et types publics définis dans `crates/gba-core/`. Aucune dépendance circulaire n'est tolérée.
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

**Matérialisation :** ces périmètres sont appliqués par les `permissions` des
agents OpenCode (`.opencode/agents/`) : toute édition hors périmètre est refusée
par l'outil **pour les quatre rôles `@dev-*` et `@qa-reviewer`**. `@architect`
fait exception par sa règle de repli (ci-dessus), et une règle
`external_directory → ask` lui demande confirmation dès qu'il sort du dépôt.
**Ce que ça ne garantit pas :** permissions = garde-fou de
**courtoisie** — une commande shell (`sed -i`) les contourne, et
`scripts/check-perimeter.sh` en CI ne vérifie que **deux règles** (interdiction
de toucher `crates/gba-core/` et d'**ajouter** un `#[ignore]` sur
`feat/*`/`fix/*`). Le reste du cloisonnement repose sur la discipline des agents
et sur la revue humaine (`@qa-reviewer`). Pour approfondir :
[`workflow/quality-gates.md`](./workflow/quality-gates.md).

## Protocole d'escalade (Règle des 3 tentatives)

Si une erreur de compilation, un avertissement Clippy ou un échec de test persiste après **3 itérations** :

1. Arrête immédiatement de modifier le code.
2. Documente le symptôme exact, l'hypothèse d'origine et le blocage rencontré dans un commentaire sur la tâche ou la Pull Request.
3. Escalade vers `@architect` (si le blocage vient d'un contrat dans `gba-core`) ou vers le Chef de Projet.

## Boucle goal (étapes 3-4 du pipeline)

La commande native **`/goal`** (OpenCode **≥ 2.2.1**) fait tourner une session
jusqu'à ce qu'un reviewer juge l'objectif atteint. L'orchestrateur `/ticket`
l'arme via l'API : `POST /api/session/<ID>/command` avec
`{"name":"goal","text":"<objectif court>"}` — le nom est **`goal`**, sans slash.
`/goal` n'existe pas dans `opencode run` (mode non interactif) ; l'API est le
chemin scriptable.

### Cadre d'exécution

L'orchestrateur crée une session `@dev-*` **dans le worktree** de la branche
`feat/<crate>-<sujet>` (ou `fix/…`) et y arme le goal. La session ne change ni
de branche ni de worktree ; elle **commite** sur sa branche (Conventional
Commits) mais ne pousse pas, n'ouvre pas de PR et ne merge pas — c'est
l'orchestrateur qui s'en charge à l'étape 5.

> **Une session propre par ticket (retour S2-17) :** le goal est une propriété
> de **session** — reviewer à chaque tour, `blocked`, `resume` —, pas de
> sous-agent (ceux-ci font les tâches bornées : spec TDD, audit, exploration).
> Ne réutilise pas une session d'un autre ticket et ne réarme pas un goal
> correctif sur une session qui a déjà committé un contournement : sur S2-17,
> le réarmement A6 sur la session existante a réintroduit
> `calibre_ldm_interne` (`8b5d56a`). Une correction après audit = **session
> neuve dans le même worktree**, objectif neuf avec interdiction explicite.

### Critère done

`./scripts/gate.sh` = 0 (fmt, clippy `-D warnings`, check
`--no-default-features`, tests, **contrôle d'intégrité goal**). Le verdict du
reviewer ne suffit **jamais** :
il pilote la boucle, il ne valide pas la livraison.

> **Angle mort (retour du pilote S2-17) :** `gate.sh` ne lance **pas** la suite
> de référence `ref_mgba_suite` (`GBA_REF_ROMS=1`), qui est la seule à mesurer
> les cycles matériels. Un goal `done` sur un gate vert peut donc masquer une
> **régression de verdict** (S2-17 : Timing +34 mais count-up −78, total −44).
> L'orchestrateur ajoute systématiquement le verdict 14 suites à sa
> vérification indépendante (§3.4 du workflow), et l'audit l'exige dans son
> rapport. Le reviewer du goal ne juge que la boucle, jamais l'acceptation.

### Pilotage

Le reviewer du goal rend `done`, `continue` ou `blocked`. `done` ne vaut que si
les preuves (sorties de commandes, diffs) montrent `gate.sh` = 0 ; `blocked`
met le goal en pause et déclenche l'escalade. `gate.sh` et la CI restent les
**seuls juges** ; le reviewer n'est qu'un pilote.

### Interdictions

- Ne modifier, supprimer ou reformuler **aucune assertion** dans `tests/` ; seul
  le retrait d'un `#[ignore]` des tests ciblés est autorisé.
- Aucun fichier hors du périmètre du rôle (voir « Équipe et cloisonnement »).
- `crates/gba-core/` intouchable (évolution par `@architect` sur `arch/*`).
- Zéro `.unwrap()` / `.expect()` / `panic!()` dans `crates/*`.
- **Aucun ajustement empirique** destiné à reconstituer un score (décision CP
  S2-17) : `scripts/check-goal-integrity.sh` bloque les définitions de
  calibration, les ancres connues et toute suppression d'`assert!`, sans
  remplacer l'audit humain.
- GBATEK reste la source de vérité matérielle.

### Escalade (3 échecs identiques)

Si le **même** échec de `gate.sh` persiste **3 fois de suite** :

1. Arrête-toi (pas de 4ᵉ contournement).
2. Documente le symptôme exact, l'hypothèse d'origine et le blocage.
3. Conclus pour que le reviewer rende `blocked` → le goal passe en **pause**.
4. Escalade vers `@architect` (contrat `gba-core`) ou vers le Chef de Projet.

### Fin de boucle

Quand `gate.sh` = 0, rédige un **résumé final visible** : tentatives, échecs,
décisions, fichiers touchés. Les continuations du goal n'apparaissent pas dans
la timeline ; ce résumé est la trace laissée à l'audit.

### Portes humaines

Un goal ne franchit **jamais** une étape à merge humain :

- étape 2 (validation et fusion des tests TDD sur `main`) ;
- étape 5 (*squash and merge* de la PR).

Il s'arrête ou se met en pause **avant** la porte ; la reprise est humaine.
`gate.sh` vert ne vaut pas autorisation de merge.

### Reprise après redémarrage

Un redémarrage du service met les goals actifs en **pause**. Reprendre avec
`/goal resume` (ou `{"name":"goal","text":"resume"}` via l'API) ; ne pas
relancer un nouvel objectif par-dessus.
