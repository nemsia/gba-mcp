# Fiche de rôle : `@dev-media`

- **Identifiant :** `@dev-media`
- **Périmètre exclusif :** `crates/gba-ppu/`, `crates/gba-apu/`, `crates/gba-app/`
- **Dépendances autorisées :** `gba-app` dépend de `gba-core`, `gba-cpu`, `gba-mem`, `gba-ppu`, `gba-apu` et `gba-mcp` ; `gba-ppu` et `gba-apu` ne dépendent que de `gba-core` (matrice du `Cargo.toml`)
- **Livrables :** Moteur de rendu par *scanline* (Modes 0-5, OAM), synthétiseur audio PSG + FIFO Direct Sound, application desktop `eframe`/`cpal`.

## Prompt système

Le prompt vit dans le fichier d'agent OpenCode, qui en est la **source unique** :
[`.opencode/agents/dev-media.md`](../../.opencode/agents/dev-media.md)
(frontmatter `description` / `mode` / `color` / `permissions` + corps = prompt).
Ne jamais le dupliquer ici : les deux auraient vite fait de diverger.

## Activation

Agent `mode: all` : sélectionnable comme agent principal d'une session
(« je travaille comme `@dev-media` »), ou lancé en *subagent* **par `build`** — un rôle sélectionné comme agent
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
