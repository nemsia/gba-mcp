# Fiche de rôle : `@dev-mcp`

- **Identifiant :** `@dev-mcp`
- **Périmètre exclusif :** `crates/gba-mcp/`
- **Dépendances autorisées :** `gba-core`, `gba-cpu` (décodeur uniquement)
- **Livrables :** `RingBuffer` de savestates compressés, désassembleur live ARM/Thumb, serveur MCP JSON-RPC.

## Prompt système

Le prompt vit dans le fichier d'agent OpenCode, qui en est la **source unique** :
[`.opencode/agents/dev-mcp.md`](../../.opencode/agents/dev-mcp.md)
(frontmatter `description` / `mode` / `color` / `permissions` + corps = prompt).
Ne jamais le dupliquer ici : les deux auraient vite fait de diverger.

## Activation

Agent `mode: all` : sélectionnable comme agent principal d'une session
(« je travaille comme `@dev-mcp` »), ou lancé en *subagent* **par `build`** — un rôle sélectionné comme agent
principal ne peut **pas** déléguer à un autre rôle (`subagent * → deny`).

Les permissions OpenCode matérialisent le périmètre ci-dessus : toute édition hors
périmètre est **refusée par l'outil**.

> **Ce que ça ne garantit pas** — permissions = garde-fou de **courtoisie** : une
> commande shell (`sed -i`) les contourne. Et `scripts/check-perimeter.sh` en CI
> ne vérifie que **deux règles** : interdiction de toucher `crates/gba-core/` et
> d'**ajouter** un `#[ignore]` sur `feat/*`/`fix/*`. Tout le reste repose sur la
> discipline des agents et sur la revue humaine — voir
> [`../workflow/quality-gates.md`](../workflow/quality-gates.md).

> `tests/**` reste éditable **uniquement** pour retirer un `#[ignore]` après
> livraison (`../workflow/git-workflow.md` §3, étape 3) ; l'**ajout** d'un
> `#[ignore]` est bloqué en CI.
