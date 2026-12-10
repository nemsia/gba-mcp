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
(« je travaille comme `@architect` »), ou lancé en *subagent* **par `build`** — un rôle sélectionné comme agent
principal ne peut **pas** déléguer à un autre rôle (`subagent * → deny`). La
règle suivante `subagent explore → allow` garde **`explore` autorisé en lecture
seule** pour les recherches, sans délégation à un rôle d'agent.

Les permissions OpenCode matérialisent le périmètre ci-dessus : `@architect` est le
**seul** rôle dont l'édition n'est **jamais** refusée — c'est la règle de repli
(voir ci-dessous). Sortir du dépôt exige en revanche une confirmation
(`external_directory → ask`).

> **Ce que ça ne garantit pas** — permissions = garde-fou de **courtoisie** : une
> commande shell (`sed -i`) les contourne. En CI, `scripts/check-perimeter.sh`
> applique le périmètre déclaré via `perimeter:` sur `feat/*`/`fix/*`, les
> contrôles globaux sur `integ/*` et les deux contraintes historiques
> (`crates/gba-core/` intouchable, aucun `#[ignore]` ajouté). La source unique
> est [`../workflow/quality-gates.md`](../workflow/quality-gates.md) §3, sans
> duplication ici.

> **Règle de repli :** tout fichier du dépôt non couvert par un périmètre
> déclaré revient à `@architect` (point d'escalade unique) — voir
> [`../AGENTS.md`](../AGENTS.md). Seule exception déclarée :
> `roms/checksums.txt` → `@qa-reviewer`.
>
> Elle est **matérialisée** par la règle `edit * → allow` posée en **dernière règle
> d'édition** : `@architect` est ainsi le seul rôle capable d'intervenir hors de
> son périmètre — voulu, puisqu'il est le point d'escalade. Les quatre autres
> rôles restent bloqués hors périmètre par leur propre configuration.
