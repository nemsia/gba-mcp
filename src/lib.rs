//! Crate racine du workspace **GBA-MCP**.
//!
//! Ce crate ne contient **aucune logique d'émulation** : il héberge
//! uniquement les cibles transverses du dépôt, à charge de `@qa-reviewer` :
//!
//! - `tests/` — suites de tests d'intégration (TDD piloté par les specs GBATEK) ;
//! - `benches/` — benchmarks `criterion` veillant au maintien des 60 FPS.
//!
//! Le découpage des fonctionnalités se fait exclusivement dans les crates de
//! `crates/` ; voir [`docs/`](https://github.com/) et plus spécifiquement
//! `docs/architecture/workspace-and-rules.md`.
