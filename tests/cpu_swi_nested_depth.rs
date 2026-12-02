//! Tests d'acceptation de la **garde de profondeur d'imbrication** des
//! fenêtres d'exécution (correctif de l'audit PR #44 — risque n°1, non
//! bloquant mais réel).
//!
//! Périmètre `@dev-core` pour ce correctif ciblé (aucun `#[ignore]`, aucun
//! test existant modifié). Le défaut : la récursion native
//! `execution_imbriquee` → `step_instruction` → `exec_swi` →
//! `hle_intr_wait` → `execution_imbriquee` n'était **bornée en cycles
//! que, pas en profondeur** — chaque niveau recevant un budget quasi neuf
//! (`BORNE_ATTENTE_SWI − attente`, `attente` remis à zéro à chaque
//! `exec_swi`), un ROM adversarial dont le handler efface `CPSR.I`
//! (`msr`, licite en mode IRQ privilégié) puis boucle sur `swi IntrWait`
//! **sans acquitter `IF` ni poser le drapeau `03007FF8h`** faisait croître
//! la pile native (`Vec<FenetreImbree>` + cadres d'exécution) jusqu'au
//! débordement (SIGSEGV ⇒ crash process).
//!
//! Le correctif : une **garde de profondeur** `PROFONDEUR_MAX_IMBRIQUEE`
//! (= 8, marge > 2× sur l'imbrication IRQ réelle ≤ 2-3) sur
//! `Cpu::execution_imbriquee` — au plafond, repli sur `simule` (réplication
//! du dispatch : `flag |= IE&IF` + acquittement `IF`, handler **non**
//! exécuté, comportement antérieur à la fenêtre imbriquée) au lieu
//! d'ouvrir une nouvelle fenêtre. Zéro panique, déterministe, borné.
//!
//! Scénario (sans ROM externe — BIOS factice + handler fabriqué, mêmes
//! motifs que `tests/cpu_swi_nested.rs`) :
//!
//! 1. `IntrWait(1, 8)` applicatif en attente du débordement de TM0
//!    (recharge `0xFFFE`, préscaleur 1024) — premier réveil à +2048 ;
//! 2. le handler **adversarial** (installé au vecteur `[03007FFCh]`) :
//!    compteur d'entrées en IWRAM, `IME = 0`, effacement de `CPSR.I`,
//!    puis boucle `swi IntrWait(1, 8)` qui **n'acquitte jamais `IF`** ni
//!    le drapeau — chaque fenêtre ouverte en rouvre une nouvelle ;
//! 3. la garde arrête la récursion à la profondeur 8 : les fenêtres
//!    se referment sur leurs bornes de cycles, la pile native ne
//!    dépasse jamais 8 niveaux et la machine **revient** à
//!    l'application (le scénario sans garde ne termine jamais — SIGSEGV).
//!
//! Exécution : `cargo test --test cpu_swi_nested_depth` — **GREEN** dès
//! la livraison du correctif (aucun retrait de `#[ignore]`).
//!
//! # Observable du repli `simule` — trace, pas chronométrage
//! (révision post-mesure du lot A, ADR-004 §3)
//!
//! L'assertion de fin historique `IF3 == 0` n'est **pas** un invariant
//! d'émulation sous latence : le Timer relève `IF3` à la borne anti-hang
//! (le dernier retour de `hle_intr_wait` a `IME = 0`, le handler
//! n'acquitte jamais `IF`) et l'échéance de dispatch est consommée sans
//! qu'aucune nouvelle fenêtre ne s'ouvre. Cette assertion testait donc la
//! **borne**, pas la **garde de profondeur** — elle est retirée (ADR-004
//! §3, « Observable du repli `simule` », tranche (b)).
//!
//! L'observable est désormais la **trace** des écritures sur `IF`
//! ([`common::TraceBus<MemoryMap>`], qui délègue l'intégralité du trait
//! [`Bus`]) : le handler du scénario n'écrit **jamais** `IF`, donc **tout
//! effacement d'`IF3` prouve `simule_dispatch_irq`**, quel que soit le
//! moment de la relecture. Invariants **contractuels** conservés : plafond
//! `compteur >= PROFONDEUR_MAX_IMBRIQUEE`, effacement d'`IF3` au moins une
//! fois, retour sain (`PC`/mode/drapeau), bornage `< 5 trames`, comptabilité
//! `t1 − t0 == cycles`.
//!
//! Les bornes de cycles (plancher 4 trames − 1024, plafond 5 trames) sont
//! **dérivées** du chronométrage : à re-vérifier à chaque évolution du
//! coût des entrées (lot A « latence IRQ » : +7 cycles de dispatch).

mod common;

use common::TraceBus;
use gba_core::{Bus, Machine};
use gba_cpu::exec::PROFONDEUR_MAX_IMBRIQUEE;
use gba_cpu::{CYCLES_PER_FRAME, Cpu, CpuMode, FLAG_I, ROM_BASE};
use gba_mem::MemoryMap;

// Registres I/O (même repère que tests/cpu_swi_nested.rs).
const T0_L: u32 = 0x0400_0100;
const T0_H: u32 = 0x0400_0102;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;
/// *Interrupt Check Flag* du BIOS (GBATEK — miroir `03FFFFF8h`).
const DRAPEAU: u32 = 0x0300_7FF8;
/// Vecteur du handler utilisateur (GBATEK — miroir `03FFFFFCh`).
const VECTEUR_HANDLER: u32 = 0x0300_7FFC;
/// Adresse d'installation du handler adversarial en IWRAM.
const ADRESSE_HANDLER: u32 = 0x0300_0100;
/// Compteur d'entrées du handler (IWRAM) : une entrée par fenêtre ouverte.
const COMPTEUR: u32 = 0x0300_0000;

/// Front montant d'`enable` (TMxCNT_H bit 7).
const ENABLE: u16 = 0x0080;
/// Contrôle TM0 : `enable` | IRQ | préscaleur 1024 (GBATEK bits 0-1 = 11).
const CONTROLE_TM0: u16 = 0x00C3;
/// Demande d'interruption Timer0 (IF/IE bit 3).
const IF_TIMER0: u16 = 0x0008;
/// Masque `r1` d'`IntrWait` pour Timer0.
const MASQUE_TIMER0: u32 = 8;

/// `SWI IntrWait` (0x04) en ARM — convention bits 16:23 (GBATEK).
const SWI_INTR_WAIT: u32 = 0xEF04_0000;
/// Instruction jamais exécutée au-delà du SWI (le scénario ne revient à
/// l'application qu'au terme de la cascade de fermeture).
const APRES_SWI: u32 = 0xE1A0_5005; // mov r5, r5

/// Image BIOS factice 16 Ko (motif de `tests/mem_bios.rs` / `cpu_swi_nested.rs`,
/// aucun fichier externe) : vecteur IRQ + dispatch vers `[03007FFCh]`.
fn bios_synthe() -> Vec<u8> {
    let mut image = vec![0_u8; 0x4000];
    for (offset, word) in [
        (0x00_usize, 0xEA00_0018_u32), // b 0x068 (marqueur image brute)
        (0x18, 0xEA00_0042),           // b 0x128 (vecteur IRQ)
        (0x128, 0xE92D_500F),          // stmfd sp!, {r0-r3, r12, lr}
        (0x12C, 0xE3A0_0301),          // mov r0, #0x04000000
        (0x130, 0xE28F_E000),          // add lr, pc, #0 (LR = 0x138)
        (0x134, 0xE510_F004),          // ldr pc, [r0, #-4] -> [03007FFC]
        (0x138, 0xE8BD_500F),          // ldmfd sp!, {r0-r3, r12, lr}
        (0x13C, 0xE25E_F004),          // subs pc, lr, #4 (retour IRQ)
        (0x188, 0xE1B0_F00E),          // movs pc, lr (retour SWI)
        (0x190, 0xE3A0_2004),          // mov r2, #4 — dernier prefetch SWI
    ] {
        image[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    }
    image
}

/// **Handler adversarial** (ARM, en IWRAM) — le ROM de l'audit PR #44 :
///
/// 1. **compteur d'entrées** `+= 1` en `[03000000h]` (une entrée par
///    fenêtre ouverte — observable de profondeur) ;
/// 2. **`IME = 0`** : sans cela, l'instruction suivante serait consommée
///    par l'entrée IRQ de `step_instruction` (`!CPSR.I && irq_pending`)
///    au lieu d'atteindre le `swi` — l'ordre « IME d'abord » est donc
///    requis pour que la récursion passe bien par `swi IntrWait` ;
/// 3. **`CPSR.I` effacé** (`mrs`/`bic`/`msr cpsr_c`) — ré-entrées IRQ
///    licites en mode IRQ privilégié (le cœur de la vulnérabilité) ;
/// 4. **boucle** : `IntrWait(1, 8)` **sans jamais acquitter `IF` ni poser
///    le drapeau `03007FF8h`** — chaque fenêtre ouverte en rouvre une
///    nouvelle jusqu'au plafond de la garde.
fn handler_adversarial() -> Vec<u32> {
    vec![
        // — prologue : compteur d'entrées (IWRAM).
        0xE3A0_4403, // mov r4, #0x03000000
        0xE594_5000, // ldr r5, [r4]
        0xE285_5001, // add r5, r5, #1
        0xE584_5000, // str r5, [r4]
        // — IME = 0 (avant tout effacement de CPSR.I, cf. point 2).
        0xE3A0_0301, // mov r0, #0x04000000
        0xE280_0F82, // add r0, r0, #0x208 -> IME (04000208h)
        0xE3A0_1000, // mov r1, #0
        0xE580_1000, // str r1, [r0]        -> IME = 0
        // — CPSR.I = 0 (mode IRQ privilégié : `msr` licite).
        0xE10F_2000, // mrs r2, cpsr
        0xE3C2_2080, // bic r2, r2, #0x80
        0xE121_F002, // msr cpsr_c, r2
        // — boucle : IntrWait(1, 8) sans acquittement ni drapeau.
        0xE3A0_0001, // mov r0, #1 (discard)
        0xE3A0_1008, // mov r1, #8 (masque Timer0)
        0xEF04_0000, // swi 0x040000 (IntrWait)
        0xEAFF_FFFB, // b <boucle> (retour au mov r0, #1)
    ]
}

/// Machine ARM adversariale : `swi IntrWait` en tête de ROM, `mov r5, r5`
/// à l'offset +4 (jamais exécutée dans un scénario correct), BIOS factice
/// et handler adversarial installé au vecteur `[03007FFCh]`.
///
/// Le bus est un [`TraceBus<MemoryMap>`](TraceBus) : il enregistre les
/// écritures sur `IF` **sans modifier** le comportement de la carte.
fn machine_adversariale() -> Cpu<TraceBus<MemoryMap>> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + 8];
    rom[0..4].copy_from_slice(&SWI_INTR_WAIT.to_le_bytes());
    rom[4..8].copy_from_slice(&APRES_SWI.to_le_bytes());
    let mut cpu = Cpu::new(TraceBus::new(MemoryMap::new()));
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.bus_mut().load_bios(&bios_synthe());
    for (index, mot) in handler_adversarial().iter().enumerate() {
        let decalage = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
        cpu.bus_mut()
            .write32(ADRESSE_HANDLER.wrapping_add(decalage), *mot);
    }
    cpu.bus_mut().write32(VECTEUR_HANDLER, ADRESSE_HANDLER);
    cpu
}

/// Scénario de réveil : `IntrWait(1, 8)` en attente du débordement de
/// TM0, IRQ dispatchable (`IME = 1`, `CPSR.I` libre).
fn configure_reveil_timer0(cpu: &mut Cpu<TraceBus<MemoryMap>>) {
    cpu.bus_mut().write16(IE, IF_TIMER0); // IE3 : Timer0
    cpu.bus_mut().write32(IME, 1);
    cpu.registers_mut().set_flag(FLAG_I, false); // entrées IRQ autorisées
    cpu.registers_mut().set(0, 1); // r0 = 1 : discard des anciens bits
    cpu.registers_mut().set(1, MASQUE_TIMER0); // r1 = masque Timer0
    cpu.bus_mut().write16(T0_L, 0xFFFE); // recharge (timer éteint)
    cpu.bus_mut().write16(T0_H, CONTROLE_TM0); // armement : front montant
}

/// **Le cœur du correctif** : le scénario adversarial de l'audit PR #44
/// doit **terminer** — profondeur bornée à
/// [`PROFONDEUR_MAX_IMBRIQUEE`], repli `simule` observé, retour
/// sain à l'application.
///
/// Sans la garde, ce test ne termine **jamais** : la récursion native
/// consomme `BORNE_ATTENTE_SWI / ~200` niveaux ≫ pile disponible →
/// SIGSEGV (échec du process de test). Avec la garde :
///
/// 1. le handler a bien **atteint le plafond** (≥ 8 fenêtres ouvertes) —
///    le scénario n'est pas triviallement avorté ;
/// 2. **`IF3` est acquitté au moins une fois** (trace du [`TraceBus`])
///    alors que le handler ne l'acquitte *jamais* : seule la réplication du
///    repli `simule` (garde) peut l'avoir fait — preuve directe du repli ;
/// 3. retour sain : `PC` au-delà du SWI, mode d'origine restauré,
///    drapeau vidé ;
/// 4. bornage : le total reste sous 5 trames (anti-hang) et le
///    scheduler avance exactement du total rendu (comptabilité ADR-004 §3).
#[test]
fn la_garde_de_profondeur_empeche_le_debordement_de_pile() {
    let mut cpu = machine_adversariale();
    configure_reveil_timer0(&mut cpu);

    // Prérequis : compteur vierge, IF propre, timer armé.
    assert_eq!(
        cpu.bus_mut().read32(COMPTEUR),
        0,
        "prérequis : compteur vierge"
    );
    assert_eq!(
        cpu.bus_mut().read16(IF) & IF_TIMER0,
        0,
        "prérequis : IF3 propre avant le SWI"
    );
    assert_eq!(
        cpu.bus_mut().read16(T0_H) & ENABLE,
        ENABLE,
        "prérequis : TM0 armé avant le SWI"
    );

    let t0 = cpu.bus().inner().scheduler().now();
    let cycles = cpu.step_instruction();
    let t1 = cpu.bus().inner().scheduler().now();

    // 1. Le scénario a bien atteint la profondeur du plafond : le handler
    //    s'est exécuté une fois par fenêtre ouverte, plafond compris (il
    //    ne se ré-exécute ensuite qu'au sein de la même fenêtre, sans
    //    ouvrir de niveau supplémentaire).
    let compteur = cpu.bus_mut().read32(COMPTEUR);
    assert!(
        compteur >= PROFONDEUR_MAX_IMBRIQUEE,
        "le handler doit atteindre la profondeur du plafond \
         (compteur = {compteur}, plafond = {PROFONDEUR_MAX_IMBRIQUEE})"
    );

    // 2. LA PREUVE DU REPLI : ce handler n'acquitte **jamais** `IF` —
    //    seul le repli `simule` de la garde (réplication
    //    `flag |= IE&IF` puis acquittement) peut l'avoir acquitté. Preuve
    //    non chronométrique : la trace des écritures 16 bits sur `IF`
    //    (masque « 1 pour effacer ») porte le bit 3 au moins une fois.
    //    L'assertion de fin historique `IF3 == 0` est retirée : sous
    //    latence, le Timer relève `IF3` à la borne anti-hang, ce qui teste
    //    la borne, pas la garde (ADR-004 §3, « Observable du repli
    //    `simule` »).
    assert!(
        cpu.bus().if3_efface_au_moins_une_fois(),
        "IF3 acquitté au moins une fois (trace des écritures sur IF) : \
         seule la réplication du repli `simule` le peut (le handler ne \
         l'acquitte jamais, le Halt 0x02 n'est pas pris) — écritures \
         observées : {:?}",
        cpu.bus().if_writes()
    );

    // 3. Retour sain à l'application (la cascade de fermeture a bien
    //    restauré le contexte — sinon le scénario serait bloqué en mode
    //    IRQ dans le handler).
    assert_eq!(
        cpu.registers().pc(),
        ROM_BASE + 4,
        "PC au-delà du SWI (retour à l'application)"
    );
    assert_eq!(
        cpu.registers().mode(),
        CpuMode::System,
        "retour au contexte d'origine (aucun mode IRQ résiduel)"
    );
    assert_eq!(
        cpu.bus_mut().read32(DRAPEAU),
        0,
        "drapeau vidé : bits consommés au retour d'IntrWait"
    );

    // 4. Bornage : la fonction est revenue — sans la garde, le scénario
    //    ne consommerait jamais assez de cycles pour revenir (il crée
    //    des niveaux jusqu'au débordement de pile). Le plancher atteste
    //    que la cascade complète a bien tourné jusqu'à la borne
    //    anti-hang de l'attente applicative.
    assert!(
        cycles >= 4 * CYCLES_PER_FRAME - 1024,
        "la cascade complète a consommé la borne anti-hang \
         (cycles = {cycles})"
    );
    assert!(
        cycles < 5 * CYCLES_PER_FRAME,
        "retour borné : {cycles} cycles (< 5 trames, anti-hang)"
    );
    // Comptabilité ADR-004 §3 : ni cycle perdu, ni cycle double.
    assert_eq!(
        t1 - t0,
        cycles,
        "scheduler avancé exactement du total rendu par step_instruction"
    );
}
