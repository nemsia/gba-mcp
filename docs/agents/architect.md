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
principal ne peut **pas** déléguer à un autre rôle (`subagent * → deny`).

Les permissions OpenCode matérialisent le périmètre ci-dessus : `@architect` est le
**seul** rôle dont l'édition n'est **jamais** refusée — c'est la règle de repli
(voir ci-dessous). Sortir du dépôt exige en revanche une confirmation
(`external_directory → ask`).

> **Ce que ça ne garantit pas** — permissions = garde-fou de **courtoisie** : une
> commande shell (`sed -i`) les contourne. Et `scripts/check-perimeter.sh` en CI
> ne vérifie que **deux règles** : interdiction de toucher `crates/gba-core/` et
> d'**ajouter** un `#[ignore]` sur `feat/*`/`fix/*`. Tout le reste repose sur la
> discipline des agents et sur la revue humaine — voir
> [`../workflow/quality-gates.md`](../workflow/quality-gates.md).

> **Règle de repli :** tout fichier du dépôt non couvert par un périmètre
> déclaré revient à `@architect` (point d'escalade unique) — voir
> [`../AGENTS.md`](../AGENTS.md). Seule exception déclarée :
> `roms/checksums.txt` → `@qa-reviewer`.
>
> Elle est **matérialisée** par la règle `edit * → allow` posée en **dernière règle
> d'édition** : `@architect` est ainsi le seul rôle capable d'intervenir hors de
> son périmètre — voulu, puisqu'il est le point d'escalade. Les quatre autres
> rôles restent bloqués hors périmètre par leur propre configuration.
