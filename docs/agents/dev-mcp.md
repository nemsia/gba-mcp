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
(« je travaille comme `@dev-mcp` »), ou lancé en *subagent* par l'agent en cours.

Les permissions OpenCode matérialisent le périmètre ci-dessus : toute édition hors
périmètre est **refusée par l'outil**, et vérifiée en CI par
`scripts/check-perimeter.sh` (garde-fou de dernier ressort).

> `tests/**` reste éditable **uniquement** pour retirer un `#[ignore]` après
> livraison (`../workflow/git-workflow.md` §3, étape 3) ; l'**ajout** d'un
> `#[ignore]` est bloqué en CI.
