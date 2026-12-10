# Fiche de rôle : `@dev-core`

- **Identifiant :** `@dev-core`
- **Périmètre exclusif :** `crates/gba-cpu/`, `crates/gba-mem/`, `crates/gba-cli/`
- **Dépendances autorisées :** `gba-cli` dépend de `gba-apu`, `gba-core`, `gba-cpu` et `gba-mem` (matrice du `Cargo.toml`)
- **Livrables :** Décodeur/exécuteur `ARM7TDMI` (ARM & Thumb), contrôleur mémoire, DMA, Timers, gestionnaire d'interruptions, appels système BIOS (HLE) et binaire CLI headless `gba-cli` (voir ADR-002).

## Prompt système

Le prompt vit dans le fichier d'agent OpenCode, qui en est la **source unique** :
[`.opencode/agents/dev-core.md`](../../.opencode/agents/dev-core.md)
(frontmatter `description` / `mode` / `color` / `permissions` + corps = prompt).
Ne jamais le dupliquer ici : les deux auraient vite fait de diverger.

## Activation

Agent `mode: all` : sélectionnable comme agent principal d'une session
(« je travaille comme `@dev-core` »), ou lancé en *subagent* **par `build`** — un rôle sélectionné comme agent
principal ne peut **pas** déléguer à un autre rôle (`subagent * → deny`). La
règle suivante `subagent explore → allow` garde **`explore` autorisé en lecture
seule** pour les recherches, sans délégation à un rôle d'agent.

Les permissions OpenCode matérialisent le périmètre ci-dessus : toute édition hors
périmètre est **refusée par l'outil**.

> **Ce que ça ne garantit pas** — permissions = garde-fou de **courtoisie** : une
> commande shell (`sed -i`) les contourne. En CI, `scripts/check-perimeter.sh`
> applique le périmètre déclaré via `perimeter:` sur `feat/*`/`fix/*`, les
> contrôles globaux sur `integ/*` et les deux contraintes historiques
> (`crates/gba-core/` intouchable, aucun `#[ignore]` ajouté). La source unique
> est [`../workflow/quality-gates.md`](../workflow/quality-gates.md) §3, sans
> duplication ici.

> `tests/**` reste éditable **uniquement** pour retirer un `#[ignore]` après
> livraison (`../workflow/git-workflow.md` §3, étape 3) ; l'**ajout** d'un
> `#[ignore]` est bloqué en CI.
