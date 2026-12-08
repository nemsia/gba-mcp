//! Contrats TDD — dette de la suite « Timer count-up tests » (W13).
//!
//! Périmètre `@qa-reviewer`. Aucune implémentation dans `crates/*`, aucune
//! valeur d'oracle, aucun score de suite, aucune ancre numérique de résultat :
//! les assertions sont **relationnelles** (avant/après, borne par les cycles
//! de l'instruction) et restent valides si le coût absolu des instructions
//! évolue (S2-15b prefetch, S2-17 LDM/STM).
//!
//! ## Dérivation instruction par instruction
//!
//! `roms/mgba-suite/src/timers.c` `runTest` (L454-531) arme Timer0 par un
//! **mot 32 bits** `str %[timer], [r4]` sur `TM0CNT_L` (recharge + `TM0CNT_H`
//! d'un coup), puis tourne une boucle IWRAM :
//!
//! ```text
//! 1: add r0, #1
//!    ldr r2, [r4]          ; 32 bits : TM0CNT_L + TM0CNT_H
//!    tst r2, #0x800000     ; bit 7 de TM0CNT_H (enable)
//!    bne 1b
//! ```
//!
//! Le handler `testIrq` (L431-436) fait `--irqCounter` et, quand il atteint
//! zéro, **désarme le Timer par `REG_TM0CNT_H = 0`** — exactement le `strh`
//! reproduit ci-dessous. La boucle s'arrête donc sur la lecture qui voit le
//! bit d'enable retombé ; la valeur de `TM0CNT_L` et la ligne `IF` à ce point
//! sont les observables de la suite.
//!
//! GBATEK « Timers » : `TMxCNT_H` bit 7 = Enable, bit 6 = IRQ Enable,
//! bit 2 = Count Up (incrément sur le débordement du timer précédent),
//! bits 0-1 = préscaleur ; un débordement recharge `TMxCNT_L` et lève
//! `IF` bit `3 + n`. L'écriture d'un registre est le **dernier temps** de
//! l'instruction (mGBA `GBATimerUpdateRegister` : le compteur est mis à jour
//! jusqu'au cycle de l'écriture, puis le contrôle est appliqué).
//!
//! `tests/mem_timer_granularity.rs` **C1** verrouille la moitié montante :
//! l'écriture d'activation ne pré-compte pas le coût de sa propre `STRH`.
//! Les contrats ci-dessous en sont la moitié descendante, encore absente :
//! une écriture de **désactivation** ne doit pas effacer rétroactivement les
//! cycles écoulés *avant* elle dans la même instruction. Sur `main`, le tick
//! de fin d'instruction voit déjà `enable = 0` et `update_timers` saute le
//! timer de tout le chunk : compteur figé, `IF` non levé, enfant cascade non
//! incrémenté. C'est une raison matérielle de RED, distincte de tout calibrage
//! de score.

mod common;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::Cpu;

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

/// Préambule : `r0 = TM0CNT_L`, `r1 = 0`, puis le `strh r1, [r0,#2]` de
/// `testIrq` qui pose `TM0CNT_H = 0`. Les trois premières instructions
/// s'exécutent hors de la fenêtre critique : le timer est déjà armé et le
/// compteur y est lu juste avant le désarmement.
fn machine_desarmement() -> Cpu<FlatBus> {
    machine(&[
        0xE3A0_0301, // mov r0, #0x04000000
        0xE280_0C01, // add r0, r0, #0x100 -> r0 = 0x04000100 (TM0CNT_L)
        0xE3A0_1000, // mov r1, #0
        0xE1C0_10B2, // strh r1, [r0,#2] -> TM0CNT_H = 0 (testIrq, timers.c L434)
        0xE1A0_5005, // mov r5, r5 -> instruction témoin après désarmement
    ])
}

/// **D1 — le désarmement ne gèle pas le compteur avant la fin de l'instruction.**
///
/// Le Timer est armé **hors instruction** (harnais) en /1 avec une recharge
/// choisie arbitrairement, loin du rebord : chaque cycle de la `STRH` qui
/// désactive doit être compté, l'écriture n'ayant lieu qu'au dernier temps.
/// Le contrat ne fixe aucun coût d'instruction : il exige seulement un
/// avancement strict, borné par les cycles rapportés par `step_instruction`.
///
/// RED sur `main` : `TM0CNT_L` relit exactement la valeur d'avant — le tick
/// de fin d'instruction découvre `enable = 0` et `update_timers` ne traite
/// aucun cycle du chunk.
#[test]
#[ignore = "WIP"]
fn le_desarmement_par_strh_ne_gèle_pas_les_cycles_de_l_instruction() {
    let mut cpu = machine_desarmement();
    cpu.bus_mut().write16(T0_L, 0x0100);
    cpu.bus_mut().write16(T0_H, ENABLE);

    for _ in 0..3 {
        cpu.step_instruction(); // préambule : Timer encore actif
    }
    let avant = cpu.bus_mut().read16(T0_L);
    let cycles = cpu.step_instruction(); // le `strh` de désarmement
    let apres = cpu.bus_mut().read16(T0_L);

    assert!(
        u64::from(apres) > u64::from(avant),
        "D1 : le compteur doit inclure les cycles écoulés AVANT l'écriture \
         qui désactive (avant = {avant:#06X}, après = {apres:#06X}, \
         cycles de l'instruction = {cycles}) — sinon le `REG_TM0CNT_H = 0` \
         de testIrq efface rétroactivement le temps de sa propre STRH"
    );
    assert!(
        u64::from(apres) <= u64::from(avant).saturating_add(cycles),
        "D1 : le compteur ne peut pas voir au-delà de la frontière de \
         l'instruction (avant = {avant:#06X}, après = {apres:#06X}, \
         cycles = {cycles})"
    );

    // Le désarmement est définitif : les instructions suivantes ne doivent
    // plus faire avancer le compteur (garde, sans valeur attendue en dur).
    let fige = cpu.bus_mut().read16(T0_L);
    cpu.step_instruction();
    assert_eq!(
        cpu.bus_mut().read16(T0_L),
        fige,
        "D1 : après le dernier temps de désarmement, le compteur est figé"
    );
}

/// **D2 — un débordement survenu pendant l'instruction de désarmement lève
/// encore `IF`.**
///
/// Même `strh` que `testIrq`, mais avec une recharge au rebord et le
/// préscaleur /1 : les cycles précédant l'écriture produisent des
/// débordements successifs. `IF` est acquitté juste avant l'instruction pour
/// que l'observable soit non ambigu. GBATEK : `IF` bit 3 est posé au
/// débordement ; `irq_pending()` suit `IE & IF` et `IME`, sans attendre la
/// latence de dispatch (mGBA `GBATestIRQ`).
///
/// RED sur `main` : `IF` reste effacé et `irq_pending()` faux — chaque
/// débordement de l'instruction de désarmement est perdu, alors que la suite
/// compte précisément ces levées pour bornir sa boucle.
#[test]
#[ignore = "WIP"]
fn le_desarmement_ne_supprime_pas_la_levée_if_du_dernier_temps() {
    let mut cpu = machine_desarmement();
    cpu.bus_mut().write16(IE, IF_TIMER0);
    cpu.bus_mut().write32(IME, 1);
    cpu.bus_mut().write16(T0_L, 0xFFFF);
    cpu.bus_mut().write16(T0_H, ENABLE | IRQ);

    for _ in 0..3 {
        cpu.step_instruction();
    }
    // Acquittement explicite : toute levée observée après appartient à la
    // fenêtre de l'instruction de désarmement.
    cpu.bus_mut().write16(IF, IF_TIMER0);
    assert_eq!(
        cpu.bus_mut().read16(IF) & IF_TIMER0,
        0,
        "prérequis : IF bit 3 acquitté avant le désarmement"
    );

    cpu.step_instruction(); // `strh` : désarmement au dernier temps

    assert_ne!(
        cpu.bus_mut().read16(IF) & IF_TIMER0,
        0,
        "D2 : les débordements qui précèdent l'écriture de TM0CNT_H = 0 \
         doivent lever IF bit 3 — la ligne est posée au cycle matériel du \
         débordement, pas à la frontière suivant le désarmement"
    );
    assert!(
        cpu.bus_mut().irq_pending(),
        "D2 : irq_pending() vrai après la levée (IE3 et IME armés) — la \
         suite Timer count-up compte ces demandes pour arrêter sa boucle"
    );
}

/// **D3 — le timer en mode Count Up (cascade) reçoit les débordements du
/// parent survenus pendant l'instruction qui désactive ce parent.**
///
/// GBATEK `TMxCNT_H` bit 2 : un timer cascade s'incrémente sur chaque
/// débordement du timer précédent (mGBA `GBATimerFlagsIsCountUp`). Le parent
/// /1 à recharge au rebord déborde à chaque cycle ; l'enfant doit donc
/// avancer d'autant pendant l'instruction de désarmement du parent, même si
/// `update_timers` constate `enable = 0` à la fin du chunk.
///
/// RED sur `main` : le compteur de l'enfant reste gelé — le parent sauté
/// n'alimente pas son `AvanceTimer`, donc aucun incrément n'est propagé.
#[test]
#[ignore = "WIP"]
fn le_desarmement_du_parent_ne_supprime_pas_les_increments_en_cascade() {
    let mut cpu = machine_desarmement();
    cpu.bus_mut().write16(T0_L, 0xFFFF);
    cpu.bus_mut().write16(T0_H, ENABLE);
    cpu.bus_mut().write16(T1_L, 0x0100);
    cpu.bus_mut().write16(T1_H, ENABLE | CASCADE);

    for _ in 0..3 {
        cpu.step_instruction();
    }
    let avant = cpu.bus_mut().read16(T1_L);
    let cycles = cpu.step_instruction(); // désarmement du seul Timer0
    let apres = cpu.bus_mut().read16(T1_L);

    assert!(
        u64::from(apres) > u64::from(avant),
        "D3 : chaque débordement du parent avant l'écriture doit incrémenter \
         l'enfant en Count Up (avant = {avant:#06X}, après = {apres:#06X}, \
         cycles = {cycles})"
    );
    assert!(
        u64::from(apres) <= u64::from(avant).saturating_add(cycles),
        "D3 : l'enfant ne peut pas compter plus d'incréments que de cycles de \
         l'instruction (avant = {avant:#06X}, après = {apres:#06X}, \
         cycles = {cycles})"
    );
}
