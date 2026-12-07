# ADR-008 : Variante `Event::SioComplete` pour l'achèvement série (W9)

- **Date :** 2026-12-07
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** `gba-core` (contrat, cette PR), `gba-mem` (câblage futur, hors de cette PR), `tests/` et l'orchestrateur (contrats TDD W9)

## Contexte

En W8, `crates/gba-mem/src/map.rs` arme la fin d'un transfert série Normal via
`Event::TimerOverflow(SIO_ACHEMENT_TIMER)`, où `SIO_ACHEMENT_TIMER = u8::MAX`
est un index de Timer **hors de `0..=3`** (lignes 132-137). Le bus intercepte
cette valeur dans `advance_time` **avant** de la pousser dans `pending` et
`record_at` (lignes 1658-1672) : le jeton n'est donc jamais observé comme un
débordement de timer, mais le contrat reste implicite et fragile.

Trois raisons motivent une variante de première classe :

1. **Sémantique** : `Event::TimerOverflow(u8)` est documenté pour les timers
   `0..=3` ; détourner `u8::MAX` rend l'état sérialisé ambigu pour tout outil
   extérieur (Time-Travel, MCP, rejeu de traces).
2. **Lisibilité du contrat** : l'achèvement série est un événement matériel
   distinct, avec sa propre échéance (`GBASIOTransferCycles`) et sa propre IRQ
   (`SIO`, bit 7 de `IF`) ; il mérite un nom dans l'énumérateur public.
3. **Évolutivité** : un signal unitaire n'embarque aucune donnée de transfert,
   donc aucune décision de format de sérialisation à prendre plus tard.

## Décision

### 1. Une variante unitaire ajoutée en fin d'énumérateur

`gba_core::scheduler::Event` gagne, **après** `DmaRequest(u8)` :

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    // ... variantes existantes inchangées ...
    SioComplete,
}
```

La documentation attachée à la variante rappelle GBATEK : fin de transfert
Normal8/Normal32, échéance `GBASIOTransferCycles` (mGBA `sio.c` L351-366,
`8`/`32` bits × `MASTER_CLOCK_HZ` / ((horloge interne ? 2048 : 256) × 1024)),
IRQ `SIO` levée à `+7` (`GBATestIRQ`, `gba.c` L591-597 ; réveil d'attente par
`_triggerIRQ`, `gba.c` L1035-1047).

**Aucune donnée de transfert** dans la variante : c'est un signal d'achèvement,
pas une valeur. Les registres de données restent dans l'état du bus. Le délai
matériel `+7`, l'effacement de `Start` et la levée conditionnelle de `IF` sont
appliqués par `gba-mem` au moment où il sert l'événement ; `gba-core` ne
programme aucune IRQ et ne fait pas avancer l'horloge.

### 2. Compatibilité Time-Travel

`Event` dérive déjà `serde::Serialize` et `serde::Deserialize` (ADR-001) : la
variante hérite de ces dérivations sans nouveau type ni `dyn`. L'ajout **en
dernière position** conserve l'index de sérialisation des variantes existantes
pour les formats positionnels (par exemple *bincode*) et ne modifie pas les
savestates produits avant cette décision, tant qu'aucun `SioComplete` n'est
planifié. Le `Scheduler` sérialise sa file d'attente et son compteur `seq` :
l'ordre FIFO à cycle égal reste déterministe. Le basculement effectif du bus
vers la nouvelle variante (hors de cette PR) est un changement de son état
sérialisé, à traiter comme tel par `@dev-core` — pas par `gba-core`.

### 3. Aucune dépendance circulaire, aucun coût d'abstraction

La variante vit dans `gba-core`, que tout le monde dépend déjà ; aucun trait
n'est modifié, aucune méthode ajoutée, aucun `Arc<Mutex<...>>` introduit. Le
dispatch reste statique (`<B: Bus>`) et l'énumérateur reste `Copy` : pas de
boîte de tas, pas de pointeur, pas de changement de signature publique autre
que l'ajout du variant.

## Conséquences

- **Avantages :** contrat explicite et auto-documenté ; état sérialisé non
  ambigu pour le mode Time-Travel et le serveur MCP ; la gate reste verte sans
  changement de comportement car les `match` existants sur `Event` possèdent
  tous un bras générique (`_ =>`) qui absorbe le nouveau variant.
- **Contraintes pour `@dev-core` (hors de cette PR) :** remplacer le
  `schedule(..., Event::TimerOverflow(SIO_ACHEMENT_TIMER))` de
  `crates/gba-mem/src/map.rs:782` par `Event::SioComplete`, remplacer le bras de
  garde `Event::TimerOverflow(canal) if canal == SIO_ACHEMENT_TIMER` de la ligne
  1665 par `Event::SioComplete`, retirer la constante `SIO_ACHEMENT_TIMER` et son
  commentaire de dette (lignes 132-137), puis rejouer la suite de référence
  `GBA_REF_ROMS=1` : le verdict 14 suites doit rester identique.
- **Contraintes pour l'orchestrateur / `@qa-reviewer` :** écrire les contrats
  TDD de la vague W9 dans `test/w9-contracts` contre `Event::SioComplete`
  (ordonnancement, sémantique de signal, sérialisation) ; aucune assertion de
  `tests/` n'est touchée par cette PR de contrat.
- **Inertie :** aucun bus existant ne planifie `SioComplete` dans cette PR ;
  `cargo check`, `cargo test` et `gate.sh` doivent rester verts à comportement
  et verdict inchangés. GBATEK reste la source de vérité matérielle.
