# ADR-007 : Pont d'écritures audio du bus vers l'APU (W7 / F4)

- **Date :** 2026-12-05
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** `gba-core` (contrat), `gba-mem` et `gba-apu` (câblage futur, hors de cette PR), `tests/` (contrats TDD)

## Contexte

`crates/gba-apu/src/lib.rs` contient déjà une copie miroir des registres
`TMnCNT_*` et consomme `Apu::write16(addr, value)` pour armer les FIFO Direct
Sound. Mais **aucun appelant ne transmet ces écritures depuis le bus** :
`MemoryMap` gère les écritures I/O `0x0400_0100..0x0400_010F` dans son propre
état sérialisable, et `gba-apu` ne dépend pas de `gba-mem`. En émulation
complète, les FIFO ne sont donc jamais alimentées (dette F4 du backlog W4,
reportée W5, W6).

Trois contraintes structurent la décision :

1. **Aucune dépendance croisée** : `gba-mem` et `gba-apu` ne se référencent pas
   mutuellement ; tous les échanges passent par `gba-core` (ADR-001).
2. **Time-Travel** : toute structure d'état matériel doit être
   `Serialize + Deserialize` (ADR-001). Un `dyn` ou un pointeur vers l'APU
   stocké dans la carte mémoire est interdit.
3. **Aucun changement de modèle de cycles** : le bus possède le `Scheduler`
   (ADR-004 §1). Le pont ne doit ni avancer l'horloge, ni déplacer une
   échéance, ni toucher aux compteurs de timers du bus — sinon le verdict 14
   suites et les suites Timing régresseraient.

## Décision

### 1. Une valeur de données sérialisable, pas un objet

`gba-core` expose une structure de transfert pure (module `audio`, réexportée
à la racine) :

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioRegisterWrite {
    pub addr: u32,
    pub value: u16,
}

impl AudioRegisterWrite {
    pub const fn new(addr: u32, value: u16) -> Self;
    pub const fn timer_reload_addr(timer: u8) -> Option<u32>; // 0x0400_0100 + 4n
    pub const fn timer_control_addr(timer: u8) -> Option<u32>; // 0x0400_0102 + 4n
}
```

Les constantes (`TMNCNT_L_BASE`, `TMNCNT_H_BASE`, `TIMER_ENABLE_MASK`,
`TIMER_PRESCALER_MASK`) vivent dans `constants.rs` : elles sont la source de
vérité GBATEK partagée, pas une duplication dans chaque crate.

### 2. Deux méthodes `Bus` à implémentation par défaut neutre

```rust
pub trait Bus {
    // ... lectures/écritures et méthodes de timing inchangées ...

    fn note_audio_write(&mut self, write: AudioRegisterWrite) { let _ = write; }
    fn drain_audio_writes<S: AudioWriteSink>(&mut self, sink: &mut S) { let _ = sink; }
}
```

Le **consommateur** est un trait séparé, lui aussi à défaut neutre :

```rust
pub trait AudioWriteSink {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) { let _ = write; }
}
```

L'émetteur garde sa file (`VecDeque<AudioRegisterWrite>` ou équivalent) dans
**son propre état sérialisable** ; `gba-core` ne stocke aucune file et aucun
callback. `drain_audio_writes` reçoit `&mut S` (dispatch statique, pas de
`dyn`), vide la file dans l'ordre d'émission et ne livre chaque écriture
qu'une fois. Les implémentations existantes (`FlatBus`, bus de test, bus CLI)
n'ont rien à écrire : les défauts sont des no-ops.

### 3. Séquence d'appels attendue (contrat pour `@qa-reviewer`)

1. Le CPU (ou le DMA) écrit dans l'I/O via `Bus::write16` / `write32` /
   `write8` de `MemoryMap`.
2. `gba-mem` met à jour son registre comme aujourd'hui, puis appelle
   `self.note_audio_write(AudioRegisterWrite::new(addr, value))`. Les écritures
   octet par octet sont **coalescées par l'émetteur** en un demi-mot canonique
   aligné sur 2 : l'APU ne reçoit jamais un demi-registre.
3. L'hôte de la boucle d'émulation possède le bus et l'APU. À un point
   déterministe (typiquement après l'instruction, avant l'appel qui fait
   consommer les cycles audio), il appelle
   `bus.drain_audio_writes(&mut apu)`.
4. `gba-apu` implémente `AudioWriteSink` en délégant
   `accept_audio_write(write)` à `self.write16(write.addr, write.value)` :
   `write16` reste la **seule** cible, inchangée. Les adresses inconnues sont
   ignorées comme aujourd'hui.
5. Le temps avance exclusivement par les cycles déjà fournis au
   `Scheduler`/`Apu::step(cycles)` : le pont ne génère aucun cycle propre.

### 4. Sémantique GBATEK rappelée

`TMnCNT_L` = `0x0400_0100 + 4n` fixe la recharge ; `TMnCNT_H` =
`0x0400_0102 + 4n` porte la **validation (bit 7)** et le **préscaleur
(bits 0-1 : 0 = /1, 1 = /64, 2 = /256, 3 = /1024)**. La notification est un
**miroir d'écriture**, pas un modèle de cycles : elle peut déclencher dans
l'APU une recharge ou un front montant de validation, mais elle ne modifie ni
le `Scheduler`, ni les compteurs du bus, ni le verdict matériel.

## Conséquences

- **Avantages :** `gba-mem` et `gba-apu` restent indépendants ; l'état en file
  est sérialisé avec le reste de la carte mémoire (Time-Travel intact) ; le
  dispatch est statique et sans allocation imposée par le contrat ; toutes les
  gates restent vertes tant que le câblage n'est pas livré.
- **Contraintes :** deux tickets `feat/*` distincts sont nécessaires après
  cette PR (émission côté `@dev-core`, consommation côté `@dev-media`), plus
  le point d'appel côté hôte ; `@qa-reviewer` écrit les contrats TDD contre
  les signatures ci-dessus. Aucune assertion de `tests/` n'est modifiée par
  cette PR de contrat.
- **Croisement :** [ADR-012 : observation matérielle consignable](./012-observation-materielle-consignable.md) — la file d'écritures audio sérialisable est consignable avec la carte mémoire ; ADR-012 distingue cette propriété de l'alimentation automatique de la file, sans modifier le drain ni les cycles.
