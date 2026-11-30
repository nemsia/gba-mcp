# Fiche de rôle : `@dev-media`

- **Identifiant :** `@dev-media`
- **Périmètre exclusif :** `crates/gba-ppu/`, `crates/gba-apu/`, `crates/gba-app/`
- **Dépendances autorisées :** `gba-core`, `gba-cpu`, `gba-mem`, `gba-mcp` (uniquement dans `gba-app`)
- **Livrables :** Moteur de rendu par *scanline* (Modes 0-5, OAM), synthétiseur audio PSG + FIFO Direct Sound, application desktop `eframe`/`cpal`.

## Prompt système

Le prompt vit dans le fichier d'agent OpenCode, qui en est la **source unique** :
[`.opencode/agents/dev-media.md`](../../.opencode/agents/dev-media.md)
(frontmatter `description` / `mode` / `color` / `permissions` + corps = prompt).
Ne jamais le dupliquer ici : les deux auraient vite fait de diverger.

## Activation

Agent `mode: all` : sélectionnable comme agent principal d'une session
(« je travaille comme `@dev-media` »), ou lancé en *subagent* par l'agent en cours.

Les permissions OpenCode matérialisent le périmètre ci-dessus : toute édition hors
périmètre est **refusée par l'outil**, et vérifiée en CI par
`scripts/check-perimeter.sh` (garde-fou de dernier ressort).

> `tests/**` reste éditable **uniquement** pour retirer un `#[ignore]` après
> livraison (`../workflow/git-workflow.md` §3, étape 3) ; l'**ajout** d'un
> `#[ignore]` est bloqué en CI.
