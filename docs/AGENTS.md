# Règles globales du projet GBA-MCP (Rust)

Ce document constitue le socle commun chargé par l'ensemble des agents intervenant sur le dépôt.

## Principes directeurs

- **Source de vérité matérielle :** Spécification technique **GBATEK** (`ARM7TDMI`, horloge maître 16,78 MHz, résolution native 240×160).
- **Contrat d'abord :** Tous les échanges entre crates passent exclusivement par les `traits` et types publics définis dans `crates/gba-core/`. Aucune dépendance circulaire n'est tolérée.
- **Sérialisation universelle :** Toute structure représentant l'état matériel d'un composant DOIT dériver `serde::Serialize` et `serde::Deserialize` afin de garantir le fonctionnement du mode Time-Travel.
- **Zéro panique en production :** Interdiction formelle d'utiliser `.unwrap()`, `.expect()` ou `panic!()` dans le code des bibliothèques (`crates/*`). Utilise des types explicites ou des opérations arithmétiques saturantes/masquantes (`wrapping_add`, etc.) conformes au comportement matériel.
- **Déterminisme strict :** Aucun accès à l'horloge système (`std::time::Instant`) ni génération aléatoire dans les crates d'émulation (`gba-cpu`, `gba-mem`, `gba-ppu`, `gba-apu`). Tout est cadencé par les cycles du `Scheduler`.

## Équipe et cloisonnement

Chaque agent agit uniquement dans son périmètre assigné (voir [`agents/README.md`](./agents/README.md)) :

- `@architect` : `Cargo.toml`, `docs/`, `.opencode/`, `crates/gba-core/`, **outillage du dépôt** (`scripts/`, `.github/`, `clippy.toml`, `rust-toolchain.toml`, `README.md`, `.gitignore`, `AGENTS.md`, `Cargo.lock`)
- `@dev-core` : `crates/gba-cpu/`, `crates/gba-mem/`, `crates/gba-cli/`
- `@dev-media` : `crates/gba-ppu/`, `crates/gba-apu/`, `crates/gba-app/`
- `@dev-mcp` : `crates/gba-mcp/`
- `@qa-reviewer` : `tests/`, `benches/`, `src/` (crate racine, ADR-002), `roms/checksums.txt`, revues de Pull Requests

**Règle de repli :** `@architect` est propriétaire **par défaut** de tout fichier
du dépôt qui ne tomberait dans aucun périmètre déclaré ci-dessus — il est le point
d'escalade unique, ce qui évite tout fichier « orphelin ». Seule exception
déclarée : `roms/checksums.txt` → `@qa-reviewer` (ADR-003).

**Matérialisation :** ces périmètres sont appliqués par les `permissions` des
agents OpenCode (`.opencode/agents/`) **et** vérifiés en CI par
`scripts/check-perimeter.sh`. Les permissions sont un **garde-fou de courtoisie** —
le shell peut les contourner ; seule la CI fait foi.

## Protocole d'escalade (Règle des 3 tentatives)

Si une erreur de compilation, un avertissement Clippy ou un échec de test persiste après **3 itérations** :

1. Arrête immédiatement de modifier le code.
2. Documente le symptôme exact, l'hypothèse d'origine et le blocage rencontré dans un commentaire sur la tâche ou la Pull Request.
3. Escalade vers `@architect` (si le blocage vient d'un contrat dans `gba-core`) ou vers le Chef de Projet.
