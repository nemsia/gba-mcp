//! Contrats TDD — dette de la suite « Timer count-up » (W13), **re-dérivés**.
//!
//! Périmètre `@qa-reviewer` : `tests/w13_timer_countup.rs` uniquement. Aucune
//! implémentation, aucun calage, aucune valeur d'oracle ni résultat de verdict.
//! Les trois contrats sont `#[ignore = "WIP"]` (RED explicite) tant que le tick
//! de fin d'instruction compte le chunk avec l'ancien contrôle : `gate.sh`
//! reste vert et `--ignored --nocapture` prouve le RED.
//!
//! # Dérivation : l'écriture de `TMxCNT_H` est horodatée au DÉBUT de l'instruction
//!
//! - mGBA `src/gba/timer.c` `GBATimerWriteTMCNT_HI` (L120-152) appelle
//!   `GBATimerUpdateRegister(gba, timer, 0)` **avant** de modifier `flags`.
//!   Sur un front descendant d'enable, `reschedule = true` (L134-135), puis
//!   `mTimingDeschedule` (L145-146) ; sans `enable`, aucun re-armement
//!   (L147-151). L'événement de débordement de l'instruction en cours est
//!   donc supprimé : le compteur s'arrête à l'horodatage de l'écriture.
//! - mGBA `src/arm/isa-arm.c` `DEFINE_INSTRUCTION_ARM` (L278-283) exécute
//!   `BODY` avant `cpu->cycles += currentCycles`. Le `STRH`
//!   (`DEFINE_LOAD_STORE_MODE_3_INSTRUCTION_ARM`, L563) fait son `store16`
//!   pendant que `mTimingCurrentTime()` vaut encore le **début**
//!   de l'instruction ; `src/arm/arm.c` `ARMRun` (L229-240) ne traite les
//!   événements qu'avant/après elle. `cyclesLate = 0` arrête ainsi le
//!   compteur au cycle de l'écriture, et non à la fin de l'instruction.
//! - GBATEK `4000102h - TM0CNT_H` : bit 7 = Start/Stop, bit 6 = IRQ sur
//!   débordement, bit 2 = Count-up (incrément sur le débordement du timer
//!   précédent), bits 0-1 = préscaleur. GBATEK `4000100h - TM0CNT_L` :
//!   la lecture donne le compteur courant **ou la valeur figée si le timer
//!   est arrêté**. mGBA `GBAIORead` (`src/gba/io.c` L777-780) appelle bien
//!   `GBATimerUpdateRegister(..., 2)`, mais celui-ci sort immédiatement
//!   quand `enable = 0` (`timer.c` L88-90) : nul rattrapage après l'arrêt.
//! - mGBA `GBATimerUpdate` (`timer.c` L13-43) : `GBARaiseIRQ` (L21-23) et
//!   l'incrément du timer cascade suivant (L35-42) vivent **dans** le
//!   callback de l'événement. Un événement désarmé ne lève ni IRQ ni
//!   incrément cascade pour ce chunk.
//! - Harnais `roms/mgba-suite/src/timers.c` : `testIrq` (L431-436) pose
//!   `REG_TM0CNT_H = 0` quand `irqCounter` atteint zéro ; `runTest`
//!   (L454-531) observe la boucle `add r0,#1 ; ldr r2,[r4] ;
//!   tst r2,#0x800000 ; bne 1b`. Le compteur figé et l'`IF` vus par la
//!   lecture qui constate la retombée du bit d'enable sont les observables
//!   de la suite.
//!
//! # Attentes re-dérivées
//!
//! - **D1** : le compteur lu après l'instruction de désarmement est
//!   **exactement** celui de l'instant de l'écriture — aucun cycle de la
//!   `STRH` n'est compté avec l'ancien contrôle — et reste figé ensuite.
//! - **D2** : aucun débordement de ce chunk ne pose `IF` bit 3 et ne rend
//!   `irq_pending()` vrai, même avec le compteur au rebord 16 bits et le
//!   chunk couvrant plusieurs cycles.
//! - **D3** : le timer en Count Up suivant ne reçoit aucun incrément de ce
//!   chunk : l'événement du parent qui les propagerait a été désarmé.
//!
//! Invariants **relationnels** uniquement (`avant`/`apres`, recharge lue
//! dans l'état matériel, cycles retournés par `step_instruction`) : aucune
//! ancre de résultat, aucun coût d'instruction en dur. `0xFFFF` est la
//! largeur 16 bits du compteur GBATEK, pas une valeur d'oracle de score.
//! Commit de base `f251e78` (2 cycles comptés avec l'ancien contrôle) :
//! D1/D2/D3 rouges par dérive matérielle, non par calibrage.

mod common;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::{Cpu, FLAG_I};

const T0_L: u32 = 0x0400_0100;
const T0_H: u32 = 0x0400_0102;
const T1_L: u32 = 0x0400_0104;
const T1_H: u32 = 0x0400_0106;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;

/// GBATEK `TMxCNT_H` bit 7 (Enable), bit 6 (IRQ Enable), bit 2 (Count Up).
const ENABLE: u16 = 0x0080;
const IRQ: u16 = 0x0040;
const CASCADE: u16 = 0x0004;
/// GBATEK : débordement Timer0 = `IF` bit 3.
const IF_TIMER0: u16 = 0x0008;

/// Machine ARM chargée avec `code` en tête de ROM (style
/// `tests/mem_timer_granularity.rs`).
fn machine(code: &[u32]) -> Cpu<FlatBus> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + code.len() * 4];
    for (index, word) in code.iter().enumerate() {
        let debut = index * 4;
        if let Some(slot) = rom.get_mut(debut..debut + 4) {
            slot.copy_from_slice(&word.to_le_bytes());
        }
    }
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu
}

/// Préambule : `r0 = TM0CNT_L`, `r1 = 0`, deux témoins `mov r5, r5` avec le
/// Timer encore actif, puis le `strh r1, [r0,#2]` de `testIrq` qui pose
/// `TM0CNT_H = 0`, puis un dernier témoin avec le Timer arrêté.
///
/// Le désarmement est l'instruction d'index 4 : les quatre premières
/// s'exécutent hors de la fenêtre critique (le compteur y avance), la
/// cinquième est le front descendant, la sixième vérifie le gel.
fn machine_desarmement() -> Cpu<FlatBus> {
    machine(&[
        0xE3A0_0301, // mov r0, #0x04000000
        0xE280_0C01, // add r0, r0, #0x100 -> r0 = 0x04000100 (TM0CNT_L)
        0xE3A0_1000, // mov r1, #0
        0xE1A0_5005, // mov r5, r5 -> témoin : Timer encore actif
        0xE1C0_10B2, // strh r1, [r0,#2] -> TM0CNT_H = 0 (testIrq, timers.c L434)
        0xE1A0_5005, // mov r5, r5 -> témoin : Timer désarmé
    ])
}

/// **D1 — le désarmement fige le compteur à l'horodatage de l'écriture.**
///
/// `GBATimerWriteTMCNT_HI` met le compteur à jour avec l'ancien contrôle
/// jusqu'au cycle **de l'écriture**, puis désarme : les cycles de la `STRH`
/// elle-même arrivent après le front descendant et ne peuvent pas être
/// comptés. Le préambule prouve que le Timer tournait juste avant, pour que
/// l'égalité ne soit pas vacue. Aucun coût d'instruction n'est supposé.
///
/// RED visé à la rédaction, avant le correctif : le front descendant était
/// mémorisé et le chunk entier recompté avec l'ancien contrôle, donc
/// `apres > avant`.
#[test]
fn le_desarmement_par_strh_fige_le_compteur_a_l_horodatage_de_l_ecriture() {
    let mut cpu = machine_desarmement();
    cpu.bus_mut().write16(T0_L, 0x0100); // recharge loin du rebord 16 bits
    cpu.bus_mut().write16(T0_H, ENABLE); // /1, hors instruction

    for _ in 0..3 {
        cpu.step_instruction(); // préambule : Timer encore actif
    }
    let avant_temoin = cpu.bus_mut().read16(T0_L);
    let cycles_temoin = cpu.step_instruction(); // mov r5,r5 : encore actif
    let avant = cpu.bus_mut().read16(T0_L);
    assert!(
        u64::from(avant) > u64::from(avant_temoin),
        "prérequis D1 : le Timer avance hors de l'instruction de désarmement \
         (avant_temoin = {avant_temoin:#06X}, avant = {avant:#06X}, \
         cycles du témoin = {cycles_temoin})"
    );

    let cycles = cpu.step_instruction(); // le `strh` de désarmement
    assert!(
        cycles > 0,
        "prérequis D1 : la `STRH` couvre des cycles matériels (cycles = {cycles})"
    );
    let apres = cpu.bus_mut().read16(T0_L);
    assert_eq!(
        apres, avant,
        "D1 : l'écriture de TM0CNT_H est horodatée au début de la STRH \
         (mGBA GBATimerWriteTMCNT_HI : update avec l'ancien contrôle AVANT \
         les flags ; DEFINE_INSTRUCTION_ARM ajoute cpu->cycles APRÈS) — \
         aucun cycle de cette instruction ne doit être compté \
         (avant = {avant:#06X}, après = {apres:#06X}, cycles = {cycles})"
    );

    // Après le front descendant, même une instruction sans accès Timer ne
    // doit plus faire avancer le compteur (GBATEK : valeur figée).
    let fige = cpu.bus_mut().read16(T0_L);
    cpu.step_instruction();
    assert_eq!(
        cpu.bus_mut().read16(T0_L),
        fige,
        "D1 : le compteur reste figé sur les instructions suivantes"
    );
}

/// **D2 — le chunk du désarmement ne lève pas l'IRQ du Timer.**
///
/// Le débordement qui lèverait `IF` bit 3 est porté par l'événement
/// `GBATimerUpdate` (mGBA `timer.c` L21-23). Le `strh` désarme avant que les
/// cycles de l'instruction soient facturés : l'événement est déschedule, `IF`
/// reste à l'état où l'écriture l'a trouvé, et `irq_pending()` (IE3 & IF3,
/// IME) reste faux. Le compteur est remis au rebord 16 bits juste avant la
/// `STRH` via les écritures hors instruction du harnais, de sorte que tout
/// débordement observé appartienne au chunk critique.
///
/// RED visé à la rédaction, avant le correctif : le chunk recompté débordait
/// et posait `IF`3.
#[test]
fn le_desarmement_ne_leve_pas_if_du_chunk_de_la_strh() {
    let mut cpu = machine_desarmement();
    // Le test masque explicitement l'IRQ pour isoler le désarmement du timer,
    // indépendamment du CPSR laissé par le BIOS à l'entrée du cartouche.
    cpu.registers_mut().set_flag(FLAG_I, true);
    cpu.bus_mut().write16(IE, IF_TIMER0);
    cpu.bus_mut().write32(IME, 1);
    cpu.bus_mut().write16(T0_L, 0xFFFF);
    cpu.bus_mut().write16(T0_H, ENABLE | IRQ);

    for _ in 0..4 {
        cpu.step_instruction(); // Timer actif au rebord : l'IRQ peut se lever
    }
    // Reprise du rebord et acquittement **hors instruction** (le harnais
    // écrit les registres, aucune `STRH` de test n'est en vol) : le front
    // montant recharge `TM0CNT_L` depuis la valeur matérielle de recharge.
    cpu.bus_mut().write16(T0_H, 0);
    cpu.bus_mut().write16(T0_L, 0xFFFF);
    cpu.bus_mut().write16(T0_H, ENABLE | IRQ);
    cpu.bus_mut().write16(IF, IF_TIMER0);

    assert_eq!(
        cpu.bus_mut().read16(IF) & IF_TIMER0,
        0,
        "prérequis D2 : IF bit 3 acquitté avant la désactivation"
    );
    assert!(
        !cpu.bus_mut().irq_pending(),
        "prérequis D2 : aucune IRQ en attente avant la désactivation"
    );

    let cycles = cpu.step_instruction(); // `strh` : désarmement au premier temps
    assert!(
        cycles > 0,
        "prérequis D2 : la `STRH` couvre des cycles matériels (cycles = {cycles})"
    );
    assert_eq!(
        cpu.bus_mut().read16(IF) & IF_TIMER0,
        0,
        "D2 : l'événement de débordement est désarmé par l'écriture de \
         TM0CNT_H (mGBA timer.c L134-146) — aucun débordement de ce chunk \
         ne peut poser IF bit 3 (cycles = {cycles})"
    );
    assert!(
        !cpu.bus_mut().irq_pending(),
        "D2 : IE3 et IME sont armés, donc irq_pending() doit suivre IF3 resté \
         à zéro — testIrq ne doit pas être rappelé par sa propre écriture"
    );
}

/// **D3 — le timer cascade ne reçoit rien du chunk de désarmement du parent.**
///
/// GBATEK `TMxCNT_H` bit 2 : en Count-up, le timer s'incrémente quand le
/// précédent déborde (préscaleur ignoré). Dans mGBA, cet incrément se fait
/// dans `GBATimerUpdate` (`timer.c` L35-42), c'est-à-dire dans le callback
/// de l'événement que l'écriture de désactivation a déschedule. Le parent
/// ayant été maintenu au rebord pendant le préambule, l'enfant y a bien
/// avancé : l'égalité après la `STRH` n'est pas vacue.
///
/// RED visé à la rédaction, avant le correctif : les débordements du chunk
/// recompté incrémentaient l'enfant.
#[test]
fn le_desarmement_du_parent_ne_propage_pas_d_increment_en_cascade() {
    let mut cpu = machine_desarmement();
    cpu.bus_mut().write16(T0_L, 0xFFFF); // recharge du parent au rebord
    cpu.bus_mut().write16(T0_H, ENABLE);
    cpu.bus_mut().write16(T1_L, 0x0100); // enfant loin de son propre rebord
    cpu.bus_mut().write16(T1_H, ENABLE | CASCADE);

    let enfant_initial = cpu.bus_mut().read16(T1_L);
    for _ in 0..4 {
        cpu.step_instruction(); // parent actif : l'enfant doit y avancer
    }
    let avant = cpu.bus_mut().read16(T1_L);
    assert!(
        u64::from(avant) > u64::from(enfant_initial),
        "prérequis D3 : l'enfant en Count-up avance pendant que le parent est \
         actif (initial = {enfant_initial:#06X}, avant = {avant:#06X})"
    );

    let cycles = cpu.step_instruction(); // désarmement du seul Timer0
    assert!(
        cycles > 0,
        "prérequis D3 : la `STRH` couvre des cycles matériels (cycles = {cycles})"
    );
    let apres = cpu.bus_mut().read16(T1_L);
    assert_eq!(
        apres, avant,
        "D3 : l'écriture de TM0CNT_H déschedule l'événement du parent avant \
         que ses cycles soient facturés — le callback qui propagerait \
         l'incrément (mGBA timer.c L35-42) n'a pas lieu \
         (avant = {avant:#06X}, après = {apres:#06X}, cycles = {cycles})"
    );
}
