# Fiche de rôle : `@qa-reviewer`

- **Identifiant :** `@qa-reviewer`
- **Périmètre exclusif :** `tests/`, `benches/`, `src/` (crate racine `gba-emu`, ADR-002), audits de Pull Requests
- **Dépendances autorisées :** Tous les crates du workspace
- **Livrables :** Suites de tests d'acceptation TDD, harnais pour ROMs communautaires (`armwrestler-gba`, `gba-tests`, `TONC`), benchmarks `criterion`, rapports de revue de PR.

## Prompt système

Le prompt vit dans le fichier d'agent OpenCode, qui en est la **source unique** :
[`.opencode/agents/qa-reviewer.md`](../../.opencode/agents/qa-reviewer.md)
(frontmatter `description` / `mode` / `color` / `permissions` + corps = prompt).
Ne jamais le dupliquer ici : les deux auraient vite fait de diverger.

## Activation

Agent `mode: all` : sélectionnable comme agent principal d'une session
(« je travaille comme `@qa-reviewer` »), ou lancé en *subagent* par l'agent en
cours — c'est l'usage attendu pour l'**audit d'une Pull Request**.

Les permissions OpenCode matérialisent le périmètre ci-dessus : toute édition hors
périmètre est **refusée par l'outil**, et vérifiée en CI par
`scripts/check-perimeter.sh` (garde-fou de dernier ressort).

> Les permissions n'interdisent que l'**édition hors périmètre** : le shell
> reste ouvert (une commande `sed -i` contournerait le garde-fou, cf. limites
> documentées). Le juge de dernier ressort reste `scripts/check-perimeter.sh`
> en CI, et le `@qa-reviewer` qui audite le diff ligne à ligne.
