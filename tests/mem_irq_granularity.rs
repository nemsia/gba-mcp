//! Tests d'acceptation de la **granularité exacte des levées d'IRQ**
//! (S2-16b, ADR-004 §3, bullet « Révision post-mesure du lot A — décision
//! (ii) et granularité exacte »).
//!
//! Périmètre `@qa-reviewer`. Spec exécutable (étape 2 du pipeline, branche
//! `test/mem-irq-granularity`) : **G1-G5 ont été activés** par la PR
//! d'implémentation `feat/mem-irq-granularity` (§3 de
//! `docs/workflow/git-workflow.md`). **G6 est ajouté actif** par la revue de
//! la PR #53 (finding A) : il était **RED** avant `fbb1298`, puis **GREEN**
//! après le recalage de la phase à la fin de l'instruction par `@dev-core`.
//! La revue a corrigé le montage lui-même (l'opcode d'activation valait
//! `#0x41`, sans le bit `ENABLE` 0x80 : le timer n'était jamais activé).
//!
//! ## Origine matérielle (mGBA)
//!
//! Le lot A arme une levée à **`fin de chunk + 7`** (décision (i)) : un
//! `set_interrupt_flag` appelé depuis `advance_time` ne connaît que
//! `scheduler.now()` à la fin du chunk, pas le cycle exact de l'événement.
//! mGBA, lui, programme `GBA_IRQ_DELAY − cyclesLate` :
//!
//! - `GBATimerUpdate` (`src/gba/timer.c`) passe son `cyclesLate` à
//!   `GBARaiseIRQ` → `GBATestIRQ(cyclesLate)` (`src/gba/gba.c` L591-597)
//!   programme l'événement à `GBA_IRQ_DELAY − cyclesLate` (`GBA_IRQ_DELAY =
//!   7`), soit **`at + 7`** avec `at = now − cyclesLate` ;
//! - `GBATestIRQ` ne reprogramme **que si** `mTimingIsScheduled` est faux :
//!   une échéance en cours n'est jamais repoussée ;
//! - `GBATimerUpdateRegister` aligne l'horloge sur des **frontières
//!   absolues** (`currentTime &= ~((1 << prescaleBits) − 1)`) : à
//!   l'activation, le premier incrément tombe sur la **prochaine frontière
//!   absolue** du préscaleur, pas `prescaler` cycles après l'activation.
//!
//! ## Ordre de consommation intercalée (spec S2-16b)
//!
//! `advance_time` doit : avancer le `Scheduler` ; calculer les levées
//! Timer (offsets exacts) et les événements PPU dus (`at`) ; les fusionner
//! par `at` croissant ; pour chaque levée : **consommer d'abord** toute
//! échéance `deadline <= at`, **puis** poser `IF` et armer `at + 7` ; à la
//! fin, consommer `deadline <= now`. Sans cette consommation **intercalée**,
//! un premier événement (HBlank à 960) armerait 967, le second (VBlank à
//! 197 120) verrait encore une échéance et ne ré-armerait pas : le contrat
//! A1 de `tests/mem_irq_delay.rs` serait cassé.
//!
//! ## Ancres
//!
//! `cycle_vblank() = 160 × 1232 = 197 120` (mêmes constantes que
//! `tests/mem_events.rs`) ; `HBlank` de la ligne `n` à
//! `n × 1232 + (1232 − 272) = n × 1232 + 960`.
//!
//! ## Table des contrats
//!
//! | Contrat | Ce qu'il prouve | Assertion centrale |
//! | :--- | :--- | :--- |
//! | **G1** `un_vblank_depasse_par_le_chunk_est_du` | échéance `at + 7` pour VBlank | `tick(197 150)` : `irq_dispatchable()` vrai (échéance 197 127 ≤ 197 150) |
//! | **G2** `un_overflow_timer_depasse_par_le_chunk_est_du` | échéance `at + 7` pour Timer | `tick(400)` : `IF3` posé, `irq_dispatchable()` vrai (échéance ~263 ≤ 400) |
//! | **G3** `prescaler_64_est_aligne_sur_les_frontieres_absolues` | alignement absolu mGBA | activation à 5, `TM0CNT_L == 1` à 64 (phase relative actuelle : 0) |
//! | **G4** `deux_levees_dans_un_chunk_sont_consommees_de_facon_intercalee` | consommation intercalée | `tick(3000)` : HBlanks à 960/2192, `irq_dispatchable()` vrai |
//! | **G5** `cascade_timer_irq_depassee_par_le_chunk_est_due` | cascade + `at + 7` | `tick(400)` : 128ᵉ débordement de TM0 au cycle 256, `irq_dispatchable()` vrai |
//! | **G6** `activation_par_strh_en_prescaler_64_suit_la_frontiere_absolue` | phase calée sur la **fin** d'instruction (finding A, PR #53) | `STRH` d'activation en `/64` (`#0x81` = ENABLE | /64) : `TM0CNT_L == 1` à la frontière absolue 64 — GREEN sur `fbb1298` ; RED mesuré **0** à 64 et **1** à 128 sur `2f4ce92` (phase prise au **début** de l'instruction) |
//!
//! ## G6 — finding A de l'audit PR #53
//!
//! Le recalage absolu du préscaleur est pris à `scheduler.now()` **pendant**
//! l'exécution de l'instruction d'activation : `now` vaut alors le **début**
//! de l'instruction, alors que l'écriture est le **dernier temps** de celle-ci
//! (`timer_recharge_pending`). La phase doit être recalée sur la **fin** de
//! l'instruction (au moment où `timer_recharge_pending` est consommé) :
//! `timer_fraction = scheduler.now() % prescaler`, avec `now` = fin.
//!
//! Montage mesuré (instructions ARM en ROM, coûts `MOV = 6`, `STRH = 9`) :
//! `MOV`/`ADD`/`MOV`/`STRH`/`MOV` amènent `now = 33` au début de la `STRH`
//! d'activation ; celle-ci coûte **9** cycles et se termine à
//! **`t_activation = 42`**. En `/64`, la prochaine frontière **absolue** est
//! **64** : la phase attendue est `42 % 64 = 42` (premier incrément 22 cycles
//! après 42 → **64**), d'où `TM0CNT_L == 1` à 64. L'ancienne phase
//! (`now = 33` au début) donne `33 % 64 = 33` (premier incrément 31 cycles
//! après 42 → **73**) : `TM0CNT_L == 0` à 64 — c'est le RED.
//!
//! **Valeurs mesurées** (opcode d'activation corrigé en `#0x81`, sans quoi
//! le bit `ENABLE` 0x80 manquait et le timer ne comptait jamais) :
//!
//! - **RED** sur `2f4ce92` (avant le correctif `fbb1298`) : `TM0CNT_L == 0`
//!   à 64 et `== 1` à 128 (fronts à 73 puis 137) ;
//! - **GREEN** sur `fbb1298` (+ correctif QA) : `TM0CNT_L == 1` à 64 et
//!   `== 2` à 128 (fronts à 64 puis 128), **6/6** tests du fichier.
//!
//! Exécution : `cargo test --test mem_irq_granularity` (G1-G6 verts, aucun
//! `#[ignore]`).

mod common;

use common::FlatBus;
use gba_core::{Bus, CYCLES_PER_HBLANK, CYCLES_PER_SCANLINE, Machine, VISIBLE_SCANLINES};
use gba_cpu::Cpu;
use gba_mem::MemoryMap;

// Registres I/O (même repère que `tests/mem_irq_delay.rs`, `tests/mem_timers.rs`).
const DISPSTAT: u32 = 0x0400_0004;
const T0_L: u32 = 0x0400_0100;
const T0_H: u32 = 0x0400_0102;
const T1_L: u32 = 0x0400_0104;
const T1_H: u32 = 0x0400_0106;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;

/// Enable IRQ VBlank (`DISPSTAT` bit 3).
const ENABLE_VBLANK: u16 = 0x0008;
/// Enable IRQ HBlank (`DISPSTAT` bit 4).
const ENABLE_HBLANK: u16 = 0x0010;

/// `TMxCNT_H` : timer actif.
const ENABLE: u16 = 0x0080;
/// `TMxCNT_H` : débordement → `IF` bit `3 + n`.
const IRQ: u16 = 0x0040;
/// `TMxCNT_H` : horloge = débordements du timer précédent.
const CASCADE: u16 = 0x0004;
/// `TMxCNT_H` bits 0-1 = 1 → préscaleur **64** (GBATEK : 0 = /1, 1 = /64,
/// 2 = /256, 3 = /1024).
const PRESCALER_64: u16 = 0x0001;

/// Cycle du premier VBlank (ligne 160) : `160 × 1232 = 197 120`.
fn cycle_vblank() -> u64 {
    u64::from(VISIBLE_SCANLINES) * CYCLES_PER_SCANLINE
}

/// Cycle du HBlank de la ligne `line` : `line × 1232 + 960`.
fn cycle_hblank(line: u64) -> u64 {
    line * CYCLES_PER_SCANLINE + (CYCLES_PER_SCANLINE - CYCLES_PER_HBLANK)
}

/// Carte prête pour le VBlank : `DISPSTAT` bit 3, `IE = 1`, `IME = 1`.
fn carte_pret_pour_vblank() -> MemoryMap {
    let mut map = MemoryMap::new();
    map.write16(DISPSTAT, ENABLE_VBLANK);
    map.write16(IE, 0x0001); // IE0 : VBlank
    map.write32(IME, 1);
    map
}

// ============================================================================
// G1 — une levée VBlank dépassée par le chunk est due
// ============================================================================

/// **G1** : `DISPSTAT` bit 3, `IE = 1`, `IME = 1`. Le VBlank tombe à
/// **197 120**, la spec arme l'échéance à **`197 120 + 7 = 197 127`**.
/// Un **seul** `tick(197 150)` va 30 cycles plus loin : l'échéance est donc
/// **consommée pendant le chunk** → `irq_dispatchable()` vrai.
///
/// RED constaté à la rédaction, avant le correctif (décision (i)) : `record()`
/// ne connaissait que la fin du chunk et armait `197 150 + 7 = 197 157` →
/// `irq_dispatchable()` était faux.
#[test]
fn un_vblank_depasse_par_le_chunk_est_du() {
    let mut map = carte_pret_pour_vblank();
    let vblank = cycle_vblank();
    map.tick(vblank + 30); // 197 150

    assert_eq!(
        map.read16(IF) & 0x0001,
        0x0001,
        "prérequis : IF0 posé par le VBlank à 197 120"
    );
    assert_eq!(
        u8::from(map.irq_pending()),
        1,
        "ligne haute (IME && IE & IF) : latch immédiat, indépendant de l'échéance"
    );
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        1,
        "levée à 197 120 -> échéance spec 197 127 (= levée + 7) <= 197 150 : \
         consommée DANS le chunk. RED actuel : fin de chunk + 7 = 197 157 -> faux"
    );
}

// ============================================================================
// G2 — un overflow Timer dépassé par le chunk est dû
// ============================================================================

/// **G2** : `TM0CNT_L = 0xFF00` (recharge), `TM0CNT_H = ENABLE | IRQ`
/// (préscaleur /1) à l'instant 0, **hors instruction** ; `IE = 8`,
/// `IME = 1`. Le débordement a lieu au cycle **256** (`0x1_0000 − 0xFF00`),
/// l'échéance spec vaut **`256 + 7 = 263`**. `tick(400)` la dépasse → le
/// dispatch est dû.
///
/// RED constaté à la rédaction, avant le correctif : le débordement n'était
/// constaté qu'en fin de chunk et armait `400 + 7 = 407` →
/// `irq_dispatchable()` était faux.
#[test]
fn un_overflow_timer_depasse_par_le_chunk_est_du() {
    let mut map = MemoryMap::new();
    map.write16(T0_L, 0xFF00); // recharge : premier débordement à 256 cycles
    map.write16(T0_H, ENABLE | IRQ); // préscaleur /1 + IRQ
    map.write16(IE, 0x0008); // IE3 : Timer0
    map.write32(IME, 1);

    let overflow = 0x1_0000_u64 - 0xFF00; // 256
    map.tick(400);

    assert_eq!(
        map.read16(IF) & 0x0008,
        0x0008,
        "prérequis : IF3 posé par le débordement Timer0"
    );
    assert_eq!(
        u8::from(map.irq_pending()),
        1,
        "ligne haute (IME && IE & IF) après la levée"
    );
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        1,
        "débordement à {overflow} -> échéance spec {} (= levée + 7) <= 400 : \
         consommée DANS le chunk. RED actuel : fin de chunk + 7 = 407 -> faux",
        overflow + 7
    );
}

// ============================================================================
// G3 — alignement absolu du préscaleur (mGBA GBATimerUpdateRegister)
// ============================================================================

/// **G3** : alignement **absolu** de l'horloge du préscaleur, comme mGBA
/// `GBATimerUpdateRegister` (`currentTime &= ~((1 << prescaleBits) − 1)`,
/// `lastEvent` recadré sur la frontière courante à l'activation).
///
/// Montage : `TM0CNT_L = 0` ; `tick(5)` (now = 5) ; activation
/// `TM0CNT_H = ENABLE | PRESCALER_64` (bits 0-1 = **1**, GBATEK /64) ;
/// la prochaine frontière **absolue** de 64 est **64**. À now = 63,
/// `TM0CNT_L == 0` (les deux sémantiques sont d'accord) ; à now = 64 il
/// vaut **1** (spec) — la phase **relative** actuelle (`timer_fraction = 59`,
/// `59 / 64 = 0`) donne **0**, c'est le RED. À now = 128, spec **2** vs
/// relatif **1**.
#[test]
fn prescaler_64_est_aligne_sur_les_frontieres_absolues() {
    let mut map = MemoryMap::new();
    map.write16(T0_L, 0x0000);
    map.tick(5); // now = 5
    assert_eq!(map.scheduler().now(), 5, "prérequis : activation à now = 5");

    map.write16(T0_H, ENABLE | PRESCALER_64);

    map.tick(58); // now = 63
    assert_eq!(map.scheduler().now(), 63, "prérequis : now = 63");
    assert_eq!(
        map.read16(T0_L),
        0,
        "aucune frontière absolue (64) franchie avant 63"
    );

    map.tick(1); // now = 64
    assert_eq!(
        map.read16(T0_L),
        1,
        "mGBA GBATimerUpdateRegister : première incrémentation à la frontière \
         ABSOLUE 64 (activation à 5). RED actuel (phase relative, \
         timer_fraction = 59) : 0"
    );

    map.tick(64); // now = 128
    assert_eq!(
        map.read16(T0_L),
        2,
        "frontière absolue 128 : spec 2. RED actuel (phase relative) : 1"
    );
}

// ============================================================================
// G4 — deux levées dans un même chunk : consommation intercalée
// ============================================================================

/// **G4** : `DISPSTAT` bit 4 (HBlank IRQ), `IE = 2`, `IME = 1`.
/// `tick(3000)` couvre **deux** HBlanks : cycle **960** et cycle **2192**
/// (`960 + 1232`).
///
/// Spec (consommation intercalée) : la 1ʳᵉ levée arme `960 + 7 = 967`,
/// **consommée** à la 2ᵉ levée (2192 ≥ 967) ; la 2ᵉ arme `2192 + 7 = 2199`,
/// consommée en fin de chunk (3000 ≥ 2199) → `irq_dispatchable()` vrai.
///
/// RED constaté à la rédaction, avant le correctif : les deux levées étaient
/// enregistrées à 3000 (fin de chunk), la 1ʳᵉ armait `3000 + 7 = 3007`, la 2ᵉ
/// ne ré-armait pas (`mTimingIsScheduled`) → `irq_dispatchable()` était faux.
#[test]
fn deux_levees_dans_un_chunk_sont_consommees_de_facon_intercalee() {
    let mut map = MemoryMap::new();
    map.write16(DISPSTAT, ENABLE_HBLANK);
    map.write16(IE, 0x0002); // IE1 : HBlank
    map.write32(IME, 1);

    let premiere = cycle_hblank(0);
    let seconde = cycle_hblank(1);
    assert_eq!(premiere, 960, "prérequis : HBlank de la ligne 0");
    assert_eq!(seconde, 2_192, "prérequis : HBlank de la ligne 1");

    map.tick(3_000);

    assert_eq!(
        map.read16(IF) & 0x0002,
        0x0002,
        "prérequis : IF1 posé par les HBlanks"
    );
    assert_eq!(
        u8::from(map.irq_pending()),
        1,
        "ligne haute (IME && IE & IF) après les deux levées"
    );
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        1,
        "1ʳᵉ levée à {premiere} -> échéance {} consommée à la 2ᵉ ({seconde}) ; \
         la 2ᵉ arme {} consommée à 3000. RED actuel : les deux levées sont \
         vues à 3000 -> échéance 3007 -> faux",
        premiere + 7,
        seconde + 7
    );
}

// ============================================================================
// G5 — cascade : l'IRQ du Timer1 est due après le chunk
// ============================================================================

/// **G5** : cascade. `TM0CNT_L = 0xFFFE` (débordement tous les **2**
/// cycles), `TM0CNT_H = ENABLE` (préscaleur /1, sans IRQ) ; `TM1CNT_L =
/// 0xFF80` (recharge), `TM1CNT_H = ENABLE | CASCADE | IRQ`, `IE = 0x10`
/// (Timer1), `IME = 1`. Chaque débordement de TM0 incrémente TM1 : le
/// **128ᵉ** tombe au cycle **256** (`128 × 2`), donc l'échéance spec vaut
/// **`256 + 7 = 263`**. `tick(400)` la dépasse → dispatch dû.
///
/// RED constaté à la rédaction, avant le correctif : TM1 était simulé en bloc
/// à la fin du chunk, l'IRQ était armée à `400 + 7 = 407` →
/// `irq_dispatchable()` était faux. (Montage retenu : il est stable — le
/// compteur de TM1 ne dépend que de `overflows[0]`, et la recharge 0xFF80
/// garantit un unique débordement dans le chunk.)
#[test]
fn cascade_timer_irq_depassee_par_le_chunk_est_due() {
    let mut map = MemoryMap::new();
    map.write16(T0_L, 0xFFFE); // déborde à 2, 4, 6, ... 400
    map.write16(T0_H, ENABLE); // /1, pas d'IRQ
    map.write16(T1_L, 0xFF80); // 128 incréments avant débordement
    map.write16(T1_H, ENABLE | CASCADE | IRQ);
    map.write16(IE, 0x0010); // IE4 : Timer1
    map.write32(IME, 1);

    // 128ᵉ débordement de TM0 (à 2 cycles) = cycle 256.
    let overflow_t1 = 128 * 2;
    map.tick(400);

    assert_eq!(
        map.read16(IF) & 0x0010,
        0x0010,
        "prérequis : IF4 posé par le débordement de Timer1"
    );
    assert_eq!(
        u8::from(map.irq_pending()),
        1,
        "ligne haute (IME && IE & IF) après la levée cascade"
    );
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        1,
        "TM1 déborde au cycle {overflow_t1} -> échéance spec {} <= 400 : \
         consommée DANS le chunk. RED actuel : fin de chunk + 7 = 407 -> faux",
        overflow_t1 + 7
    );
}

// ============================================================================
// G6 — phase absolue prise à la FIN de l'instruction d'activation (finding A)
// ============================================================================

/// Machine ARM chargée avec `code` en tête de ROM (style
/// `tests/mem_timer_granularity.rs` / `tests/cpu_swi.rs`).
fn machine(code: &[u32]) -> Cpu<FlatBus> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + code.len() * 4];
    for (index, word) in code.iter().enumerate() {
        let bytes = word.to_le_bytes();
        let start = index * 4;
        rom[start..start + 4].copy_from_slice(&bytes);
    }
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu
}

/// **G6** (finding A de l'audit PR #53) : l'alignement absolu du préscaleur
/// doit être pris à la **fin** de l'instruction d'activation, pas à son début.
///
/// `TM0CNT_L = 0x0000`, activation en préscaleur **/64** par une instruction
/// `STRH` (écriture = dernier temps de l'instruction, contrat C1). Le
/// préambule amène `now = 33` au **début** de la `STRH` d'activation ; son
/// coût (9 cycles) la termine à **`t_activation = 42`**. La frontière
/// absolue suivante est **64**. L'activation vaut `#0x81` (`ENABLE` 0x80 |
/// préscaleur /64 0x01) : sans le bit `ENABLE`, le timer ne compte jamais et
/// le test ne prouverait rien (finding A : l'ancien `#0x41` omettait 0x80).
///
/// Dérivation : la phase est l'écart au dernier front absolu du préscaleur,
/// prise à la **fin** de l'instruction ⇒ `42 % 64 = 42`, premier incrément
/// `64 − 42 = 22` cycles plus tard, donc **à 64** → `TM0CNT_L == 1` (GREEN
/// mesuré sur `fbb1298`).
/// L'ancienne implémentation (RED mesuré sur `2f4ce92`) prend `now = 33`
/// (début) ⇒ `33 % 64 = 33`, premier incrément `64 − 33 = 31` cycles plus
/// tard, donc à **73** → `TM0CNT_L == 0` à 64 (et **1** à 128, fronts 73/137,
/// contre **2** en GREEN, fronts 64/128).
#[test]
fn activation_par_strh_en_prescaler_64_suit_la_frontiere_absolue() {
    let mut cpu = machine(&[
        0xE3A0_0301, // mov r0, #0x04000000
        0xE280_0C01, // add r0, r0, #0x100    -> r0 = 0x04000100 (TM0CNT_L)
        0xE3A0_1000, // mov r1, #0
        0xE1C0_10B0, // strh r1, [r0]        -> TM0CNT_L = 0x0000 (éteint)
        0xE3A0_2081, // mov r2, #0x81        -> ENABLE (0x80) | préscaleur /64 (0x01)
        0xE1C0_20B2, // strh r2, [r0, #2]    -> activation (front montant)
        0xE1A0_5005, // mov r5, r5           -> instruction suivante
    ]);

    // Préambule : 5 instructions (6 + 6 + 6 + 9 + 6 = 33 cycles) -> now = 33.
    for _ in 0..5 {
        cpu.step_instruction();
    }
    assert_eq!(
        cpu.bus().scheduler().now(),
        33,
        "prérequis : la STRH d'activation DÉBUTE à now = 33 \
         (coût cumulé du préambule)"
    );

    cpu.step_instruction(); // la STRH d'activation : 9 cycles.
    let t_activation = cpu.bus().scheduler().now();
    assert_eq!(
        t_activation, 42,
        "prérequis : la STRH d'activation se TERMINE à 42 (33 + 9) — c'est \
         cette fin d'instruction, et non son début (33), qui fixe la phase"
    );

    // Avance jusqu'à la frontière absolue 64 (22 cycles après 42).
    cpu.bus_mut().tick(64 - t_activation);
    assert_eq!(
        cpu.bus().scheduler().now(),
        64,
        "prérequis : now = 64, frontière absolue du préscaleur /64"
    );
    assert_eq!(
        cpu.bus_mut().read16(T0_L),
        1,
        "phase recalculée à la FIN de l'instruction (42 % 64 = 42) : le \
         premier incrément tombe sur la frontière ABSOLUE 64. RED actuel \
         (phase prise au début, 33 % 64 = 33) : incrément à 73 -> 0 à 64"
    );

    // Contrôle de la frontière suivante : 128 -> 2 (fronts à 64 puis 128).
    // RED (phase 33) : fronts à 73 puis 137 -> 1 seul incrément avant 128.
    cpu.bus_mut().tick(64); // now = 128
    assert_eq!(
        cpu.bus_mut().read16(T0_L),
        2,
        "frontière absolue 128 : 2 fronts (64 puis 128) -> 2 ; RED : \
         premiers fronts à 73/137 -> 1"
    );
}
