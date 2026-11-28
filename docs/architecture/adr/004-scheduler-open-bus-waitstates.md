# ADR-004 : Propriété du `Scheduler`, *open bus* et *waitstates* (Sprint 2)

- **Date :** 2026-11-28
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** `gba-mem`, `gba-core` (trait `Bus`), `gba-cpu` (comptage des cycles)

## Contexte

Le [backlog Sprint 2](../../roadmap/backlog-sprint2.md) ouvre trois questions
structurantes avant les tickets S2-02 à S2-08 :

1. **Qui possède le `Scheduler` ?** `workspace-and-rules.md` dit « le bus
   (`gba-mem`) porte le `Scheduler` » — à verrouiller en contrat.
2. **Open bus** : que lisent les adresses non mappées ? (Les *I/O read tests*
   de `mgba-emu/suite`, 123 tests, ciblent précisément ce comportement.)
3. **Waitstates** : le timing réel dépend des attentes GamePak (4/2/3/2,
   *prefetch*) — or `Cpu::step_instruction` compte aujourd'hui 1 cycle par
   instruction et le trait `Bus` ne porte aucune notion de coût.

## Décision

### 1. `gba-mem` est le propriétaire unique du `Scheduler`

- Une instance unique, créée avec la machine, exposée par
  `MemoryMap::scheduler()` / `scheduler_mut()`.
- Le passage du temps est appelé par l'exécuteur **après chaque instruction**
  via la méthode **`Bus::tick(n_cycles)`** (à implémentation par défaut : no-op,
  même mécanisme que le compteur d'accès §3) ; le bus propriétaire déclenche
  `HBlank`, `VBlank`, débordements de Timers et transferts DMA au cycle exact.
- **Aucun `Arc<Mutex<...>>`** (règle inchangée) : le CPU possède le bus, le
  bus possède le `Scheduler`.

### 2. Open bus : `0` au Sprint 2, décision revue sur preuve

- Les lectures hors région mappées retournent **0** (continuité exacte des
  `FlatBus` d'ADR-003 : les 2 suites de référence restent à 100 %).
- L'*open bus* ARM7 (valeur fantôme du bus précédent) est **reporté** : il sera
  tranché à S2-10 à la lumière des *I/O read tests* (123) de `mgba-emu/suite`,
  avec une mise à jour de cette ADR si nécessaire.

### 3. Waitstates : compteur d'accès avec défauts dans le trait `Bus`

Le trait `Bus` **garde sa signature** (aucune rupture pour `FlatBus`, `gba-cli`
et les tests) et s'enrichit de deux méthodes **à implémentation par défaut** :

```rust
pub trait Bus {
    // ... lectures/écritures inchangées ...

    /// Remet à zéro le compteur d'accès de l'instruction en cours.
    fn reset_access_cycles(&mut self) {}
    /// Consomme et retourne les cycles d'accès mémorisés (0 par défaut).
    fn take_access_cycles(&mut self) -> u64 { 0 }
}
```

- `Cpu::step_instruction` : `reset_access_cycles()` avant l'exécution,
  `take_access_cycles()` après → `cycles = 1 + accès` (le *1* = coût de
  décodage/exécution de base, placeholder conservé).
- **S2-02** livre la carte **sans timing** (compteur toujours 0).
- **S2-03** branche le `Scheduler` ; **S2-12** (nouveau ticket) ajoute les
  *waitstates* GamePak et le *prefetch buffer* derrière `take_access_cycles`.

### 4. Cible de trame

`CYCLES_PER_FRAME = 280 896` reste la cible de `run_frame` ; avec les
waitstates, les cycles consommés par instruction augmentent naturellement —
le nombre d'instructions par trame diminue, le temps total reste identique.

## Conséquences

- **Avantages :** aucun changement de signature → `tests/` et `gba-cli`
  continuent de passer à l'identique ; le timing réel se branche par simple
  implémentation de deux méthodes ; propriété claire du `Scheduler` (testable
  sans concurrence).
- **Contraintes :** `MemoryMap` doit appeler `tick` après chaque instruction
  (S2-03) avant que les suites *Timing* (1560 tests, `mgba-emu/suite`) soient
  envisageables ; l'*open bus* reste un écart connu documenté jusqu'à S2-10.
