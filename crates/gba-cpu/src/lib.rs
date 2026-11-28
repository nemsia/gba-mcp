//! `gba-cpu` — Cœur **ARM7TDMI** de la Game Boy Advance.
//!
//! # Périmètre (`@dev-core`)
//!
//! - Décodeur/exécuteur **ARM 32-bit** et **Thumb 16-bit** ;
//! - *Barrel Shifter* (décalages logiques, arithmétiques et rotations) ;
//! - Registres bankés (`IRQ`, `FIQ`, `SVC`, `ABT`, `UND`) et CPSR/SPSR ;
//! - Pipeline à 3 étages (pré-fetch `PC + 8` en ARM, `PC + 4` en Thumb).
//!
//! # Invariants techniques
//!
//! 1. **Séparation stricte décodage / exécution** : le décodage est une
//!    fonction pure retournant une structure d'instruction, sans accès mémoire
//!    ni effet de bord. Elle est réutilisée comme désassembleur live par
//!    `gba-mcp`.
//! 2. **Déterminisme strict** : aucun accès à l'horloge système, tout est
//!    cadencé par les cycles du `Scheduler` porté par le bus.
//! 3. Ce crate ne modifie jamais `gba-core` : toute évolution de contrat passe
//!    par `@architect`.
//!
//! # État d'avancement
//!
//! Squelette initial (Sprint 1 « Fondation & CPU ») : les modules
//! décodeur/exécuteur sont à implémenter.
