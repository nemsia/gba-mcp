# ADR-001 : Contrat d'entrée machine (`Machine`)

- **Date :** 2026-11-28
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** `gba-core` (contrat), `gba-cpu`/`gba-mem`/`gba-ppu`/`gba-apu`/`gba-app` (implémentations futures), `tests/` (harnais)

## Contexte

Le Sprint 1 doit livrer l'exécution des instructions ARM/Thumb **en CLI
headless** sur la suite `armwrestler-gba` (*Definition of Done* de
`docs/roadmap/sprints.md`). Trois constats bloquent aujourd'hui la spécification
exécutable de `@qa-reviewer` :

1. `tests/` ne peut référencer que les contrats de `gba-core` : sans point
   d'entrée unique, le harnais de ROM ne peut pas compiler.
2. Le harnais, le binaire CLI et l'application desktop doivent piloter la
   console par **un seul et même vocabulaire**, sinon chaque cible réinvente sa
   boucle d'exécution.
3. Le mode *Time-Travel* impose que l'état complet de la console soit
   sérialisable (invariant n°3 de `docs/architecture/workspace-and-rules.md`) :
   la porte d'entrée doit porter cette contrainte, pas seulement les structures
   internes.

## Décision

Un unique trait `gba_core::Machine` devient la **seule** porte d'entrée d'une
console émulée, à implémenter par le crate qui possède la boucle d'exécution :

```rust
// crates/gba-core/src/machine.rs
pub trait Machine: Savestate {
    /// Charge une image ROM après validation du header GBA.
    fn load_rom(&mut self, rom: &[u8]) -> Result<(), RomError>;
    /// Exécute une instruction ; retourne les cycles consommés.
    fn step_instruction(&mut self) -> u64;
    /// Exécute jusqu'à la fin de la trame courante ; retourne les cycles consommés.
    fn run_frame(&mut self) -> u64;
    /// Cycle courant, aligné sur le `Scheduler` partagé.
    fn cycle(&self) -> u64;
    /// Repli complet de la machine (registres, mémoire, périphériques).
    fn reset(&mut self);
}
```

Décisions associées :

- **Supertrait `Savestate`** : toute
  implémentation de `Machine` est intégralement sérialisable, condition
  nécessaire au *Ring-Buffer* de rembobinage. Le trait n'est donc pas objet
  (`dyn Machine`) : on impose la **généricité statique** `<M: Machine>`,
  conformément à la préférence de conception du projet.
- **Entrée Sprint 1 :** le type concret `gba_cpu::Cpu<B: Bus>` (mémoire plate,
  décodeur/exécuteur) est porté par `@dev-core` sur `feat/cpu-*`. Le trait est
  livré en premier pour débloquer la rédaction des tests TDD.
- **Erreurs sans panique :** `RomError` est un `enum` explicite (`Display` +
  `Error`), aucune `unwrap()`/`panic!()` dans le contrat.
- **Évolution :** toute nouvelle capacité (clavier, snapshots, désassemblage)
  s'ajoute en méthode du trait ou dans un trait satellite, jamais en accès
  direct aux champs des crates.

## Conséquences

- **Avantages :**
  - `tests/`, le CLI headless et `gba-app` partagent le même vocabulaire ;
    le harnais `armwrestler-gba` devient portable d'une implémentation à l'autre.
  - Le *Time-Travel* est structurellement garanti (bound `Savestate`).
  - Aucun `Arc<Mutex<...>>` : la coordination reste portée par le `Scheduler`.
- **Contraintes :**
  - `@dev-core`, `@dev-media` et `@dev-mcp` ne peuvent exposer de boucle
    d'exécution parallèle au trait ; les signatures sont verrouillées, toute
    évolution passe par un nouvel ADR.
  - Les tests d'acceptation du Sprint 1 restent `#[ignore = "WIP"]` tant que
    `Cpu<B: Bus>` n'est pas livré (ticket S1-02 du backlog).
- **Croisement :** [ADR-012 : observation matérielle consignable](./012-observation-materielle-consignable.md) — le supertrait `Savestate` est la base de l'état consignable dans `Session`/`Snapshot` ; le contrat `Machine` n'ajoute aucun cycle d'observation.
