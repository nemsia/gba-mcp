# Backlog — Vague W7 (câblage APU, polish GUI, carry ADC/SBC/RSC)

Règles de la vague (ADR-006) : tests d'abord (`test/*`, `#[ignore = "WIP"]`),
puis implémentation (`feat/*`/`arch/*`) depuis `integ/w7`, `scripts/gate.sh`
vert avant chaque fusion dans la vague, verdict 14 suites par ticket de
cycles, audit `@qa-reviewer`, fusion finale de la PR en *merge-commit*. Les
deux portes humaines ne sont jamais franchies par un sous-agent.

## Admissibilité (§1 de la commande `/wave`)

- **Dépendances livrées** : noyau `App` déterministe + fenêtre `eframe` (W5/W6),
  APU PSG/FIFO et copie miroir des `TMnCNT_*` (W4), bus I/O et timers (S2-10),
  contrat `gba-core::Bus` (S2-01), décodeur/exécuteur `gba-cpu`.
- **Trois tickets, un seul ticket de verdict** : F4 (câblage bus→APU) ne
  modifie pas le modèle de cycles ; le polish GUI est non fonctionnel ;
  **Carry ADC/SBC/RSC** est le seul ticket dont le verdict doit progresser.
- **Périmètres disjoints** : `crates/gba-core/` (`@architect`, contrat),
  `crates/gba-mem/` + `crates/gba-apu/` (`@dev-core` + `@dev-media`, F4),
  `crates/gba-app/` (`@dev-media`, polish), `crates/gba-cpu/`
  (`@dev-core`, Carry). Aucun croisement, aucun script/CI.
- **Base au cadrage** : `origin/main = 40c9470` (fin W6), arbre propre, ROMs
  épinglées vérifiées. Verdict de référence consigné dans le LEDGER généré —
  aucune valeur n'est recopiée ici.
- **Écarté** : Multiply long (52 résultats verts) — les résultats manquants
  correspondent exactement aux cas où l'oracle attend le bit C à 1 après
  `SMULL`/`UMULL`, alors que GBATEK déclare C/V non significatifs et que mGBA
  (`isa-arm.c`, `ARM_NEUTRAL_HI_S`) ne les modifie pas : corriger exigerait un
  calage empirique (décision CP S2-17). SIO timing touche `gba-mem` (déjà
  occupé par F4) et est décalé. Le commentaire SIO de W6 est reporté : F4
  intervene dans `gba-mem` mais sa branche d'émission n'avait pas ce commentaire
  dans son périmètre ; il reste une dette documentaire pour W8.

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S4-08** | W7 | **F4 — câblage bus→APU des `TMnCNT_*`** : notification d'écriture depuis `MemoryMap`, consommation par `Apu::write16`, FIFO Direct Sound cadencées | `@architect` (contrat) + `@dev-core` + `@dev-media` | `arch/apu-bridge` → `test/w7-contracts` → `feat/mem-apu-bus` / `feat/apu-sink` depuis `integ/w7` | `tests/apu_bus_wiring.rs` (nouveau + révision #113, QA) | `gba-core::Bus`, APU W4 | ✅ **Livré** (contrats #112/#113, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |
| **S3-07** | W7 | **Polish GUI** : réutilisation du buffer d'image (une seule copie par frame), commentaires `App::run` ; en-tête `app_gui.rs` corrigé en PR A ; commentaire SIO reporté | `@dev-media` | `test/app-polish` → `feat/app-polish` | révision documentaire de `tests/app_gui.rs` (QA) | S3-06 (W6) | ✅ **Livré** (contrats #112, verdict inchangé ; table et provenance dans le LEDGER généré) |
| **S2-23** | W7 | **Carry ADC/SBC/RSC** : drapeaux N/Z/C/V conformes à l'oracle `carry.c` (31 scénarios × 3 opérations) | `@dev-core` | `test/cpu-carry` → `feat/cpu-carry` | `tests/cpu_carry.rs` (nouveau, QA) | `gba-cpu` flags (S2-13) | ✅ **Livré** (contrats #112, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |

## Surfaces d'API

### `gba-core` (S4-08) — `@architect`

Contrat livré par `arch/apu-bridge` (`684b62b`), ADR-007. Module
`gba_core::audio` réexporté à la racine :

- `AudioRegisterWrite { addr: u32, value: u16 }` (serde), `new`,
  `timer_reload_addr(timer)`, `timer_control_addr(timer)` ;
- `trait AudioWriteSink { fn accept_audio_write(&mut self, write) }` avec
  implémentation par défaut no-op ;
- `Bus::note_audio_write(write)` et `Bus::drain_audio_writes(&mut S)`,
  toutes deux **no-op par défaut** (bus de test inchangés) ;
- constantes `TMNCNT_L_BASE`, `TMNCNT_H_BASE`, `TIMER_ENABLE_MASK`,
  `TIMER_PRESCALER_MASK`.

`gba-mem` possède la file sérialisable et émet à l'écriture I/O ; l'hôte
appelle `drain_audio_writes(&mut apu)` à un point déterministe avant
`Apu::step` ; `gba-apu` implémente `AudioWriteSink` en délégant à son
`write16` existant. Aucune dépendance `gba-mem` ↔ `gba-apu`, aucun `dyn`,
aucune échéance déplacée — le pont ne modifie pas le modèle de cycles.

### `gba-mem` + `gba-apu` (S4-08)

- `MemoryMap` émet la notification sur toute écriture I/O dans
  `0x04000100..=0x0400010F` (demi-mot ou octet), sans changer ses propres
  compteurs/waitstates ;
- `Apu` consomme la notification via son `write16` existant ; aucun changement
  de `Apu::step`, de cadence PSG ou du modèle de cycles.

### `gba-app` (S3-07) — `@dev-media`

- une seule copie de l'image par frame (mise à jour de la texture sans
  `image.clone()` redondant) ;
- commentaire de `App::run` exact sur la perte d'état après `std::mem::take` ;
- aucun changement de l'API headless, de la normalisation F-A ni de l'horloge
  réelle confinée à l'adaptateur.

### `gba-cpu` (S2-23) — `@dev-core`

- `ADC`, `SBC`, `RSC` avec `S=1` : C entrant, drapeaux N/Z/C après opération,
  dérivés de GBATEK « ARM7TDMI Instruction Set » et de la table
  `roms/mgba-suite/src/carry.c` (valeurs attendues avec numéro de ligne) ;
- aucun special-casing de `suite.gba`, PC ou `KEY_A`, aucun ajustement de score.

## Contrats attendus (écrits par `@qa-reviewer` avant tout code)

1. **S4-08** — notification émise pour les 8 offsets `TMnCNT_*`, aucun effet
   sur les bus de test, état sérialisable (aller-retour serde), FIFO A/B
   alimentées après écriture du timer maître ; non-régression `mem_io_read`,
   `mem_map`, `apu_fifo`.
2. **S3-07** — gardes de non-régression GUI/headless/F-A inchangées ; contrôle
   de structure sur l'absence de double `clone()` ; aucun test modifié hors
   mise à jour documentaire de l'en-tête `app_gui.rs`.
3. **S2-23** — vecteurs de `carry.c` (31 scénarios × ADC/SBC/RSC) copiés avec
   numéro de ligne, RED prouvé par binaire ; Timing et tests CPU existants verts.

## Critères d'acceptation de la vague W7

- Une seule PR de contrats (`test/w7-contracts`) fusionnée par l'humain avant
  tout code ; une seule PR d'intégration (`integ/w7`) fusionnée en
  merge-commit par l'humain.
- `gate.sh` = 0 rejoué par l'orchestrateur sur chaque branche de ticket avec
  `GBA_DIFF_BASE=integ/w7`, puis `check-perimeter.sh` = 0, puis verdict 14
  suites avant chaque `git merge --no-ff` (S2-23 est le seul ticket de verdict).
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté par une
  branche d'implémentation, aucun ajustement empirique (décision CP S2-17).
- Verdict sans régression ; LEDGER régénéré une seule fois depuis les journaux
  réels.
- Worktrees et branches de ticket supprimés juste après leur fusion dans la
  vague.

## Audit final

`@qa-reviewer` : **APPROVE WITH COMMENTS** — aucune assertion affaiblie hors la
révision QA #113 approuvée par porte humaine, aucun calage empirique ni
special-casing, pont ADR-007 sérialisable, correction du bit V dérivée du
complément à deux, verdict sans régression et PC final stable. Toutes les
portes sont vertes ; le verdict est mesuré séparément de `gate.sh`. Deux
commentaires non bloquants, à traiter en W8 :

- **[LOW]** les en-têtes de `tests/apu_bus_wiring.rs` et `tests/cpu_carry.rs`
  affirment encore que les contrats portent `#[ignore = "WIP"]` alors qu'ils
  sont réarmés : correction documentaire par `@qa-reviewer` uniquement.
- **[LOW / dette W8]** aucun appel de production à
  `bus.drain_audio_writes(&mut apu)` n'existe encore (le noyau `App` ne porte
  ni bus ni APU) : le point d'appel hôte déterministe, avant `Apu::step`, est
  à livrer avec un contrat TDD (ordre FIFO, livraison unique, zéro cycle).
- **[dette documentaire]** le commentaire de routage SIO dans
  `crates/gba-mem/src/map.rs` reste à reformuler (masques dérivés de mGBA,
  valeurs validées par l'oracle `sio-read.c`).
- Non relancés : Multiply long (C/V non significatifs d'après GBATEK/mGBA) et
  SIO timing (sans contrat matériel préalable). Aucun ajustement empirique.
