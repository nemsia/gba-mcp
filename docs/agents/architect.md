# Fiche de rôle : `@architect`

- **Identifiant :** `@architect`
- **Périmètre exclusif :** `Cargo.toml`, `docs/`, `.opencode/`, `crates/gba-core/`
- **Livrables :** Traits `Bus`, `Scheduler`, `Savestate`, types d'interruptions, constantes matérielles GBATEK, fichiers ADR dans `docs/architecture/adr/`.

## Prompt système

Le prompt vit dans le fichier d'agent OpenCode, qui en est la **source unique** :
[`.opencode/agents/architect.md`](../../.opencode/agents/architect.md)
(frontmatter `description` / `mode` / `color` / `permissions` + corps = prompt).
Ne jamais le dupliquer ici : les deux auraient vite fait de diverger.

## Activation

Agent `mode: all` : sélectionnable comme agent principal d'une session
(« je travaille comme `@architect` »), ou lancé en *subagent* par l'agent en cours.

Les permissions OpenCode matérialisent le périmètre ci-dessus : toute édition hors
périmètre est **refusée par l'outil**, et vérifiée en CI par
`scripts/check-perimeter.sh` (garde-fou de dernier ressort).

> **Ouverture proposée :** `README.md` (racine) est également éditable, faute de
> périmètre déclaré pour ce fichier. À confirmer ou retirer.
