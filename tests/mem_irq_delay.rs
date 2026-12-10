//! Tests d'acceptation de la **latence de dispatch IRQ** (S2-18 lot A,
//! ADR-004 §3, bullet « latence de dispatch IRQ »).
//!
//! Périmètre `@qa-reviewer`. Spec exécutable (étape 2 du pipeline, branche
//! `test/mem-irq-delay`) : les quatre contrats ci-dessous étaient **RED** sur
//! cette base (livrés en PR #49) et sont restés `#[ignore = "WIP"]` jusqu'à
//! l'implémentation `feat/mem-irq-delay` (PR #51), qui les a activés. Ils ne
//! verrouillent que du **comportement
//! observable** via les deux prédicats **ajoutés au contrat** (défaut neutre
//! = délégation immédiate) :
//!
//! - [`Bus::irq_dispatchable`] — la **ligne** (`IME && (IE & IF)`) *et*
//!   l'échéance de dispatch dues ;
//! - [`Bus::wake_dispatchable`] — l'**échéance** due (ligne indifférente).
//!
//! ## Origine matérielle (mGBA)
//!
//! mGBA ne dispatche pas une IRQ au cycle de la levée. `GBATestIRQ`
//! (`src/gba/gba.c` L591-597) programme l'événement `irqEvent` à
//! `GBA_IRQ_DELAY − cyclesLate` (`GBA_IRQ_DELAY = 7`, L28) **seulement s'il
//! n'est pas déjà programmé** (`mTimingIsScheduled`) ; à l'échéance,
//! `_triggerIRQ` (L1035-1047) réveille la halte puis re-teste `IE & IF` et
//! n'entre en IRQ que si `IME && !CPSR.i`.
//!
//! Règles d'armement retenues par l'ADR :
//! - **levée matérielle** (`set_interrupt_flag` : Timer/HBlank/VBlank/VCount/
//!   DMA) → échéance = cycle de levée **+ 7** ;
//! - **écriture `IE`/`IF`/`IME`** → échéance = cycle de l'écriture **+ 6**
//!   (`GBATestIRQ(gba, 1)` : le cycle du store est déjà consommé) ;
//! - **pas de ré-armement** tant que `now < échéance` (mGBA
//!   `mTimingIsScheduled`) ; une échéance expirée vaut « consommée » ;
//! - une **extinction** de `IE & IF` n'annule pas l'échéance : le **réveil**
//!   a lieu quand même (`wake_dispatchable`), seule l'**entrée** IRQ est
//!   annulée (`irq_dispatchable` exige la ligne).
//!
//! ## Ancres
//!
//! Le premier VBlank tombe à `cycle_vblank() = 160 × 1232 = 197 120` cycles
//! (`VISIBLE_SCANLINES` × `CYCLES_PER_SCANLINE`, mêmes constantes que
//! `tests/mem_irq.rs`). Toutes les positions ci-dessous sont exprimées par
//! rapport à cette ancre : **197 126 = +6**, **197 127 = +7**.
//!
//! ## Table des contrats
//!
//! | Contrat | Ce qu'il prouve | Assertion centrale |
//! | :--- | :--- | :--- |
//! | **A1** `une_levee_materielle_nest_dispatchable_qu_a_sept_cycles` | `+7` pour une levée matérielle **et** latch immédiat | `irq_pending()` vrai à 197 120 ; `irq_dispatchable()` faux à 197 120 et 197 126, vrai à 197 127 |
//! | **A2** `aucun_re_armement_pendant_une_echeance_en_cours` | `mTimingIsScheduled` (pas de ré-armement) | après ré-écriture d'`IE` à 197 123, dispatchable faux à 197 126, vrai à 197 127 (un ré-armement naïf donnerait 197 129) |
//! | **A3** `une_ecriture_d_ie_arme_a_six_cycles` | distinction **écriture** (`+6`) / **hardware** (`+7`) | `IE = 0` → ligne nulle à 197 120 ; `write16(IE, 1)` à 197 120 → faux à 197 125, vrai à 197 126 |
//! | **A4** `le_reveil_halt_depend_de_l_echeance` | budget de réveil **+7** (base annulée) | même `swi Halt` : `cycles_b − cycles_a == 7` (échéance expirée vs échéance à venir) |
//!
//! Journal RED historique (non rejoué) — exécution de l'époque :
//! `cargo test --test mem_irq_delay -- --ignored --nocapture`. L'attribut WIP
//! a été retiré par la PR d'implémentation `feat/*`
//! (`docs/workflow/git-workflow.md` §3) : les contrats sont armés et verts
//! depuis la livraison.

use gba_core::{Bus, CYCLES_PER_SCANLINE, Machine, VISIBLE_SCANLINES};
use gba_cpu::{Cpu, FLAG_I};
use gba_mem::MemoryMap;

// Registres I/O (même repère que tests/mem_irq.rs et tests/cpu_swi_halt.rs).
const DISPSTAT: u32 = 0x0400_0004;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;

/// Enable IRQ VBlank (DISPSTAT bit 3).
const ENABLE_VBLANK: u16 = 0x0008;

/// `SWI Halt` (0x02) en ARM — convention bits 16:23 (GBATEK).
const SWI_HALT: u32 = 0xEF02_0000;

/// Cycle du premier VBlank (ligne 160) : `160 × 1232 = 197 120`.
fn cycle_vblank() -> u64 {
    u64::from(VISIBLE_SCANLINES) * CYCLES_PER_SCANLINE
}

/// Carte prête pour le VBlank : source `DISPSTAT` activée, `IE = 1`,
/// `IME = 1`. Au repos, aucune échéance n'est armée (ligne nulle).
fn carte_pret_pour_vblank() -> MemoryMap {
    let mut map = MemoryMap::new();
    map.write16(DISPSTAT, ENABLE_VBLANK);
    map.write16(IE, 0x0001); // IE0 : VBlank
    map.write32(IME, 1);
    map
}

/// Machine ARM exécutant un **unique** `SWI` posé en tête de ROM
/// (`ROM_BASE`), sur `MemoryMap` (réveil matériel — style
/// `tests/cpu_swi_halt.rs`).
fn machine_swi(swi: u32) -> Cpu<MemoryMap> {
    // Boucle explicite : depuis S2-10 une ROM qui déborde de son image lit le
    // bus cartouche (formule hors bornes) — plus de nop-slide de zéros.
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    rom[0..4].copy_from_slice(&swi.to_le_bytes());
    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu
}

/// Configure la source d'interruption (`DISPSTAT`), `IE` et `IME` sur la
/// carte de la machine (même montage que `tests/cpu_swi_halt.rs`).
fn configure_source(cpu: &mut Cpu<MemoryMap>, source: u16, ie: u16, ime: u32) {
    cpu.bus_mut().write16(DISPSTAT, source);
    cpu.bus_mut().write16(IE, ie);
    cpu.bus_mut().write32(IME, ime);
}

// ============================================================================
// A1 — une levée matérielle n'est dispatchable qu'à +7
// ============================================================================

/// **A1** : carte prête VBlank (`DISPSTAT` bit 3, `IE = 1`, `IME = 1`).
/// Juste après `tick(197 120)`, la **ligne** est déjà haute (`irq_pending`,
/// latch immédiat) mais le **dispatch** ne l'est pas : l'échéance vaut
/// `197 120 + 7 = 197 127`. Il reste faux à `+6` (197 126) et ne devient vrai
/// qu'à `+7` (197 127).
#[test]
fn une_levee_materielle_nest_dispatchable_qu_a_sept_cycles() {
    let mut map = carte_pret_pour_vblank();
    map.tick(cycle_vblank()); // 197 120 : VBlank, échéance = 197 127

    // Latch immédiat : `IF` est posé au cycle de la levée, la ligne tombe
    // tout de suite (contrat `irq_pending` inchangé).
    assert_eq!(
        u8::from(map.irq_pending()),
        1,
        "la ligne (IME && IE & IF) est un latch IMMÉDIAT à 197 120"
    );
    assert_eq!(map.read16(IF) & 0x0001, 0x0001, "IF0 posé par le VBlank");

    // Dispatch différé : +7. Le défaut actuel du trait délègue à la ligne et
    // rend vrai dès 197 120 → c'est le RED attendu.
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        0,
        "levée matérielle : dispatch non dû à 197 120 (échéance 197 127)"
    );

    map.tick(6); // 197 126
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        0,
        "toujours pas dû à +6 (197 126) — la latence est de 7, pas de 6"
    );

    map.tick(1); // 197 127
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        1,
        "dû à +7 (197 127) : l'échéance de la levée matérielle est atteinte"
    );
}

// ============================================================================
// A2 — aucun ré-armement pendant une échéance en cours
// ============================================================================

/// **A2** : une levée à 197 120 arme l'échéance 197 127. Une **ré-écriture
/// identique** d'`IE` à 197 123 ne doit **pas** ré-armer (mGBA
/// `mTimingIsScheduled` déjà programmé) : l'échéance reste 197 127, et non
/// `197 123 + 6 = 197 129`. Le dispatch est donc faux à 197 126 puis vrai à
/// 197 127.
#[test]
fn aucun_re_armement_pendant_une_echeance_en_cours() {
    let mut map = carte_pret_pour_vblank();
    map.tick(cycle_vblank()); // 197 120 : échéance armée à 197 127
    map.tick(3); // 197 123

    // Ré-écriture identique de `IE` (mGBA `GBATestIRQ(gba, 1)`) : l'événement
    // est DÉJÀ programmé, il ne doit pas être repoussé.
    map.write16(IE, 0x0001);
    assert_eq!(
        map.read16(IE) & 0x0001,
        0x0001,
        "prérequis : IE0 toujours activé"
    );

    map.tick(3); // 197 126
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        0,
        "pas dû à 197 126 (l'échéance d'origine, 197 127, n'est pas repoussée)"
    );

    map.tick(1); // 197 127
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        1,
        "dû à 197 127 : un ré-armement naïf aurait donné 197 129 (mTimingIsScheduled)"
    );
}

// ============================================================================
// A3 — une écriture d'IE arme à +6 (et non +7)
// ============================================================================

/// **A3** : VBlank armé côté `DISPSTAT`, mais `IE = 0` au moment de la
/// levée : `IF0` est posé, la **ligne** reste nulle (`irq_pending` faux), et
/// aucune échéance n'est armée (pas de `IE & IF`). L'écriture `IE = 1` à
/// 197 120 arme alors l'échéance à **`+6` = 197 126** (`GBATestIRQ(gba, 1)`,
/// le cycle du store déjà consommé) : le dispatch est faux à 197 125 et vrai
/// à 197 126. Une implémentation à `+7` échouerait à 197 126.
#[test]
fn une_ecriture_d_ie_arme_a_six_cycles() {
    let mut map = MemoryMap::new();
    map.write16(DISPSTAT, ENABLE_VBLANK);
    map.write16(IE, 0x0000); // IE = 0 : la ligne reste nulle à la levée
    map.write32(IME, 1);

    map.tick(cycle_vblank()); // 197 120 : IF0 posé, aucune échéance armée
    assert_eq!(
        map.read16(IF) & 0x0001,
        0x0001,
        "prérequis : IF0 posé par le VBlank malgré IE = 0"
    );
    assert_eq!(
        u8::from(map.irq_pending()),
        0,
        "ligne nulle à la levée (IE = 0) — le latch seul ne suffit pas"
    );
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        0,
        "pas de dispatch sans ligne (IE = 0)"
    );

    // L'écriture d'IE rend la ligne non nulle : elle arme (+6) à 197 126.
    map.write16(IE, 0x0001);
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        0,
        "écriture IE : dispatch non dû immédiatement (échéance 197 126)"
    );

    map.tick(5); // 197 125
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        0,
        "toujours pas dû à +5 (197 125)"
    );

    map.tick(1); // 197 126
    assert_eq!(
        u8::from(map.irq_dispatchable()),
        1,
        "dû à +6 (197 126) : une écriture d'IE arme à 6, pas à 7"
    );
}

// ============================================================================
// A4 — le réveil Halt dépend de l'échéance (delta exact de 7)
// ============================================================================

/// Exécute un `swi Halt` sur une machine fraîche, après avoir levé le VBlank
/// à `cycle_vblank()` puis attendu `attente_avant` cycles supplémentaires.
/// Retourne `(cycles consommés, t0, t1)` du scheduler.
///
/// Le montage est **identique** dans les deux runs de A4 : seule la position
/// du SWI par rapport à l'échéance change — `IME = 0` (aucune entrée IRQ),
/// `CPSR.I` libre (indifférent au réveil), `IF0` posé par le VBlank.
fn halt_apres_vblank(attente_avant: u64) -> (u64, u64, u64) {
    let mut cpu = machine_swi(SWI_HALT);
    configure_source(&mut cpu, ENABLE_VBLANK, 0x0001, 0); // IME = 0
    cpu.registers_mut().set_flag(FLAG_I, false);

    assert_eq!(
        cpu.bus_mut().read16(IF) & 0x0001,
        0,
        "prérequis : IF propre avant la levée"
    );

    cpu.bus_mut().tick(cycle_vblank()); // 197 120 : VBlank, échéance = 197 127
    assert_eq!(
        cpu.bus_mut().read16(IF) & 0x0001,
        0x0001,
        "prérequis : IF0 posé par le VBlank (réveil possible)"
    );

    if attente_avant > 0 {
        cpu.bus_mut().tick(attente_avant);
    }

    let t0 = cpu.bus().scheduler().now();
    let cycles = cpu.step_instruction();
    let t1 = cpu.bus().scheduler().now();
    (cycles, t0, t1)
}

/// **A4** : deux exécutions du **même** `swi Halt` (0x02), sur une machine
/// fraîche à chaque run (`IE = 1`, `IME = 0`, `CPSR.I` libre, `IF0` posé par
/// le VBlank), la seule différence étant le **moment du Halt** :
///
/// - **(a)** VBlank à 197 120 puis `tick(7)` → le Halt démarre à 197 127,
///   l'échéance (197 127) est **déjà expirée** : attente attendue **0** ;
/// - **(b)** VBlank à 197 120 puis le Halt **immédiatement** → échéance à
///   `+7` : attente attendue **7**.
///
/// La base du SWI s'annule par différence : `cycles_b − cycles_a == 7`.
/// L'assertion ne dépend donc **pas** du coût absolu du SWI (couvert par
/// `tests/cpu_swi_cycles.rs`). La comptabilité S2-16 (`t1 − t0 == cycles`)
/// est vérifiée dans chaque run.
#[test]
fn le_reveil_halt_depend_de_l_echeance() {
    // (a) échéance déjà expirée au moment du SWI : réveil immédiat.
    let (cycles_a, t0_a, t1_a) = halt_apres_vblank(7);
    assert_eq!(
        t1_a - t0_a,
        cycles_a,
        "run (a) : scheduler avancé exactement du total renvoyé par step_instruction"
    );

    // (b) échéance encore à venir (+7) au moment du SWI : le Halt doit
    //     consommer exactement le budget de dispatch.
    let (cycles_b, t0_b, t1_b) = halt_apres_vblank(0);
    assert_eq!(
        t1_b - t0_b,
        cycles_b,
        "run (b) : scheduler avancé exactement du total renvoyé par step_instruction"
    );

    // Base du SWI annulée : l'écart mesure le seul budget de réveil. Sur le
    // défaut du trait (`wake_pending` immédiat), les deux runs valent la
    // base → écart 0, c'est le RED attendu.
    assert_eq!(
        cycles_b - cycles_a,
        7,
        "réveil lié à l'échéance : +7 quand elle est à venir, 0 quand elle est expirée"
    );
}
