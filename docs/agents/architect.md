# Fiche de rôle : `@architect`

- **Identifiant :** `@architect`
- **Périmètre exclusif :** `Cargo.toml`, `docs/`, `.opencode/`, `crates/gba-core/`, outillage du dépôt (`scripts/`, `.github/`, `clippy.toml`, `rust-toolchain.toml`, `README.md`, `.gitignore`, `AGENTS.md`, `Cargo.lock`)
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

> **Règle de repli :** tout fichier du dépôt non couvert par un périmètre
> déclaré revient à `@architect` (point d'escalade unique) — voir
> [`../AGENTS.md`](../AGENTS.md). Seule exception déclarée :
> `roms/checksums.txt` → `@qa-reviewer`.
>
> **Limite assumée :** ces permissions sont un garde-fou de courtoisie ; une
> commande shell (`sed -i`) les contourne. Seul `scripts/check-perimeter.sh` en
> CI fait foi.
