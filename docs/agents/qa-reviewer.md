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
principal ne peut pas déléguer : `subagent * → deny`). La règle suivante
`subagent explore → allow` garde **`explore` autorisé en lecture seule** pour
les recherches, sans délégation à un rôle d'agent.

Les permissions OpenCode matérialisent le périmètre ci-dessus : toute édition hors
périmètre est **refusée par l'outil**.

> **Ce que ça ne garantit pas** — permissions = garde-fou de **courtoisie** : une
> commande shell (`sed -i`) les contourne. En CI, `scripts/check-perimeter.sh`
> applique le périmètre déclaré via `perimeter:` sur `feat/*`/`fix/*`, les
> contrôles globaux sur `integ/*` et les deux contraintes historiques
> (`crates/gba-core/` intouchable, aucun `#[ignore]` ajouté). La source unique
> est [`../workflow/quality-gates.md`](../workflow/quality-gates.md) §3, sans
> duplication ici.

> La revue de PR reste **humaine sur le fond** : le script CI ne contrôle ni la
> pertinence des tests ni la qualité de la revue ; il applique mécaniquement le
> périmètre déclaré et les contraintes historiques décrits dans
> [`../workflow/quality-gates.md`](../workflow/quality-gates.md) §3. La checklist
> de revue du `@qa-reviewer` est donc ce qui ferme la porte.
