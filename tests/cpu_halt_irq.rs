//! Contrats TDD — fenêtre d'IRQ matérielle du `Halt` (S9-02, vague W10).
//!
//! Périmètre `@qa-reviewer`. Ce fichier est écrit **avant** l'implémentation
//! S2-26 (`gba-cpu` + `gba-mem`) : tous ses contrats sont `#[ignore = "WIP"]`
//! Les contrats discriminants (table, structure du Halt, handler utilisateur,
//! écart des deux chemins) sont **rouges** sur la branche de cadrage ; les
//! gardes de table/descripteur et le chemin `no_handler` sont verts par
//! construction. Aucune assertion existante n'est modifiée : il s'agit d'un
//! fichier nouveau.
//!
//! # Sources archivées (dérivation, jamais d'oracle de score)
//!
//! - mGBA, `src/gba/hle-bios.s` :
//!   <https://github.com/mgba-emu/mgba/blob/master/src/gba/hle-bios.s>
//!   **L10-L17** (table de vecteurs : le vecteur IRQ `00000018h` est le
//!   7ᵉ mot, `b irqBase`, à `4 × 6 = 0x18`) et **L116-L122** (`irqBase` :
//!   `stmfd`, `mov`, `add lr,pc`, `ldr pc,[r0,#-4]`, `ldmfd`, `subs pc,lr,#4`).
//! - mGBA, `src/arm/arm.c` **L124-L140** : `ARMRaiseIRQ` pose le mode IRQ,
//!   `LR = PC − instructionWidth + 4`, `PC = BASE_IRQ` (`0x18`) et facture
//!   `ARMWritePC`.
//! - mGBA, `include/mgba/internal/arm/isa-inlines.h` **L73-L81** :
//!   `ARMWritePC = 2 + N32 + S32` de la cible.
//! - mGBA, `src/gba/memory.c` **L35-L38** : tables `GBA_BASE_WAITSTATES`
//!   et `GBA_BASE_WAITSTATES_SEQ` — BIOS/IWRAM valent **0/0** dans la table
//!   mGBA, ce qui correspond à la notation GBATEK `S = I = 1` (un cycle
//!   interne par accès, zéro waitstate ajouté).
//! - devkitPro/libgba, `src/InterruptDispatcher.s` :
//!   <https://github.com/devkitPro/libgba/blob/master/src/InterruptDispatcher.s>
//!   **L35-L52** (prologue, IE/IME, miroir `03007FF8h`, `IntrTable`),
//!   **L55-L63** (`findIRQ`), **L66-L71** (`no_handler`), **L74-L93**
//!   (`jump_intr` / `got_handler`, acquittement `IF`, `bx r2`), **L96-L110**
//!   (`IntrRet` : restauration CPSR/SPSR/IME et `mov pc,lr`).
//! - `roms/mgba-suite/build/suite.elf.map` **L2040-L2041** :
//!   `.iwram 0x03002d88 … 0xb8`, symbole `IntrMain` à `0x03002d88`. La
//!   désassemblée de l'image épinglée confirme mot pour mot le `.s` ci-dessus
//!   (45 instructions + le mot de pool `IntrTable = 0x03003358`).
//! - mGBA, `src/gba/sio.c` **L351-L366** (`GBASIOTransferCycles`) et
//!   **L391-L405** (acquittement `Start` puis `GBARaiseIRQ(..., GBA_IRQ_SIO,
//!   cyclesLate)`) — la ligne SIO est latchée à l'échéance du transfert.
//! - `roms/mgba-suite/src/sio-timing.c` **L44-L49** (`testIrq`), **L56**
//!   (`irqSet(IRQ_TIMER1, testIrq)`), **L58** (`IE = Timer1 | Serial`),
//!   **L65-L79** (armement TM0/TM1, `Start`, `swi 0x20000` = `Halt`),
//!   **L90-L94** (lecture des compteurs). Le garde Timer1 est le **seul**
//!   handler enregistré : le réveil SIO suit donc le chemin `no_handler`, le
//!   timeout Multi le chemin `testIrq`.
//!
//! **Aucune valeur de la colonne `expected` de `sio-timing.c` ni aucun écart
//! d'oracle n'est utilisée pour choisir un cycle ci-dessous** (décision CP
//! S2-17 : pas d'ajustement empirique, pas d'ancre de score). Les durées sont
//! toutes des sommes `1S + nI` / `2 + N + S` dérivées des sources ci-dessus.

mod common;

use common::TraceBus;
use gba_core::{Bus, IrqRegister, IrqWindow, Machine};
use gba_cpu::{Cpu, CpuMode, FLAG_I, ROM_BASE};
use gba_mem::MemoryMap;

const DISPSTAT: u32 = 0x0400_0004;
const T0_H: u32 = 0x0400_0102;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;
/// Miroir BIOS de l'*Interrupt Check Flag* (GBATEK `03007FF8h`).
const DRAPEAU: u32 = 0x0300_7FF8;
/// Pointeur du handler utilisateur (GBATEK `03007FFCh`).
const VECTEUR_HANDLER: u32 = 0x0300_7FFC;
/// `IntrMain` de la ROM épinglée (`suite.elf.map` L2041).
const ADRESSE_INTR_MAIN: u32 = 0x0300_2D88;
/// `IntrTable` de libgba (mot de pool de `IntrMain`, `suite.elf.map` L2080).
const INTR_TABLE: u32 = 0x0300_3358;
/// Handler de test en IWRAM (rôle de `testIrq`, `sio-timing.c` L44-L49).
const ADRESSE_HANDLER: u32 = 0x0300_0100;
/// Marqueur IWRAM écrit par le handler (action observable).
const MARQUEUR: u32 = 0x0300_0000;

/// `SWI Halt` (0x02, GBATEK) en ARM — bits 16:23 du commentaire.
const SWI_HALT: u32 = 0xEF02_0000;
/// `IE`/`IF` bit 0 : VBlank.
const IF_VBLANK: u16 = 0x0001;
/// Enable IRQ VBlank (DISPSTAT bit 3).
const ENABLE_VBLANK: u16 = 0x0008;
/// Premier VBlank, scanline 160 : `160 × 1232` cycles (GBATEK).
const DELAI_VBLANK: u64 = 160 * 1232;
/// Latence matérielle de dispatch après la levée (mGBA
/// `GBATestIRQ`, `GBA_IRQ_DELAY = 7`).
const LATENCE_DISPATCH: u64 = 7;

// ============================================================================
// Table de cycles COMMITTÉE — instruction par instruction
// ============================================================================

/// Une ligne de la table : sa source (URL dans le module doc), son numéro de
/// ligne, le mnémonique et son coût en cycles horloge maître.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Etape {
    source: &'static str,
    ligne: u32,
    mnemonique: &'static str,
    cycles: u64,
}

const fn somme(etapes: &[Etape]) -> u64 {
    let mut total = 0_u64;
    let mut index = 0_usize;
    while index < etapes.len() {
        total += etapes[index].cycles;
        index += 1;
    }
    total
}

/// Entrée d'exception : `ARMRaiseIRQ` (`arm.c` L140) puis le saut du vecteur
/// (`hle-bios.s` L16). `ARMWritePC = 2 + N32 + S32 = 2` sur le BIOS interne
/// (`memory.c` L35/L37) ; `b irqBase` = 1 + 2 de refill.
const ENTREE: [Etape; 2] = [
    Etape {
        source: "arm.c",
        ligne: 140,
        mnemonique: "ARMRaiseIRQ -> ARMWritePC(0x18)",
        cycles: 2,
    },
    Etape {
        source: "hle-bios.s",
        ligne: 16,
        mnemonique: "b irqBase",
        cycles: 3,
    },
];

/// `hle-bios.s::irqBase` L116-L122, BIOS interne ARM (`S = I = 1`).
///
/// - `stmfd`/`ldmfd` 6 registres : `1S + nI` (STM) et `1S + nI + 1I` (LDM),
///   soit `1 + 6 = 7` et `1 + 6 + 1 = 8` (GBATEK § LDM/STM ; mGBA
///   `LDM_LOOP`/`STM_LOOP`, `memory.c` L1450/L1568).
/// - `ldr pc,[r0,#-4]` : `1 + 2` d'accès (1N+1I) + `ARMWritePC` 2 = 5.
/// - `subs pc,lr,#4` : 1 + `ARMWritePC` 2 = 3, avec restauration CPSR ← SPSR.
const IRQBASE: [Etape; 6] = [
    Etape {
        source: "hle-bios.s",
        ligne: 117,
        mnemonique: "stmfd sp!, {r0-r3, r12, lr}",
        cycles: 7,
    },
    Etape {
        source: "hle-bios.s",
        ligne: 118,
        mnemonique: "mov r0, #0x04000000",
        cycles: 1,
    },
    Etape {
        source: "hle-bios.s",
        ligne: 119,
        mnemonique: "add lr, pc, #0",
        cycles: 1,
    },
    Etape {
        source: "hle-bios.s",
        ligne: 120,
        mnemonique: "ldr pc, [r0, #-4]",
        cycles: 5,
    },
    Etape {
        source: "hle-bios.s",
        ligne: 121,
        mnemonique: "ldmfd sp!, {r0-r3, r12, lr}",
        cycles: 8,
    },
    Etape {
        source: "hle-bios.s",
        ligne: 122,
        mnemonique: "subs pc, lr, #4",
        cycles: 3,
    },
];

/// `IntrMain` L37-L52 : lecture `IE`/`IME`, désactivation `IME`, `mrs spsr`,
/// sauvegarde interne, `IE & IF`, miroir `03007FF8h`, adresse d'`IntrTable`.
/// En IWRAM : ALU = 1, `ldr` = 3 (`1 + 2`), `str` = 2 (`1 + 1`),
/// `ldm`/`stm` de 4 = 5/6.
const INTR_MAIN_PROLOGUE: [Etape; 12] = [
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 37,
        mnemonique: "mov r3, #REG_BASE",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 38,
        mnemonique: "ldr r2, [r3, #0x200]  @ IE",
        cycles: 3,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 40,
        mnemonique: "ldr r1, [r3, #0x208]  @ IME",
        cycles: 3,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 41,
        mnemonique: "str r3, [r3, #0x208]  @ IME = 0",
        cycles: 2,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 42,
        mnemonique: "mrs r0, spsr",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 43,
        mnemonique: "stmfd sp!, {r0-r1,r3,lr}",
        cycles: 5,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 45,
        mnemonique: "and r1, r2, r2, lsr #16  @ IE & IF",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 47,
        mnemonique: "ldrh r2, [r3, #-8]  @ 03007FF8h",
        cycles: 3,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 48,
        mnemonique: "orr r2, r2, r1",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 49,
        mnemonique: "strh r2, [r3, #-8]  @ miroir",
        cycles: 2,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 51,
        mnemonique: "ldr r2, =IntrTable",
        cycles: 3,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 52,
        mnemonique: "add r3, r3, #0x200",
        cycles: 1,
    },
];

/// Une itération de `findIRQ` (L57-L63) dont le masque ne concorde pas :
/// `ldr` 3 + `cmp` 1 + `beq` non pris 1 + `ands` 1 + `bne` non pris 1 +
/// `add` 1 + `b findIRQ` pris (1 + refill 2) 3 = **11**.
const FIND_MISS: [Etape; 7] = [
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 57,
        mnemonique: "ldr r0, [r2, #4]  @ masque",
        cycles: 3,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 58,
        mnemonique: "cmp r0, #0",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 59,
        mnemonique: "beq no_handler (non pris)",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 60,
        mnemonique: "ands r0, r0, r1",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 61,
        mnemonique: "bne jump_intr (non pris)",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 62,
        mnemonique: "add r2, r2, #8",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 63,
        mnemonique: "b findIRQ (pris)",
        cycles: 3,
    },
];

/// Itération qui concorde (L57-L61) : `ldr` 3 + `cmp` 1 + `beq` non pris 1 +
/// `ands` 1 + `bne` **pris** 3 = **9**.
const FIND_MATCH: [Etape; 5] = [
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 57,
        mnemonique: "ldr r0, [r2, #4]",
        cycles: 3,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 58,
        mnemonique: "cmp r0, #0",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 59,
        mnemonique: "beq no_handler (non pris)",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 60,
        mnemonique: "ands r0, r0, r1",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 61,
        mnemonique: "bne jump_intr (pris)",
        cycles: 3,
    },
];

/// Sonde finale de `findIRQ` quand plus aucun masque ne concorde : `ldr` 3 +
/// `cmp` 1 + `beq` **pris** 3 = **7** (le `b findIRQ` de L63 a déjà été
/// facturé dans la dernière itération manquée).
const FIND_FINAL: [Etape; 3] = [
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 57,
        mnemonique: "ldr r0, [r2, #4]",
        cycles: 3,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 58,
        mnemonique: "cmp r0, #0",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 59,
        mnemonique: "beq no_handler (pris)",
        cycles: 3,
    },
];

/// `jump_intr` / `got_handler` L76-L93 : lecture de l'adresse utilisateur,
/// bascule CPSR en mode System IRQ/FIQ actifs, **acquittement `IF` une fois**
/// (`strh r0,[r3,#2]`), `push {lr}`, `adr lr,IntrRet`, `bx r2` (1 + 2).
const JUMP_HANDLER: [Etape; 11] = [
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 76,
        mnemonique: "ldr r2, [r2]  @ handler utilisateur",
        cycles: 3,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 77,
        mnemonique: "cmp r2, #0",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 78,
        mnemonique: "beq no_handler (non pris)",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 84,
        mnemonique: "mrs r1, cpsr",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 85,
        mnemonique: "bic r1, r1, #0xdf",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 86,
        mnemonique: "orr r1, r1, #0x1f",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 87,
        mnemonique: "msr cpsr, r1",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 89,
        mnemonique: "strh r0, [r3, #2]  @ IF acquitté",
        cycles: 2,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 91,
        mnemonique: "push {lr}",
        cycles: 2,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 92,
        mnemonique: "adr lr, IntrRet",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 93,
        mnemonique: "bx r2",
        cycles: 3,
    },
];

/// `no_handler` L66-L71 : acquittement `IF`, restauration IME, `mov pc,lr`.
const NO_HANDLER: [Etape; 4] = [
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 68,
        mnemonique: "strh r1, [r3, #2]  @ IF acquitté",
        cycles: 2,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 69,
        mnemonique: "ldmfd sp!, {r0-r1,r3,lr}",
        cycles: 6,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 70,
        mnemonique: "str r1, [r3, #0x208]  @ IME restauré",
        cycles: 2,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 71,
        mnemonique: "mov pc, lr",
        cycles: 3,
    },
];

/// `IntrRet` L96-L110 : retour du handler, IME désarmé puis restauré, mode
/// IRQ rétabli (`0x92`), `msr spsr,r0`, `mov pc,lr`.
const EPILOGUE: [Etape; 11] = [
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 98,
        mnemonique: "pop {lr}",
        cycles: 3,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 99,
        mnemonique: "mov r3, #REG_BASE",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 100,
        mnemonique: "str r3, [r3, #0x208]",
        cycles: 2,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 102,
        mnemonique: "mrs r3, cpsr",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 103,
        mnemonique: "bic r3, r3, #0xdf",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 104,
        mnemonique: "orr r3, r3, #0x92",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 105,
        mnemonique: "msr cpsr, r3",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 107,
        mnemonique: "ldmfd sp!, {r0-r1,r3,lr}",
        cycles: 6,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 108,
        mnemonique: "str r1, [r3, #0x208]",
        cycles: 2,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 109,
        mnemonique: "msr spsr, r0",
        cycles: 1,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 110,
        mnemonique: "mov pc, lr",
        cycles: 3,
    },
];

/// Corps du handler de test installé dans la machine (ARM/IWRAM). Il
/// matérialise les deux effets observables de `testIrq` (`sio-timing.c`
/// L46-L49 : désarmer TM0, poser `timedOut`) plus le `bx lr` de retour.
/// Le handler C réel ayant une forme compiler-dépendante, le contrat de cycles
/// porte sur **ce corps de test déterministe** ; la table documente
/// séparément la position de `testIrq` dans `IntrTable` (indice 4).
const HANDLER_TEST: [Etape; 8] = [
    Etape {
        source: "sio-timing.c",
        ligne: 45,
        mnemonique: "mov r0, #0x04000000",
        cycles: 1,
    },
    Etape {
        source: "sio-timing.c",
        ligne: 46,
        mnemonique: "add r0, r0, #0x100",
        cycles: 1,
    },
    Etape {
        source: "sio-timing.c",
        ligne: 46,
        mnemonique: "mov r1, #0",
        cycles: 1,
    },
    Etape {
        source: "sio-timing.c",
        ligne: 46,
        mnemonique: "strh r1, [r0,#2]  @ REG_TM0CNT_H = 0",
        cycles: 2,
    },
    Etape {
        source: "sio-timing.c",
        ligne: 48,
        mnemonique: "mov r2, #marqueur",
        cycles: 1,
    },
    Etape {
        source: "sio-timing.c",
        ligne: 48,
        mnemonique: "mov r3, #0x42  @ timedOut",
        cycles: 1,
    },
    Etape {
        source: "sio-timing.c",
        ligne: 48,
        mnemonique: "str r3, [r2]",
        cycles: 2,
    },
    Etape {
        source: "InterruptDispatcher.s",
        ligne: 93,
        mnemonique: "bx lr  @ retour vers IntrRet",
        cycles: 3,
    },
];

const C_ENTREE: u64 = somme(&ENTREE);
const C_STUB: u64 = somme(&IRQBASE);
const C_PROLOGUE: u64 = somme(&INTR_MAIN_PROLOGUE);
const C_MISS: u64 = somme(&FIND_MISS);
const C_MATCH: u64 = somme(&FIND_MATCH);
const C_FINAL: u64 = somme(&FIND_FINAL);
const C_JUMP: u64 = somme(&JUMP_HANDLER);
const C_NO_HANDLER: u64 = somme(&NO_HANDLER);
const C_EPILOGUE: u64 = somme(&EPILOGUE);
const C_HANDLER: u64 = somme(&HANDLER_TEST);

/// `testIrq` est enregistré sur `IRQ_TIMER1` (`sio-timing.c` L56) : bit 4 de
/// `IE`/`IF`, donc entrée 4 de `IntrTable` (libgba `irqSet`, un bit = une
/// entrée). Quatre entrées sont visitées avant le handler.
const INDEX_TEST_IRQ: usize = 4;

/// Fenêtre complète, chemin **avec handler** (`testIrq`, indice 4).
const C_FENETRE_TESTIRQ: u64 = C_ENTREE
    + C_STUB
    + C_PROLOGUE
    + INDEX_TEST_IRQ as u64 * C_MISS
    + C_MATCH
    + C_JUMP
    + C_HANDLER
    + C_EPILOGUE;

/// Fenêtre complète, chemin **sans handler** (réveil SIO : `irqInit` n'installe
/// aucun handler pour `IRQ_SERIAL`, `sio-timing.c` L55-L59) : 16 entrées
/// visitées, sonde finale, puis `no_handler`.
const C_FENETRE_SANS_HANDLER: u64 =
    C_ENTREE + C_STUB + C_PROLOGUE + 16 * C_MISS + C_FINAL + C_NO_HANDLER;

/// Variante utilisée par les contrats comportementaux : handler en entrée 0
/// (VBlank), même séquence `IntrMain`.
const C_FENETRE_HANDLER_INDEX0: u64 =
    C_ENTREE + C_STUB + C_PROLOGUE + C_MATCH + C_JUMP + C_HANDLER + C_EPILOGUE;

/// Code machine de `IntrMain` (ROM épinglée, voir module doc) — 45
/// instructions + mot de pool `IntrTable = 0x03003358`.
const INTR_MAIN: [u32; 46] = [
    0xE3A0_3301, // mov r3, #0x04000000
    0xE593_2200, // ldr r2, [r3,#0x200]  (IE)
    0xE593_1208, // ldr r1, [r3,#0x208]  (IME)
    0xE583_3208, // str r3, [r3,#0x208]
    0xE14F_0000, // mrs r0, spsr
    0xE92D_400B, // stmfd sp!, {r0,r1,r3,lr}
    0xE002_1822, // and r1, r2, r2, lsr #16
    0xE153_20B8, // ldrh r2, [r3,#-8]
    0xE182_2001, // orr r2, r2, r1
    0xE143_20B8, // strh r2, [r3,#-8]
    0xE59F_2084, // ldr r2, [pc,#0x84]  (IntrTable)
    0xE283_3C02, // add r3, r3, #0x200
    0xE592_0004, // ldr r0, [r2,#4]      (findIRQ)
    0xE350_0000, // cmp r0, #0
    0x0A00_0003, // beq no_handler
    0xE010_0001, // ands r0, r0, r1
    0x1A00_0005, // bne jump_intr
    0xE282_2008, // add r2, r2, #8
    0xEAFF_FFF8, // b findIRQ
    0xE1C3_10B2, // strh r1, [r3,#2]     (no_handler : IF)
    0xE8BD_400B, // ldmfd sp!, {r0,r1,r3,lr}
    0xE583_1208, // str r1, [r3,#0x208]
    0xE1A0_F00E, // mov pc, lr
    0xE592_2000, // ldr r2, [r2]         (jump_intr)
    0xE352_0000, // cmp r2, #0
    0x0AFF_FFF8, // beq no_handler
    0xE10F_1000, // mrs r1, cpsr
    0xE3C1_10DF, // bic r1, r1, #0xdf
    0xE381_101F, // orr r1, r1, #0x1f
    0xE129_F001, // msr cpsr, r1
    0xE1C3_00B2, // strh r0, [r3,#2]     (IF acquitté)
    0xE52D_E004, // str lr, [sp,#-4]!    (push {lr})
    0xE28F_E000, // add lr, pc, #0       (IntrRet)
    0xE12F_FF12, // bx r2
    0xE49D_E004, // ldr lr, [sp], #4     (pop {lr})
    0xE3A0_3301, // mov r3, #0x04000000
    0xE583_3208, // str r3, [r3,#0x208]
    0xE10F_3000, // mrs r3, cpsr
    0xE3C3_30DF, // bic r3, r3, #0xdf
    0xE383_3092, // orr r3, r3, #0x92
    0xE129_F003, // msr cpsr, r3
    0xE8BD_400B, // ldmfd sp!, {r0,r1,r3,lr}
    0xE583_1208, // str r1, [r3,#0x208]
    0xE169_F000, // msr spsr, r0
    0xE1A0_F00E, // mov pc, lr
    0x0300_3358, // pool : IntrTable
];

/// Corps du handler de test (ARM/IWRAM) — correspond ligne à ligne à
/// [`HANDLER_TEST`].
const HANDLER_CODE: [u32; 8] = [
    0xE3A0_0301, // mov r0, #0x04000000
    0xE280_0C01, // add r0, r0, #0x100 -> TM0CNT_L
    0xE3A0_1000, // mov r1, #0
    0xE1C0_10B2, // strh r1, [r0,#2]  -> TM0CNT_H = 0
    0xE3A0_2403, // mov r2, #0x03000000
    0xE3A0_3042, // mov r3, #0x42
    0xE582_3000, // str r3, [r2]
    0xE12F_FF1E, // bx lr
];

// ============================================================================
// Helpers de lecture de source (aucune panique, aucun débordement)
// ============================================================================

fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

fn sans_commentaires(source: &str) -> String {
    let mut sortie = String::new();
    let mut en_bloc = false;
    for ligne in source.lines() {
        let mut code = String::new();
        let mut caracteres = ligne.chars().peekable();
        while let Some(caractere) = caracteres.next() {
            if en_bloc {
                if caractere == '*' && caracteres.peek() == Some(&'/') {
                    caracteres.next();
                    en_bloc = false;
                }
                continue;
            }
            if caractere == '/' && caracteres.peek() == Some(&'/') {
                break;
            }
            if caractere == '/' && caracteres.peek() == Some(&'*') {
                caracteres.next();
                en_bloc = true;
                continue;
            }
            code.push(caractere);
        }
        sortie.push_str(&code);
        sortie.push('\n');
    }
    sortie
}

/// Image BIOS factice : vecteur IRQ `b 0x128` (équivalent de `hle-bios.s`
/// L16) puis `irqBase` L116-L122, plus le vecteur de retour SWI `188h`.
fn bios_synthe() -> Vec<u8> {
    let mut image = vec![0_u8; 0x4000];
    for (offset, word) in [
        (0x18_usize, 0xEA00_0042_u32), // b 0x128 (`b irqBase`) : 0x18 + 8 + 4×0x42
        (0x128, 0xE92D_500F),          // stmfd sp!, {r0-r3,r12,lr}
        (0x12C, 0xE3A0_0301),          // mov r0, #0x04000000
        (0x130, 0xE28F_E000),          // add lr, pc, #0
        (0x134, 0xE510_F004),          // ldr pc, [r0,#-4]
        (0x138, 0xE8BD_500F),          // ldmfd sp!, {r0-r3,r12,lr}
        (0x13C, 0xE25E_F004),          // subs pc, lr, #4
        (0x188, 0xE1B0_F00E),          // movs pc, lr (retour SWI)
        (0x190, 0xE3A0_2004),          // mov r2, #4 (dernier prefetch SWI)
    ] {
        if let Some(slot) = image.get_mut(offset..offset + 4) {
            slot.copy_from_slice(&word.to_le_bytes());
        }
    }
    image
}

/// Machine `swi Halt` · BIOS stub · `IntrMain` réel · `IntrTable` à `index`
/// (0 = VBlank pour le contrat comportemental, 4 = `testIrq` pour la table,
/// 16 = 16 entrées sans masque VBlank ni handler : `findIRQ` les parcourt
/// toutes puis bascule sur `no_handler`).
fn machine_halt(index: usize, masque: u16) -> Cpu<TraceBus<MemoryMap>> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + 8];
    if let Some(slot) = rom.get_mut(0..4) {
        slot.copy_from_slice(&SWI_HALT.to_le_bytes());
    }
    if let Some(slot) = rom.get_mut(4..8) {
        slot.copy_from_slice(&0xE1A0_5005u32.to_le_bytes()); // mov r5, r5
    }
    let mut cpu = Cpu::new(TraceBus::new(MemoryMap::new()));
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.bus_mut().load_bios(&bios_synthe());
    for (position, mot) in INTR_MAIN.iter().enumerate() {
        let decalage = u32::try_from(position).unwrap_or(0).wrapping_mul(4);
        cpu.bus_mut()
            .write32(ADRESSE_INTR_MAIN.wrapping_add(decalage), *mot);
    }
    for (position, mot) in HANDLER_CODE.iter().enumerate() {
        let decalage = u32::try_from(position).unwrap_or(0).wrapping_mul(4);
        cpu.bus_mut()
            .write32(ADRESSE_HANDLER.wrapping_add(decalage), *mot);
    }
    if index < 16 {
        let entree = INTR_TABLE.wrapping_add(u32::try_from(index).unwrap_or(15) * 8);
        cpu.bus_mut().write32(entree, ADRESSE_HANDLER);
        cpu.bus_mut()
            .write32(entree.wrapping_add(4), u32::from(masque));
    } else if index == 16 {
        // 16 entrées non nulles, sans bit VBlank et sans handler : `findIRQ`
        // visite les 16 masques puis lit une sonde finale à zéro -> no_handler.
        for i in 0..16_u32 {
            let entree = INTR_TABLE.wrapping_add(i.wrapping_mul(8));
            cpu.bus_mut().write32(entree, 0);
            cpu.bus_mut()
                .write32(entree.wrapping_add(4), 1_u32 << (i + 1));
        }
    }
    cpu.bus_mut().write32(VECTEUR_HANDLER, ADRESSE_INTR_MAIN);
    cpu.bus_mut().write16(DISPSTAT, ENABLE_VBLANK);
    cpu.bus_mut().write16(IE, masque);
    cpu.bus_mut().write32(IME, 1);
    cpu.registers_mut().set_flag(FLAG_I, false);
    cpu
}

// ============================================================================
// Contrat 1 — la table de cycles est committée et dérivée, non calée
// ============================================================================

/// La table entière est vérifiée par sommes : chaque ligne porte sa source et
/// son numéro de ligne ; les totaux sont des sommes de `1S+nI` / `2+N+S`,
/// jamais des valeurs lues dans une colonne d'oracle.
#[test]
#[ignore = "WIP"]
fn table_de_cycles_est_derivee_instruction_par_instruction() {
    assert_eq!(C_ENTREE, 5, "ARMWritePC(0x18) 2 + b irqBase 3");
    assert_eq!(C_STUB, 25, "irqBase L117-L122 : 7+1+1+5+8+3");
    assert_eq!(C_PROLOGUE, 26, "IntrMain L37-L52");
    assert_eq!(C_MISS, 11, "findIRQ itération sans concordance L57-L63");
    assert_eq!(C_MATCH, 9, "findIRQ itération concordante L57-L61");
    assert_eq!(C_FINAL, 7, "findIRQ sonde finale L57-L59");
    assert_eq!(C_JUMP, 17, "jump_intr/got_handler L76-L93");
    assert_eq!(C_NO_HANDLER, 13, "no_handler L66-L71");
    assert_eq!(C_EPILOGUE, 22, "IntrRet L96-L110");
    assert_eq!(C_HANDLER, 12, "handler de test (8 instructions IWRAM)");
    assert_eq!(
        C_FENETRE_TESTIRQ, 160,
        "testIrq (indice 4) : entrée+stub+prologue+4×miss+match+jump+handler+épilogue"
    );
    assert_eq!(
        C_FENETRE_SANS_HANDLER, 252,
        "réveil SIO sans handler : entrée+stub+prologue+16×miss+final+no_handler"
    );

    for etape in ENTREE
        .iter()
        .chain(IRQBASE.iter())
        .chain(INTR_MAIN_PROLOGUE.iter())
        .chain(FIND_MISS.iter())
        .chain(FIND_MATCH.iter())
        .chain(FIND_FINAL.iter())
        .chain(JUMP_HANDLER.iter())
        .chain(NO_HANDLER.iter())
        .chain(EPILOGUE.iter())
        .chain(HANDLER_TEST.iter())
    {
        assert!(
            etape.ligne > 0 && etape.cycles > 0,
            "{} L{} : une ligne de la table doit être sourcée et positive",
            etape.source,
            etape.ligne
        );
    }
}

/// Aucune valeur de la colonne `expected` de l'oracle ni aucun score de la
/// suite de référence ne doit être recopié : les durées de la table sont
/// toutes des sommes d'étapes élémentaires, jamais des littéraux isolés.
#[test]
#[ignore = "WIP"]
fn table_sans_ancre_de_score_ni_valeur_doracle() {
    let code = sans_commentaires(&lire("tests/cpu_halt_irq.rs"));
    for ligne in code
        .lines()
        .filter(|ligne| ligne.trim_start().starts_with("const C_"))
    {
        // Une constante dérivée ne contient que des noms de sommes (C_...)
        // ou de petits compteurs structurels (indice 4, 16 entrées) : aucun
        // littéral de cycle complet, aucun score à plusieurs milliers.
        let mut suite_chiffres = 0_usize;
        for caractere in ligne.chars() {
            if caractere.is_ascii_digit() {
                suite_chiffres += 1;
                assert!(
                    suite_chiffres < 3,
                    "constante de cycle dérivée attendue, pas un littéral de score : {ligne}"
                );
            } else {
                suite_chiffres = 0;
            }
        }
        assert_eq!(
            u8::from(ligne.contains("0x")),
            0,
            "aucune durée hexadécimale recopiée dans une constante de cycle : {ligne}"
        );
    }
    for etape in ENTREE
        .iter()
        .chain(IRQBASE.iter())
        .chain(INTR_MAIN_PROLOGUE.iter())
        .chain(FIND_MISS.iter())
        .chain(FIND_MATCH.iter())
        .chain(FIND_FINAL.iter())
        .chain(JUMP_HANDLER.iter())
        .chain(NO_HANDLER.iter())
        .chain(EPILOGUE.iter())
        .chain(HANDLER_TEST.iter())
    {
        assert!(
            etape.cycles <= 8,
            "{} L{} : une étape GBATEK ne dépasse pas 8 cycles (pas de \
             valeur d'oracle)",
            etape.source,
            etape.ligne
        );
    }
}

// ============================================================================
// Contrat 2 — le descripteur `gba-core` est le contrat GBATEK par défaut
// ============================================================================

#[test]
#[ignore = "WIP"]
fn irq_window_defaut_est_le_descripteur_gbatek() {
    let carte = MemoryMap::new();
    let fenetre = carte.irq_window();
    assert_eq!(fenetre, IrqWindow::GBATEK);
    assert_eq!(fenetre.vector, 0x0000_0018);
    assert_eq!(fenetre.handler_pointer, 0x0300_7FFC);
    assert_eq!(fenetre.flag, 0x0300_7FF8);
    for registre in [
        IrqRegister::R0,
        IrqRegister::R1,
        IrqRegister::R2,
        IrqRegister::R3,
        IrqRegister::R12,
        IrqRegister::Lr,
    ] {
        assert_eq!(
            u8::from(fenetre.preserves(registre)),
            1,
            "le stub BIOS préserve {registre:?}"
        );
    }
    let encode = serde_json::to_string(&fenetre).unwrap_or_default();
    let decode: IrqWindow = serde_json::from_str(&encode).unwrap_or_default();
    assert_eq!(
        decode, fenetre,
        "IrqWindow reste sérialisable (Time-Travel)"
    );
}

// ============================================================================
// Contrat 3 — contrôle de structure : le Halt n'utilise plus le repli HLE
// ============================================================================

/// `simule_dispatch_irq` (réplication `flag |= IE&IF` + `IF = IE&IF` sans
/// exécuter le stub ni `IntrMain`) est le chemin W9 du Halt. W10 exige que
/// `exec.rs` consulte `Bus::irq_window()` et ouvre la fenêtre imbriquée sur
/// ce chemin. Le contrôle porte sur le code (commentaires retirés), sans
/// imposer de nom de fonction à `@dev-core`.
#[test]
#[ignore = "WIP"]
fn exec_halt_ouvre_la_fenetre_irq_sans_replication_hle() {
    let code = sans_commentaires(&lire("crates/gba-cpu/src/exec.rs"));
    assert_eq!(
        u8::from(code.contains(".irq_window()")),
        1,
        "exec.rs doit lire le descripteur matériel via Bus::irq_window()"
    );
    assert_eq!(
        u8::from(code.contains("enter_nested_execution()")),
        1,
        "la fenêtre d'IRQ utilise la paire enter/exit existante"
    );
    assert_eq!(
        u8::from(code.contains("exit_nested_execution()")),
        1,
        "la fenêtre d'IRQ doit être refermée"
    );

    let debut = match code.find("0x02 => {") {
        Some(position) => position,
        None => return,
    };
    let reste = match code.get(debut..) {
        Some(slice) => slice,
        None => return,
    };
    let fin = match reste.find("0x04 => {") {
        Some(position) => position,
        None => reste.len(),
    };
    let bras_halt = reste.get(..fin).unwrap_or("");
    assert_eq!(
        u8::from(bras_halt.contains("simule_dispatch_irq")),
        0,
        "le bras Halt ne doit plus appeler la réplication HLE"
    );
    assert_eq!(
        u8::from(bras_halt.contains(", true)")),
        0,
        "le bras Halt ne doit plus demander `simule = true` à attente_reveil"
    );
}

// ============================================================================
// Contrats comportementaux — stub BIOS + IntrMain réels au sein du SWI Halt
// ============================================================================

/// **Avec handler** (`IntrTable[0]` = VBlank) : le handler de test tourne au
/// sein de la seule instruction `SWI Halt`. On vérifie la chaîne matérielle :
/// vecteur `0x18` → `irqBase` → `IntrMain` → handler → `IntrRet` → `subs`.
/// `IF` est acquitté **une fois** par `IntrMain`, le miroir reçoit `IE & IF`,
/// le CPSR d'origine est restauré, le PC revient juste après le SWI et la
/// comptabilité `t1 − t0 == Cpu::cycle() == step` tient.
#[test]
#[ignore = "WIP"]
fn halt_execute_stub_bios_et_intrmain_avec_handler() {
    let mut cpu = machine_halt(0, IF_VBLANK);
    assert_eq!(
        cpu.bus_mut().read32(MARQUEUR),
        0,
        "prérequis : marqueur vierge"
    );
    assert_eq!(
        cpu.bus_mut().if_writes().len(),
        0,
        "prérequis : aucune écriture IF avant le SWI"
    );
    let cpsr_avant = cpu.registers().cpsr();
    let registres_avant: [u32; 5] = [
        cpu.registers().get(0).unwrap_or(0),
        cpu.registers().get(1).unwrap_or(0),
        cpu.registers().get(2).unwrap_or(0),
        cpu.registers().get(3).unwrap_or(0),
        cpu.registers().get(12).unwrap_or(0),
    ];

    let t0 = cpu.bus().inner().scheduler().now();
    let cycles = cpu.step_instruction();
    let t1 = cpu.bus().inner().scheduler().now();

    assert_eq!(
        cpu.bus_mut().read32(MARQUEUR),
        0x42,
        "le handler utilisateur installé dans IntrTable doit s'exécuter AU \
         SEIN du Halt — la réplication HLE ne l'exécute jamais"
    );
    assert_eq!(
        cpu.bus_mut().read16(T0_H),
        0,
        "le handler a désarmé TM0 (rôle de testIrq, sio-timing.c L46)"
    );
    let ecritures = cpu.bus_mut().if_writes();
    assert_eq!(ecritures.len(), 1, "IF acquitté exactement une fois");
    assert_eq!(
        ecritures.first().copied().unwrap_or(0) & IF_VBLANK,
        IF_VBLANK,
        "l'acquittement porte le masque IE & IF (write-1-clear GBATEK)"
    );
    assert_eq!(
        cpu.bus_mut().read16(IF) & IF_VBLANK,
        0,
        "IF0 effacé au retour"
    );
    assert_eq!(
        cpu.bus_mut().read32(DRAPEAU) & u32::from(IF_VBLANK),
        u32::from(IF_VBLANK),
        "03007FF8h reçoit IE & IF (miroir IntrWait)"
    );
    assert_eq!(
        cpu.registers().cpsr(),
        cpsr_avant,
        "CPSR restauré par subs pc,lr,#4"
    );
    assert_eq!(
        cpu.registers().mode(),
        CpuMode::System,
        "retour en mode System"
    );
    let registres_apres: [u32; 5] = [
        cpu.registers().get(0).unwrap_or(0),
        cpu.registers().get(1).unwrap_or(0),
        cpu.registers().get(2).unwrap_or(0),
        cpu.registers().get(3).unwrap_or(0),
        cpu.registers().get(12).unwrap_or(0),
    ];
    for (avant, apres) in registres_avant.iter().zip(registres_apres.iter()) {
        assert_eq!(avant, apres, "registre préservé par le stub BIOS");
    }
    assert_eq!(
        cpu.registers().pc(),
        ROM_BASE + 4,
        "retour à l'instruction suivant le SWI"
    );
    assert_eq!(t1 - t0, cycles, "invariant t1 - t0 == cycles (ADR-004 §3)");
    assert_eq!(cpu.cycle(), cycles, "Cpu::cycle() aligné sur le Scheduler");
    assert!(
        cycles >= DELAI_VBLANK + LATENCE_DISPATCH + C_FENETRE_HANDLER_INDEX0,
        "le total inclut l'attente matérielle (VBlank + 7) ET les {} cycles \
         de la fenêtre dérivée",
        C_FENETRE_HANDLER_INDEX0
    );
}

/// **Sans handler** (`IntrTable` : 16 masques non nuls hors VBlank, handler
/// nul, réveil VBlank) : `findIRQ` parcourt les 16 entrées, la sonde finale
/// bascule sur `no_handler`, `IF` est acquitté une fois et le contexte est
/// restauré — sans exécuter le handler de test.
#[test]
#[ignore = "WIP"]
fn halt_execute_intrmain_sans_handler_et_acquitte_if_une_fois() {
    let mut cpu = machine_halt(16, IF_VBLANK); // 16 => 16 entrées sans concordance
    assert_eq!(
        cpu.bus_mut().read32(MARQUEUR),
        0,
        "prérequis : marqueur vierge"
    );

    let t0 = cpu.bus().inner().scheduler().now();
    let cycles = cpu.step_instruction();
    let t1 = cpu.bus().inner().scheduler().now();

    assert_eq!(
        cpu.bus_mut().read32(MARQUEUR),
        0,
        "aucun handler à exécuter"
    );
    let ecritures = cpu.bus_mut().if_writes();
    assert_eq!(
        ecritures.len(),
        1,
        "IF acquitté une seule fois dans no_handler"
    );
    assert_eq!(
        ecritures.first().copied().unwrap_or(0) & IF_VBLANK,
        IF_VBLANK,
        "masque d'acquittement = IE & IF"
    );
    assert_eq!(
        cpu.bus_mut().read32(DRAPEAU) & u32::from(IF_VBLANK),
        u32::from(IF_VBLANK),
        "le miroir est mis à jour même sans handler"
    );
    assert_eq!(cpu.registers().mode(), CpuMode::System, "mode restauré");
    assert_eq!(cpu.registers().pc(), ROM_BASE + 4, "PC restauré");
    assert_eq!(t1 - t0, cycles, "invariant t1 - t0 == cycles");
    assert_eq!(cpu.cycle(), cycles, "compteur CPU aligné");
}

/// Les deux chemins partagent le même réveil VBlank et le même coût fixe du
/// SWI : leur **écart** de cycles doit être exactement la différence des deux
/// colonnes de la table committée. C'est la preuve que `@dev-core` facture
/// réellement `findIRQ` et les deux épilogues, et non un offset plat.
#[test]
#[ignore = "WIP"]
fn ecart_des_deux_chemins_egale_lecart_de_la_table() {
    let mut avec = machine_halt(0, IF_VBLANK);
    let cycles_avec = avec.step_instruction();
    let mut sans = machine_halt(16, IF_VBLANK);
    let cycles_sans = sans.step_instruction();

    assert_eq!(
        cycles_sans.saturating_sub(cycles_avec),
        C_FENETRE_SANS_HANDLER - C_FENETRE_HANDLER_INDEX0,
        "chemin sans handler (16 entrées + no_handler) minus chemin avec \
         handler (1 entrée + jump + épilogue) = écart dérivé, pas un calage"
    );
}
