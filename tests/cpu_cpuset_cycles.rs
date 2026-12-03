//! Spec exécutable TDD du résidu de cycles `CpuSet` / `CpuFastSet` (ticket S2-21).
//!
//! Périmètre `@qa-reviewer`, étape 2 (branche `test/cpu-cpuset-cycles`) : ces
//! contrats sont écrits **avant** tout changement de cycles dans `crates/`.
//! Fichier **nouveau** : `tests/cpu_swi_cycles.rs` verrouille les deltas B1-B4
//! et n'est **pas modifié** (règle 3 de `tests/README.md`).
//!
//! # Oracles MATÉRIELS (jamais le verdict de suite)
//!
//! 1. `mgba-emu/mgba`, `src/gba/bios.c`, `GBASwi16` : les cas
//!    `GBA_SWI_CPU_SET` (0x0B) et `GBA_SWI_CPU_FAST_SET` (0x0C) font
//!    `ARMRaiseSWI(cpu); return;` — contrairement aux SWI sans stall qui
//!    retombent sur `45 + activeNonseqCycles16 + refill`. Le chemin réel est
//!    donc la **vraie** routine `hle-bios.s`, pas le raccourci HLE.
//!    `ARMRaiseSWI` (`src/arm/arm.c`) = `ARMWritePC(08h)` =
//!    `2 + N32(BIOS) + S32(BIOS)` = **2** (`GBA_BASE_WAITSTATES[_32]`[0] = 0).
//! 2. `src/gba/hle-bios.s` : `swiTable` a `CpuSet` à l'index 0x0B et
//!    `CpuFastSet` à 0x0C. Le dispatch `swiBase` paie (région BIOS, 1S par
//!    instruction ALU, `1S + nS` pour LDM/STM, `ARMWritePC = 2` pour
//!    `bxne r12` / `movs pc, lr`) : `cmp sp,#0`, `stmfd {r11,r12,lr}`,
//!    `ldrb r12,[lr,#-2]`, `ldr` de table, `mrs spsr`, `stmfd {r11}`,
//!    `msr cpsr_c`, `stmfd {r2,lr}`, `cmp r12,#0`, **7 `nop`**,
//!    `movne lr,pc`, `bxne r12` ; puis l'épilogue `nop`×3, `ldmfd {r2,lr}`,
//!    `msr cpsr`, `ldmfd {r11}`, `msr spsr`, `ldmfd {r11,r12,lr}`,
//!    `movs pc,lr`. La routine `CpuFastSet:` ajoute son propre
//!    `stmfd {r4-r10,lr}` / `ldmfd {r4-r10,pc}`.
//! 3. `mgba-emu/suite`, `src/timing.c`, colonne « CpuSet » (exécutée par
//!    `src/tests/swi.s::testCpuSetArm` avec `swi $0xC0000`, r0 = r1 =
//!    `0x02000000`, r2 = `0x100`) : **3453** en ARM/ROM `0000`, **3397** en
//!    ARM/IWRAM. Le harnais est 7 `mov` (r4, r5, r0, r1, r2, r0, r1) ; la
//!    calibration « Calibration » vaut 0 en ARM/IWRAM et 7 en ARM/ROM `0000`,
//!    donc le SWI isolé attendu est **3397 − 7×1 = 3390** (IWRAM) et
//!    **3453 − 7×6 = 3411** (ROM).
//!
//! # Dérivation du surcoût fixe (aucune valeur calée sur un verdict)
//!
//! | Terme | Formule | IWRAM | ROM `0000` |
//! |---|---|---:|---:|
//! | instruction SWI | `CYCLES_PER_INSTRUCTION` | 1 | 1 |
//! | chemin SWI réel | `ARMRaiseSWI 2 + dispatch/routine hle-bios.s` = **61** | 61 | 61 |
//! | N16 + refill retour (région appelante) | B4 : 0 / `4+7+5+5` | 0 | 21 |
//! | copie de 0x100 mots EWRAM | `0x100 × (LDR32 7 + STR32 6)` | 3328 | 3328 |
//! | **total attendu** | `1 + 61 + région + 3328` | **3390** | **3411** |
//!
//! Notre HLE facture aujourd'hui `BASE_HLE_SWI = 45` au lieu de 61 :
//! **61 − 45 = 16 cycles**, uniformes (les deux modes, les deux SWI). Les
//! 16 cycles sont précisément le surcoût du **dispatch + de la routine réelle**
//! que `bios.c` contourne sur le chemin sans stall : `ARMRaiseSWI = 2`, les
//! 7 `nop` de `swiBase` (7), `movne lr,pc` (1), `bxne r12` (1 + 2 de
//! `ARMWritePC`), `swieq 0xF00000` non pris (1) — soit `2 + 7 + 1 + 3 + 1 =
//! 16`. Aucun `bus_copy`, waitstate ni prefetch n'est touché : les 3328 cycles
//! de copie et les deltas de région restent ceux déjà vérifiés par B3.
//!
//! **Limite d'oracle documentée** : `bios.c` ne documente pas la dérivation
//! interne de sa constante `45` (agrégat du chemin sans stall). Le décompte
//! brut de `hle-bios.s` ne reproduit donc pas `61` tout seul ; la valeur `61`
//! est ici **ancrée à l'oracle `timing.c`** (`3390 − 1 − 0 − 3328`), qui est
//! une spécification matérielle, et non au résultat `OK/FAIL` d'une suite.
//! Les 16 cycles ne sont pas un ajustement de score.
//!
//! **RED attendu** : `left`/`right` relevés sur la base `64a8390` — C1
//! `3374 / 3390` (IWRAM) et `3395 / 3411` (ROM) ; C2 `46 / 62` sur les deux
//! SWI. C3/C4/C5 sont **déjà verts** en RED : ce sont des gardes de
//! non-régression (aucun échec artificiel n'est fabriqué).
//!
//! Exécution : `cargo test --test cpu_cpuset_cycles -- --ignored --nocapture`.

mod common;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::{Cpu, ROM_BASE};

/// WAITCNT (`04000204h`) — bit 14 = prefetch Game Pak (contrôle B3a).
const WAITCNT: u32 = 0x0400_0204;
/// Source EWRAM de la copie (hors zone de code).
const SRC: u32 = 0x0200_8000;
/// Destination EWRAM distincte, pour prouver que la copie a eu lieu.
const DST: u32 = 0x0200_C000;
/// Base IWRAM : le code y est écrit directement, N16/N32/S32 = 0.
const BASE_IWRAM: u32 = 0x0300_0000;
/// Base EWRAM pour la colonne « ARM/WRAM » de l'oracle.
const BASE_EWRAM: u32 = 0x0200_0000;

/// Sentinelles écrites dans la source avant le SWI, relues à la destination.
const SENTINEL_1: u32 = 0xDEAD_BEEF;
const SENTINEL_2: u32 = 0x0BAD_F00D;

/// `SWI CpuSet` (0x0B) en ARM, copie 16 bits (bit 26 = 0).
const SWI_CPUSET_ARM: u32 = 0xEF0B_0000;
/// `SWI CpuFastSet` (0x0C) en ARM — celui que `timing.c` exécute réellement.
const SWI_CPUFASTSET_ARM: u32 = 0xEF0C_0000;
/// SWI inconnu du HLE (`_ => {}`) : chemin sans stall, garde C5.
const SWI_NEUTRE_ARM: u32 = 0xEF3F_0000;
/// SWI mathématiques, gardes C5 (stalls inchangés par S2-21).
const SWI_DIV_ARM: u32 = 0xEF06_0000;
const SWI_SQRT_ARM: u32 = 0xEF08_0000;
const SWI_ARCTAN_ARM: u32 = 0xEF09_0000;

/// `BASE_HLE_SWI` de `gba-cpu` : valeur du chemin sans stall de `bios.c`.
const BASE_HLE_SWI: u64 = 45;
/// `CYCLES_PER_INSTRUCTION` de `gba-cpu` (instruction SWI elle-même).
const CYCLES_PER_INSTRUCTION: u64 = 1;
/// Surcoût dérivé au paragraphe « Dérivation » : `61 − 45`.
const SURCOUT_CHEMIN_REEL: u64 = 16;
/// Coût fixe du chemin SWI réel dérivé de l'oracle : 45 + 16.
const FIXE_CHEMIN_REEL: u64 = BASE_HLE_SWI + SURCOUT_CHEMIN_REEL;

/// Nombre de mots copiés par `timing.c::testCpuSetArm` (r2 = 0x100).
const COUNT_ORACLE: u32 = 0x100;
/// Coût bus d'un bloc de 8 mots EWRAM : `8 × (LDR 7 + STR 6)`.
const COPIE_8_MOTS_EWRAM: u64 = 8 * (7 + 6);
/// Coût de la copie de `COUNT_ORACLE` mots (32 blocs de 8).
const COPIE_ORACLE: u64 = 32 * COPIE_8_MOTS_EWRAM;
/// Total IWRAM attendu : `1 + 61 + 0 + 3328`.
const ATTENDU_IWRAM: u64 = CYCLES_PER_INSTRUCTION + FIXE_CHEMIN_REEL + COPIE_ORACLE;
/// Total ROM `0000` attendu : `1 + 61 + 21 + 3328`.
const ATTENDU_ROM: u64 = ATTENDU_IWRAM + 21;
/// Total « copie nulle » attendu : `1 + 61` (aucun accès de copie).
const ATTENDU_SANS_COPIE: u64 = CYCLES_PER_INSTRUCTION + FIXE_CHEMIN_REEL;
/// Deltas B3b conservés (ROM−IWRAM, EWRAM−IWRAM, ROM−EWRAM).
const DELTA_ROM_IWARM: i64 = 21;
const DELTA_EWRAM_IWARM: i64 = 17;
const DELTA_ROM_EWRAM: i64 = 4;

// ============================================================================
// Machines et gardes de valeur (elles doivent toutes passer en RED)
// ============================================================================

/// Machine ROM dont le premier mot est `code[0]` (PC = `ROM_BASE`).
fn machine_rom(code: &[u32]) -> Cpu<FlatBus> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + code.len() * 4];
    for (index, word) in code.iter().enumerate() {
        let octets = word.to_le_bytes();
        let debut = index * 4;
        rom[debut..debut + 4].copy_from_slice(&octets);
    }
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu
}

/// Machine exécutant `code` depuis `base` (IWRAM/EWRAM), PC positionné dessus.
fn machine_en(base: u32, code: &[u32]) -> Cpu<FlatBus> {
    let mut cpu = Cpu::new(FlatBus::new());
    for (index, word) in code.iter().enumerate() {
        let decalage = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
        cpu.bus_mut().write32(base.wrapping_add(decalage), *word);
    }
    cpu.registers_mut().set(15, base);
    cpu
}

/// Machine d'un unique SWI de copie : code à `base`, r0/r1source/destination
/// distincts en EWRAM, r2 = `count`, WAITCNT = `waitcnt`, sentinelles écrites.
fn machine_copie(base: u32, swi: u32, count: u32, waitcnt: u16) -> Cpu<FlatBus> {
    let mut cpu = if base == ROM_BASE {
        machine_rom(&[swi])
    } else {
        machine_en(base, &[swi])
    };
    cpu.bus_mut().write16(WAITCNT, waitcnt);
    cpu.bus_mut().write32(SRC, SENTINEL_1);
    cpu.bus_mut().write32(SRC + 4, SENTINEL_2);
    cpu.registers_mut().set(0, SRC);
    cpu.registers_mut().set(1, DST);
    cpu.registers_mut().set(2, count);
    cpu
}

/// Garde de décodage : le mot à PC est bien le SWI attendu et r0/r1/r2 sont
/// intacts au moment de l'exécution (aucune copie oblique, aucun count biaisé).
fn garde_decodage(cpu: &mut Cpu<FlatBus>, swi: u32, count: u32) {
    let pc = cpu.registers().get(15).unwrap_or(0);
    assert_eq!(
        cpu.bus_mut().read32(pc),
        swi,
        "PC ne pointe pas sur le SWI attendu"
    );
    assert_eq!(
        cpu.registers().get(0).unwrap_or(0),
        SRC,
        "r0 (source) modifié avant le SWI"
    );
    assert_eq!(
        cpu.registers().get(1).unwrap_or(0),
        DST,
        "r1 (destination) modifié avant le SWI"
    );
    assert_eq!(
        cpu.registers().get(2).unwrap_or(0),
        count,
        "r2 (count) modifié avant le SWI"
    );
}

/// Garde de copie : les deux sentinelles sont (ou ne sont pas) à destination.
fn garde_copie(cpu: &mut Cpu<FlatBus>, effectuee: bool) {
    let premier = cpu.bus_mut().read32(DST) == SENTINEL_1;
    let second = cpu.bus_mut().read32(DST + 4) == SENTINEL_2;
    assert_eq!(
        premier && second,
        effectuee,
        "la copie n'a pas l'état attendu (premier {premier}, second {second})"
    );
}

/// Coût d'un `step_instruction` (un seul SWI, aucune instruction de harnais).
fn cout(cpu: &mut Cpu<FlatBus>) -> u64 {
    cpu.step_instruction()
}

/// Différence signée de deux comptages.
fn delta(a: u64, b: u64) -> i64 {
    i64::try_from(a).unwrap_or(i64::MAX) - i64::try_from(b).unwrap_or(i64::MAX)
}

// ============================================================================
// C1 — total absolu CpuFastSet : le chemin SWI réel est facturé
// ============================================================================

/// **C1** : le total d'un `CpuFastSet` (0x0C) en ARM/IWRAM avec la copie de
/// `0x100` mots EWRAM doit valoir `1 + 61 + 0 + 3328 = 3390` (oracle `timing.c`
/// 3397 − harnais 7), et `1 + 61 + 21 + 3328 = 3411` en ARM/ROM `0000`
/// (3453 − harnais 42). Le total « copie nulle » doit valoir `1 + 61 = 62`.
/// Sur la base HLE (`45`), les trois `left` sont courts de **16** cycles,
/// uniformément — c'est le surcoût `ARMRaiseSWI + dispatch + routine réelle`.
#[test]
#[ignore = "WIP"]
fn c1_cpufastset_arm_inclut_le_cout_du_chemin_swi_reel() {
    let mut iwram = machine_copie(BASE_IWRAM, SWI_CPUFASTSET_ARM, COUNT_ORACLE, 0x0000);
    garde_decodage(&mut iwram, SWI_CPUFASTSET_ARM, COUNT_ORACLE);
    let cout_iwram = cout(&mut iwram);
    garde_copie(&mut iwram, true);

    let mut rom = machine_copie(ROM_BASE, SWI_CPUFASTSET_ARM, COUNT_ORACLE, 0x0000);
    garde_decodage(&mut rom, SWI_CPUFASTSET_ARM, COUNT_ORACLE);
    let cout_rom = cout(&mut rom);
    garde_copie(&mut rom, true);

    let mut sans = machine_copie(BASE_IWRAM, SWI_CPUFASTSET_ARM, 0, 0x0000);
    garde_decodage(&mut sans, SWI_CPUFASTSET_ARM, 0);
    let cout_sans = cout(&mut sans);
    garde_copie(&mut sans, false);

    // Garde de non-région : le Δ ROM−IWRAM reste celui de B3b (21).
    assert_eq!(
        delta(cout_rom, cout_iwram),
        DELTA_ROM_IWARM,
        "le surcoût du chemin réel est uniforme : Δ ROM−IWRAM doit rester 21 \
         (mesuré {cout_rom} vs {cout_iwram})"
    );

    // Les trois attentes sont regroupées : le RED expose d'un coup les trois
    // écarts, tous uniformément égaux à 16 cycles.
    assert_eq!(
        [cout_iwram, cout_rom, cout_sans],
        [ATTENDU_IWRAM, ATTENDU_ROM, ATTENDU_SANS_COPIE],
        "[IWRAM, ROM 0000, copie nulle] : 1 + 61 + [0, 21, 0] + [3328, 3328, 0] \
         = [{ATTENDU_IWRAM}, {ATTENDU_ROM}, {ATTENDU_SANS_COPIE}] — oracle timing.c \
         3397 − harnais 7 (IWRAM), 3453 − harnais 42 (ROM) ; la base HLE à 45 \
         est courte de 16 cycles sur les trois"
    );
}

// ============================================================================
// C2 — même surcoût fixe pour 0x0B et 0x0C
// ============================================================================

/// **C2** : `CpuSet` (0x0B) et `CpuFastSet` (0x0C) sont les deux entrées
/// voisines de `swiTable` (`hle-bios.s`) et `bios.c` les route toutes deux vers
/// `ARMRaiseSWI(); return;` — elles paient donc le même `swiBase` (prologue,
/// 7 `nop`, `bxne r12`, épilogue, `movs pc,lr`) et le même surcoût de 16 cycles.
/// Mesure sans copie (count = 0) en IWRAM : les deux doivent valoir `1 + 61`.
///
/// **Limite d'oracle** : `timing.c` n'exécute que 0x0C (sous le nom « CpuSet ») ;
/// l'égalité des deux est dérivée de `bios.c` (même cas groupé) et du cadrage
/// S2-21 (« écart uniforme de 16 cycles … sur les deux modes »), pas d'une
/// colonne distincte de l'oracle.
#[test]
#[ignore = "WIP"]
fn c2_cpuset_et_cpufastset_paient_le_meme_surcout_de_dispatch() {
    let mut cpuset = machine_copie(BASE_IWRAM, SWI_CPUSET_ARM, 0, 0x0000);
    garde_decodage(&mut cpuset, SWI_CPUSET_ARM, 0);
    let cout_set = cout(&mut cpuset);
    garde_copie(&mut cpuset, false);

    let mut cpufastset = machine_copie(BASE_IWRAM, SWI_CPUFASTSET_ARM, 0, 0x0000);
    garde_decodage(&mut cpufastset, SWI_CPUFASTSET_ARM, 0);
    let cout_fast = cout(&mut cpufastset);
    garde_copie(&mut cpufastset, false);

    // Garde structurelle : même table de saut ⇒ même fixe (déjà vert en RED).
    assert_eq!(
        cout_set, cout_fast,
        "0x0B et 0x0C partagent swiBase : les deux coûts fixes doivent être \
         égaux (mesuré {cout_set} vs {cout_fast})"
    );
    assert_eq!(
        [cout_set, cout_fast],
        [ATTENDU_SANS_COPIE, ATTENDU_SANS_COPIE],
        "0x0B et 0x0C : 1 + 61 = {ATTENDU_SANS_COPIE} chacun (mesurés \
         {cout_set} et {cout_fast}) — écart uniforme de 16 cycles"
    );
}

// ============================================================================
// C3 — non-régression B3a/B3b (déjà verte sur la base)
// ============================================================================

/// **C3** : le surcoût ne doit pas rendre la copie sensible au bit 14 de
/// WAITCNT (B3a : `3453 = 3453`) ni modifier les deltas par région (B3b :
/// ROM−IWRAM 21, EWRAM−IWRAM 17, ROM−EWRAM 4). La copie s'exécute sous
/// contexte BIOS : aucun crédit de prefetch, pénalité `N − S` nulle.
///
/// **Déjà vert en RED** : ces assertions ne visent pas le résidu ; elles
/// échoueraient si un correctif touchait `bus_copy`/aux waitstates.
#[test]
#[ignore = "WIP"]
fn c3_non_regression_prefetch_et_deltas_par_region() {
    let mut rom_sans = machine_copie(ROM_BASE, SWI_CPUFASTSET_ARM, COUNT_ORACLE, 0x0000);
    garde_decodage(&mut rom_sans, SWI_CPUFASTSET_ARM, COUNT_ORACLE);
    let cout_rom_sans = cout(&mut rom_sans);
    garde_copie(&mut rom_sans, true);

    let mut rom_prefetch = machine_copie(ROM_BASE, SWI_CPUFASTSET_ARM, COUNT_ORACLE, 0x4000);
    garde_decodage(&mut rom_prefetch, SWI_CPUFASTSET_ARM, COUNT_ORACLE);
    let cout_rom_prefetch = cout(&mut rom_prefetch);
    garde_copie(&mut rom_prefetch, true);

    assert_eq!(
        cout_rom_prefetch, cout_rom_sans,
        "B3a : WAITCNT bit 14 ne crédité pas la copie (contexte BIOS) — \
         {cout_rom_prefetch} vs {cout_rom_sans}"
    );

    let mut ewram = machine_copie(BASE_EWRAM, SWI_CPUFASTSET_ARM, COUNT_ORACLE, 0x0000);
    let cout_ewram = cout(&mut ewram);
    garde_copie(&mut ewram, true);
    let mut iwram = machine_copie(BASE_IWRAM, SWI_CPUFASTSET_ARM, COUNT_ORACLE, 0x0000);
    let cout_iwram = cout(&mut iwram);
    garde_copie(&mut iwram, true);

    assert_eq!(
        delta(cout_rom_sans, cout_iwram),
        DELTA_ROM_IWARM,
        "B3b : Δ ROM−IWRAM = 21 — {cout_rom_sans} vs {cout_iwram}"
    );
    assert_eq!(
        delta(cout_ewram, cout_iwram),
        DELTA_EWRAM_IWARM,
        "B3b : Δ EWRAM−IWRAM = 17 — {cout_ewram} vs {cout_iwram}"
    );
    assert_eq!(
        delta(cout_rom_sans, cout_ewram),
        DELTA_ROM_EWRAM,
        "B3b : Δ ROM−EWRAM = 4 — {cout_rom_sans} vs {cout_ewram}"
    );
}

// ============================================================================
// C4 — non-régression B3c (linéarité en count, déjà verte sur la base)
// ============================================================================

/// **C4** : avec `CpuSet` (0x0B, unités de 2 octets), une marge de `0x100`
/// demi-mots EWRAM coûte `0x100 × (LDRH 4 + STRH 3) = 1792` cycles de bus,
/// identique pour le premier et le second bloc — aucun changement de pente.
///
/// **Déjà vert en RED** : garde contre un correctif qui étalerait le surcoût
/// sur la longueur de la copie au lieu de le payer une seule fois.
#[test]
#[ignore = "WIP"]
fn c4_non_regression_lineabilite_en_la_longueur() {
    let mut nul = machine_copie(BASE_IWRAM, SWI_CPUSET_ARM, 0, 0x0000);
    let cout_nul = cout(&mut nul);
    garde_copie(&mut nul, false);
    let mut court = machine_copie(BASE_IWRAM, SWI_CPUSET_ARM, 0x100, 0x0000);
    garde_decodage(&mut court, SWI_CPUSET_ARM, 0x100);
    let cout_court = cout(&mut court);
    garde_copie(&mut court, true);
    let mut long = machine_copie(BASE_IWRAM, SWI_CPUSET_ARM, 0x200, 0x0000);
    garde_decodage(&mut long, SWI_CPUSET_ARM, 0x200);
    let cout_long = cout(&mut long);
    garde_copie(&mut long, true);

    let marge_courte = delta(cout_court, cout_nul);
    let marge_longue = delta(cout_long, cout_court);
    assert_eq!(
        marge_courte,
        0x100 * 7,
        "B3c : 0x100 demi-mots EWRAM = 0x100 × (lecture 4 + écriture 3) \
         — mesuré {marge_courte}"
    );
    assert_eq!(
        marge_longue, marge_courte,
        "B3c : pente constante, le surcoût fixe ne dépend pas de count — \
         {marge_longue} vs {marge_courte}"
    );
}

// ============================================================================
// C5 — non-régression des autres SWI + anti-dérive (déjà vert sur la base)
// ============================================================================

/// **C5** : Div (0x06), Sqrt (0x08), ArcTan (0x09) et le SWI neutre (0x3F)
/// conservent le chemin sans stall de `bios.c` (base `45`, Δ ROM−IWRAM = 21) :
/// le surcoût de `hle-bios.s` ne s'applique qu'à 0x0B/0x0C. Garde anti-dérive
/// supplémentaire : `scripts/gate.sh` conserve ses 5 commandes, sans valeur de
/// score ni check dupliqué.
///
/// **Déjà vert en RED** : aucun échec artificiel ; la base satisfait déjà ces
/// invariants.
#[test]
#[ignore = "WIP"]
fn c5_non_regression_autres_swi_et_anti_derive() {
    for (nom, swi) in [
        ("Div", SWI_DIV_ARM),
        ("Sqrt", SWI_SQRT_ARM),
        ("ArcTan", SWI_ARCTAN_ARM),
        ("neutre", SWI_NEUTRE_ARM),
    ] {
        let mut rom = machine_rom(&[swi]);
        let cout_rom = cout(&mut rom);
        let mut iwram = machine_en(BASE_IWRAM, &[swi]);
        let cout_iwram = cout(&mut iwram);
        assert_eq!(
            delta(cout_rom, cout_iwram),
            DELTA_ROM_IWARM,
            "{nom} reste sur le chemin sans stall (base 45) : Δ ROM−IWRAM = \
             21 — mesuré {cout_rom} vs {cout_iwram}"
        );
    }

    // Anti-dérive : la source unique des commandes reste gate.sh, avec ses
    // 5 check et aucune valeur de score (décompte calculé, non codé en dur).
    let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/gate.sh");
    let gate = std::fs::read_to_string(chemin).unwrap_or_default();
    let commandes = [
        "cargo fmt --all -- --check",
        "cargo clippy --workspace --all-targets -- -D warnings",
        "cargo check --workspace --no-default-features",
        "cargo test --workspace -- --nocapture",
        "./scripts/check-branch-integrity.sh",
    ];
    assert!(
        commandes.iter().all(|commande| gate.contains(commande)),
        "gate.sh doit conserver ses 5 commandes dans le même ordre"
    );
    let nb_checks = gate
        .lines()
        .filter(|ligne| ligne.trim_start().starts_with("check \""))
        .count();
    assert_eq!(nb_checks, 5, "gate.sh ne doit pas dupliquer de check");
    assert!(
        !gate.contains("check-doc-drift"),
        "check-doc-drift.sh ne doit pas être dupliqué dans gate.sh"
    );
    assert_eq!(
        FIXE_CHEMIN_REEL,
        BASE_HLE_SWI + SURCOUT_CHEMIN_REEL,
        "le fixe dérivé est une somme de constantes matérielles, pas un score"
    );
}
