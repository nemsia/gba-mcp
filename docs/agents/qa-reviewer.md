# Fiche de rôle : `@qa-reviewer`

- **Identifiant :** `@qa-reviewer`
- **Périmètre exclusif :** `tests/`, `benches/`, `src/` (crate racine `gba-emu`, ADR-002), `roms/checksums.txt` (ADR-003), audits de Pull Requests
- **Dépendances autorisées :** Tous les crates du workspace
- **Livrables :** Suites de tests d'acceptation TDD, harnais pour ROMs communautaires (`armwrestler-gba`, `gba-tests`, `TONC`), benchmarks `criterion`, rapports de revue de PR.

## Prompt système

Le prompt vit dans le fichier d'agent OpenCode, qui en est la **source unique** :
[`.opencode/agents/qa-reviewer.md`](../../.opencode/agents/qa-reviewer.md)
(frontmatter `description` / `mode` / `color` / `permissions` + corps = prompt).
Ne jamais le dupliquer ici : les deux auraient vite fait de diverger.

## Activation

Agent `mode: all` : sélectionnable comme agent principal d'une session
(« je travaille comme `@qa-reviewer` »), ou lancé en *subagent*
**par `build`** — usage attendu pour l'**audit d'une Pull Request** (un rôle
principal ne peut pas déléguer : `subagent * → deny`).

Les permissions OpenCode matérialisent le périmètre ci-dessus : toute édition hors
périmètre est **refusée par l'outil**.

> **Ce que ça ne garantit pas** — permissions = garde-fou de **courtoisie** : une
> commande shell (`sed -i`) les contourne. Et `scripts/check-perimeter.sh` en CI
> ne vérifie que **deux règles** : interdiction de toucher `crates/gba-core/` et
> d'**ajouter** un `#[ignore]` sur `feat/*`/`fix/*`. Tout le reste repose sur la
> discipline des agents et sur la revue humaine — voir
> [`../workflow/quality-gates.md`](../workflow/quality-gates.md).

> La revue de PR reste **humaine sur le fond** : le script CI ne contrôle ni la
> pertinence des tests ni le périmètre réellement touché — il ne voit que les
> deux règles énoncées ci-dessus. La checklist de revue du `@qa-reviewer` est donc
> ce qui ferme la porte.
