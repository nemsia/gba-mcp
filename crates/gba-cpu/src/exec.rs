//! **Exécuteur ARM7TDMI** (ticket S1-05).
//!
//! Consomme le contrat de décodage ([`crate::decode`]) produit par
//! [`crate::Cpu::next_instruction`] et fait progresser la machine :
//! ALU + Barrel Shifter avec sémantique complète des drapeaux NZCV,
//! mémoire (LDR/STR, LDM/STM, demi-mots, SWP), branches (B/BL/BX),
//! multiplications, MSR/MRS — en **ARM** (S1-05) et en **Thumb** (S1-06,
//! les 19 formats).
//!
//! # Invariants
//!
//! - **Déterminisme strict** : aucun accès à l'horloge système, aucun aléatoire.
//! - **Zéro panique** : indices bornés par `Option`, arithmétique `wrapping_*`.
//! - **Pipeline** : `R15` lu comme opérande vaut `fetch + 8` (ARM) ; le PC non
//!   écrit est avancé à `fetch + 4` avant l'exécution.
//! - **Timing** : [`CYCLES_PER_INSTRUCTION`] vaut 1 en mémoire plate — les
//!   *waitstates* arrivent avec `gba-mem` (Sprint 2), ce qui alimentera le
//!   décompte réel de [`Cpu::run_frame`].

use gba_core::{Bus, IrqWindow};

use crate::cpu::Cpu;
use crate::decode::{
    AluOp, ArmKind, BlockMode, HalfAccess, HalfOffset, HiOp, Instruction, Operand, Shift, ShiftOp,
    ThumbAluOp, ThumbKind, decode_arm, decode_thumb,
};
use crate::registers::{CpuMode, FLAG_C, FLAG_I, FLAG_N, FLAG_T, FLAG_V, FLAG_Z};

/// Cycles par instruction en mémoire plate (placeholder Sprint 1).
const CYCLES_PER_INSTRUCTION: u64 = 1;

/// **Base HLE d'un SWI** (S2-18 lot B) — mGBA `src/gba/bios.c`,
/// `GBASwi16`, bloc `if (!useStall)` : `cycles += 45 +
/// activeNonseqCycles16`. La constante `45` approxime le prologue, le
/// dispatch et l'épilogue de `hle-bios.s` (`swiBase`) ; le `N16` est
/// compté à part par [`Cpu::nonseq16`].
///
/// Ancrages `roms/mgba-suite/src/timing.c` (colonnes ARM/IWRAM, où tout
/// waitstate vaut 0 et la base est donc isolée) : « BIOS Sqrt »
/// **104** = 5 × 1 + (1 + 45 + 53), « BIOS Division 2 » **78** = 5 + 3 +
/// (1 + 45 + 24), « BIOS Sqrt 3 » **1137** = 4 + 3 + (1 + 45 + 1084).
const BASE_HLE_SWI: u64 = 45;

/// **Surcoût du chemin SWI réel** pour `CpuSet` (0x0B) et `CpuFastSet`
/// (0x0C) — S2-21. mGBA `src/gba/bios.c`, `GBASwi16`, route ces deux cas
/// vers `ARMRaiseSWI(cpu); return;` (comme 02/04/05) : la **vraie** routine
/// `src/gba/hle-bios.s` est exécutée (`swiTable[0x0B]` / `[0x0C]`), et non
/// le raccourci HLE du bloc `if (!useStall)` facturé par [`BASE_HLE_SWI`].
///
/// Décompte dérivé (région BIOS : `N32/S32 = 0`) :
/// - `ARMRaiseSWI = ARMWritePC(08h)` : **2** ;
/// - `swiBase` : les **7 `nop`** = **7**, `movne lr,pc` = **1**,
///   `bxne r12` = **1 + 2** de son `ARMWritePC` = **3**,
///   `swieq 0xF00000` non pris = **1** ;
/// - retour de la routine `CpuFastSet` : `ldmfd sp!, {r4-r10, pc}` écrit
///   `PC` et paie son propre `ARMWritePC` = **2** (vers l'épilogue de
///   `swiBase`) — terme absent du chemin HLE.
///
/// Soit `2 + 7 + 1 + 3 + 1 + 2 = 16`, ce qui porte le coût fixe de `45` à
/// **61** (`61 − 45 = 16`, uniformément en ARM/Thumb et sur les deux SWI).
/// Ancrage matériel (`roms/mgba-suite/src/timing.c`, colonne « CpuSet »
/// exécutée par `swi $0xC0000`, harnais soustrait) : **3390** en ARM/IWRAM
/// = `1 + 61 + 0 + 0x100×13`, **3411** en ARM/ROM `0000` =
/// `1 + 61 + 21 + 0x100×13`. Valeur dérivée du matériel, non calée sur un
/// verdict de suite.
const SURCOUT_CHEMIN_REEL: u64 = 2 + 7 + 1 + 3 + 1 + 2;

/// Limite haute de la région BIOS (16 Ko) pour le suivi de la région
/// d'exécution (protection BIOS — ADR-004 §2).
const BIOS_EXEC_LIMIT: u32 = 0x4000;

/// **Adresse de reprise BIOS — `Halt` (SWI 02h)** (W28) : instruction BIOS
/// non exécutée au moment où l'IRQ est levée par l'écriture `HALTCNT` en
/// `0x1B0`, que le `subs pc, lr, #4` du stub doit ré-exécuter. Sources :
/// GBATEK « BIOS Halt Functions » / « BIOS Interrupt handling », BIOS
/// officielle `0x1AC … 0x1B4 bx lr`, `hle-bios.s::Halt`. Ce n'est **pas**
/// l'appelant ROM du SWI ; aucune valeur de suite n'intervient ici.
const REPRISE_BIOS_HALT: u32 = 0x0000_01B4;

/// **Adresse de reprise BIOS — `IntrWait`/`VBlankIntrWait` (SWI 04h/05h)**
/// (W28) : `0x348 bl 0x358` de la boucle de la BIOS officielle, interrompue
/// à l'écriture `HALTCNT` en `0x344` (GBATEK : `VBlankIntrWait` pose
/// `r0=1, r1=1` puis exécute `IntrWait`). Sources : GBATEK « BIOS Functions
/// → IntrWait/VBlankIntrWait », BIOS officielle `0x330 … 0x354`,
/// `hle-bios.s::IntrWait`.
const REPRISE_BIOS_INTR_WAIT: u32 = 0x0000_0348;

/// **Épilogue BIOS — file commune `0x170…0x184`** (W29) : `pop {r2,lr}`
/// (`LDM nS+1N+1I`, n=2), `mov ip,#0xd3` (`ALU 1S`), `msr cpsr_fc,ip`
/// (`MSR 1S`), `ldm sp!,{fp}` (`LDM`, n=1), `msr spsr_fc,fp` (`MSR 1S`),
/// `pop {fp,ip,lr}` (`LDM`, n=3). Sources : GBATEK « ARM Instruction Summary »
/// et « ARM CPU Instruction Cycle Times », région BIOS `1/1/1` (GBATEK
/// « Address Bus Width and CPU Read/Write Access Widths »), désassemblage de
/// la BIOS officielle épinglée et `hle-bios.s::swiBase` L57-61. Durée
/// dérivée instruction par instruction : `4 + 1 + 1 + 3 + 1 + 5`.
const EPILOGUE_BIOS_QUEUE_COMMUNE: u64 = 4 + 1 + 1 + 3 + 1 + 5;

/// **Épilogue BIOS — `Halt` (SWI 02h), `0x1B4 bx lr`** (W29) : `BX 2S+1N`
/// évalué en région BIOS `1/1/1` = `2 + 1`. C'est l'instruction non exécutée
/// au moment de l'écriture `HALTCNT` en `0x1B0` — voir [`REPRISE_BIOS_HALT`].
/// Sources : GBATEK « ARM Instruction Summary », « BIOS Halt Functions » et
/// « BIOS Interrupt handling », BIOS officielle épinglée `0x1AC…0x1B4`,
/// `hle-bios.s::Halt`, `arm.c::ARMRaiseIRQ` (épinglé).
const EPILOGUE_BIOS_HALT: u64 = 2 + 1;

/// **Épilogue BIOS — `IntrWait`/`VBlankIntrWait` (SWI 04h/05h),
/// `0x348…0x354`** (W29) : `BL 2S+1N`, `mov` (`ALU 1S`), `strb`/`strb`
/// (`STR 2N`, I/O `1/1/1`), `ldrh` (`LDR 1S+1N+1I`, I/O), `ands`/`eorne`
/// (`ALU 1S`), `strhne` pris (`STRH 2N`), `bx` (×2, `BX 2S+1N`), `beq` non
/// pris (`cond=false 1S`), `pop {r4,lr}` (`LDM`, n=2). Sources : GBATEK
/// « ARM Instruction Summary », « ARM CPU Instruction Cycle Times » et
/// « BIOS Functions → IntrWait/VBlankIntrWait », BIOS `1/1/1` et I/O `1/1/1`
/// (GBATEK « Address Bus Width… »), BIOS officielle épinglée `0x330…0x354`,
/// `hle-bios.s::IntrWait`, `bios.c::IntrWait` (épinglé). La branche
/// « re-halte » (`beq` pris) n'est pas observée et n'est pas facturée ici.
const EPILOGUE_BIOS_INTR_WAIT: u64 = 3 + 1 + 2 + 3 + 1 + 1 + 2 + 2 + 3 + 1 + 4 + 3;

/// *Interrupt Check Flag* du BIOS (GBATEK, `IntrWait`/`VBlankIntrWait`) —
/// miroir documenté `03FFFFF8h` : l'IWRAM est masquée sur `addr & 0x7FFF`
/// (`gba-mem`, `locate`), les deux adresses tombent donc au même octet.
const DRAPEAU_INTERRUPTION: u32 = 0x0300_7FF8;

/// Registre global `IME` (bit 0 — GBATEK « Interrupt Master Enable »).
const IME_IO: u32 = 0x0400_0208;

/// Registre `IE` (masque d'interruptions autorisées).
const IE_IO: u32 = 0x0400_0200;

/// Registre `IF` (drapeaux en attente — écriture « 1 pour effacer »).
const IF_IO: u32 = 0x0400_0202;

/// **Borne anti-hang** du fast-forward d'attente (S2-07) : GBATEK décrit
/// une attente dont `IE & IF` ne devient jamais non nul comme un
/// *lock-up*, mais une attente non bornée figerait le harnais (budget
/// `DEFAULT_MAX_STEPS` compte des **instructions**, l'attente consomme du
/// **temps**) : l'attente rend donc la main après 4 trames **moins une
/// marge de 1024 cycles**, strictement supérieure au coût maximal d'une
/// instruction SWI (1 + refill vecteur `08h` + fetch + accès) — le total
/// reste ainsi sous le plafond du contrat (`4 × CYCLES_PER_FRAME`).
/// Hypothèse ouverte à ratifier (`@architect`/Chef de Projet), cf. ticket.
const BORNE_ATTENTE_SWI: u64 = crate::CYCLES_PER_FRAME * 4 - 1024;

/// **Plafond de profondeur d'imbrication** des fenêtres d'exécution
/// (correctif de l'audit PR #44 — risque n°1) : au-delà,
/// [`Cpu::execution_imbriquee`] bascule en **repli `simule`** (réplication
/// du dispatch : `flag |= IE&IF` + acquittement `IF`, **pas** d'exécution
/// du handler — la sémantique antérieure à la fenêtre imbriquée) au lieu
/// d'ouvrir une fenêtre. La pile native (cadres d'exécution + `Vec` de
/// fenêtres) est ainsi bornée à 8 niveaux ≈ quelques Ko, là où un ROM
/// adversarial (handler qui efface `CPSR.I` puis boucle sur `swi IntrWait`
/// sans acquitter `IF`) ferait croître la pile jusqu'au débordement
/// (SIGSEGV ⇒ crash process — contre-esprit du « zéro panic »).
///
/// **Choix de la valeur (8)** : sur matériel réel, l'imbrication IRQ est
/// typiquement ≤ 2-3 (le BIOS et les handlers courants gardent `CPSR.I`
/// posé ; seul un handler qui l'efface explicitement — `msr`, licite en
/// mode IRQ privilégié — peut être ré-entrée à son tour). 8 laisse donc
/// une marge légitime > 2× au-delà du pire cas réellement observé, tout en
/// bornant la pile native très largement sous les 8 Mo du thread principal
/// (le scénario adversarial non borné atteint des milliers de niveaux,
/// `BORNE_ATTENTE_SWI / ~200` cycles par niveau). Hypothèse documentée
/// (audit PR #44), dormante sur les suites existantes.
pub const PROFONDEUR_MAX_IMBRIQUEE: u32 = 8;

/// Attente interne d'une multiplication — GBATEK « Execution Time: 1S+mI »
/// (§ Multiply) : `m` dépend des bits de poids fort de **Rs** — 1 si les
/// bits 31:8 sont tous à 0 (ou tous à 1 pour une opération **signée**),
/// 2 pour 31:16, 3 pour 31:24, 4 sinon.
///
/// `base` porte les cycles propres à l'instruction : MUL `0`, MLA `+1I`,
/// UMULL/SMULL `+1I`, UMLAL/SMLAL `+2I` — exactement les `WAIT` que mGBA
/// passe à `ARM_WAIT_SMUL` / `ARM_WAIT_UMUL` (dont la règle `m` est
/// signée pour les premiers, non signée pour les seconds).
fn multiply_wait(rs: u32, signed: bool, base: u64) -> u64 {
    const MASKS: [(u32, u32); 3] = [
        (0xFFFF_FF00, 0xFFFF_FF00),
        (0xFFFF_0000, 0xFFFF_0000),
        (0xFF00_0000, 0xFF00_0000),
    ];
    let m = MASKS
        .iter()
        .position(|&(mask, ones)| {
            let high = rs & mask;
            high == 0 || (signed && high == ones)
        })
        .map_or(4, |index| index + 1);
    base + m as u64
}

/// **Corps de boucle d'un transfert de bloc ARM** (S2-17, oracle mGBA
/// `GBALoadMultiple`/`GBAStoreMultiple`, `src/gba/memory.c` `LDM_LOOP`/
/// `STM_LOOP`) : le coût d'accès est signé —
/// `wait = S32(données) − N32(données) + n × (1 + S32(données))`, plus `1`
/// en fin de boucle LDM uniquement. En IWRAM (`S32 = N32 = 0`) on retrouve
/// `LDM = n+1` / `STM = n` (GBATEK `1S + nI + 1I`), en ROM l'amorce `−(N−S)`
/// compense le premier accès non séquentiel.
///
/// `s_data` porte `S32` de la région de données et `penalty_data` son
/// `N32 − S32`, tous deux servis par le bus. Le **masque vide** est passé
/// avec `count = 16` (16 accès effectifs dans `LDM_LOOP`/`STM_LOOP`,
/// `GBATEK` § LDM/STM) et paie le `+1` de fin de boucle comme le LDM —
/// contrat A6 : `LDM = 1+16+1+2 = 20`, `STM = 1+16+1 = 18` en IWRAM.
fn block_loop_wait(load: bool, empty: bool, count: u32, s_data: u64, penalty_data: u64) -> i64 {
    let s = i64::try_from(s_data).unwrap_or(i64::MAX);
    let penalty = i64::try_from(penalty_data).unwrap_or(i64::MAX);
    let n = i64::from(count);
    0_i64
        .saturating_sub(penalty)
        .saturating_add(n.saturating_mul(s.saturating_add(1)))
        .saturating_add(i64::from(load || empty))
}

/// **Plafond de compensation du buffer de prefetch** sur un bloc LDM/STM
/// (S2-17). `Bus::prefetch_stall` modélise `GBAMemoryStall` et peut rendre
/// un wait fortement négatif pour un bloc de plusieurs registres ; les
/// ancres `timing.c` (`4000`, `S16 = 2`) montrent que le remplissage ne paie
/// au plus que `1 + 3 × S16` cycles : au-delà, la pénalité `N − S` de la
/// région d'exécution reste due (`LDM6` 8 au lieu de 6, `STM6` 7 au lieu de
/// 6). Les fenêtres `S16 = 1` conservent le comportement mGBA (S2-15b).
/// `stalled` est la valeur renvoyée par le bus, `wait` l'entrée, `s16_exec`
/// le `S16` de la région d'exécution.
fn borne_prefetch_bloc(wait: i64, stalled: i64, s16_exec: u64) -> i64 {
    // `S16 = 1` garde le comportement mGBA intégral (les colonnes `4010`
    // suivent déjà la table à un cycle près — divergence S2-15b documentée,
    // un plafonnement supplémentaire les ferait retomber d'un cycle) : le
    // plafond ne s'applique qu'aux fenêtres `S16 >= 2` (`4000`/`4004`).
    if s16_exec < 2 {
        return stalled;
    }
    let cap = i64::try_from(s16_exec)
        .unwrap_or(i64::MAX)
        .saturating_mul(3)
        .saturating_add(1);
    stalled.max(wait.saturating_sub(cap))
}

impl<B: Bus> Cpu<B> {
    /// Exécute la prochaine instruction et retourne les cycles consommés
    /// (ajoutés au compteur de [`Cpu::cycle`]).
    ///
    /// Les deux modes sont exécutés (S1-05 ARM, S1-06 Thumb) ; un encodage
    /// indéfini est ignoré : le PC avance et la machine continue.
    pub fn step_instruction(&mut self) -> u64 {
        // Blocage CPU par DMA (S2-19c, mGBA `GBAProcessEvents` L331-359) :
        // tant qu'un transfert est en cours, aucune instruction n'est
        // décodée — ni fetch, ni entrée IRQ, ni avancement du PC. Le bus a
        // déjà avancé son Scheduler lui-même : ces cycles ne lui sont PAS
        // repassés (`Bus::tick`), ils sont seulement ajoutés au total et au
        // compteur CPU (anti-double-comptage, contrat B3/B4).
        let attente = self.bus.tick_until_cpu_ready();
        if attente > 0 || self.bus.cpu_blocked() {
            self.cycles = self.cycles.saturating_add(attente);
            return attente;
        }

        let fetch = self.registers.pc();

        // Waitstates (ADR-004 §3) : compteur d'accès propre à chaque
        // instruction — consommé juste avant le tick ci-dessous.
        self.bus.reset_access_cycles();

        // Entrée IRQ (ticket S2-04, latence S2-18 lot A) : ligne du bus ET
        // échéance de dispatch dues (`irq_dispatchable` — mGBA progresse
        // `irqEvent` de `GBA_IRQ_DELAY = 7` cycles après la levée), plus le
        // masque CPSR.I.
        // L'entrée CONSOMME l'instruction : le handler (vecteur 0x18)
        // s'exécute à l'appel suivant, LR = adresse de l'instruction NON
        // exécutée (`fetch`) + 4 — `SUBS PC, LR, #4` la ré-exécute au retour
        // (ARM7TDMI TRM DDI 0029, Table 2-3).
        if !self.registers.flag(FLAG_I) && self.bus.irq_dispatchable() {
            // Adr-009 : le vecteur d'entrée est fourni par le descripteur
            // matériel [`IrqWindow`] du bus (GBATEK `00000018h` par défaut).
            let vector = self.bus.irq_window().vector;
            self.enter_irq(fetch, vector);
            // Entrée d'exception = rechargement de pipeline vers le
            // vecteur d'IRQ (mGBA `ARMRaiseIRQ` → `ARMWritePC`) : le coût
            // total est `2 + N + S` = 2 sur le BIOS interne, soit
            // `branch_refill_cycles` seul — `ARMWritePC`
            // (`include/mgba/internal/arm/isa-inlines.h` L73-81) facture
            // `2 + activeNonseqCycles32 + activeSeqCycles32`, tables BIOS
            // `0`/`0` (`src/gba/memory.c` L36/L38). Le `1` interne de
            // `CYCLES_PER_INSTRUCTION` ne fait pas partie de ce coût
            // (S2-18 lot A : entrée IRQ 3 → 2). La latence d'IRQ mesurée par
            // la suite « Timer IRQ » dépend de ce coût.
            let cycles = self.bus.branch_refill_cycles(vector, false);
            self.bus.tick(cycles);
            self.cycles = self.cycles.saturating_add(cycles);
            return cycles;
        }

        // Protection BIOS (ADR-004 §2) : le bus suit la région d'exécution
        // du PC — à la sortie de la région BIOS, `self.prefetch` (mot à
        // `PC+8` de la dernière instruction exécutée en BIOS) devient le
        // *dernier opcode fetché* que les lectures de données restituent
        // (GBATEK « BIOS Readonly Memory » ; mGBA `GBASetActiveRegion`).
        self.bus
            .set_bios_exec(fetch < BIOS_EXEC_LIMIT, self.prefetch);

        let thumb = self.registers.flag(FLAG_T);

        // Contexte d'exécution (S2-15) : le bus en déduit sa région et le
        // fil d'eau du buffer de prefetch Game Pak (mGBA
        // `GBASetActiveRegion`, appelé à chaque écriture du PC).
        self.bus.set_exec_context(fetch, thumb);

        // Open bus I/O (ADR-004 §2, révisé sur preuve — suite io-read) : le
        // bus doit refléter la **dernière instruction pré-fetchée** pendant
        // l'exécution. Pipeline ARM7TDMI à deux profondeurs : en Thumb, le
        // dernier demi-mot pré-fetché est à `fetch + 4` ; en ARM, le mot à
        // `fetch + 8` (poids fort ignoré : le bus expose une valeur 16 bits).
        // Open bus I/O (u16) + pré-fetch **assemblé** (GBATEK) : ARM =
        // mot à fetch+8 complet ; Thumb = demi-mot à fetch+4 dupliqué
        // (LSW = MSW) — ce dernier est restitué par les lectures de
        // données vers les mémoires inutilisées.
        //
        // Fenêtre **spéculative** (ADR-004 §3) : le pré-fetch et le fetch
        // réel ne comptabilisent pas d'accès de données — leur coût est
        // porté par `fetch_cycles` (mGBA `ARM/THUMB_PREFETCH_CYCLES`).
        self.bus.set_speculative(true);
        let prefetch = if thumb {
            let half = u32::from(self.bus.read16(fetch.wrapping_add(4)));
            half | (half << 16)
        } else {
            self.bus.read32(fetch.wrapping_add(8))
        };
        self.prefetch = prefetch;
        self.bus
            .set_open_bus(u16::try_from(prefetch & 0xFFFF).unwrap_or(0));
        let raw = if thumb {
            u32::from(self.bus.read16(fetch))
        } else {
            self.bus.read32(fetch)
        };
        self.bus.set_speculative(false);

        // Observation W15-02 : le décodeur est une fonction PURE — ce second
        // appel n'effectue aucun accès bus et ne consomme aucun cycle
        // matériel. Le mnémonique est un `&'static str` issu d'une table
        // statique : aucune allocation dans la boucle d'exécution.
        let mnemonic = if thumb {
            crate::decode::instruction_mnemonic(&decode_thumb(u16::try_from(raw).unwrap_or(0)))
        } else {
            crate::decode::instruction_mnemonic(&decode_arm(raw))
        };

        let body = if thumb {
            let raw = u16::try_from(raw).unwrap_or(0);
            match decode_thumb(raw) {
                Instruction::Thumb(kind) => self.execute_thumb(kind, fetch),
                Instruction::Undecoded(_) => {
                    self.set_pc(fetch.wrapping_add(2));
                    CYCLES_PER_INSTRUCTION
                }
                _ => 0,
            }
        } else {
            // `raw` est déjà lu **dans** la fenêtre spéculative (ci-dessus) :
            // le relire ici serait comptabilisé comme un accès de données
            // (N + 2 + pénalité N − S) — régression S2-12 mesurée par la
            // suite Timing (`nop` ARM = 17 cycles au lieu de 6).
            match decode_arm(raw) {
                Instruction::Arm { cond, kind } => {
                    if self.condition_passed(cond) {
                        self.execute_arm(kind, fetch, raw)
                    } else {
                        // Condition non vérifiée : le PCM avance, 1 cycle.
                        self.set_pc(fetch.wrapping_add(4));
                        CYCLES_PER_INSTRUCTION
                    }
                }
                Instruction::Undecoded(_) => {
                    self.set_pc(fetch.wrapping_add(4));
                    CYCLES_PER_INSTRUCTION
                }
                _ => 0,
            }
        };

        // Waitstates (ADR-004 §3, modèle mGBA) :
        //   cycles = 1 (interne, porté par `body`) + S de fetch
        //          + accès de données (N + 2 charge / N + 1 écriture)
        //          + pénalité N − S si l'instruction a accédé à la mémoire
        //          + refill 2 + N + S si elle a écrit le PC.
        let cycles = if body == 0 {
            // Stub inexécuté : invariant `run_frame` (aucune boucle
            // infinie — voir la doc de `run_frame`).
            0
        } else {
            // La pénalité `N − S` est déjà intégrée par le bus dans
            // `take_access_cycles` (S2-15) : la ré-appliquer ici serait un
            // double comptage.
            let access = self.bus.take_access_cycles();
            let mut total = body
                .saturating_add(self.bus.fetch_cycles(fetch, thumb))
                .saturating_add(access);
            let next = self.registers.pc();
            let sequential = fetch.wrapping_add(if thumb { 2 } else { 4 });
            if next != sequential {
                total = total.saturating_add(self.bus.branch_refill_cycles(next, thumb));
            }
            total
        };

        // Le bus fait avancer son temps matériel (Scheduler, ADR-004 §1) —
        // no-op pour les bus sans timing (FlatBus, tests).
        self.bus.tick(cycles);

        // Point d'observation passif : publié APRÈS le calcul des cycles et
        // le tick du bus, donc sans aucun effet sur le timing (le compteur
        // et le Scheduler restent exactement ceux d'avant ce correctif).
        self.last_observation = crate::cpu::InstructionObservation {
            pc: fetch,
            mnemonic,
            cycles,
        };

        self.cycles = self.cycles.saturating_add(cycles);
        cycles
    }

    /// Exécute jusqu'à la fin de la trame courante ([`crate::CYCLES_PER_FRAME`]).
    ///
    /// Se rompt si [`Cpu::step_instruction`] retourne `0` (stub Thumb ou
    /// exécution bloquée) : jamais de boucle infinie.
    pub fn run_frame(&mut self) -> u64 {
        let target = crate::CYCLES_PER_FRAME;
        let mut consumed = 0_u64;
        while consumed < target {
            let cycles = self.step_instruction();
            if cycles == 0 {
                break;
            }
            consumed = consumed.saturating_add(cycles);
        }
        consumed
    }

    // --------------------------------------------------------------------
    // Cœur d'exécution ARM
    // --------------------------------------------------------------------

    /// Exécute une catégorie ARM déjà décodée. `raw` est le mot complet,
    /// conservé pour reconstruire la rotation de l'opérande immédiat.
    fn execute_arm(&mut self, kind: ArmKind, fetch: u32, raw: u32) -> u64 {
        // Par défaut, l'instruction suivante : une écriture de PC explicite
        // (branche, MOV vers R15, ...) écrase cette valeur.
        self.set_pc(fetch.wrapping_add(4));

        match kind {
            ArmKind::DataProcessing {
                op,
                set_flags,
                rn,
                rd,
                operand,
            } => self.exec_data_processing(op, set_flags, rn, rd, operand, fetch, raw),
            ArmKind::Multiply {
                accumulate,
                set_flags,
                rd,
                rn,
                rs,
                rm,
            } => self.exec_multiply(accumulate, set_flags, rd, rn, rs, rm, fetch),
            ArmKind::MultiplyLong {
                signed,
                accumulate,
                set_flags,
                rd_hi,
                rd_lo,
                rs,
                rm,
            } => {
                self.exec_multiply_long(signed, accumulate, set_flags, rd_hi, rd_lo, rs, rm, fetch)
            }
            ArmKind::SingleDataTransfer {
                load,
                byte,
                rd,
                rn,
                operand,
                pre_indexed,
                up,
                write_back,
            } => self.exec_single_data_transfer(
                load,
                byte,
                rd,
                rn,
                operand,
                pre_indexed,
                up,
                write_back,
                fetch,
                raw,
            ),
            ArmKind::HalfwordTransfer {
                access,
                rd,
                rn,
                offset,
                up,
                pre_indexed,
                write_back,
            } => self.exec_halfword_transfer(
                access,
                rd,
                rn,
                offset,
                up,
                pre_indexed,
                write_back,
                fetch,
            ),
            ArmKind::BlockTransfer {
                load,
                write_back,
                rn,
                registers,
                mode,
                user_bank,
            } => self.exec_block_transfer(load, write_back, rn, registers, mode, user_bank, fetch),
            ArmKind::Branch { link, offset } => {
                if link {
                    // BL : R14 = adresse de l'instruction suivante (alignée).
                    self.registers.set(14, fetch.wrapping_add(4));
                }
                let delta = u32::from_ne_bytes(offset.to_ne_bytes());
                self.set_pc(fetch.wrapping_add(8).wrapping_add(delta));
                CYCLES_PER_INSTRUCTION
            }
            ArmKind::BranchExchange { rm } => self.exec_branch_exchange(rm, fetch, 8),
            ArmKind::Swap { byte, rd, rn, rm } => {
                let addr = self.operand_reg(rn, fetch, 8);
                let value = self.operand_reg(rm, fetch, 8);
                if byte {
                    let previous = self.bus.read8(addr);
                    self.bus
                        .write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
                    self.set_reg(rd, u32::from(previous));
                } else {
                    // SWP mot : lecture pivotée comme un LDR mal aligné
                    // (test ref n°452 « Misaligned swap »), écriture alignée.
                    let previous = self.read_word_unaligned(addr);
                    self.bus.write32(addr, value);
                    self.set_reg(rd, previous);
                }
                CYCLES_PER_INSTRUCTION
            }
            ArmKind::MoveFromStatus { to_spsr, rd } => {
                let value = if to_spsr {
                    self.registers
                        .spsr()
                        .unwrap_or_else(|| self.registers.cpsr())
                } else {
                    self.registers.cpsr()
                };
                self.set_reg(rd, value);
                CYCLES_PER_INSTRUCTION
            }
            ArmKind::MoveToStatus {
                from_spsr,
                operand,
                mask,
            } => {
                let (value, _) =
                    self.resolve_operand(operand, fetch, self.registers.flag(FLAG_C), raw);
                if from_spsr {
                    if let Some(spsr) = self.registers.spsr() {
                        let _ = self.registers.set_spsr(merge_psr(spsr, value, mask));
                    }
                } else {
                    self.registers
                        .set_cpsr(merge_psr(self.registers.cpsr(), value, mask));
                }
                CYCLES_PER_INSTRUCTION
            }
            // HLE BIOS (S2-07/S2-10/S2-14/S2-18) : le PC a déjà avancé,
            // l'appelant continue au-delà du SWI.
            ArmKind::SoftwareInterrupt { comment } => self.exec_swi(comment, fetch, false),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_data_processing(
        &mut self,
        op: AluOp,
        set_flags: bool,
        rn: u8,
        rd: u8,
        operand: Operand,
        fetch: u32,
        raw: u32,
    ) -> u64 {
        // ARM7TDMI : quand la quantité de décalage vient d'un REGISTRE (Rs),
        // un PC lu comme opérande vaut fetch + 12 (et non + 8) — couvert par
        // les tests ref n°224 « PC as shifted register » et n°225 « PC as
        // operand 1 with shifted register ».
        let register_shift = matches!(
            operand,
            Operand::Register {
                shift: Shift::LslByRegister(_)
                    | Shift::LsrByRegister(_)
                    | Shift::AsrByRegister(_)
                    | Shift::RorByRegister(_),
                ..
            }
        );
        let rn_delta = if register_shift { 12 } else { 8 };
        let left = self.operand_reg(rn, fetch, rn_delta);
        let carry_in = self.registers.flag(FLAG_C);
        let (right, shifter_carry) = self.resolve_operand(operand, fetch, carry_in, raw);
        let (value, alu_carry, alu_overflow) = alu_compute(op, left, right, carry_in);

        if set_flags {
            self.registers.set_flag(FLAG_N, value >> 31 == 1);
            self.registers.set_flag(FLAG_Z, value == 0);
            // Logique : retenue du Barrel Shifter ; arithmétique : retenue ALU.
            self.registers
                .set_flag(FLAG_C, alu_carry.unwrap_or(shifter_carry));
            if let Some(overflow) = alu_overflow {
                self.registers.set_flag(FLAG_V, overflow);
            }
        }

        let is_test = matches!(op, AluOp::Tst | AluOp::Teq | AluOp::Cmp | AluOp::Cmn);
        if !is_test {
            if rd == 15 {
                if set_flags {
                    // Rd = PC avec S : restauration CPSR <- SPSR (changement de mode).
                    if let Some(spsr) = self.registers.spsr() {
                        self.registers.set_cpsr(spsr);
                    }
                }
                self.set_pc(value);
            } else {
                self.set_reg(rd, value);
            }
        } else if rd == 15 && set_flags {
            // TST/TEQ/CMP/CMN avec Rd = 15 et S : pas d'écriture de registre,
            // mais restauration CPSR <- SPSR (ARM ARM) — c'est le « Bad CMP
            // change the mode » du test ref n°234.
            if let Some(spsr) = self.registers.spsr() {
                self.registers.set_cpsr(spsr);
            }
        }

        CYCLES_PER_INSTRUCTION
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_multiply(
        &mut self,
        accumulate: bool,
        set_flags: bool,
        rd: u8,
        rn: u8,
        rs: u8,
        rm: u8,
        fetch: u32,
    ) -> u64 {
        let multiplicand = self.operand_reg(rm, fetch, 8);
        let multiplier = self.operand_reg(rs, fetch, 8);
        let mut value = multiplicand.wrapping_mul(multiplier);
        if accumulate {
            value = value.wrapping_add(self.operand_reg(rn, fetch, 8));
        }
        self.set_reg(rd, value);

        if set_flags {
            self.registers.set_flag(FLAG_N, value >> 31 == 1);
            self.registers.set_flag(FLAG_Z, value == 0);
            // ARM7 : C et V sont imprévisibles sur MUL -> inchangés.
        }
        // GBATEK « 1S+mI » : `m` sur Rs, MLA ajoute `+1I` (base 1).
        CYCLES_PER_INSTRUCTION
            + self.multiply_cycles(multiplier, true, u64::from(accumulate), fetch)
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_multiply_long(
        &mut self,
        signed: bool,
        accumulate: bool,
        set_flags: bool,
        rd_hi: u8,
        rd_lo: u8,
        rs: u8,
        rm: u8,
        fetch: u32,
    ) -> u64 {
        let left = self.operand_reg(rm, fetch, 8);
        let right = self.operand_reg(rs, fetch, 8);

        // Produit 64 bits (réinterprété par octets : pas de conversion de signe).
        let product = if signed {
            let a = i64::from(left as i32);
            let b = i64::from(right as i32);
            u64::from_le_bytes((a * b).to_le_bytes())
        } else {
            u64::from(left) * u64::from(right)
        };

        let mut value = product;
        if accumulate {
            let previous = (u64::from(self.operand_reg(rd_hi, fetch, 8)) << 32)
                | u64::from(self.operand_reg(rd_lo, fetch, 8));
            value = value.wrapping_add(previous);
        }

        self.set_reg(rd_lo, u32::try_from(value & 0xFFFF_FFFF).unwrap_or(0));
        self.set_reg(rd_hi, u32::try_from(value >> 32).unwrap_or(0));

        if set_flags {
            self.registers.set_flag(FLAG_N, value >> 63 == 1);
            self.registers.set_flag(FLAG_Z, value == 0);
        }
        // GBATEK « 1S+mI+1I » (UMULL/SMULL) ou « +2I » (UMLAL/SMLAL) ;
        // la règle `m` suit le signe de l'opération.
        let base = u64::from(accumulate) + 1;
        CYCLES_PER_INSTRUCTION + self.multiply_cycles(right, signed, base, fetch)
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_single_data_transfer(
        &mut self,
        load: bool,
        byte: bool,
        rd: u8,
        rn: u8,
        operand: Operand,
        pre_indexed: bool,
        up: bool,
        write_back: bool,
        fetch: u32,
        raw: u32,
    ) -> u64 {
        let base = self.operand_reg(rn, fetch, 8);
        let (offset, _) = self.resolve_operand(operand, fetch, self.registers.flag(FLAG_C), raw);
        let offset = if up {
            offset
        } else {
            0_u32.wrapping_sub(offset)
        };
        let addr = if pre_indexed {
            base.wrapping_add(offset)
        } else {
            base
        };
        let final_base = base.wrapping_add(offset);

        if load {
            let value = if byte {
                u32::from(self.read_data8(addr))
            } else {
                // ARM7 : lecture mot non alignée = mot aligné pivoté.
                self.read_word_unaligned(addr)
            };
            self.set_reg(rd, value);
        } else if byte {
            let value = self.operand_reg(rd, fetch, 8);
            self.bus
                .write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
        } else {
            // Quirk ARM7 (test ref n°356 « Store PC + 4 ») : STR de R15
            // stocke fetch + 12 (et non + 8).
            let delta = if rd == 15 { 12 } else { 8 };
            let value = self.operand_reg(rd, fetch, delta);
            self.bus.write32(addr, value);
        }

        // Write-back : post-indexé toujours, pré-indexé si W. Le chargement
        // dans Rn lui-même préserve la valeur chargée (spécification ARM).
        if (write_back || !pre_indexed) && !(load && rd == rn) && rn != 15 {
            self.set_reg(rn, final_base);
        }
        CYCLES_PER_INSTRUCTION
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_halfword_transfer(
        &mut self,
        access: HalfAccess,
        rd: u8,
        rn: u8,
        offset: HalfOffset,
        up: bool,
        pre_indexed: bool,
        write_back: bool,
        fetch: u32,
    ) -> u64 {
        let base = self.operand_reg(rn, fetch, 8);
        let raw_offset = match offset {
            HalfOffset::Immediate(value) => u32::from(value),
            HalfOffset::Register(index) => self.operand_reg(index, fetch, 8),
        };
        let offset = if up {
            raw_offset
        } else {
            0_u32.wrapping_sub(raw_offset)
        };
        let addr = if pre_indexed {
            base.wrapping_add(offset)
        } else {
            base
        };
        let final_base = base.wrapping_add(offset);

        let is_load = access != HalfAccess::StoreHalf;
        if is_load {
            let value = match access {
                HalfAccess::LoadHalf => self.read_halfword_unaligned(addr),
                HalfAccess::LoadSignedByte => sign_extend8(self.read_data8(addr)),
                // ARM7 : LDRSH sur adresse impaire se comporte en LDRSB
                // (test ref Thumb n°212 « Misaligned load half signed »).
                HalfAccess::LoadSignedHalf => {
                    if addr & 1 == 1 {
                        sign_extend8(self.read_data8(addr))
                    } else {
                        sign_extend16(self.read_data16(addr))
                    }
                }
                HalfAccess::StoreHalf => 0, // exclu par `is_load`
            };
            self.set_reg(rd, value);
        } else {
            // Quirk ARM7 (test ref n°407 « Aligned store halfword ») :
            // un STRH d'adresse impaire est FORCÉ sur l'adresse paire.
            let value = self.operand_reg(rd, fetch, 8);
            self.bus
                .write16(addr, u16::try_from(value & 0xFFFF).unwrap_or(0));
        }

        if (write_back || !pre_indexed) && !(is_load && rd == rn) && rn != 15 {
            self.set_reg(rn, final_base);
        }
        CYCLES_PER_INSTRUCTION
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_block_transfer(
        &mut self,
        load: bool,
        write_back: bool,
        rn: u8,
        list: u16,
        mode: BlockMode,
        user_bank: bool,
        fetch: u32,
    ) -> u64 {
        let base = self.operand_reg(rn, fetch, 8);
        let count = list.count_ones();
        // Quirk ARM7 : liste VIDE -> write-back de 0x40 (16 mots),
        // tests ref n°227 « Load empty rlist » / n°229 « Store ».
        let span = if count == 0 {
            0x40
        } else {
            count.wrapping_mul(4)
        };

        let (first, final_base) = match mode {
            BlockMode::Ia => (base, base.wrapping_add(span)),
            BlockMode::Ib => (base.wrapping_add(4), base.wrapping_add(span)),
            BlockMode::Da => (
                base.wrapping_sub(span).wrapping_add(4),
                base.wrapping_sub(span),
            ),
            BlockMode::Db => (base.wrapping_sub(span), base.wrapping_sub(span)),
        };

        // S2-17 : le bloc est facturé par `block_transfer_cycles` (boucle
        // mGBA `LDM_LOOP`/`STM_LOOP` + `POST_BODY`), pas par un `note_access`
        // par mot : `LDM = n+1` / `STM = n` en IWRAM, compensation du buffer
        // bornée en ROM prefetch. Les accès sont donc **spéculatifs** ici —
        // `Bus::take_access_cycles` ne doit rien ajouter pour ce bloc.
        // GBATEK : une liste vide transfère **16** mots (les 16 accès de
        // `LDM_LOOP`/`STM_LOOP`) — `count` reste à 0 pour le quirk de
        // write-back `0x40` ci-dessus, mais le coût est calculé sur 16.
        let effectif = if list == 0 { 16 } else { count };
        let cycles = self.block_transfer_cycles(load, list == 0, effectif, first, fetch);
        self.bus.set_speculative(true);

        if list == 0 {
            // Quirks ARM7 des listes vides (tests ref n°227/229/515) :
            //  - LDM : PC <- [base] ;
            //  - STM : stocke « fetch + 12 » à [base] (même valeur qu'un STM
            //    de R15, cf. n°510) ;
            //  - write-back de 0x40 dans les deux cas (span plus haut).
            // La cible est la PREMIÈRE adresse du bloc (IA : base,
            // DA : base - 0x40 + 4 — tests ref n°515/530/531).
            if load {
                let target = self.read_data32(first & !3);
                self.set_pc(target & !3);
            } else {
                self.bus.write32(first, fetch.wrapping_add(12));
            }
            if write_back && rn != 15 {
                self.set_reg(rn, final_base);
            }
            self.bus.set_speculative(false);
            return cycles;
        }

        // Banque utilisateur (^ sans PC) : les transferts parlent aux
        // registres USER — on tourne autour de la boucle (test ref n°511).
        let restore_mode = if user_bank && !(load && list & 0x8000 != 0) {
            let current = self.registers.mode();
            self.registers.switch_mode(CpuMode::System);
            Some(current)
        } else {
            None
        };

        let mut addr = first;
        for index in 0..16_u32 {
            if list & (1_u16 << index) == 0 {
                continue;
            }
            let register = u8::try_from(index).unwrap_or(0);
            if load {
                let value = self.read_data32(addr & !3);
                if index == 15 {
                    // LDM avec R15 : la cible est alignée sur mot.
                    self.set_pc(value & !3);
                } else {
                    self.set_reg(register, value);
                }
            } else if index == u32::from(rn) {
                // Base dans la liste (refs n°230/232) : valeur d'origine si
                // elle est PREMIÈRE de la liste, sinon APRÈS write-back.
                let value = if list.trailing_zeros() == u32::from(rn) {
                    self.operand_reg(register, fetch, 8)
                } else {
                    final_base
                };
                self.bus.write32(addr, value);
            } else {
                let value = if index == 15 {
                    // Quirk ARM7 (test ref n°510 « Store PC + 4 ») : un STM de
                    // R15 stocke fetch + 12 (comme le STR de R15).
                    fetch.wrapping_add(12)
                } else {
                    self.operand_reg(register, fetch, 8)
                };
                self.bus.write32(addr, value);
            }
            addr = addr.wrapping_add(4);
        }

        self.bus.set_speculative(false);

        if let Some(mode) = restore_mode {
            self.registers.switch_mode(mode);
        }

        // LDM dont Rn est lu : la valeur chargée gagne (pas de write-back).
        let rn_in_list = list & (1_u16 << u32::from(rn)) != 0;
        if write_back && rn != 15 && !(load && rn_in_list) {
            self.set_reg(rn, final_base);
        }
        cycles
    }

    // --------------------------------------------------------------------
    // Accès registres, pipeline et Barrel Shifter
    // --------------------------------------------------------------------

    /// Bascule en mode IRQ (ticket S2-04) : `SPSR <- CPSR`, masque I posé,
    /// drapeau T effacé (le handler est ARM), `LR = fetch + 4` et
    /// `PC = vector` (vecteur fourni par [`IrqWindow::vector`], ADR-009 —
    /// `00000018h` sur le matériel GBA).
    ///
    /// `fetch` est l'adresse de l'instruction **non exécutée** (l'entrée a
    /// consommé le pas avant de l'exécuter) : ARM7TDMI TRM DDI 0029,
    /// Table 2-3 — IRQ r14 = PC+4 *« où PC est l'adresse de l'instruction
    /// qui n'a pas été exécutée »*. Le retour `SUBS PC, LR, #4` doit donc
    /// ré-exécuter cette instruction : `LR = fetch + 4` (et non `+ 8`, qui
    /// la sautait à chaque interruption — régression S2-10).
    fn enter_irq(&mut self, fetch: u32, vector: u32) {
        let previous = self.registers.cpsr();
        self.registers.switch_mode(CpuMode::Irq);
        let _ = self.registers.set_spsr(previous);
        self.registers.set_flag(FLAG_I, true);
        self.registers.set_flag(FLAG_T, false);
        let _ = self.registers.set(14, fetch.wrapping_add(4));
        self.set_pc(vector);
    }

    /// Écrit `value` dans le registre `index` (hors PC, géré par l'appelant).
    fn set_reg(&mut self, index: u8, value: u32) {
        let _ = self.registers.set(usize::from(index), value);
    }

    /// Force le PC (adresse de fetch).
    fn set_pc(&mut self, value: u32) {
        let _ = self.registers.set(15, value);
    }

    /// Lit un registre : `R15` lu comme opérande vaut `fetch + delta`
    /// (pipeline à 3 étages : `+ 8` en ARM, `+ 4` en Thumb).
    fn operand_reg(&self, index: u8, fetch: u32, delta: u32) -> u32 {
        if index == 15 {
            fetch.wrapping_add(delta)
        } else {
            self.registers.get(usize::from(index)).unwrap_or(0)
        }
    }

    /// Attente `N − S` de la région d'exécution (mGBA
    /// `activeNonseqCycles* − activeSeqCycles*`).
    ///
    /// Servie par les load/store **et** — contrairement à ce que le nom
    /// suggère — par les multiplications, qui n'ont pourtant aucun accès
    /// de données : mGBA termine chaque macro
    /// `DEFINE_MULTIPLY_INSTRUCTION_*` par ce terme.
    fn region_penalty(&mut self, fetch: u32) -> u64 {
        let thumb = self.registers.flag(FLAG_T);
        self.bus.access_penalty_cycles(fetch, thumb)
    }

    /// Temps mort d'une **multiplication** (GBATEK « 1S+mI ») ajusté par
    /// le buffer de prefetch : mGBA applique `cpu->memory.stall()` à
    /// l'attente interne de chaque macro `ARM_WAIT_SMUL`/`ARM_WAIT_UMUL`,
    /// **puis** ajoute le surcoût `N − S` (cf. [`Cpu::region_penalty`]).
    ///
    /// `GBAMemoryStall` peut retourner un négatif (le buffer paie
    /// l'attente) : la somme signée est bornée à zéro — zéro panic.
    fn multiply_cycles(&mut self, multiplier: u32, signed: bool, base: u64, fetch: u32) -> u64 {
        let wait = i64::try_from(multiply_wait(multiplier, signed, base)).unwrap_or(i64::MAX);
        let stalled = self.bus.prefetch_stall(wait);
        let penalty = i64::try_from(self.region_penalty(fetch)).unwrap_or(i64::MAX);
        u64::try_from(stalled.saturating_add(penalty).max(0)).unwrap_or(0)
    }

    /// **Corps d'un LDM/STM ARM** (S2-17) : `1` interne + attente de la
    /// boucle de blocs + pénalité `N − S` de la région d'exécution
    /// (`*_LOAD/STORE_POST_BODY`, `isa-arm.c`), le tout borné à zéro.
    ///
    /// Les accès eux-mêmes sont rendus **spéculatifs** par l'appelant
    /// ([`Cpu::exec_block_transfer`]) : ils ne doivent pas être comptés deux
    /// fois par `Bus::take_access_cycles`. Le remplissage du buffer de
    /// prefetch est plafonné par [`borne_prefetch_bloc`] et le fil d'eau du
    /// bus est avancé par `Bus::prefetch_stall` exactement comme mGBA (les
    /// variantes `x2` de `timing.c` en dépendent).
    fn block_transfer_cycles(
        &mut self,
        load: bool,
        empty: bool,
        count: u32,
        first: u32,
        fetch: u32,
    ) -> u64 {
        let data = first & !3;
        let s_data = self.bus.fetch_cycles(data, false);
        let penalty_data = self.bus.access_penalty_cycles(data, false);
        let mut wait = block_loop_wait(load, empty, count, s_data, penalty_data);

        // mGBA n'appelle `GBAMemoryStall` que si la cible est **sous** ROM0
        // (les accès de données en cartouche ne remplissent pas le buffer).
        if data < crate::cpu::ROM_BASE {
            let stalled = self.bus.prefetch_stall(wait);
            let s16_exec = self.bus.fetch_cycles(fetch, true);
            wait = borne_prefetch_bloc(wait, stalled, s16_exec);
        }

        // `*_POST_BODY` : même pénalité que pour un accès isolé, mais
        // facturée ici une seule fois pour tout le bloc.
        let penalty_exec = i64::try_from(self.region_penalty(fetch)).unwrap_or(i64::MAX);
        let cout = u64::try_from(wait.saturating_add(penalty_exec).max(0)).unwrap_or(0);
        CYCLES_PER_INSTRUCTION.saturating_add(cout)
    }

    /// Résout un opérande décodé et retourne `(valeur, retenue sortante du
    /// Barrel Shifter)`.
    fn resolve_operand(
        &self,
        operand: Operand,
        fetch: u32,
        carry_in: bool,
        raw: u32,
    ) -> (u32, bool) {
        match operand {
            Operand::Immediate(value) => {
                // La rotation n'est conservée que dans le mot brut : si elle est
                // non nulle, la retenue sortante vaut le bit 31 du résultat.
                let rotate = (raw >> 8) & 0xF;
                let carry = if rotate == 0 {
                    carry_in
                } else {
                    value >> 31 == 1
                };
                (value, carry)
            }
            Operand::Register { rm, shift } => {
                // PC comme Rm avec décalage par registre : fetch + 12.
                let delta = if rm == 15
                    && matches!(
                        shift,
                        Shift::LslByRegister(_)
                            | Shift::LsrByRegister(_)
                            | Shift::AsrByRegister(_)
                            | Shift::RorByRegister(_)
                    ) {
                    12
                } else {
                    8
                };
                let value = self.operand_reg(rm, fetch, delta);
                // `Shift::*ByRegister` porte le NUMÉRO de registre Rs (contrat
                // de décodage) : la quantité de décalage est sa VALEUR (masquée
                // sur 8 bits), lue ici.
                let shift = match shift {
                    Shift::LslByRegister(rs) => {
                        Shift::LslByRegister(self.shift_amount_from_register(rs, fetch))
                    }
                    Shift::LsrByRegister(rs) => {
                        Shift::LsrByRegister(self.shift_amount_from_register(rs, fetch))
                    }
                    Shift::AsrByRegister(rs) => {
                        Shift::AsrByRegister(self.shift_amount_from_register(rs, fetch))
                    }
                    Shift::RorByRegister(rs) => {
                        Shift::RorByRegister(self.shift_amount_from_register(rs, fetch))
                    }
                    other => other,
                };
                shift_with_carry(shift, value, carry_in)
            }
        }
    }

    /// Lit un mot avec la rotation de l'ARM7 pour les adresses non alignées.
    fn read_word_unaligned(&mut self, addr: u32) -> u32 {
        // Le bus applique lui-même l'alignement (ou l'adresse exacte pour
        // la SRAM) — voir `MemoryMap::read32`.
        let aligned = self.read_data32(addr);
        let rotation = (addr & 3) * 8;
        if rotation == 0 {
            aligned
        } else {
            aligned.rotate_right(rotation)
        }
    }

    /// Teste la condition d'exécution d'une instruction ARM.
    fn condition_passed(&self, cond: crate::decode::Condition) -> bool {
        use crate::decode::Condition;
        let registers = &self.registers;
        let n = registers.flag(FLAG_N);
        let z = registers.flag(FLAG_Z);
        let c = registers.flag(FLAG_C);
        let v = registers.flag(FLAG_V);
        match cond {
            Condition::Eq => z,
            Condition::Ne => !z,
            Condition::Cs => c,
            Condition::Cc => !c,
            Condition::Mi => n,
            Condition::Pl => !n,
            Condition::Vs => v,
            Condition::Vc => !v,
            Condition::Hi => c && !z,
            Condition::Ls => !c || z,
            Condition::Ge => n == v,
            Condition::Lt => n != v,
            Condition::Gt => !z && n == v,
            Condition::Le => z || n != v,
            Condition::Al => true,
            Condition::Nv => false,
        }
    }
    // --------------------------------------------------------------------
    // Exécuteur Thumb (ticket S1-06)
    // --------------------------------------------------------------------

    /// Exécute une catégorie Thumb déjà décodée. `fetch` est l'adresse du
    /// demi-mot en cours ; le PC par défaut avance de 2.
    fn execute_thumb(&mut self, kind: ThumbKind, fetch: u32) -> u64 {
        self.set_pc(fetch.wrapping_add(2));

        match kind {
            // Format 1 : décalage immédiat, drapeaux toujours positionnés.
            ThumbKind::Shift { op, offset, rs, rd } => {
                let value = self.operand_reg(rs, fetch, 4);
                let shift = match op {
                    ShiftOp::Lsl => Shift::Lsl(offset),
                    // LSR/ASR #0 valent #32 (convention ARM, cf. `Shift`).
                    ShiftOp::Lsr if offset == 0 => Shift::Lsr(32),
                    ShiftOp::Lsr => Shift::Lsr(offset),
                    ShiftOp::Asr if offset == 0 => Shift::Asr(32),
                    ShiftOp::Asr => Shift::Asr(offset),
                };
                let (result, carry) = shift_with_carry(shift, value, self.registers.flag(FLAG_C));
                self.set_reg(rd, result);
                self.set_flags_result(result, Some(carry), None);
                CYCLES_PER_INSTRUCTION
            }

            // Format 2 : ADD/SUB registre ou immédiat 3 bits, toujours S.
            ThumbKind::AddSubtract {
                subtract,
                immediate,
                rn_or_imm,
                rs,
                rd,
            } => {
                let left = self.operand_reg(rs, fetch, 4);
                let right = if immediate {
                    u32::from(rn_or_imm)
                } else {
                    self.operand_reg(rn_or_imm, fetch, 4)
                };
                let op = if subtract { AluOp::Sub } else { AluOp::Add };
                let carry_in = self.registers.flag(FLAG_C);
                let (result, carry, overflow) = alu_compute(op, left, right, carry_in);
                self.set_reg(rd, result);
                self.set_flags_result(result, carry, overflow);
                CYCLES_PER_INSTRUCTION
            }

            // Format 3 : MOV/CMP/ADD/SUB avec immédiat 8 bits.
            ThumbKind::MoveCompareAddSubtract { op, rd, imm } => {
                let left = self.operand_reg(rd, fetch, 4);
                let carry_in = self.registers.flag(FLAG_C);
                let (result, carry, overflow) = alu_compute(op, left, u32::from(imm), carry_in);
                self.set_flags_result(result, carry, overflow);
                if !matches!(op, AluOp::Cmp) {
                    self.set_reg(rd, result);
                }
                CYCLES_PER_INSTRUCTION
            }

            // Format 4 : opérations ALU registre (dont décalages par registre).
            ThumbKind::AluOperation { op, rs, rd } => self.exec_thumb_alu(op, rd, rs, fetch),

            // Format 5 : registres hauts ADD/CMP/MOV.
            ThumbKind::HiRegisterOperation { op, rd, rs } => {
                let left = self.operand_reg(rd, fetch, 4);
                let right = self.operand_reg(rs, fetch, 4);
                let carry_in = self.registers.flag(FLAG_C);
                match op {
                    HiOp::Cmp => {
                        let (result, carry, overflow) =
                            alu_compute(AluOp::Sub, left, right, carry_in);
                        self.set_flags_result(result, carry, overflow);
                    }
                    HiOp::Mov => {
                        if rd == 15 {
                            self.set_pc(right & !1);
                        } else {
                            self.set_reg(rd, right);
                        }
                    }
                    HiOp::Add => {
                        let (result, carry, overflow) =
                            alu_compute(AluOp::Add, left, right, carry_in);
                        self.set_flags_result(result, carry, overflow);
                        if rd == 15 {
                            self.set_pc(result & !1);
                        } else {
                            self.set_reg(rd, result);
                        }
                    }
                }
                CYCLES_PER_INSTRUCTION
            }

            ThumbKind::BranchExchange { rm } => self.exec_branch_exchange(rm, fetch, 4),

            // Format 6 : LDR Rd, [PC, #imm] — base alignée sur 4.
            ThumbKind::PcRelativeLoad { rd, imm } => {
                let base = fetch.wrapping_add(4) & !3;
                let value = self.bus.read32(base.wrapping_add(u32::from(imm)) & !3);
                self.set_reg(rd, value);
                CYCLES_PER_INSTRUCTION
            }

            // Format 7 : LDR/STR offset registre.
            ThumbKind::LoadStoreRegisterOffset {
                load,
                byte,
                ro,
                rb,
                rd,
            } => {
                let addr = self
                    .operand_reg(rb, fetch, 4)
                    .wrapping_add(self.operand_reg(ro, fetch, 4));
                if load {
                    let value = if byte {
                        u32::from(self.read_data8(addr))
                    } else {
                        self.read_word_unaligned(addr)
                    };
                    self.set_reg(rd, value);
                } else if byte {
                    let value = self.operand_reg(rd, fetch, 4);
                    self.bus
                        .write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
                } else {
                    let value = self.operand_reg(rd, fetch, 4);
                    self.bus.write32(addr, value);
                }
                CYCLES_PER_INSTRUCTION
            }

            // Format 8 : LDRH/STRH/LDRSB/LDRSH offset registre (sans write-back).
            ThumbKind::LoadStoreHalfwordReg { access, ro, rb, rd } => {
                let addr = self
                    .operand_reg(rb, fetch, 4)
                    .wrapping_add(self.operand_reg(ro, fetch, 4));
                self.halfword_access(access, rd, addr, fetch);
                CYCLES_PER_INSTRUCTION
            }

            // Format 9 : LDR/STR mot ou octet, offset immédiat 5 bits.
            ThumbKind::LoadStoreImmOffset {
                load,
                byte,
                imm5,
                rb,
                rd,
            } => {
                let offset = if byte {
                    u32::from(imm5)
                } else {
                    u32::from(imm5) << 2
                };
                let addr = self.operand_reg(rb, fetch, 4).wrapping_add(offset);
                if load {
                    let value = if byte {
                        u32::from(self.read_data8(addr))
                    } else {
                        self.read_word_unaligned(addr)
                    };
                    self.set_reg(rd, value);
                } else if byte {
                    let value = self.operand_reg(rd, fetch, 4);
                    self.bus
                        .write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
                } else {
                    let value = self.operand_reg(rd, fetch, 4);
                    self.bus.write32(addr, value);
                }
                CYCLES_PER_INSTRUCTION
            }

            // Format 10 : LDRH/STRH immédiat 5 bits (×2).
            ThumbKind::LoadStoreHalfword {
                access,
                imm5,
                rb,
                rd,
            } => {
                let addr = self
                    .operand_reg(rb, fetch, 4)
                    .wrapping_add(u32::from(imm5) << 1);
                self.halfword_access(access, rd, addr, fetch);
                CYCLES_PER_INSTRUCTION
            }

            // Format 11 : LDR/STR SP-relative.
            ThumbKind::SpRelativeLoadStore { load, rd, imm } => {
                let addr = self.registers.sp().wrapping_add(u32::from(imm) << 2);
                if load {
                    let value = self.read_word_unaligned(addr);
                    self.set_reg(rd, value);
                } else {
                    let value = self.operand_reg(rd, fetch, 4);
                    self.bus.write32(addr, value);
                }
                CYCLES_PER_INSTRUCTION
            }

            // Format 12 : ADR / ADD Rd, SP, #imm (offsets déjà en octets).
            ThumbKind::LoadAddress {
                sp_relative,
                rd,
                imm,
            } => {
                let value = if sp_relative {
                    self.registers.sp().wrapping_add(u32::from(imm))
                } else {
                    (fetch.wrapping_add(4) & !3).wrapping_add(u32::from(imm))
                };
                self.set_reg(rd, value);
                CYCLES_PER_INSTRUCTION
            }

            // Format 13 : ADD/SUB SP, #imm (imm en octets, 0..=508).
            ThumbKind::AddAdjustSp { subtract, imm } => {
                let sp = self.registers.sp();
                let value = if subtract {
                    sp.wrapping_sub(u32::from(imm))
                } else {
                    sp.wrapping_add(u32::from(imm))
                };
                let _ = self.registers.set(13, value);
                CYCLES_PER_INSTRUCTION
            }

            // Format 14 : PUSH/POP.
            ThumbKind::PushPop {
                pop,
                registers,
                extra,
            } => self.exec_push_pop(pop, registers, extra, fetch),

            // Format 15 : LDMIA/STMIA.
            ThumbKind::MultipleLoadStore {
                load,
                rb,
                registers,
            } => self.exec_multiple(load, rb, registers, fetch),

            // Format 16 : B inconditionnelle (cible = fetch + 4 + offset).
            ThumbKind::Branch { offset } => {
                self.set_pc(add_signed(fetch.wrapping_add(4), offset));
                CYCLES_PER_INSTRUCTION
            }

            // Format 15 : B conditionnelle.
            ThumbKind::ConditionalBranch { cond, offset } => {
                if self.condition_passed(cond) {
                    self.set_pc(add_signed(fetch.wrapping_add(4), offset));
                }
                CYCLES_PER_INSTRUCTION
            }

            // Format 18 : préfixe de BL — LR = fetch + 4 + (imm11 << 12).
            ThumbKind::BranchLinkPrefix { offset } => {
                let lr = add_signed(fetch.wrapping_add(4), offset);
                self.registers.set(14, lr);
                CYCLES_PER_INSTRUCTION
            }

            // Format 18 : suffixe de BL — cible = LR + (imm11 << 1),
            // LR = (instruction SUIVANT LA PAIRE) | 1 (bit Thumb du retour).
            // Le suffixe occupe `fetch` : la paire va de `fetch - 2` à `fetch`,
            // donc le retour est `fetch + 2` — et non `fetch + 4` (régression
            // S2-10 : +2 sautait une instruction au `bx lr`, crt0 de suite.gba
            // ignorait `ldr r0 = __bss_start__` et effaçait 16,5 Mo).
            ThumbKind::BranchLinkSuffix { offset } => {
                let target = add_signed(self.registers.lr(), offset);
                self.registers.set(14, fetch.wrapping_add(2) | 1);
                self.set_pc(target);
                CYCLES_PER_INSTRUCTION
            }

            // HLE BIOS (S2-18) : ignorée, le PC a déjà avancé.
            ThumbKind::SoftwareInterrupt { comment } => {
                self.exec_swi(u32::from(comment), fetch, true)
            }
        }
    }

    /// Format 4 : opérations ALU registre Thumb.
    fn exec_thumb_alu(&mut self, op: ThumbAluOp, rd: u8, rs: u8, fetch: u32) -> u64 {
        let left = self.operand_reg(rd, fetch, 4);
        let right = self.operand_reg(rs, fetch, 4);
        let carry_in = self.registers.flag(FLAG_C);
        let mut cycles = CYCLES_PER_INSTRUCTION;

        match op {
            // Décalages par registre : quantité masquée sur 8 bits.
            ThumbAluOp::Lsl | ThumbAluOp::Lsr | ThumbAluOp::Asr | ThumbAluOp::Ror => {
                let amount = u8::try_from(right & 0xFF).unwrap_or(0);
                let shift = match op {
                    ThumbAluOp::Lsl => Shift::LslByRegister(amount),
                    ThumbAluOp::Lsr => Shift::LsrByRegister(amount),
                    ThumbAluOp::Asr => Shift::AsrByRegister(amount),
                    _ => Shift::RorByRegister(amount),
                };
                let (result, carry) = shift_with_carry(shift, left, carry_in);
                self.set_reg(rd, result);
                self.set_flags_result(result, Some(carry), None);
            }
            // Multiplication : N et Z seuls (C et V imprévisibles sur ARM7).
            ThumbAluOp::Mul => {
                let result = left.wrapping_mul(right);
                self.set_reg(rd, result);
                self.set_flags_result(result, None, None);
                // GBATEK « 1S+mI » : `m` dépend de **Rd original** (mGBA
                // `ARM_WAIT_SMUL(cpu->gprs[rd], 0)`) — pas de Rs.
                cycles = CYCLES_PER_INSTRUCTION + self.multiply_cycles(left, true, 0, fetch);
            }
            // Soustraction par zéro.
            ThumbAluOp::Neg => {
                let (result, carry, overflow) = alu_compute(AluOp::Sub, 0, right, carry_in);
                self.set_reg(rd, result);
                self.set_flags_result(result, carry, overflow);
            }
            // Opérations logiques : retenue = entrée du Barrel Shifter (inchangée).
            ThumbAluOp::And
            | ThumbAluOp::Eor
            | ThumbAluOp::Orr
            | ThumbAluOp::Bic
            | ThumbAluOp::Mvn
            | ThumbAluOp::Tst => {
                let (result, _, _) = alu_compute(alu_op_of_thumb(op), left, right, carry_in);
                if op != ThumbAluOp::Tst {
                    self.set_reg(rd, result);
                }
                self.set_flags_result(result, Some(carry_in), None);
            }
            // Comparaisons et arithmétique avec retenue.
            ThumbAluOp::Cmp | ThumbAluOp::Cmn | ThumbAluOp::Adc | ThumbAluOp::Sbc => {
                let (result, carry, overflow) =
                    alu_compute(alu_op_of_thumb(op), left, right, carry_in);
                if op != ThumbAluOp::Cmp && op != ThumbAluOp::Cmn {
                    self.set_reg(rd, result);
                }
                self.set_flags_result(result, carry, overflow);
            }
        }
        cycles
    }

    /// PUSH (STMDB) / POP (LDMIA) au format 14.
    fn exec_push_pop(&mut self, pop: bool, registers: u8, extra: bool, fetch: u32) -> u64 {
        let mut sp = self.registers.sp();
        let count = registers.count_ones() + u32::from(extra);
        let span = count.wrapping_mul(4);

        if pop {
            for index in 0..8_u32 {
                if registers & (1_u8 << index) == 0 {
                    continue;
                }
                let value = self.read_data32(sp & !3);
                self.set_reg(u8::try_from(index).unwrap_or(0), value);
                sp = sp.wrapping_add(4);
            }
            if extra {
                let target = self.read_data32(sp & !3);
                sp = sp.wrapping_add(4);
                // POP {PC} : reste en Thumb, alignement demi-mot.
                self.set_pc(target & !1);
            }
            let _ = fetch; // non utilisé : aucun opérande PC ici.
            let _ = self.registers.set(13, sp);
        } else {
            let start = sp.wrapping_sub(span);
            let mut addr = start;
            for index in 0..8_u32 {
                if registers & (1_u8 << index) == 0 {
                    continue;
                }
                let value = self
                    .registers
                    .get(usize::from(u8::try_from(index).unwrap_or(0)))
                    .unwrap_or(0);
                self.bus.write32(addr, value);
                addr = addr.wrapping_add(4);
            }
            if extra {
                let value = self.operand_reg(14, fetch, 4);
                self.bus.write32(addr, value);
            }
            let _ = self.registers.set(13, start);
        }
        CYCLES_PER_INSTRUCTION
    }

    /// LDMIA / STMIA (format 15) : adresses croissantes depuis Rb.
    fn exec_multiple(&mut self, load: bool, rb: u8, registers: u8, fetch: u32) -> u64 {
        let base = self.operand_reg(rb, fetch, 4);
        let mut addr = base;
        let mut list = registers;
        // Liste vide : write-back de 0x40 (quirk ARM7 — ref n°227/229).
        let empty_span = u32::from(registers == 0) * 0x40;
        if registers == 0 {
            // Liste vide (quirk ARM7 — tests ref n°227/229) :
            //  - LDM : le PC <- [base] (la ROM y dépose l'adresse de suite) ;
            //  - STM : stocke `fetch + 6` à [base] (valeur attendue par la ROM) ;
            //  - write-back de 0x40 dans les deux cas.
            if load {
                let target = self.read_data32(base & !3);
                self.set_pc(target & !1);
            } else {
                self.bus.write32(base, fetch.wrapping_add(6));
            }
            let _ = self
                .registers
                .set(usize::from(rb), base.wrapping_add(empty_span));
            return CYCLES_PER_INSTRUCTION;
        }
        while list != 0 {
            let bit = list.trailing_zeros();
            list &= list.wrapping_sub(1); // retire le bit de poids faible
            let register = u8::try_from(bit).unwrap_or(0);
            if load {
                let value = self.read_data32(addr & !3);
                self.set_reg(register, value);
            } else if u32::from(register) == u32::from(rb) {
                // Base dans la liste (refs n°230/232) : valeur d'origine si
                // elle est PREMIÈRE de la liste, sinon APRÈS write-back.
                let value = if registers.trailing_zeros() == u32::from(register) {
                    self.operand_reg(register, fetch, 4)
                } else {
                    base.wrapping_add(registers.count_ones() * 4)
                };
                self.bus.write32(addr, value);
            } else {
                let value = self.operand_reg(register, fetch, 4);
                self.bus.write32(addr, value);
            }
            addr = addr.wrapping_add(4);
        }
        // Write-back : sauf si Rb est lu pendant un LDM (valeur chargée gagne).
        if !(load && registers & (1_u8 << usize::from(rb)) != 0) {
            let _ = self
                .registers
                .set(usize::from(rb), addr.wrapping_add(empty_span));
        }
        CYCLES_PER_INSTRUCTION
    }

    /// Accès demi-mot Thumb (formats 8 et 10), sans write-back.
    fn halfword_access(&mut self, access: HalfAccess, rd: u8, addr: u32, fetch: u32) {
        let is_load = access != HalfAccess::StoreHalf;
        if is_load {
            let value = match access {
                HalfAccess::LoadHalf => self.read_halfword_unaligned(addr),
                HalfAccess::LoadSignedByte => sign_extend8(self.read_data8(addr)),
                // ARM7 : LDRSH sur adresse impaire se comporte en LDRSB
                // (test ref Thumb n°212 « Misaligned load half signed »).
                HalfAccess::LoadSignedHalf => {
                    if addr & 1 == 1 {
                        sign_extend8(self.read_data8(addr))
                    } else {
                        sign_extend16(self.read_data16(addr))
                    }
                }
                HalfAccess::StoreHalf => 0, // exclu par `is_load`
            };
            self.set_reg(rd, value);
        } else {
            // STRH impair forcé sur l'adresse paire (quirk ARM7).
            let value = self.operand_reg(rd, fetch, 4);
            self.bus
                .write16(addr, u16::try_from(value & 0xFFFF).unwrap_or(0));
        }
    }

    /// BX commun ARM (delta 8) et Thumb (delta 4).
    fn exec_branch_exchange(&mut self, rm: u8, fetch: u32, delta: u32) -> u64 {
        let target = self.operand_reg(rm, fetch, delta);
        if target & 1 == 1 {
            // Vers Thumb : bit 0 -> drapeau T, adresse demi-mot.
            self.registers.set_flag(FLAG_T, true);
            self.set_pc(target & !1);
        } else {
            self.registers.set_flag(FLAG_T, false);
            self.set_pc(target & !3);
        }
        CYCLES_PER_INSTRUCTION
    }

    /// HLE BIOS (tickets S2-07/S2-10/S2-14/S2-18) : `Halt` (0x02),
    /// `IntrWait` (0x04), `VBlankIntrWait` (0x05), `Div` (0x06), `DivArm`
    /// (0x07), `Sqrt` (0x08), `ArcTan` (0x09), `ArcTan2` (0x0A), `CpuSet`
    /// (0x0B), `CpuFastSet` (0x0C) — les autres appels restent des no-op
    /// explicites.
    ///
    /// # Modèle de cycles (S2-18 lot B) — **ratifié ici**
    ///
    /// Oracle : `GBASwi16` de mGBA (`src/gba/bios.c`). Chaque SWI est
    /// facturé **cycles = 1 (interne) + S du fetch + corps**, avec
    ///
    /// ```text
    /// corps = fixe + N16(région programme) + refill retour + stall + copie
    /// ```
    ///
    /// - **`fixe`** : la constante **`45`** du bloc `if (!useStall)` de
    ///   `GBASwi16` (« 8 bit load for SWI # ») — elle approxime le
    ///   prologue/épilogue du dispatch BIOS. **Exception 02/04/05** :
    ///   `GBASwi16` y fait `ARMRaiseSWI(cpu); return;` et n'atteint **jamais**
    ///   ce bloc ; on retient donc le seul rechargement d'entrée
    ///   `ARMWritePC` = 2 (vecteur `08h`), le corps réel de la routine étant
    ///   remplacé par le fast-forward S2-07 ;
    /// - **`N16`** : `activeNonseqCycles16` de la **région du programme**
    ///   (le `ldrb r12, [lr, #-2]` du prologue lit le commentaire du SWI
    ///   *côté application*) ;
    /// - **refill de retour** : `movs pc, lr` = `N + S` de la région du
    ///   programme, dans le **mode de l'instruction** (ARM : `N32+S32`,
    ///   Thumb : `N16+S16`) ;
    /// - **`stall`** : `biosStall` des SWI mathématiques (voir
    ///   [`crate::exec::stall_div`] / `stall_sqrt` / `stall_arctan`) ;
    /// - **`copie`** : waitstates de `bus_copy`, mesurés sous **contexte
    ///   BIOS** (le vrai `CpuSet` tourne depuis la BIOS — cf.
    ///   [`Cpu::bus_copy`]).
    ///
    /// **Entrée (ancrage `+1` du cadrage §2.3, vérifié)** : le chemin sans
    /// stall de mGBA **n'appelle pas** `ARMRaiseSWI` — il ne facture donc
    /// *aucun* rechargement de pipeline vers le vecteur `08h`. Notre
    /// ancien `CYCLES_PER_INSTRUCTION + branch_refill_cycles(0x08)` (= 3)
    /// était donc de trop : le refill d'entrée est **retiré**, la base `45`
    /// prend le relais. (Sur le chemin *à stall*, mGBA facture bien
    /// `ARMRaiseSWI = 2`, mais ce `2` est déjà absorbé par l'égalité
    /// `45 + stall ≡ (stall−18)&3 + 2 + <vrai BIOS> + StallCall`, vérifiée
    /// cycle près sur les 120 colonnes SWI de `timing.c`.)
    ///
    /// **Ancrages** (`roms/mgba-suite/src/timing.c`) : « BIOS Sqrt »
    /// ARM/ROM `0000` = **150**, ARM/WRAM = 146, ARM/IWRAM = **104** ;
    /// « BIOS Division » ARM/IWRAM = **338**, « BIOS Division 2 » = **78**
    /// (Δ 260) ; « BIOS Sqrt 3 » ARM/ROM = **1192** ; Thumb/IWRAM « BIOS
    /// Sqrt » = **104**.
    ///
    /// **Chemin réel de `CpuSet`/`CpuFastSet` (S2-21)** : mGBA route ces deux
    /// SWI (0x0B/0x0C) vers `ARMRaiseSWI` + la **vraie** routine `hle-bios.s`,
    /// là où la base [`BASE_HLE_SWI`] approxime le chemin sans stall. Le
    /// surcoût dérivé du dispatch ([`SURCOUT_CHEMIN_REEL`] : `ARMRaiseSWI`,
    /// 7 `nop`, `bxne r12`, `swieq` non pris, `ARMWritePC` du retour de la
    /// routine) est donc ajouté au fixe pour ces deux numéros seulement :
    /// `45 + 16 = 61`. L'oracle
    /// `timing.c` donne alors `1 + 61 + [0|21] + 0x100×13` = **3390** en
    /// ARM/IWRAM et **3411** en ARM/ROM `0000`. Les autres SWI (02/04/05,
    /// mathématiques, neutre) conservent la base `45` et le chemin décrit
    /// ci-dessus ; `bus_copy`, les waitstates et le prefetch sont inchangés.
    ///
    /// Les trois attentes (02/04/05) sont un **fast-forward en une
    /// instruction** (ADR-004 §3) : le temps est sauté par
    /// [`Bus::tick_during_instruction`] **sans exécuter d'instruction**
    /// jusqu'au réveil [`Bus::wake_pending`], et les cycles d'attente sont
    /// **rendus dans le total** retourné — le `tick` de fin d'instruction
    /// décompte alors `total − pre_ticked` (comptabilité S2-16, frontière
    /// `t1 − t0 == cycles` exacte), `run_frame` et la CLI ne voient qu'un
    /// seul bond de cycles.
    ///
    /// **Fenêtre imbriquée (02/04/05)** : après le réveil, l'entrée IRQ,
    /// le stub BIOS et le **handler utilisateur** sont exécutés réellement
    /// au sein du SWI ([`Cpu::execution_imbriquee`], paire
    /// `enter/exit_nested_execution` PR #41) — les cycles de la fenêtre
    /// entrent dans `attente` et le total retourné, comptés une seule fois.
    /// Le Halt (0x02) ouvre cette fenêtre via [`Cpu::fenetre_irq_halt`],
    /// qui lit le descripteur [`IrqWindow`] du bus (ADR-009) et ne retombe
    /// sur la réplication réseau que si aucun dispatcher n'est installé
    /// (configuration du contrat 5 de `tests/cpu_swi_halt.rs`).
    fn exec_swi(&mut self, comment: u32, fetch: u32, thumb: bool) -> u64 {
        // Deux conventions de numéro : bits 16:23 (GBATEK, `swi 0x060000`)
        // et commentaire direct (< 0x100, certains assembleurs).
        let number = if comment < 0x100 {
            comment
        } else {
            (comment >> 16) & 0xFF
        };

        // Cycles d'attente fast-forward éventuels (S2-07) : inclus dans le
        // total retourné ci-dessous.
        let mut attente = 0_u64;
        // W29 : nombre de fenêtres IRQ réellement revenues à l'adresse de
        // reprise BIOS ; l'épilogue n'est facturé que pour ces chemins-là.
        let mut fenetres_bios = 0_u64;
        // `biosStall` des SWI mathématiques (S2-18 lot B) — cf. doc ci-dessus.
        let mut stall = 0_u64;
        // Waitstates de `bus_copy`, mesurés sous contexte BIOS (S2-18 lot B).
        let mut copie = 0_u64;

        match number {
            // Halt (0x02) : suspend l'exécution jusqu'à `IE & IF ≠ 0`
            // (GBATEK HALTCNT « IME don't care ») — `IME` et `CPSR.I` sont
            // indifférents au réveil lui-même. Quand l'IRQ est réellement
            // dispatchable à la frontière (`IME && !CPSR.I`), la fenêtre
            // matérielle s'ouvre au sein du SWI : vecteur du descripteur,
            // stub BIOS, `IntrMain`, handler utilisateur, retour `subs`.
            // Sans dispatcher installé, `fenetre_irq_halt` conserve les
            // effets réseau historiques (contrat 5 de `cpu_swi_halt.rs`).
            0x02 => {
                attente = self.attente_reveil(BORNE_ATTENTE_SWI, false);
                if attente < BORNE_ATTENTE_SWI
                    && self.bus.irq_dispatchable()
                    && !self.registers.flag(FLAG_I)
                {
                    attente = attente.saturating_add(self.fenetre_irq_halt(
                        BORNE_ATTENTE_SWI.saturating_sub(attente),
                        &mut fenetres_bios,
                    ));
                }
            }
            // IntrWait (0x04) : `r0` = 0 (ancien drapeau) / 1 (discard),
            // `r1` = masque — sémantique complète dans `hle_intr_wait`.
            0x04 => {
                let nouveau = self.registers.get(0).unwrap_or(0) != 0;
                let masque = self.registers.get(1).unwrap_or(0);
                attente = self.hle_intr_wait_suivi(nouveau, masque, &mut fenetres_bios);
            }
            // VBlankIntrWait (0x05) ≡ IntrWait(1, 1) (GBATEK).
            0x05 => {
                attente = self.hle_intr_wait_suivi(true, 1, &mut fenetres_bios);
            }
            // Div : r0 = r0 / r1, r1 = r0 % r1, r3 = |quotient| (GBATEK).
            0x06 => {
                let dividend = self.registers.get(0).unwrap_or(0);
                let divisor = self.registers.get(1).unwrap_or(0);
                // `biosStall` mGBA (`_Div`) : calculé sur les opérandes
                // **bruts**, y compris diviseur nul (`clz(0) = 32`) — la
                // sémantique *valeurs* de S2-14 reste intacte.
                stall = stall_div(dividend, divisor);
                let (quotient, remainder) = signed_div_mod(dividend, divisor);
                let _ = self.registers.set(0, quotient);
                let _ = self.registers.set(1, remainder);
                let _ = self.registers.set(3, absolute_of(quotient));
            }
            // DivArm : opérandes inversées (r1 = dividende, r0 = diviseur).
            0x07 => {
                let dividend = self.registers.get(1).unwrap_or(0);
                let divisor = self.registers.get(0).unwrap_or(0);
                stall = stall_div(dividend, divisor);
                let (quotient, remainder) = signed_div_mod(dividend, divisor);
                let _ = self.registers.set(0, quotient);
                let _ = self.registers.set(1, remainder);
                let _ = self.registers.set(3, absolute_of(quotient));
            }
            // Sqrt : racine carrée entière de r0 (Newton entier, déterministe).
            0x08 => {
                let value = self.registers.get(0).unwrap_or(0);
                stall = stall_sqrt(value);
                let root = isqrt(value);
                let _ = self.registers.set(0, root);
            }
            // ArcTan (0x09) : r0 = tangente Q2.14 -> angle signé Q16,
            // r1 = rapport `t`, r3 = accumulateur du polynôme (mGBA
            // `_ArcTan` — GBATEK « BIOS Functions »).
            0x09 => {
                let tangent = self.registers.get(0).unwrap_or(0) as i32;
                stall = stall_arctan(tangent);
                let (angle, ratio, accumulator) = arctan_polynomial(tangent);
                let _ = self.registers.set(0, bits_of(angle));
                let _ = self.registers.set(1, bits_of(ratio));
                let _ = self.registers.set(3, bits_of(accumulator));
            }
            // ArcTan2 (0x0A) : r0 = angle non signé sur 16 bits, r1 =
            // rapport du secteur (inchangé sur les axes), r3 = 0x170
            // (mGBA `_ArcTan2` — la suite `bios-math` vérifie `r3`).
            0x0A => {
                let x = self.registers.get(0).unwrap_or(0) as i32;
                let y = self.registers.get(1).unwrap_or(0) as i32;
                let (angle, ratio, arctan_stall) = arctan2_bios(x, y);
                stall = arctan_stall;
                let _ = self.registers.set(0, angle);
                if let Some(ratio) = ratio {
                    let _ = self.registers.set(1, bits_of(ratio));
                }
                let _ = self.registers.set(3, 0x170);
            }
            // CpuSet (0x0B) : copie/remplissage 16 ou 32 bits — bit 24 =
            // remplissage, bit 26 = taille (GBATEK « BIOS Memory Copy »).
            0x0B => {
                let src = self.registers.get(0).unwrap_or(0);
                let dst = self.registers.get(1).unwrap_or(0);
                let params = self.registers.get(2).unwrap_or(0);
                let count = params & 0x001F_FFFF;
                let fill = params & 0x0100_0000 != 0;
                let wide = params & 0x0400_0000 != 0;
                copie = self.bus_copy(src, dst, count, fill, wide);
            }
            // CpuFastSet (0x0C) : 32 bits uniquement — le GBA arrondit la
            // longueur AU-DESSUS au multiple de 8 mots (GBATEK).
            0x0C => {
                let src = self.registers.get(0).unwrap_or(0);
                let dst = self.registers.get(1).unwrap_or(0);
                let params = self.registers.get(2).unwrap_or(0);
                let count = (params & 0x001F_FFFF).wrapping_add(7) & !7;
                let fill = params & 0x0100_0000 != 0;
                copie = self.bus_copy(src, dst, count, fill, true);
            }
            _ => {}
        }
        // Protection BIOS (V4a, audit PR #40 §3) : tout SWI ferait entrer
        // le matériel dans la région BIOS (vecteur `08h`) puis en sortir par
        // `movs pc, lr` (`188h`) — le dernier opcode fetché devient donc le
        // mot pré-fetché à `190h` (contrat `Bus::note_swi`), même pris en
        // charge en HLE. Appel **en fin** d'`exec_swi` : c'est la position
        // matérielle exacte (le retour au programme a lieu après le corps du
        // SWI), et toute fenêtre imbriquée (chemins 0x04/0x05) est déjà
        // refermée — `exit_nested_execution` a restauré l'état BIOS avant
        // cette ligne, qui pose alors la valeur du retour à l'application.
        self.bus.note_swi();

        // Coût fixe du chemin BIOS (S2-18 lot B, cf. la tête de la fonction) :
        // - **02/04/05** : `GBASwi16` y fait `ARMRaiseSWI(cpu); return;` —
        //   il **n'atteint jamais** le bloc `45`. On retient donc le seul
        //   rechargement d'entrée `ARMWritePC` (= 2 sur la région BIOS,
        //   cf. [`Bus::branch_refill_cycles`] vecteur `08h`) ; le corps
        //   réel de la routine (dont la boucle d'attente) est remplacé par
        //   le fast-forward S2-07 ;
        // - **0x0B/0x0C** (CpuSet/CpuFastSet, S2-21) : mGBA les route aussi
        //   vers `ARMRaiseSWI`, mais exécute la **vraie** routine BIOS au
        //   lieu du raccourci HLE : `45 + SURCOUT_CHEMIN_REEL` = `61` (cf.
        //   la constante et sa dérivation en tête de module) ;
        // - **tous les autres** (`_ => {}` et les SWI mathématiques) : la
        //   constante `45` du bloc `if (!useStall)` de mGBA. Le rechargement
        //   d'entrée vers le vecteur `08h` n'y est **plus** facturé (ancrage
        //   « entrée » du cadrage §2.3, vérifié : mGBA ne l'applique qu'au
        //   chemin à stall, où il est déjà absorbé par `45 + stall`).
        let fixe = if matches!(number, 0x02 | 0x04 | 0x05) {
            self.bus.branch_refill_cycles(0x0000_0008, false)
        } else if number == 0x0B || number == 0x0C {
            BASE_HLE_SWI.saturating_add(SURCOUT_CHEMIN_REEL)
        } else {
            BASE_HLE_SWI
        };
        // Épilogue BIOS (W29) — terme distinct, ajouté **après** la fermeture
        // de la fenêtre IRQ (`exit_nested_execution` dans
        // `execution_imbriquee`) et après `note_swi` ci-dessus. Il ne
        // s'applique qu'aux fenêtres réellement revenues au PC de reprise
        // BIOS ; le repli `simule` (sans dispatcher ou à la garde de
        // profondeur) n'exécute aucune instruction de cet épilogue.
        // `fixe`, `refill_retour` et `note_swi` ne reçoivent aucun cycle
        // nouveau : les 15 cycles du `movs pc,lr` final y sont déjà portés
        // une seule fois par `1 + 2 + refill_retour`.
        let epilogue = match number {
            0x02 => fenetres_bios
                .saturating_mul(EPILOGUE_BIOS_HALT.saturating_add(EPILOGUE_BIOS_QUEUE_COMMUNE)),
            0x04 | 0x05 => fenetres_bios.saturating_mul(
                EPILOGUE_BIOS_INTR_WAIT.saturating_add(EPILOGUE_BIOS_QUEUE_COMMUNE),
            ),
            _ => 0,
        };
        // Corps HLE : coût fixe + `N16` (prologue) + refill de retour
        // `movs pc, lr` + `biosStall` + copie, **plus** le fast-forward
        // d'attente S2-07 et les cycles de la fenêtre imbriquée éventuelle
        // (04/05) : ces cycles sont avancés une fois par la fenêtre et
        // **pré-billés** dans `pre_ticked` à la sortie — ce total est passé
        // tel quel au `tick` de fin d'instruction, qui ne recompte que
        // `total − pre_ticked` (ADR-004 §3, contrat 2 de
        // `tests/cpu_swi_nested.rs`).
        CYCLES_PER_INSTRUCTION
            .saturating_add(fixe)
            .saturating_add(self.nonseq16(fetch))
            .saturating_add(self.refill_retour(fetch, thumb))
            .saturating_add(stall)
            .saturating_add(copie)
            .saturating_add(attente)
            .saturating_add(epilogue)
    }

    /// `activeNonseqCycles16` (**N16**) de la région d'exécution `fetch` —
    /// le second terme du corps HLE (« 8 bit load for SWI # » de mGBA,
    /// `GBASwi16`). Dérivé sans nouveau contrat de trait : la pénalité
    /// `N − S` en 16 bits ([`Bus::access_penalty_cycles`]) plus le `S` 16
    /// bits du fetch ([`Bus::fetch_cycles`]) donnent exactement `N16`.
    fn nonseq16(&mut self, fetch: u32) -> u64 {
        self.bus
            .access_penalty_cycles(fetch, true)
            .saturating_add(self.bus.fetch_cycles(fetch, true))
    }

    /// Refill de retour `movs pc, lr` : `N + S` de la **région du
    /// programme**, dans le mode de l'instruction (mGBA, fin de
    /// `GBASwi16` : `activeNonseq/SeqCycles32` en ARM, `…16` en Thumb).
    /// [`Bus::branch_refill_cycles`] rend `2 + N + S` (les deux mots du
    /// pipeline) : le `2` appartient au branchement, pas au retour.
    fn refill_retour(&mut self, fetch: u32, thumb: bool) -> u64 {
        self.bus
            .branch_refill_cycles(fetch, thumb)
            .saturating_sub(2)
    }

    /// **Fast-forward d'attente** (S2-07, ADR-004 §3) : fait avancer le
    /// temps **sans exécuter d'instruction** jusqu'au réveil
    /// [`Bus::wake_dispatchable`] — échéance de l'événement IRQ due
    /// (`GBA_IRQ_DELAY = 7`, S2-18 lot A) ou, sans échéance, ligne
    /// `IE & IF ≠ 0` (`GBATEK HALTCNT : « until IE AND IF becomes nonzero,
    /// **IME don't care** »`), au cycle près (les événements sont émis à
    /// leur cycle exact dans `advance_time`).
    ///
    /// **`simule` — réplication du dispatch IRQ** (BIOS officiel +
    /// libgba `IntrMain`) : au réveil, si `simule` est vrai **et** que
    /// l'IRQ serait *réellement* prise à la frontière suivante
    /// ([`Bus::irq_dispatchable`] — ligne **et** échéance dues — et
    /// `CPSR.I` libre), les effets réseau du dispatcher sont appliqués ici
    /// ([`Cpu::simule_dispatch_irq`]) — repli des fenêtres sans dispatcher
    /// installé (contrat 5 de `tests/cpu_swi_halt.rs`, garde de profondeur).
    ///
    /// **Toutes les entrées HLE (0x02/0x04/0x05) passent `simule = false`**
    /// depuis S2-26 : acquitter `IF` ici, **avant** la fenêtre imbriquée,
    /// rendrait `irq_pending` faux à l'entrée et le handler utilisateur ne
    /// tournerait jamais (ticket count-up — note d'implémentation des tests
    /// PR #43). L'entrée IRQ, le stub et le handler tournent réellement dans
    /// [`Cpu::execution_imbriquee`], qui se charge de l'acquittement.
    ///
    /// Le budget de réveil inclut donc la **latence de dispatch** (+7
    /// après la levée) : la boucle avance d'un cycle à la fois, si bien que
    /// l'échéance est atteinte au cycle exact (contrat A4b de
    /// `tests/mem_irq_delay.rs`).
    ///
    /// Borné par `budget` (cf. [`crate::CYCLES_PER_FRAME`]) : le matériel
    /// réel reste bloqué (GBATEK « locks up »), l'émulateur rend la main —
    /// écart de conception documenté au ticket. Retourne le nombre de
    /// cycles d'attente, facturé **dans le total** de l'instruction (le
    /// `tick` de fin ne les recompte pas, cf. [`Cpu::exec_swi`]).
    fn attente_reveil(&mut self, budget: u64, simule: bool) -> u64 {
        let mut attente = 0_u64;
        while attente < budget && !self.bus.wake_dispatchable() {
            self.bus.tick_during_instruction(1);
            attente = attente.saturating_add(1);
        }
        // Réveil atteint (hors borne) : dispatch réseau éventuel (Halt).
        if simule && attente < budget && self.bus.irq_dispatchable() && !self.registers.flag(FLAG_I)
        {
            self.simule_dispatch_irq();
        }
        attente
    }

    /// **Effets réseau du dispatch IRQ** pendant une attente **Halt (0x02)**
    /// (S2-07).
    ///
    /// Sur le matériel, la fin de la halte sort en IRQ à la frontière
    /// suivante — **au sein** du SWI — et le dispatcher libgba
    /// (`IntrMain`, dissemblé) exécute avant le retour :
    /// - `flag[03007FF8h] |= (IE & IF)` — *« mixed up with BIOS irq flags
    ///   at 3007FF8h … required when using the (VBlank)IntrWait functions »* ;
    /// - acquittement `IF &= !(IE & IF)` (écriture « 1 pour effacer »).
    ///
    /// Le **handler utilisateur** n'est pas exécuté sur ce chemin : repli
    /// réservé aux configurations sans dispatcher installé (contrat 5 de
    /// `tests/cpu_swi_halt.rs`) et à la garde de profondeur. Les entrées
    /// HLE normales (0x02/0x04/0x05) exécutent le dispatch **réel** au sein
    /// de la fenêtre imbriquée ([`Cpu::execution_imbriquee`], ADR-009).
    ///
    /// L'adresse du miroir est lue dans le descripteur matériel
    /// [`IrqWindow::flag`] — aucune adresse propre au CPU n'est figée ici.
    fn simule_dispatch_irq(&mut self) {
        let ie_if = self.bus.read16(IE_IO) & self.bus.read16(IF_IO);
        if ie_if == 0 {
            return;
        }
        let drapeau_addr: u32 = self.bus.irq_window().flag;
        let drapeau = self.bus.read32(drapeau_addr);
        self.bus.write32(drapeau_addr, drapeau | u32::from(ie_if));
        self.bus.write16(IF_IO, ie_if);
    }

    /// **Fenêtre IRQ matérielle du `Halt` (0x02, S2-26)** (ADR-009) : lit le
    /// descripteur [`Bus::irq_window`] et ouvre la même fenêtre imbriquée
    /// que `IntrWait`/`VBlankIntrWait` ([`Cpu::execution_imbriquee`]).
    ///
    /// Le stub BIOS (`hle-bios.s::irqBase`) charge le dispatcher applicatif
    /// depuis [`IrqWindow::handler_pointer`] (`03007FFCh`) : quand cette
    /// case vaut `0`, il sauterait à `00000000h` et la machine ne pourrait
    /// pas revenir. Cette configuration — un programme sans `IntrMain`
    /// installé — est précisément celle du contrat 5 de
    /// `tests/cpu_swi_halt.rs` : on y conserve les **effets réseau** du
    /// dispatcher ([`Cpu::simule_dispatch_irq`] : miroir + acquittement `IF`,
    /// sans handler) au lieu d'ouvrir une fenêtre invalide. Dès qu'un
    /// dispatcher est présent, la chaîne complète s'exécute : vecteur
    /// [`IrqWindow::vector`], stub, `IntrMain` de la ROM, handler
    /// utilisateur, retour `subs pc, lr, #4`.
    fn fenetre_irq_halt(&mut self, budget: u64, fenetres_bios: &mut u64) -> u64 {
        let fenetre: IrqWindow = self.bus.irq_window();
        if self.bus.read32(fenetre.handler_pointer) == 0 {
            self.simule_dispatch_irq();
            return 0;
        }
        // Halt (02h) : la reprise BIOS est celle de `Halt`, pas l'appelant
        // du SWI (GBATEK / BIOS officielle, cf. `REPRISE_BIOS_HALT`).
        self.execution_imbriquee(budget, REPRISE_BIOS_HALT, fenetres_bios)
    }

    /// HLE `IntrWait` (0x04) / `VBlankIntrWait` (0x05 ≡ `IntrWait(1, 1)`) —
    /// GBATEK « BIOS Functions » + boucle du **BIOS officiel** (désassemblé,
    /// `0330h` : halte → re-vérification du drapeau → re-halte) :
    /// - **`r0 = 0`** : retour immédiat si l'ancien drapeau `[03007FF8h]`
    ///   (miroir `03FFFFF8h`) porte déjà un bit du masque (aucune attente) ;
    /// - **`r0 = 1`** (*discard*) : les anciens bits sont écartés, puis
    ///   l'attente fast-forward jusqu'à ce qu'un **nouveau** bit du masque
    ///   arrive dans le drapeau ;
    /// - **`IME` forcé à 1** (GBATEK « forcefully sets IME=1 » — le BIOS
    ///   réel le fait **avant** la première halte) ;
    /// - **au retour** : bits du masque *consommés* dans le drapeau.
    ///
    /// **Fenêtre imbriquée (ticket count-up)** : dès que l'IRQ est
    /// dispatchable au réveil (`irq_dispatchable` — échéance due, `IME`
    /// forcé et `IE & IF ≠ 0`), le dispatch **réel** est exécuté
    /// au sein du SWI ([`Cpu::execution_imbriquee`] : entrée IRQ, stub BIOS,
    /// handler utilisateur, puis retour `subs pc, lr, #4`). Le handler est
    /// ce qui pose le bit du drapeau (libgba `IntrMain`) et acquitte `IF` —
    /// `IF` n'est donc **plus** répliqué avant la fenêtre (cf.
    /// [`Cpu::attente_reveil`]). Si `CPSR.I` masque l'IRQ (aucune entrée
    /// possible), le drapeau ne sera jamais écrit : la boucle rend alors la
    /// main sans progrès (le BIOS réel y resterait, GBATEK « locks up »).
    ///
    /// Bornée à [`BORNE_ATTENTE_SWI`] **y compris les cycles de la fenêtre**
    /// (anti-hang).
    /// Variante de test de [`Cpu::hle_intr_wait_suivi`] : aucun fenêtre
    /// d'épilogue n'est attendue par les sondes unitaires de ce module.
    #[cfg(test)]
    fn hle_intr_wait(&mut self, nouveau: bool, masque: u32) -> u64 {
        let mut fenetres_bios = 0_u64;
        self.hle_intr_wait_suivi(nouveau, masque, &mut fenetres_bios)
    }

    fn hle_intr_wait_suivi(&mut self, nouveau: bool, masque: u32, fenetres_bios: &mut u64) -> u64 {
        // r0 = 1 : les anciens bits du drapeau sont écartés avant d'attendre.
        let drapeau = self.bus.read32(DRAPEAU_INTERRUPTION);
        if nouveau {
            self.bus.write32(DRAPEAU_INTERRUPTION, drapeau & !masque);
        }
        // GBATEK : IntrWait force IME = 1 (avant la halte, comme le BIOS).
        let ime = self.bus.read32(IME_IO);
        self.bus.write32(IME_IO, ime | 1);

        // Boucle du BIOS : halte → réveil → dispatch réel en fenêtre
        // imbriquée → re-vérification, jusqu'au premier bit du masque.
        // Bornée (anti-hang) : la borne inclut les cycles de fenêtre.
        let mut attente = 0_u64;
        while self.bus.read32(DRAPEAU_INTERRUPTION) & masque == 0 && attente < BORNE_ATTENTE_SWI {
            let avant = attente;
            // Réveil **sans** réplication réseau : `IF` doit rester posé
            // pour que l'entrée IRQ imbriquée soit dispatchable (note
            // d'implémentation PR #43). L'échéance de dispatch est due à
            // ce moment-là (S2-18 lot A) : `irq_dispatchable` exige en plus
            // la ligne (`IME` forcé ci-dessus, `IE & IF ≠ 0`).
            attente = attente.saturating_add(
                self.attente_reveil(BORNE_ATTENTE_SWI.saturating_sub(attente), false),
            );
            if self.bus.irq_dispatchable() && !self.registers.flag(FLAG_I) {
                // IRQ dispatchable au sein du SWI : entrée IRQ + stub BIOS
                // + handler utilisateur réels (ticket count-up). Les cycles
                // de la fenêtre sont facturés une seule fois (voir
                // `execution_imbriquee`) et viennent grossir `attente`.
                // **Garde de profondeur** (audit PR #44) : au plafond
                // `PROFONDEUR_MAX_IMBRIQUEE`, `execution_imbriquee` ne
                // rouvre pas de fenêtre et réplique le dispatch à la place
                // (repli `simule` — voir la tête de la fonction).
                let fenetre = self.execution_imbriquee(
                    BORNE_ATTENTE_SWI.saturating_sub(attente),
                    REPRISE_BIOS_INTR_WAIT,
                    fenetres_bios,
                );
                attente = attente.saturating_add(fenetre);
                continue;
            }
            if attente == avant {
                // Ni avance ni dispatch possible (déjà réveillé, IRQ
                // empêché par `CPSR.I`) : on sort sans boucler — le
                // matériel réel y resterait (GBATEK « locks up »).
                break;
            }
        }

        // Retour : consommation des bits du masque (GBATEK « automatically
        // reset … upon return »).
        let reste = self.bus.read32(DRAPEAU_INTERRUPTION);
        self.bus.write32(DRAPEAU_INTERRUPTION, reste & !masque);
        attente
    }

    /// **Fenêtre d'exécution imbriquée** (ticket count-up, ADR-004 §3,
    /// paire `enter/exit_nested_execution` PR #41) : exécute **réellement**,
    /// au sein du SWI `IntrWait`/`VBlankIntrWait`, la séquence matérielle
    /// complète d'une interruption :
    ///
    /// 1. **entrée IRQ** — identique au chemin d'exception de
    ///    `step_instruction` ([`Cpu::enter_irq`] : mode IRQ, `SPSR ← CPSR`,
    ///    `I` posé, `T` effacé, `LR ← pc_retour + 4` pour que le retour
    ///    `subs pc, lr, #4` **ré-exécute** l'instruction non exécutée —
    ///    ARM7TDMI TRM Table 2-3) + rechargement de pipeline vers le
    ///    vecteur du descripteur [`IrqWindow::vector`] (`00000018h`) ;
    /// 2. **instructions réelles** (boucle [`Cpu::step_instruction`] dans la
    ///    fenêtre) : vecteur `0x18` → stub BIOS du dispatch (`stmfd` …
    ///    `ldr pc, [r0, #-4]` → handler au vecteur `[03007FFCh]`) →
    ///    **handler utilisateur** (il pose le drapeau, acquitte `IF`,
    ///    désarme le Timer…) → retour `ldmfd` + `subs pc, lr, #4` ;
    /// 3. la boucle s'arrête dès que le PC rejoint `pc_retour` (le `subs`
    ///    final a restauré CPSR et PC) : **le code applicatif n'est jamais
    ///    exécuté dans la fenêtre** ;
    /// 4. `exit_nested_execution` restaure la fenêtre bus ; le contexte
    ///    CPU (pré-fetch assemblé, compteur) est restauré ci-dessous —
    ///    responsabilités de l'appelant (ADR-004 §3).
    ///
    /// # Comptabilité des cycles (contrat 2 : `t1 − t0 == Cpu::cycle() == step`)
    ///
    /// Les cycles imbriqués sont avancés **une fois** par le `tick` de
    /// chaque instruction imbriquée (le bus est propriétaire du temps), et
    /// **pré-billés** à la sortie : `exit_nested_execution` ajoute le temps
    /// écoulé au `pre_ticked` restauré, si bien que le `tick` de fin
    /// d'instruction externe ne re-bille rien. Les cycles sont ensuite
    /// **facturés une seule fois par le total externe** : cet ajout à
    /// `attente` (appelant) + le `+=` final de `step_instruction` — d'où le
    /// remontement du compteur `Cpu::cycles` à l'état d'entrée ici (sinon
    /// les cycles seraient comptés **deux fois**, la fenêtre et le total).
    /// Ni cycle perdu, ni double comptage ; `run_frame` est inchangé (il
    /// somme les totaux des pas externes).
    ///
    /// # Zéro panique / bornage
    ///
    /// `budget` (reliquat de la borne anti-hang de l'attente) rompt la
    /// boucle si le handler ne revient jamais (vecteur `[03007FFCh]` non
    /// installé — sur du matériel, un lock-up) : le repli restaure alors le
    /// CPSR et le PC d'origine. Un pas rendant `0` (stub) rompt aussi la
    /// boucle. La boucle ne peut jamais tourner indéfiniment.
    ///
    /// **Profondeur bornée (audit PR #44)** : la *profondeur* d'imbriquement
    /// est plafonnée par [`PROFONDEUR_MAX_IMBRIQUEE`] — au plafond, la
    /// fenêtre n'est **pas** ouverte et le dispatch est répliqué (repli
    /// `simule`, voir la garde en tête de fonction) : la pile native reste
    /// bornée quoi que fasse le ROM.
    ///
    /// **`pc_reprise_bios`** (W28) : adresse BIOS de la routine interrompue,
    /// transmise explicitement par le site d'appel selon la famille de SWI
    /// (GBATEK « BIOS Halt Functions » / « IntrWait », BIOS officielle et
    /// `hle-bios.s::Halt`/`::IntrWait`). Elle remplace le PC appelant comme
    /// cible du `subs pc, lr, #4` du stub — voir [`REPRISE_BIOS_HALT`] et
    /// [`REPRISE_BIOS_INTR_WAIT`]. Le PC appelant reste restauré à la
    /// fermeture de la fenêtre.
    /// **Épilogue BIOS** du retour d'IRQ (W28) : point de passage final du
    /// chemin `0x1B4 → 0x170 … 0x188 movs pc,lr` (resp. `0x348 → 0x358 …
    /// 0x188`), d'après GBATEK « BIOS Interrupt handling », la BIOS
    /// officielle et `hle-bios.s::swiBase`. Le HLE ne l'exécute pas
    /// instruction par instruction (la région BIOS du bus ne contient que
    /// le stub `0x128…0x13C`) : il restaure ici le CPSR de l'appelant, et
    /// [`Cpu::execution_imbriquee`] rend la main au caller.
    ///
    /// Les 15 cycles du `movs pc,lr` final (`0x188`) sont déjà portés par la
    /// comptabilité **existante** de [`Cpu::exec_swi`]
    /// (`1 + 2 + refill_retour`) : ce terme n'est pas doublé. Les cycles des
    /// instructions BIOS qui précèdent ce retour sont dérivés instruction
    /// par instruction depuis GBATEK et les waitstates (W29) et facturés par
    /// le terme distinct `epilogue` de [`Cpu::exec_swi`], **uniquement** quand
    /// la fenêtre est réellement revenue à `pc_reprise_bios` — jamais une
    /// valeur calée sur un total ni une suite.
    fn epilogue_bios(&mut self, cpsr_externe: u32) {
        self.registers.set_cpsr(cpsr_externe);
    }

    fn execution_imbriquee(
        &mut self,
        budget: u64,
        pc_reprise_bios: u32,
        fenetres_bios: &mut u64,
    ) -> u64 {
        // Garde de profondeur (audit PR #44, risque n°1) : au-delà du
        // plafond, on **n'ouvre pas** de nouvelle fenêtre — chaque niveau
        // recevant un budget quasi neuf, la pile native (cadres d'exécution
        // + `Vec<FenetreImbree>`) croîtrait jusqu'au débordement (SIGSEGV)
        // sur un ROM adversarial. Repli sur la réplication du dispatch
        // (`simule = true` — la sémantique de `attente_reveil` **sans**
        // exécution du handler, comportement antérieur à la fenêtre
        // imbriquée) : zéro panique, déterministe, borné par `budget` —
        // la boucle de l'appelant (`hle_intr_wait`) sort au drapeau ou sur
        // sa propre borne `BORNE_ATTENTE_SWI`.
        if self.profondeur_imbriquee >= PROFONDEUR_MAX_IMBRIQUEE {
            return self.attente_reveil(budget, true);
        }
        // Paire stricte ouverture/fermeture : le compteur transitoire
        // retombe à zéro dès la sortie (aucun retour anticipé ci-dessous).
        self.profondeur_imbriquee = self.profondeur_imbriquee.saturating_add(1);
        // Contexte CPU à préserver (ADR-004 §3, « responsabilité de
        // l'appelant ») : pré-fetch assemblé, compteur de cycles et
        // contexte d'origine (repli si le handler ne revient pas).
        let prefetch_externe = self.prefetch;
        let cycles_avant = self.cycles;
        let cpsr_externe = self.registers.cpsr();
        // PC appelant (juste après le SWI) : point de retour HLE, restauré
        // à la fermeture — distinct du PC de reprise BIOS ci-dessous.
        let pc_retour = self.registers.pc();
        // Points de passage matériels (ADR-009) : le vecteur d'entrée est
        // fourni par le bus, pas encodé dans l'exécuteur.
        let desc: IrqWindow = self.bus.irq_window();

        // Fenêtre bus : sauvegarde LIFO (PR #41) — le temps, la mémoire,
        // les Timers et le DMA fluxent, l'état de l'externe est suspendu.
        self.bus.enter_nested_execution();

        // 1. Entrée IRQ matérielle (identique au chemin d'exception) puis
        //    rechargement de pipeline vers `desc.vector` : `ARMRaiseIRQ`
        //    → `ARMWritePC` = `2 + N + S` = 2 sur le BIOS interne (tables
        //    `0`/`0`, S2-18 lot A : entrée 3 → 2), avancé ici comme le
        //    ferait le pas d'exception.
        // W28 : `LR_irq = pc_reprise + 4` — règle ARM7TDMI inchangée
        // ([`Cpu::enter_irq`]) — pour que le `subs pc, lr, #4` du stub
        // ré-exécute l'instruction BIOS interrompue, non l'appelant ROM.
        self.enter_irq(pc_reprise_bios, desc.vector);
        let entree = self.bus.branch_refill_cycles(desc.vector, false);
        self.bus.tick(entree);
        self.cycles = self.cycles.saturating_add(entree);

        // 2. Exécution réelle, jusqu'au retour `subs pc, lr, #4` vers la
        //    reprise BIOS (`pc_reprise_bios`) ou au budget. Le HLE ne
        //    poursuit pas dans la région BIOS : l'épilogue est pris en
        //    charge par la comptabilité existante de [`Cpu::exec_swi`].
        let mut fenetre = entree;
        while self.registers.pc() != pc_reprise_bios && fenetre < budget {
            let pas = self.step_instruction();
            if pas == 0 {
                break; // stub/instruction non rendue : jamais de boucle infinie
            }
            fenetre = fenetre.saturating_add(pas);
        }

        // 3. Fermeture de la fenêtre (restauration bus, temps pré-billé).
        self.bus.exit_nested_execution();
        // Décrément **immédiatement apparié** à l'incrément ci-dessus :
        // le compteur de profondeur ne doit survivre à aucune fermeture
        // (état transitoire, cf. `Cpu::profondeur_imbriquee`).
        self.profondeur_imbriquee = self.profondeur_imbriquee.saturating_sub(1);

        // Repli déterministe (zéro panique) : la reprise BIOS n'a pas été
        // atteinte (vecteur invalide, budget atteint) — le CPSR d'origine
        // est restauré par l'épilogue ; sur le chemin nominal, le `subs pc,
        // lr, #4` l'avait déjà restauré depuis le SPSR.
        if self.registers.pc() != pc_reprise_bios {
            self.epilogue_bios(cpsr_externe);
        } else {
            // W29 : la fenêtre est revenue à l'instruction BIOS interrompue
            // (`0x1B4` ou `0x348`) : elle a réellement traversé l'épilogue
            // d'entrée de la routine, dont les cycles sont facturés une
            // fois par le terme distinct `epilogue` de `exec_swi`. Le repli
            // `simule` et la borne de profondeur ne passent pas ici.
            let compte = *fenetres_bios;
            *fenetres_bios = compte.saturating_add(1);
        }
        // Épilogue BIOS du HLE : la reprise BIOS n'est qu'un point de
        // passage interne — le PC appelant est restauré à la fermeture,
        // sans laisser le CPU dans la région BIOS (W28).
        self.set_pc(pc_retour);

        // 4. Comptabilité : le compteur CPU est remis à l'état d'entrée —
        //    les cycles imbriqués sont facturés **une seule fois**, par le
        //    total externe (`attente += fenetre` puis `self.cycles +=
        //    total` du pas externe). Mesure = remontement exact (chaque pas
        //    ajoute au compteur ce qu'il rend).
        self.prefetch = prefetch_externe;
        let compte = self.cycles.saturating_sub(cycles_avant);
        self.cycles = cycles_avant;
        compte
    }

    /// Exécute le HLE `CpuSet`/`CpuFastSet` (ticket S2-10, cycles S2-18 lot
    /// B) : `count` unités de 4 octets (`wide`) ou de 2 octets, `fill`
    /// répète la première unité source (bit 24). Les registres `r0..r2` sont
    /// inchangés (GBATEK : « no return value »).
    ///
    /// Sémantique matérielle (GBATEK « BIOS Memory Copy » + « ARM CPU Memory
    /// Alignments ») :
    /// - **32 bits** : `LDMIA/STMIA` — adresses **alignées vers le bas** ;
    /// - **16 bits** : `LDRH/STRH` — lecture impaire = `LDRH [pair] ROR 8`
    ///   (octet de l'adresse impaire en poids faible), écriture impaire =
    ///   alignement forcé vers le bas ;
    /// - **source atteignant le BIOS area** (`00000000h-01FFFFFFh`) :
    ///   rejet silencieux (GBATEK « BIOS Memory Copy », cf. `bus_copy`).
    ///
    /// # Coûts sous **contexte BIOS** (B3, S2-18 lot B)
    ///
    /// Chez mGBA, `CpuSet`/`CpuFastSet` ne passent pas par le bloc HLE :
    /// `GBASwi16` appelle `ARMRaiseSWI()` et le **vrai** `hle-bios.s`
    /// exécute la routine depuis la région BIOS. Conséquences matérielles,
    /// toutes reproduites ici :
    ///
    /// - **aucun crédit du buffer de prefetch** — `GBAMemoryStall` teste
    ///   `activeRegion >= GBA_REGION_ROM0`, et l'active region est le BIOS
    ///   (contrat B3a : les colonnes `...` et `P..` de `timing.c` sont
    ///   identiques, 3453 = 3453) ;
    /// - **pénalité `N − S` nulle** — `*_POST_BODY` se calcule sur la région
    ///   *active* (BIOS : 0), pas sur la région du programme (contrat B3b :
    ///   Δ ROM−IWRAM = 21, EWRAM−IWRAM = 17, ROM−EWRAM = 4) ;
    /// - les attentes des accès restent celles de la **zone touchée**
    ///   (`region_waits(addr)`), donc la linéarité en la longueur (B3c :
    ///   0x100 demi-mots EWRAM = 0x100 × 7).
    ///
    /// **Mécanisme + savestate** : la bascule de contexte est enfermée dans
    /// la paire LIFO [`Bus::enter_nested_execution`] /
    /// [`Bus::exit_nested_execution`] — `exec_pc`, le fil d'eau prefetch,
    /// l'état BIOS, le compteur d'accès et la fenêtre S2-16 sont
    /// restaurés **avant** le retour au scheduler ; aucun état transitoire
    /// ne survit à l'instruction (pile vide en frontière d'instruction,
    /// contrat Time-Travel). Les cycles d'accès de la copie sont consommés
    /// **à l'intérieur** de la fenêtre (c'est là que le contexte BIOS
    /// s'applique) et rendus au total de l'appelant.
    ///
    /// Renvoie les cycles d'accès de la copie (0 si rejetée).
    fn bus_copy(&mut self, src: u32, dst: u32, count: u32, fill: bool, wide: bool) -> u64 {
        // GBATEK « BIOS Memory Copy » : « silently reject to do anything if
        // the source start or end addresses are reaching into the BIOS
        // area » — la *BIOS area* couvre le slot complet
        // `00000000h-01FFFFFFh` (BIOS + inutilisé, carte GBATEK) : la suite
        // « BIOS out-of-bounds load » (source `10000h`) attend une copie
        // REJETÉE (attentes `{ 0 }`) — une copie lirait le bus ouvert
        // (`GBALoadBad` ≠ 0 chez mGBA). Le débordement (fin < début)
        // recule jusqu'à l'adresse 0 : rejet aussi.
        const BIOS_AREA_END: u32 = 0x0200_0000;
        // Adresse-symbole du contexte d'exécution « la routine `CpuSet`
        // tourne en BIOS » : toute adresse `00000000h-01FFFFFFh` donne les
        // waitstates BIOS (0/0/0/0) et disqualifie le prefetch — on retient
        // le vecteur `08h`, position matérielle du dispatch SWI.
        const CONTEXTE_BIOS: u32 = 0x0000_0008;
        let unit = if wide { 4_u32 } else { 2_u32 };
        let end = src.wrapping_add(count.wrapping_mul(unit));
        if src < BIOS_AREA_END || (end < src && end > 0) {
            return 0;
        }

        // Bascule de contexte (paire LIFO — cf. la doc de la fonction).
        self.bus.enter_nested_execution();
        self.bus.set_exec_context(CONTEXTE_BIOS, false);
        self.bus.set_bios_exec(true, 0);

        if wide {
            // 32 bits : LDMIA/STMIA — alignement forcé vers le bas.
            let from = src;
            let to = dst;
            let first = if fill { self.bus.read32(from) } else { 0 };
            for index in 0..count {
                let value = if fill {
                    first
                } else {
                    self.bus.read32(from.wrapping_add(index.wrapping_mul(4)))
                };
                self.bus
                    .write32(to.wrapping_add(index.wrapping_mul(4)), value);
            }
        } else {
            // 16 bits : LDRH/STRH — la source garde son alignement (la
            // rotation ARM7 s'applique à la lecture), la destination est
            // alignée à chaque STRH.
            let first = if fill { self.read_copy_half(src) } else { 0 };
            let mut from = src;
            let mut to = dst;
            for _ in 0..count {
                let value = if fill {
                    first
                } else {
                    self.read_copy_half(from)
                };
                self.bus.write16(to, value);
                from = from.wrapping_add(2);
                to = to.wrapping_add(2);
            }
        }

        // Consommation des accès **sous contexte BIOS** (pas de prefetch,
        // pénalité nulle), puis fermeture de la fenêtre : le compteur est
        // re-mis à l'état d'entrée, ces cycles ne sont donc plus comptés
        // nulle part ailleurs — on les rend au total de l'appelant.
        let cout = self.bus.take_access_cycles();
        self.bus.exit_nested_execution();
        cout
    }

    /// Lecture `LDRH` du HLE `CpuSet` : adresse paire = `read16` ; adresse
    /// impaire = `LDRH [pair] ROR 8` masqué (ARM7, GBATEK) — soit l'octet de
    /// l'adresse impaire étendu, équivalent little-endian à `read8` (d'où
    /// `suite.gba` attend `0x00DE00BE` pour la source `0xDEADBEEF+1`).
    fn read_copy_half(&mut self, addr: u32) -> u16 {
        if addr & 1 == 0 {
            self.bus.read16(addr)
        } else {
            u16::from(self.bus.read8(addr))
        }
    }

    /// Quantité de décalage d'un `Shift::*ByRegister` : valeur du registre Rs
    /// masquée sur 8 bits (convention ARM).
    fn shift_amount_from_register(&self, rs: u8, fetch: u32) -> u8 {
        u8::try_from(self.operand_reg(rs, fetch, 8) & 0xFF).unwrap_or(0)
    }

    /// Adresse de mémoire **inutilisée** pour les lectures de données
    /// (GBATEK « Unpredictable Things ») : `00004000h-01FFFFFFh` et
    /// `10000000h+`. La protection BIOS (`< 4000h`, dernier opcode fetché)
    /// exige une image BIOS réelle — ticket dédié.
    fn is_unused(addr: u32) -> bool {
        let region = addr >> 24;
        region == 0x01 || (region == 0x00 && addr & 0x00FF_FFFF >= 0x4000) || region >= 0x10
    }

    /// Lecture de donnée 8 bits : mémoire inutilisée = octet du pré-fetch
    /// assemblé (isolement GBATEK selon l'adresse), sinon bus.
    fn read_data8(&mut self, addr: u32) -> u8 {
        if Self::is_unused(addr) {
            let trace = self.bus.read8(addr);
            return if trace != 0 {
                trace
            } else {
                u8::try_from((self.prefetch >> ((addr & 3) * 8)) & 0xFF).unwrap_or(0)
            };
        }
        self.bus.read8(addr)
    }

    /// Lecture de donnée 16 bits : mémoire inutilisée = demi-mot du
    /// pré-fetch isolé selon l'adresse (GBATEK), sinon bus.
    fn read_data16(&mut self, addr: u32) -> u16 {
        if Self::is_unused(addr) {
            let trace = self.bus.read16(addr);
            return if trace != 0 {
                trace
            } else {
                u16::try_from((self.prefetch >> ((addr & 2) * 8)) & 0xFFFF).unwrap_or(0)
            };
        }
        self.bus.read16(addr)
    }

    /// Lecture de donnée 32 bits : mémoire inutilisée = pré-fetch complet
    /// (ARM : `[$+8]` ; Thumb : `[$+4]` dupliqué), sinon bus.
    fn read_data32(&mut self, addr: u32) -> u32 {
        if Self::is_unused(addr) {
            let trace = self.bus.read32(addr);
            return if trace != 0 { trace } else { self.prefetch };
        }
        self.bus.read32(addr)
    }

    /// Chargement d'un demi-mot : adresse alignée puis **rotation ARM7** si
    /// l'adresse est impaire (test ref Thumb n°211 « Misaligned load half
    /// (rotated) » — 0x00FF lu en impair donne 0xFF000000).
    fn read_halfword_unaligned(&mut self, addr: u32) -> u32 {
        let half = u32::from(self.read_data16(addr));
        let rotation = (addr & 1) * 8;
        if rotation == 0 {
            half
        } else {
            half.rotate_right(rotation)
        }
    }

    /// Positionne N et Z ; C et V ne sont modifiés que si renseignés.
    fn set_flags_result(&mut self, value: u32, carry: Option<bool>, overflow: Option<bool>) {
        self.registers.set_flag(FLAG_N, value >> 31 == 1);
        self.registers.set_flag(FLAG_Z, value == 0);
        if let Some(carry) = carry {
            self.registers.set_flag(FLAG_C, carry);
        }
        if let Some(overflow) = overflow {
            self.registers.set_flag(FLAG_V, overflow);
        }
    }
}

// ============================================================================
// ALU et Barrel Shifter (fonctions pures)
// ============================================================================

/// Valeur absolue d'un entier signé codé en complément à deux 32 bits.
fn absolute_of(value: u32) -> u32 {
    if value >> 31 == 1 {
        0_u32.wrapping_sub(value)
    } else {
        value
    }
}

/// Division/reste signés façon BIOS (GBATEK Div). Division par zéro :
/// GBATEK ne donne aucune valeur (« endless loop » matérielle), l'oracle
/// mGBA (`bios.c`, `_Div`) rend **`+1` pour un dividende ≥ 0 et `-1`
/// sinon**, le reste restant le dividende (suite `bios-math`).
fn signed_div_mod(dividend: u32, divisor: u32) -> (u32, u32) {
    if divisor == 0 {
        let quotient = if dividend >> 31 == 1 { u32::MAX } else { 1 };
        return (quotient, dividend);
    }
    let left = dividend as i32;
    let right = divisor as i32;
    let quotient = left.wrapping_div(right);
    let remainder = left.wrapping_rem(right);
    (
        u32::from_le_bytes(quotient.to_le_bytes()),
        u32::from_le_bytes(remainder.to_le_bytes()),
    )
}

/// Racine carrée entière (Newton, entiers seuls : déterministe, sans f64).
fn isqrt(value: u32) -> u32 {
    if value < 2 {
        return value;
    }
    let mut current = value;
    let mut next = current.div_ceil(2);
    while next < current {
        current = next;
        next = (current + value / current) / 2;
    }
    current
}

// ============================================================================
// `biosStall` des SWI mathématiques (S2-18 lot B) — portage de mGBA
// `src/gba/bios.c` : ces routines sont facturées **données-dépendantes**,
// jamais par une constante plate. Aucun effet de bord : fonctions pures.
// ============================================================================

/// Attente `_Div` / `_DivArm` (mGBA `bios.c`, `_Div`) :
/// `stall = 4 /* prologue */ + 13×loops + 7 /* epilogue */` avec
/// `loops = max(1, clz32(denom) − clz32(num))`.
///
/// `clz` = [`u32::leading_zeros`] (standard, déterministe). La soustraction
/// est **saturante** : `clz(denom) − clz(num)` négatif (diviseur de poids
/// fort) retombe à 0 puis `max(1)` garantit au moins une boucle, exactement
/// comme le `if (loops < 1) loops = 1;` de mGBA. Diviseur nul :
/// `clz(0) = 32` — la sémantique *valeurs* de S2-14 (`+1`/`−1`, reste =
/// dividende) est **inchangée**, seuls les cycles varient (BIOS math
/// 615/615 conservé).
///
/// Ancrages : `(num, denom) = (0x12345678, 0xFF)` → `24 − 3 = 21` boucles →
/// stall **284** ; `(0xFF, 0x12345678)` → `3 − 24 < 1` → 1 boucle → stall
/// **24** ; Δ = `13 × 20` = **260** (contrat B1, « BIOS Division » 398 −
/// « BIOS Division 2 » 138).
fn stall_div(dividend: u32, divisor: u32) -> u64 {
    let boucles = divisor
        .leading_zeros()
        .saturating_sub(dividend.leading_zeros())
        .max(1);
    4_u64
        .saturating_add(13_u64.saturating_mul(u64::from(boucles)))
        .saturating_add(7)
}

/// Attente `_Sqrt` (mGBA `bios.c`, `_Sqrt`) — portage fidèle, entiers seuls.
///
/// - `x = 0` → retour immédiat **53** ;
/// - sinon `15`, puis `+6` par itération de la phase de bornage (poids
///   fort), puis par tour : `+6` (ouverture), `+5` (doublement de `lower`),
///   `+8` (soustraction de `upper`).
///
/// Ancrages : `Sqrt(0) = 53`, `Sqrt(0xFF) = 168`,
/// `Sqrt(0x12345678) = 1084` — Δ B2 = `1084 − 53` = **1031**.
fn stall_sqrt(value: u32) -> u64 {
    if value == 0 {
        return 53;
    }
    let mut cycles: u64 = 15;
    let mut upper = value;
    let mut bound: u32 = 1;
    // Phase de bornage : `bound` double, `upper` se divise — `bound` atteint
    // au plus `2^17` avant la rencontre (x < 2^32), aucun débordement.
    while bound < upper {
        upper >>= 1;
        bound = bound.wrapping_shl(1);
        cycles = cycles.saturating_add(6);
    }
    loop {
        cycles = cycles.saturating_add(6);
        upper = value;
        let mut accum: u32 = 0;
        let mut lower = bound;
        loop {
            cycles = cycles.saturating_add(5);
            let precedent = lower;
            if lower <= upper >> 1 {
                lower = lower.wrapping_shl(1);
            }
            if precedent >= upper >> 1 {
                break;
            }
        }
        loop {
            cycles = cycles.saturating_add(8);
            accum = accum.wrapping_shl(1);
            if upper >= lower {
                accum = accum.wrapping_add(1);
                upper -= lower;
            }
            if lower == bound {
                break;
            }
            lower >>= 1;
        }
        let precedent = bound;
        bound = bound.wrapping_add(accum) >> 1;
        if bound >= precedent {
            break;
        }
    }
    cycles
}

/// Attente d'une multiplication (`_mulWait` de mGBA `bios.c`) : 1, 2, 3 ou
/// 4 cycles selon la longueur du **mot signé** — 1 si les poids forts sont
/// tous identiques (0 ou −1 sur 8 bits), 2 sur 16, 3 sur 24, sinon 4.
fn mul_wait(produit: i32) -> u64 {
    let bits = u32::from_ne_bytes(produit.to_ne_bytes());
    if bits & 0xFFFF_FF00 == 0xFFFF_FF00 || bits & 0xFFFF_FF00 == 0 {
        1
    } else if bits & 0xFFFF_0000 == 0xFFFF_0000 || bits & 0xFFFF_0000 == 0 {
        2
    } else if bits & 0xFF00_0000 == 0xFF00_0000 || bits & 0xFF00_0000 == 0 {
        3
    } else {
        4
    }
}

/// Attente `_ArcTan` (mGBA `bios.c`, `_ArcTan`) : `37 + Σ` des huit
/// `_mulWait` du polynôme de Horner Q14 — le premier sur `i*i`, le second
/// sur `0xA9 * a`, les six suivants sur `b*a` (le septième coefficient
/// `0xA2F9` est calculé mais **plus** multiplié, comme en C).
///
/// Ancrage : `_ArcTan(0xFF)` = **53** — même stall que `_Sqrt(0)` (B2 :
/// l'égalité `coût(Sqrt(0)) == coût(ArcTan(0xFF))` est un ancrage, pas un
/// accident).
fn stall_arctan(tangent: i32) -> u64 {
    let mut cycles: u64 = 37;
    let carre = tangent.wrapping_mul(tangent);
    cycles = cycles.saturating_add(mul_wait(carre));
    let a = -(carre >> 14);
    let produit = 0xA9_i32.wrapping_mul(a);
    cycles = cycles.saturating_add(mul_wait(produit));
    let mut b = (produit >> 14).wrapping_add(0x390);
    for coefficient in [0x91C, 0xFB6, 0x16AA, 0x2081, 0x3651, 0xA2F9] {
        let suivant = b.wrapping_mul(a);
        cycles = cycles.saturating_add(mul_wait(suivant));
        b = (suivant >> 14).wrapping_add(coefficient);
    }
    cycles
}

/// Coefficients du polynôme de Horner Q14 de la routine BIOS `ArcTan`
/// (mGBA `_ArcTan`, `src/gba/bios.c`) : les 7 ajouts successifs après le
/// terme de départ `0xA9`.
const ARCTAN_COEFFICIENTS: [i32; 7] = [0x390, 0x91C, 0xFB6, 0x16AA, 0x2081, 0x3651, 0xA2F9];

/// Réinterprétation bit à bit `i32 -> u32` (complément à deux -> entier
/// non signé). Le détour par les octets — le même que `signed_div_mod` —
/// conserve exactement le motif de bits tout en restant propre sous
/// `clippy::cast_sign_loss` (deny, `Cargo.toml`).
fn bits_of(value: i32) -> u32 {
    u32::from_ne_bytes(value.to_ne_bytes())
}

/// Évalue le polynôme de la routine BIOS `ArcTan` (SWI 0x09) sur une
/// tangente Q2.14 et renvoie les **trois** registres que le HLE de mGBA
/// produit : `(r0, r1, r3)`.
///
/// Algorithme (mGBA `_ArcTan`, identique au désassemblage `GBABios.s`) :
/// - `r1` = rapport `t = -(x*x >> 14)` (arithmétique modulaire 32 bits) ;
/// - `r3` = accumulateur `acc = 0xA9`, puis 7 fois `acc = (acc*t >> 14) + c` ;
/// - `r0` = `(x*acc) >> 16`, **tronqué en `int16_t`** puis ré-étendu au
///   signe (mGBA renvoie un `int16_t` affecté à `gprs[0]`).
///
/// Toutes les opérations sont modulaires (`wrapping_*`) avec décalage
/// arithmétique (`>>`), exactement comme le code C compilé par mGBA :
/// aucun débordement ne peut paniquer.
fn arctan_polynomial(tangent: i32) -> (i32, i32, i32) {
    let ratio = (tangent.wrapping_mul(tangent) >> 14).wrapping_neg();
    let mut accumulator: i32 = 0xA9;
    for coefficient in ARCTAN_COEFFICIENTS {
        accumulator = (accumulator.wrapping_mul(ratio) >> 14).wrapping_add(coefficient);
    }
    let angle = (tangent.wrapping_mul(accumulator) >> 16) as i16;
    (i32::from(angle), ratio, accumulator)
}

/// Division C99 (troncature vers zéro) du rapport Q2.14 d'`ArcTan2`.
/// Le dénominateur est non nul (les axes sont traités avant l'appel) ;
/// `wrapping_div` conserve le comportement matériel de `-2^31 / -1`.
fn arctan_ratio(numerator: i32, denominator: i32) -> i32 {
    if denominator == 0 {
        return 0;
    }
    numerator.wrapping_div(denominator)
}

/// Évalue la routine BIOS `ArcTan2` (SWI 0x0A) et renvoie
/// `(r0, Some(r1), stall)` — l'angle **non signé sur 16 bits** (mGBA tronque
/// le retour `int16_t` puis étend vers le haut : `0x0000AD1C` et non
/// `0xFFFFAD1C`), le rapport `r1`, qui n'est **jamais modifié sur les axes**
/// (mGBA ne passe à `_ArcTan` que les secteurs à rapport), et l'attente
/// `biosStall` (S2-18 lot B) : **11** sur les axes, sinon le stall du
/// `_ArcTan` du rapport (mGBA `_ArcTan2`).
///
/// Secteurs (mGBA `_ArcTan2`) : le rapport se fait sur `y/x` quand `|x|` est
/// le plus grand, sinon sur `x/y` ; `offset`/`subtract` portent la
/// correction de quadrant (`+0x8000`, `+0x10000`, `0x4000-`, `0xC000-`).
fn arctan2_bios(x: i32, y: i32) -> (u32, Option<i32>, u64) {
    if y == 0 {
        return (if x >= 0 { 0 } else { 0x8000 }, None, 11);
    }
    if x == 0 {
        return (if y >= 0 { 0x4000 } else { 0xC000 }, None, 11);
    }

    let (numerator, denominator, offset, subtract): (i32, i32, i32, bool) = if y >= 0 {
        if x >= 0 {
            if x >= y {
                (y << 14, x, 0, false)
            } else {
                (x << 14, y, 0x4000, true)
            }
        } else if x.wrapping_neg() >= y {
            (y << 14, x, 0x8000, false)
        } else {
            (x << 14, y, 0x4000, true)
        }
    } else if x <= 0 {
        if x.wrapping_neg() > y.wrapping_neg() {
            (y << 14, x, 0x8000, false)
        } else {
            (x << 14, y, 0xC000, true)
        }
    } else if x >= y.wrapping_neg() {
        (y << 14, x, 0x10000, false)
    } else {
        (x << 14, y, 0xC000, true)
    };

    let rapport = arctan_ratio(numerator, denominator);
    let (angle, ratio, _) = arctan_polynomial(rapport);
    let stall = stall_arctan(rapport);
    let value = if subtract {
        offset.wrapping_sub(angle)
    } else {
        offset.wrapping_add(angle)
    };
    // mGBA renvoie un `int16_t` (troncature) étendu vers le haut : masque
    // sur les 16 bits de poids faible, sans conversion de signe.
    (bits_of(value) & 0xFFFF, Some(ratio), stall)
}

/// Additionne un offset signé à une base sans conversion de signe.
fn add_signed(base: u32, offset: i32) -> u32 {
    base.wrapping_add(u32::from_ne_bytes(offset.to_ne_bytes()))
}

/// Traduit une opération ALU Thumb (format 4) en opération `Data Processing`.
fn alu_op_of_thumb(op: ThumbAluOp) -> AluOp {
    match op {
        ThumbAluOp::And => AluOp::And,
        ThumbAluOp::Eor => AluOp::Eor,
        ThumbAluOp::Orr => AluOp::Orr,
        ThumbAluOp::Bic => AluOp::Bic,
        ThumbAluOp::Mvn => AluOp::Mvn,
        ThumbAluOp::Tst => AluOp::Tst,
        ThumbAluOp::Cmp => AluOp::Sub,
        ThumbAluOp::Cmn => AluOp::Add,
        ThumbAluOp::Adc => AluOp::Adc,
        ThumbAluOp::Sbc => AluOp::Sbc,
        // Décalages / multiplication / négation : gérés séparément.
        ThumbAluOp::Lsl
        | ThumbAluOp::Lsr
        | ThumbAluOp::Asr
        | ThumbAluOp::Ror
        | ThumbAluOp::Neg
        | ThumbAluOp::Mul => AluOp::And,
    }
}

/// Fusionne les champs `c/x/s/f` d'un MSR dans `old`.
fn merge_psr(old: u32, new: u32, mask: u8) -> u32 {
    let mut result = old;
    if mask & 0b0001 != 0 {
        result = (result & 0xFFFF_FF00) | (new & 0x0000_00FF);
    }
    if mask & 0b0010 != 0 {
        result = (result & 0xFFFF_00FF) | (new & 0x0000_FF00);
    }
    if mask & 0b0100 != 0 {
        result = (result & 0xFF00_FFFF) | (new & 0x00FF_0000);
    }
    if mask & 0b1000 != 0 {
        result = (result & 0x00FF_FFFF) | (new & 0xFF00_0000);
    }
    result
}

/// Extension de signe d'un octet.
fn sign_extend8(value: u8) -> u32 {
    let raw = u32::from(value);
    if value >> 7 == 1 {
        raw | 0xFFFF_FF00
    } else {
        raw
    }
}

/// Extension de signe d'un demi-mot.
fn sign_extend16(value: u16) -> u32 {
    let raw = u32::from(value);
    if value >> 15 == 1 {
        raw | 0xFFFF_0000
    } else {
        raw
    }
}

/// Applique le Barrel Shifter et retourne `(valeur, retenue sortante)`.
fn shift_with_carry(shift: Shift, value: u32, carry_in: bool) -> (u32, bool) {
    match shift {
        // --- décalages immédiats (décodeur : Lsr/Asr 0 -> 32, Ror 0 -> RRX) ---
        Shift::Lsl(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else {
                (value << amount, (value >> (32 - amount)) & 1 == 1)
            }
        }
        Shift::Lsr(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else if amount >= 32 {
                (0, value >> 31 == 1)
            } else {
                (value >> amount, (value >> (amount - 1)) & 1 == 1)
            }
        }
        Shift::Asr(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else if amount >= 32 {
                (sign_mask(value), value >> 31 == 1)
            } else {
                // Remplissage par le SEUL bit de signe (0 si positif !).
                let fill = sign_mask(value) & (u32::MAX << (32 - amount));
                ((value >> amount) | fill, (value >> (amount - 1)) & 1 == 1)
            }
        }
        Shift::Ror(0) => {
            // RRX : retenue dans le bit 31, bit 0 -> retenue sortante.
            let rotated = (value >> 1) | (u32::from(carry_in) << 31);
            (rotated, value & 1 == 1)
        }
        Shift::Ror(amount) => {
            let amount = amount & 31;
            if amount == 0 {
                (value, value >> 31 == 1)
            } else {
                (
                    value.rotate_right(u32::from(amount)),
                    (value >> (amount - 1)) & 1 == 1,
                )
            }
        }

        // --- décalages par registre (quantité = Rs & 0xFF) ---
        Shift::LslByRegister(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else if amount < 32 {
                (value << amount, (value >> (32 - amount)) & 1 == 1)
            } else if amount == 32 {
                (0, value & 1 == 1)
            } else {
                (0, false)
            }
        }
        Shift::LsrByRegister(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else if amount < 32 {
                (value >> amount, (value >> (amount - 1)) & 1 == 1)
            } else if amount == 32 {
                (0, value >> 31 == 1)
            } else {
                (0, false)
            }
        }
        Shift::AsrByRegister(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else if amount >= 32 {
                (sign_mask(value), value >> 31 == 1)
            } else {
                let fill = sign_mask(value) & (u32::MAX << (32 - amount));
                ((value >> amount) | fill, (value >> (amount - 1)) & 1 == 1)
            }
        }
        Shift::RorByRegister(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else {
                let amount = amount & 31;
                if amount == 0 {
                    (value, value >> 31 == 1)
                } else {
                    (
                        value.rotate_right(u32::from(amount)),
                        (value >> (amount - 1)) & 1 == 1,
                    )
                }
            }
        }
    }
}

/// Masque de signe : `0xFFFF_FFFF` si négatif, sinon `0`.
fn sign_mask(value: u32) -> u32 {
    if value >> 31 == 1 { u32::MAX } else { 0 }
}

/// Calcule une opération ALU et retourne
/// `(valeur, retenue sortante, débordement signé)`.
///
/// Les opérations **logiques** retournent `None` pour la retenue et le
/// débordement : ils viennent respectivement du Barrel Shifter et restent
/// inchangés.
fn alu_compute(
    op: AluOp,
    left: u32,
    right: u32,
    carry_in: bool,
) -> (u32, Option<bool>, Option<bool>) {
    use AluOp::*;
    match op {
        And => (left & right, None, None),
        Tst => (left & right, None, None),
        Eor => (left ^ right, None, None),
        Teq => (left ^ right, None, None),
        Orr => (left | right, None, None),
        Mov => (right, None, None),
        Bic => (left & !right, None, None),
        Mvn => (!right, None, None),

        Add | Cmn => add_with_carry(left, right, false),
        Adc => add_with_carry(left, right, carry_in),
        Sub | Cmp => sub_with_borrow(left, right, false),
        Sbc => sub_with_borrow(left, right, !carry_in),
        Rsb => sub_with_borrow(right, left, false),
        Rsc => sub_with_borrow(right, left, !carry_in),
    }
}

/// Addition avec retenue entrante : `(valeur, retenue sortante, débordement)`.
fn add_with_carry(left: u32, right: u32, carry_in: bool) -> (u32, Option<bool>, Option<bool>) {
    let extended = u64::from(left) + u64::from(right) + u64::from(u32::from(carry_in));
    let value = left.wrapping_add(right).wrapping_add(u32::from(carry_in));
    let carry = extended > u64::from(u32::MAX);
    let overflow = (!(left ^ right) & (left ^ value)) >> 31 == 1;
    (value, Some(carry), Some(overflow))
}

/// Soustraction avec emprunt entrant. `borrow_in` désigne l'emprunt **à
/// soustraire** (0 ou 1) : C sort à 1 quand il n'y a pas d'emprunt.
///
/// GBATEK « ARM7TDMI Instruction Set » / ARM ARM, `SBC` : l'opération est
/// `left - right - borrow = left + NOT(right) + (1 - borrow)` en complément
/// à deux. Le débordement signé est donc celui de l'**addition** dont le
/// second opérande est `NOT(right)` et la retenue entrante `1 - borrow` :
///
/// ```text
/// V = ( NOT(left XOR NOT(right)) & (left XOR result) ) >> 31
///   = ( (left XOR right)        & (left XOR result) ) >> 31
/// ```
///
/// Le signe de l'opérande soustrait est celui de `right` lui-même : ajouter
/// l'emprunt à `right` avant de tester son bit 31 est faux dès que l'emprunt
/// franchit la frontière signée (`0x7FFFFFFF + 1 = 0x80000000`). L'emprunt
/// n'influe sur V que **via le résultat** `left - right - borrow` ; C, calculé
/// sur `right + borrow`, reste inchangé.
fn sub_with_borrow(left: u32, right: u32, borrow_in: bool) -> (u32, Option<bool>, Option<bool>) {
    let borrow = u32::from(borrow_in);
    let extended_right = u64::from(right) + u64::from(borrow);
    let value = left.wrapping_sub(right).wrapping_sub(borrow);
    let carry = u64::from(left) >= extended_right;
    let overflow = ((left ^ right) & (left ^ value)) >> 31 == 1;
    (value, Some(carry), Some(overflow))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gba_core::Bus;

    /// S2-17 : la boucle de bloc suit `LDM = n+1` / `STM = n` en mémoire
    /// interne (`S32 = N32 = 0`), avec le cas spécial du masque vide (16).
    #[test]
    fn bloc_iwram_suit_la_pente_gbatek() {
        assert_eq!(block_loop_wait(true, false, 1, 0, 0), 2);
        assert_eq!(block_loop_wait(true, false, 2, 0, 0), 3);
        assert_eq!(block_loop_wait(true, false, 6, 0, 0), 7);
        assert_eq!(block_loop_wait(false, false, 1, 0, 0), 1);
        assert_eq!(block_loop_wait(false, false, 6, 0, 0), 6);
        // Masque vide : 16 accès + le `+1` de fin de boucle (A6).
        assert_eq!(block_loop_wait(true, true, 16, 0, 0), 17);
        assert_eq!(block_loop_wait(false, true, 16, 0, 0), 17);
    }

    /// S2-17 : quand les **données** sont en ROM, le prix d'amorce est
    /// `S32 − N32 = −(N−S)` et chaque mot paie `1 + S32` (accès séquentiel).
    #[test]
    fn bloc_donnees_rom_paye_la_difference_n_moins_s() {
        // Données ROM `0000` : S32 = 5, N32 = 7.
        assert_eq!(block_loop_wait(true, false, 1, 5, 2), 5);
        assert_eq!(block_loop_wait(false, false, 1, 5, 2), 4);
        assert_eq!(block_loop_wait(true, false, 2, 5, 2), 11);
        // Données ROM `0010` : S32 = 3, N32 = 6.
        assert_eq!(block_loop_wait(true, false, 1, 3, 3), 2);
    }

    /// S2-17 : le buffer de prefetch ne compense que `1 + 3·S16` cycles
    /// sur un bloc ; au-delà la pénalité `N − S` reste due (ancres
    /// `timing.c` : LDM6 `4000` = 8, STM6 `4000` = 7).
    #[test]
    fn compensation_prefetch_bloc_est_bornee() {
        // S16 = 2 → plafond 7. wait = 7 : le bus rendrait −2 (compensation
        // 9), ramené à 0 (compensation 7) ; la pénalité de 2 donne 2.
        assert_eq!(borne_prefetch_bloc(7, -2, 2), 0);
        // wait = 6 : compensation plafonnée à 7 → −1, pénalité 2 → 1.
        assert_eq!(borne_prefetch_bloc(6, -2, 2), -1);
        // petits blocs : la compensation du bus est conservée.
        assert_eq!(borne_prefetch_bloc(2, -2, 2), -2);
        // S16 = 1 → pas de plafond (divergence S2-15b préservée).
        assert_eq!(borne_prefetch_bloc(7, -2, 1), -2);
    }

    /// Bus minimal pour éprouver les helpers d'attente HLE : fenêtre
    /// réduite (`addr & 0xFFFF`), réveil et cycles d'attente pilotés par le
    /// test — le réveil maternel (`MemoryMap`) est couvert par les tests
    /// d'acceptation `tests/cpu_swi_halt.rs`.
    struct BusReveil {
        mem: Vec<u8>,
        reveil: bool,
        avance: u64,
        /// Fenêtres **ouvertes** (compteur d'ouvertures) — permet
        /// d'éprouver la garde de profondeur sans bus à fenêtre réel.
        fenetres: u32,
    }

    impl BusReveil {
        fn new(reveil: bool) -> Self {
            Self {
                mem: vec![0; 0x1_0000],
                reveil,
                avance: 0,
                fenetres: 0,
            }
        }

        fn index(addr: u32) -> usize {
            usize::try_from(addr & 0xFFFF).unwrap_or(0)
        }
    }

    impl Bus for BusReveil {
        fn read8(&mut self, addr: u32) -> u8 {
            self.mem.get(Self::index(addr)).copied().unwrap_or(0)
        }

        fn read16(&mut self, addr: u32) -> u16 {
            let low = u32::from(self.read8(addr));
            let high = u32::from(self.read8(addr.wrapping_add(1)));
            u16::try_from(low | (high << 8)).unwrap_or(0)
        }

        fn read32(&mut self, addr: u32) -> u32 {
            let low = u32::from(self.read16(addr));
            let high = u32::from(self.read16(addr.wrapping_add(2)));
            low | (high << 16)
        }

        fn write8(&mut self, addr: u32, value: u8) {
            if let Some(slot) = self.mem.get_mut(Self::index(addr)) {
                *slot = value;
            }
        }

        fn write16(&mut self, addr: u32, value: u16) {
            let bytes = value.to_le_bytes();
            self.write8(addr, bytes[0]);
            self.write8(addr.wrapping_add(1), bytes[1]);
        }

        fn write32(&mut self, addr: u32, value: u32) {
            self.write16(addr, u16::try_from(value & 0xFFFF).unwrap_or(0));
            self.write16(
                addr.wrapping_add(2),
                u16::try_from(value >> 16).unwrap_or(0),
            );
        }

        // Fast-forward : on compte les cycles sautés au lieu d'avancer un
        // scheduler (la comptabilité S2-16 est verrouillée par `tests/`).
        fn tick_during_instruction(&mut self, cycles: u64) {
            self.avance = self.avance.saturating_add(cycles);
        }

        fn wake_pending(&self) -> bool {
            self.reveil
        }

        // Dispatchable dès que le réveil est présent (IME forcé simulé) —
        // permet d'éprouver le drapeau `simule` de `attente_reveil`.
        fn irq_pending(&self) -> bool {
            self.reveil
        }

        // Compteur d'ouvertures : la garde de profondeur doit empêcher
        // l'ouverture au-delà du plafond (et la paire enter/exit doit
        // rester stricte en deçà).
        fn enter_nested_execution(&mut self) {
            self.fenetres = self.fenetres.saturating_add(1);
        }
    }

    #[test]
    fn attente_reveil_retourne_immediatement_si_reveil_deja_present() {
        let mut cpu = Cpu::new(BusReveil::new(true));

        assert_eq!(
            cpu.attente_reveil(BORNE_ATTENTE_SWI, true),
            0,
            "réveil déjà présent : 0 cycle"
        );
        assert_eq!(
            cpu.bus.avance, 0,
            "aucun tick quand `wake_pending` est vrai d'emblée"
        );
    }

    #[test]
    fn attente_reveil_est_bornee_sans_source_de_reveil() {
        let mut cpu = Cpu::new(BusReveil::new(false));

        assert_eq!(
            cpu.attente_reveil(BORNE_ATTENTE_SWI, true),
            BORNE_ATTENTE_SWI,
            "plafond anti-hang atteint (GBATEK « locks up » : écart documenté)"
        );
        assert_eq!(
            cpu.bus.avance, BORNE_ATTENTE_SWI,
            "chaque cycle d'attente est facturé exactement une fois"
        );
    }

    /// Note d'implémentation PR #43 (étendue en S2-26) : les chemins
    /// 0x02/0x04/0x05 passent `simule = false` — acquitter `IF` et écrire le
    /// drapeau **avant** la fenêtre imbriquée rendrait `irq_pending` faux à
    /// l'entrée et le handler utilisateur ne tournerait jamais. Le repli
    /// `simule = true` reste réservé aux bus sans dispatcher installé et à
    /// la garde de profondeur.
    #[test]
    fn attente_reveil_sans_simulation_laisse_if_et_drapeau_intacts() {
        // État commun : IRQ déjà dispatchable (réveil présent, `IE & IF`).
        let preparer = |reveil: bool| {
            let mut cpu = Cpu::new(BusReveil::new(reveil));
            cpu.bus.write16(IE_IO, 0x0001);
            cpu.bus.write16(IF_IO, 0x0001);
            // `CPSR.I` libre : la condition de dispatch est autrement fausse.
            cpu.registers_mut().set_flag(FLAG_I, false);
            cpu
        };

        // `simule = true` (repli sans dispatcher) : réplication réseau.
        let mut halt = preparer(true);
        assert_eq!(
            halt.attente_reveil(BORNE_ATTENTE_SWI, true),
            0,
            "réveil déjà présent : 0 cycle"
        );
        assert_eq!(
            halt.bus.read32(DRAPEAU_INTERRUPTION),
            0x0001,
            "drapeau répliqué par le dispatch simulé (repli)"
        );
        // L'acquittement `IF` (écriture « 1 pour effacer ») vit dans
        // `MemoryMap` (bus de mémoire brute ici) : il est verrouillé par le
        // contrat 5 de `tests/cpu_swi_halt.rs`, pas par ce bus de test.

        // `simule = false` (IntrWait/VBlankIntrWait) : tout reste intact
        // pour que l'entrée IRQ imbriquée soit dispatchable.
        let mut intr_wait = preparer(true);
        assert_eq!(
            intr_wait.attente_reveil(BORNE_ATTENTE_SWI, false),
            0,
            "réveil déjà présent : 0 cycle"
        );
        assert_eq!(
            intr_wait.bus.read32(DRAPEAU_INTERRUPTION),
            0,
            "drapeau intact : c'est le handler qui le posera dans la fenêtre"
        );
        assert_eq!(
            intr_wait.bus.read16(IF_IO),
            1,
            "IF intact — `irq_pending` reste vrai à l'entrée de la fenêtre"
        );
    }

    #[test]
    fn hle_intr_wait_ancien_drapeau_retourne_sans_attendre() {
        let mut cpu = Cpu::new(BusReveil::new(false));
        cpu.bus.write32(DRAPEAU_INTERRUPTION, 0x0001);

        // r0 = 0 + ancien drapeau posé : pas d'attente (le bus ne se
        // réveillerait jamais — un attendre ici figerait le test).
        let attente = cpu.hle_intr_wait(false, 0x0001);

        assert_eq!(attente, 0, "ancien drapeau : retour immédiat (r0 = 0)");
        assert_eq!(
            cpu.bus.read32(DRAPEAU_INTERRUPTION),
            0,
            "bits du masque consommés au retour"
        );
        assert_eq!(
            cpu.bus.read32(IME_IO) & 1,
            1,
            "GBATEK : IntrWait force IME = 1 au retour"
        );
    }

    /// **Garde de profondeur (audit PR #44)** : repli direct sur la
    /// mécanique. Au plafond [`PROFONDEUR_MAX_IMBRIQUEE`],
    /// `execution_imbriquee` ne doit **pas** ouvrir de fenêtre (pile
    /// native bornée) et réplique le dispatch à la place (`simule` :
    /// `flag |= IE&IF`) ; sous le plafond, la fenêtre s'ouvre puis se
    /// referme en laissant le compteur transitoire à zéro.
    #[test]
    fn execution_imbriquee_replie_sur_simule_au_dela_du_plafond() {
        // État commun : réveil/IRQ dispatchables, `CPSR.I` libre,
        // `IE = IF = 1`, drapeau vierge.
        let preparer = |profondeur: u32| {
            let mut cpu = Cpu::new(BusReveil::new(true));
            cpu.bus.write16(IE_IO, 0x0001);
            cpu.bus.write16(IF_IO, 0x0001);
            cpu.registers_mut().set_flag(FLAG_I, false);
            cpu.profondeur_imbriquee = profondeur;
            cpu
        };

        // 1. Plafond atteint : repli `simule`, AUCUNE fenêtre ouverte.
        let mut bloque = preparer(PROFONDEUR_MAX_IMBRIQUEE);
        let mut fenetres_bios = 0_u64;
        let cycles =
            bloque.execution_imbriquee(BORNE_ATTENTE_SWI, REPRISE_BIOS_HALT, &mut fenetres_bios);
        assert_eq!(
            cycles, 0,
            "repli : réveil déjà présent, aucun cycle de fenêtre facturé"
        );
        assert_eq!(
            bloque.bus.fenetres, 0,
            "aucune fenêtre ouverte au-delà du plafond (pile native bornée)"
        );
        assert_eq!(
            bloque.bus.read32(DRAPEAU_INTERRUPTION),
            0x0001,
            "repli `simule` : flag |= IE&IF (réplication du dispatch, \
             handler non exécuté)"
        );
        assert_eq!(
            bloque.profondeur_imbriquee, PROFONDEUR_MAX_IMBRIQUEE,
            "profondeur inchangée : la garde est testée AVANT l'ouverture"
        );

        // 2. Sous le plafond : la fenêtre s'ouvre (paire enter/exit
        //    stricte) et le compteur transitoire revient exactement à la
        //    profondeur d'entrée — aucun créneau entre les deux.
        let mut libre = preparer(PROFONDEUR_MAX_IMBRIQUEE - 1);
        let mut fenetres_bios = 0_u64;
        let _ = libre.execution_imbriquee(64, REPRISE_BIOS_HALT, &mut fenetres_bios);
        assert_eq!(
            libre.bus.fenetres, 1,
            "fenêtre ouverte sous le plafond (une seule ouverture)"
        );
        assert_eq!(
            libre.profondeur_imbriquee,
            PROFONDEUR_MAX_IMBRIQUEE - 1,
            "compteur transitoire strictement apparié : retour à la \
             profondeur d'entrée (aucun reliquat après fermeture)"
        );

        // 3. Depuis zéro (le cas réel : aucune fenêtre ouverte au repos),
        //    la paire ouverture/fermeture retombe bien à zéro.
        let mut frais = preparer(0);
        let mut fenetres_bios = 0_u64;
        let _ = frais.execution_imbriquee(64, REPRISE_BIOS_HALT, &mut fenetres_bios);
        assert_eq!(
            frais.profondeur_imbriquee, 0,
            "compteur transitoire retombé à zéro à la fermeture"
        );
    }

    // ========================================================================
    // Helpers `biosStall` (S2-18 lot B) — ancrages mGBA `src/gba/bios.c`
    // ========================================================================

    /// B1 : `stall = 4 + 13×loops + 7`, `loops = max(1, clz(denom)−clz(num))`
    /// — les deux ancrages du cadrage et leur Δ (« BIOS Division » 398 −
    /// « BIOS Division 2 » 138 = 260).
    #[test]
    fn stall_div_reproduit_les_ancrages_mgba() {
        assert_eq!(
            stall_div(0x1234_5678, 0xFF),
            284,
            "clz(0xFF) − clz(0x12345678) = 24 − 3 = 21 boucles"
        );
        assert_eq!(
            stall_div(0xFF, 0x1234_5678),
            24,
            "clz négatif → borné à 1 boucle (mGBA `if (loops < 1)`)"
        );
        assert_eq!(
            stall_div(0x1234_5678, 0xFF) - stall_div(0xFF, 0x1234_5678),
            260,
            "Δ = 13 × Δloops = 13 × 20 (contrat B1)"
        );
        // Garde diviseur nul : `clz(0) = 32`, au moins une boucle — les
        // *valeurs* (S2-14) ne dépendent pas de cette fonction.
        assert_eq!(stall_div(0, 0), 24, "diviseur nul : 1 boucle");
        assert_eq!(stall_div(0x1234_5678, 0), 4 + 13 * 29 + 7, "clz(0) = 32");
    }

    /// B2 : `_Sqrt` — portage fidèle du Newton entier de mGBA.
    #[test]
    fn stall_sqrt_reproduit_les_ancrages_mgba() {
        assert_eq!(stall_sqrt(0), 53, "retour immédiat mGBA `*cycles = 53`");
        assert_eq!(stall_sqrt(0xFF), 168, "ancrage « BIOS Sqrt 2 »");
        assert_eq!(
            stall_sqrt(0x1234_5678),
            1084,
            "ancrage « BIOS Sqrt 3 » (Δ 1084 − 53 = 1031, contrat B2)"
        );
        assert_eq!(stall_sqrt(0x1234_5678) - stall_sqrt(0), 1031, "B2");
    }

    /// B2 : `_ArcTan(0xFF) = 53` partage le stall de `_Sqrt(0)` — l'égalité
    /// est un ancrage du cadrage (« BIOS ArcTan » = « BIOS Sqrt » = 150),
    /// pas un accident.
    #[test]
    fn stall_arctan_partage_le_stall_de_sqrt_nul() {
        assert_eq!(stall_arctan(0xFF), 53, "37 + 8 × _mulWait = 37 + 16");
        assert_eq!(stall_arctan(0xFF), stall_sqrt(0), "53 = 53");
    }

    /// `_mulWait` : longueur du mot signé (1 / 2 / 3 / 4).
    #[test]
    fn mul_wait_suit_la_longueur_du_mot_signe() {
        assert_eq!(mul_wait(0), 1, "0 sur 32 bits");
        assert_eq!(mul_wait(-1), 1, "−1 sur 32 bits");
        assert_eq!(mul_wait(0x0000_FE01), 2, "zéro sur les poids forts 16");
        assert_eq!(mul_wait(-507), 2, "idem, signé (0xFFFFFE05)");
        assert_eq!(mul_wait(0x00FF_0000), 3, "zéro sur le poids fort 8");
        assert_eq!(mul_wait(0x1234_5678), 4, "aucune coïncidence");
    }

    /// `_ArcTan2` : **11** cycles sur les axes (le rapport n'est pas
    /// calculé), sinon report du stall du rapport.
    #[test]
    fn arctan2_bios_facture_11_sur_les_axes() {
        for (x, y) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            assert_eq!(
                arctan2_bios(x, y).2,
                11,
                "axe (x = {x}, y = {y}) : stall 11 (mGBA `_ArcTan2`)"
            );
        }
        // Hors axe : le stall est celui du `_ArcTan` du rapport.
        let (_, _, stall) = arctan2_bios(0x4000, 0x1000);
        assert_eq!(
            stall,
            stall_arctan(arctan_ratio(0x1000 << 14, 0x4000)),
            "le stall hors axe est bien celui du rapport y/x"
        );
    }

    /// S2-23 : une soustraction `left - right - borrow` est l'addition
    /// `left + NOT(right) + (1 - borrow)` — V est donc celui de cette
    /// addition, quel que soit le signe effectif de l'opérande. Le jeu de
    /// valeurs couvre les deux frontières signées (0x7FFFFFFF / 0x80000000)
    /// et les extrémités, avec et sans emprunt entrant.
    #[test]
    fn soustraction_egal_addition_complement_a_deux() {
        let valeurs = [
            0,
            1,
            0x7FFF_FFFE,
            0x7FFF_FFFF,
            0x8000_0000,
            0x8000_0001,
            0xFFFF_FFFE,
            0xFFFF_FFFF,
        ];
        for &left in &valeurs {
            for &right in &valeurs {
                for borrow in [false, true] {
                    let soustrait = sub_with_borrow(left, right, borrow);
                    let additionne = add_with_carry(left, !right, !borrow);
                    assert_eq!(soustrait.0, additionne.0);
                    assert_eq!(soustrait.1, additionne.1);
                    assert_eq!(soustrait.2, additionne.2);
                }
            }
        }
    }

    /// S2-23 : l'emprunt fait franchir la frontière signée de `right` —
    /// c'est précisément le cas où un V calculé sur `right + borrow` était
    /// faux (carry.c, lignes 32/40/47/55 en SBCS et 38/40/42/44 en RSCS).
    #[test]
    fn soustraction_overflow_a_la_frontiere_signe_avec_emprunt() {
        // 0 - 0x7FFFFFFF - 1 = 0x80000000 : 0 - (+max) déborde, V = 0.
        assert_eq!(
            sub_with_borrow(0, 0x7FFF_FFFF, true),
            (0x8000_0000, Some(false), Some(false))
        );
        // 0x7FFFFFFF - 0x7FFFFFFF - 1 = -1 : V = 0.
        assert_eq!(
            sub_with_borrow(0x7FFF_FFFF, 0x7FFF_FFFF, true),
            (0xFFFF_FFFF, Some(false), Some(false))
        );
        // 0x80000000 - 0x7FFFFFFF - 1 = 0 : −2^31 - (+max) déborde, V = 1.
        assert_eq!(
            sub_with_borrow(0x8000_0000, 0x7FFF_FFFF, true),
            (0, Some(true), Some(true))
        );
        // -1 - 0x7FFFFFFF - 1 = 0x7FFFFFFF : V = 1.
        assert_eq!(
            sub_with_borrow(0xFFFF_FFFF, 0x7FFF_FFFF, true),
            (0x7FFF_FFFF, Some(true), Some(true))
        );
    }
}
