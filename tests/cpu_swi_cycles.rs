//! Tests d'acceptation des **cycles des SWI** (ticket S2-18, lot B).
//!
//! Périmètre `@qa-reviewer`. Spec exécutable (étape 2 du pipeline, branche
//! `test/mem-swi-cycles`) : ces contrats ont été écrits **avant** le code —
//! `exec_swi` ne facture alors que `1 + refill vecteur 08h` (≈ 3 cycles de
//! corps + fetch), quel que soit l'appel système. Oracles :
//!
//! - **formules HLE BIOS de mGBA** (`src/gba/bios.c`) : `_Div` stall =
//!   `4 + 13×loops + 7` avec `loops = max(1, clz(denom) − clz(num))` ;
//!   `_Sqrt(0) = 53`, `_ArcTan(0xFF) = 53`, `_Sqrt(0x12345678) = 1084` ;
//!   SWI sans stall → `45 + activeNonseqCycles16` (« 8 bit load for SWI # »)
//!   + refill de retour (`N32 + S32` en ARM, `N16 + S16` en Thumb) ;
//! - **ancrages du cadrage** (suite `roms/mgba-suite/src/timing.c`, colonne
//!   ARM/ROM `0000`) : « BIOS Division » 398, « Division 2 » 138 (Δ 260 =
//!   13 × 20), « BIOS Sqrt » 150, « Sqrt 2 » 265, « Sqrt 3 » 1192,
//!   « BIOS ArcTan » 150, « CpuSet » 3453 / ARM/WRAM 3449 / ARM/IWRAM 3397.
//!
//! Fichier **nouveau** (et non extension de `cpu_swi.rs`) : ce dernier verrouille
//! la sémantique *valeurs* du HLE en **15 tests verts** — les contrats de
//! *cycles* étaient des specs `#[ignore = "WIP"]` isolées (aucun test vert
//! existant n'est touché, cf. `tests/README.md` §règles).
//!
//! **Statut (audit PR #47)** : **GREEN 7/7** — les 7 `#[ignore = "WIP"]`
//! ont été retirés par la PR d'implémentation `feat/mem-swi-cycles`
//! (`tests/README.md` §règles 3, retrait autorisé après livraison).
//!
//! # Contrats (7 tests, 4 familles)
//!
//! - **B1** `div_couts_sont_lineaires_en_13_fois_le_nombre_de_boucles` :
//!   deux séquences strictement identiques (seul le pool littéral change)
//!   → Δ exact `13 × Δloops` = **260** (stalls 284 / 24).
//! - **B2** `sqrt_et_arctan_partagent_leur_cout_mais_pas_de_constante` :
//!   `coût(Sqrt(0)) == coût(ArcTan(0xFF))` (stall 53 des deux côtés)
//!   **et** `Sqrt(0x12345678)` en Δ exact **1031** (1084 − 53) : trois
//!   valeurs ensemble éliminent toute constante plate.
//! - **B3** (3 tests) `cpuset_couts_*` : insensibilité au bit 14 de WAITCNT
//!   (colonnes `...`/`P..` de l'oracle : 3453 = 3453), variation par
//!   région (Δ ROM−IWRAM **21**, EWRAM−IWRAM **17**, ROM−EWRAM **4** —
//!   dérivés des attentes timing.c après retrait du harnais), linéarité en
//!   la longueur (marge d'un bloc de 0x100 demi-mots = 0x100 × 7, constante).
//! - **B4** (2 tests) `swi_sans_stall_*` : base HLE + refill de retour —
//!   delta ROM − IWRAM = **21** (ARM) / **12** (Thumb).
//!
//! Exécution : `cargo test --test cpu_swi_cycles` (**GREEN 7/7** à la
//! livraison, PR #47). Historique **RED 7/7** constaté sur la base
//! `d9e26a9` — messages `left`/`right` rapportés dans l'audit ; l'égalité
//! B2 point 1 était déjà verte par accident — un coût constant satisfait
//! l'égalité, c'est le Δ du point 2 qui tue la constante, d'où le couple
//! des deux assertions.

mod common;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::{Cpu, FLAG_T, ROM_BASE};

/// WAITCNT (GBATEK `04000204h`) — bit 14 = buffer de prefetch Game Pak.
const WAITCNT: u32 = 0x0400_0204;
/// Source/destination EWRAM des copies (hors zone de code : le code tient
/// sur un mot en `0x0200_0000`, la copie part à `+0x8000`).
const SRC_DST: u32 = 0x0200_8000;
/// Base IWRAM (code placé directement sur le bus, aucune ROM nécessaire).
const BASE_IWRAM: u32 = 0x0300_0000;
/// Base EWRAM pour le code de la région « WRAM » de l'oracle.
const BASE_EWRAM: u32 = 0x0200_0000;

/// `SWI 0x3F` en ARM (commentaire bits 23:16) : numéro **inconnu** du HLE
/// (`_ => {}` dans `exec_swi`) — le chemin neutre de mGBA `GBASwi16`
/// (case `default`, `useStall = false`) facture `45 + N16 + retour`.
const SWI_NEUTRE_ARM: u32 = 0xEF3F_0000;
/// `SWI 0x3F` en Thumb (commentaire sur 8 bits).
const SWI_NEUTRE_THUMB: u32 = 0x0000_DF3F;

/// `SWI CpuSet` (0x0B) en ARM — copie 16/32 bits **sans arrondi** de
/// longueur (bit 26 = 0 → unités de 2 octets).
const SWI_CPUSET_ARM: u32 = 0xEF0B_0000;
/// `SWI CpuFastSet` (0x0C) en ARM — c'est celui que la suite `timing.c`
/// exécute réellement (`swi $0xC0000` dans `swi.s`, malgré le nom
/// « CpuSet » du test) : longueur arrondie AU-DESSUS au multiple de 8 mots.
const SWI_CPUFASTSET_ARM: u32 = 0xEF0C_0000;

/// Δ ROM − IWRAM d'un SWI facturé `45 + N16 + refill retour + fetch` :
/// `(4 + 7 + 5) + fetch S32(ROM)=5 = 21` ; IWRAM : tout vaut 0 → 45.
/// Même nombre pour B3b (la copie ne dépend pas de la région d'exécution).
const DELTA_ROM_IWARM_ARM: i64 = 21;
/// Δ ROM − IWRAM en Thumb : `N16(ROM)=4 + (N16+S16)(ROM)=4+2=6 + fetch
/// S16(ROM)=2 = 12` ; IWRAM : 0.
const DELTA_ROM_IWARM_THUMB: i64 = 12;

// ============================================================================
// Machines
// ============================================================================

/// Machine ARM dont la ROM contient `code` (mots à l'offset 0 = `ROM_BASE`).
fn machine_rom(code: &[u32]) -> Cpu<FlatBus> {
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

/// Machine exécutant les mots `code` depuis `base` (EWRAM/IWRAM) : le PC y
/// est positionné directement, aucune ROM n'est nécessaire. `thumb` pose le
/// drapeau T (un `u32` par instruction contient le demi-mot dans sa partie
/// basse, lue telle quelle par `read16`).
fn machine_en(base: u32, code: &[u32], thumb: bool) -> Cpu<FlatBus> {
    let mut cpu = Cpu::new(FlatBus::new());
    for (index, word) in code.iter().enumerate() {
        let decalage = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
        cpu.bus_mut().write32(base.wrapping_add(decalage), *word);
    }
    cpu.registers_mut().set(15, base);
    if thumb {
        cpu.registers_mut().set_flag(FLAG_T, true);
    }
    cpu
}

/// Machine exécutant un **unique SWI de copie** (`swi`) depuis `base` (ROM,
/// EWRAM ou IWRAM) avec `count` dans `r2`, `r0 = r1 = src = dst` en EWRAM
/// (identique à la suite `timing.c`, hors zone de code) et WAITCNT posé à
/// `waitcnt`.
fn machine_copie(base: u32, swi: u32, count: u32, waitcnt: u16) -> Cpu<FlatBus> {
    let mut cpu = if base == ROM_BASE {
        machine_rom(&[swi])
    } else {
        machine_en(base, &[swi], false)
    };
    cpu.bus_mut().write16(WAITCNT, waitcnt);
    cpu.registers_mut().set(0, SRC_DST);
    cpu.registers_mut().set(1, SRC_DST);
    cpu.registers_mut().set(2, count);
    cpu
}

/// Coût en cycles de l'instruction en tête de ROM (`step_instruction`).
fn cout_premiere_instruction(cpu: &mut Cpu<FlatBus>) -> u64 {
    cpu.step_instruction()
}

// ============================================================================
// B1 — Div : linéarité en 13 × loops (mGBA `_Div` biosStall)
// ============================================================================

/// **B1** : `loops = max(1, clz(denom) − clz(num))` et stall =
/// `4 + 13×loops + 7` (mGBA `src/gba/bios.c`, `_Div`) — deux séquences
/// **octet-identiques** (mêmes `ldr`/`swi`, seul le pool littéral diffère)
/// ne varient que par les opérandes :
///
/// - `(num, denom) = (0x12345678, 0xFF)` → `clz(0xFF) − clz(0x12345678) =
///   24 − 3 = 21` boucles → stall **284** ;
/// - `(0xFF, 0x12345678)` → `3 − 24 < 1` → `1` boucle → stall **24** ;
/// - Δ mesuré attendu : `13 × (21 − 1)` = **260** cycles.
///
/// Ancrages du cadrage (suite `timing.c`, harnais identique des deux côtés —
/// un `ldr` + un `mov` dans les deux cas, le Δ isole le stall) :
/// « BIOS Division » **398** − « Division 2 » **138** = 260 ✓.
///
/// **RED constaté à la rédaction, avant la livraison** : `exec_swi` rendait
/// `1 + refill(08h)` quel que soit le diviseur → les deux séquences coûtaient
/// identique (Δ mesuré 0).
#[test]
fn div_couts_sont_lineaires_en_13_fois_le_nombre_de_boucles() {
    // ldr r0, [pc, #8] ; ldr r1, [pc, #8] ; swi 0x060000 ; boucle ; pool.
    const LDR_R0: u32 = 0xE59F_0008; // -> word 4 (num)
    const LDR_R1: u32 = 0xE59F_1008; // -> word 5 (denom)
    const SWI_DIV: u32 = 0xEF06_0000;
    const BOUCLE: u32 = 0xEAFF_FFFE; // b . (jamais atteint)

    let mut longue = machine_rom(&[
        LDR_R0,
        LDR_R1,
        SWI_DIV,
        BOUCLE,
        0x1234_5678, // r0 = dividende
        0x0000_00FF, // r1 = diviseur
    ]);
    let mut courte = machine_rom(&[
        LDR_R0,
        LDR_R1,
        SWI_DIV,
        BOUCLE,
        0x0000_00FF, // r0 = dividende
        0x1234_5678, // r1 = diviseur
    ]);

    // Mesure du PAS du SWI uniquement : les deux `ldr` paient leur accès
    // littéral (ROM : N32 + 2 + pénalité) sur leurs propres pas.
    longue.step_instruction();
    longue.step_instruction();
    let cout_longue = longue.step_instruction();
    courte.step_instruction();
    courte.step_instruction();
    let cout_courte = courte.step_instruction();

    let delta = i64::try_from(cout_longue).unwrap_or(i64::MAX)
        - i64::try_from(cout_courte).unwrap_or(i64::MAX);
    assert_eq!(
        delta, 260,
        "Δ Div(0x12345678 / 0xFF) − Div(0xFF / 0x12345678) doit valoir \
         13 × Δloops = 13 × (21 − 1) = 260 cycles (stalls mGBA 284 et 24) — \
         mesuré {cout_longue} vs {cout_courte} cycles"
    );
}

// ============================================================================
// B2 — Sqrt / ArcTan : stall partagé 53, mais pas de constante plate
// ============================================================================

/// **B2** : trois valeurs **ensemble** éliminent toute constante plate.
///
/// 1. `coût(Sqrt(0)) == coût(ArcTan(0xFF))` — stalls mGBA **identiques
///    (53 = 53)** : `_Sqrt` retourne `53` d'emblée ; `_ArcTan(0xFF)` =
///    `37 + mulWaits` du cas `i = 0xFF` = 53. L'oracle `timing.c` est
///    **identique colonne par colonne** (« BIOS Sqrt » = « BIOS ArcTan » =
///    150 sur les 20 colonnes) — l'égalité seule passerait déjà sur un coût
///    constant, d'où le couple avec le point 2 ;
/// 2. `Sqrt(0x12345678)` diffère **exactement** de `1084 − 53 = 1031`
///    cycles (Newton entier complet, mGBA `_Sqrt` ; ancrages timing.c :
///    « Sqrt 3 » 1192 − « Sqrt » 150 = 1042 = 1031 + 11, le `ldr r0, =…`
///    du harnais valant 17 cycles contre 6 pour `mov r0, #0`).
///
/// **RED constaté à la rédaction, avant la livraison** : coût constant →
/// Δ du point 2 mesuré à 0.
#[test]
fn sqrt_et_arctan_partagent_leur_cout_mais_pas_de_constante() {
    // Sqrt(0) : retour immédiat, stall = 53 (mGBA `_Sqrt`).
    let mut sqrt_nul = machine_rom(&[0xE3A0_0000, 0xEF08_0000]); // mov r0,#0 ; swi 0x080000
    sqrt_nul.step_instruction();
    let cout_sqrt_nul = sqrt_nul.step_instruction();

    // ArcTan(0xFF) : polynôme Q14, stall = 53 (mGBA `_ArcTan`).
    let mut arctan = machine_rom(&[0xE3A0_00FF, 0xEF09_0000]); // mov r0,#0xFF ; swi 0x090000
    arctan.step_instruction();
    let cout_arctan = arctan.step_instruction();

    // Sqrt(0x12345678) : Newton entier complet, stall = 1084.
    let mut sqrt_grand = machine_rom(&[0xE59F_0000, 0xEF08_0000, 0x1234_5678]);
    sqrt_grand.step_instruction();
    let cout_sqrt_grand = sqrt_grand.step_instruction();

    // 1. Stall partagé : les deux appels ont la même taille de séquence
    //    (un `mov` + le SWI mesuré) et le même stall (53).
    assert_eq!(
        cout_arctan, cout_sqrt_nul,
        "coût(ArcTan(0xFF)) doit valoir coût(Sqrt(0)) — stalls mGBA \
         identiques (53 = 53), oracle timing.c identique colonne par \
         colonne (150 = 150) — mesuré {cout_arctan} vs {cout_sqrt_nul}"
    );

    // 2. Troisième valeur : Δ exact = Δstall = 1084 − 53 = 1031.
    let delta = i64::try_from(cout_sqrt_grand).unwrap_or(i64::MAX)
        - i64::try_from(cout_sqrt_nul).unwrap_or(i64::MAX);
    assert_eq!(
        delta, 1031,
        "Sqrt(0x12345678) − Sqrt(0) doit valoir 1084 − 53 = 1031 cycles \
         (mGBA `_Sqrt`) — mesuré {cout_sqrt_grand} vs {cout_sqrt_nul} cycles"
    );
}

// ============================================================================
// B3 — CpuSet/CpuFastSet : région, prefetch, linéarité
// ============================================================================

/// **B3a — insensibilité au bit prefetch** : mêmes octets, seul WAITCNT
/// bit 14 bascule (colonnes « ARM/ROM … » et « ARM/ROM P.. » de l'oracle :
/// **3453 = 3453**, aucune différence). Le buffer de prefetch Game Pak ne
/// doit **pas** créditer la copie : `bus_copy` s'exécute sous **contexte
/// BIOS** (prérequis technique du ticket — aujourd'hui `prefetch_stall`
/// crédite le gros total d'accès, Δ mesuré **−19**).
#[test]
fn cpuset_couts_sont_independants_du_bit_prefetch() {
    let mut sans = machine_copie(ROM_BASE, SWI_CPUFASTSET_ARM, 0x100, 0x0000);
    let mut avec = machine_copie(ROM_BASE, SWI_CPUFASTSET_ARM, 0x100, 0x4000);

    let cout_sans = cout_premiere_instruction(&mut sans);
    let cout_avec = cout_premiere_instruction(&mut avec);

    assert_eq!(
        cout_avec, cout_sans,
        "colonnes ARM/ROM « ... » (WAITCNT 0000) et « P.. » (0x4000) : \
         l'oracle timing.c attend le MÊME coût (3453 = 3453) — le buffer de \
         prefetch ne crédite pas la copie CpuSet — mesuré prefetch ON \
         {cout_avec} vs OFF {cout_sans} cycles"
    );
}

/// **B3b — variation par région** : même SWI, code placé en ROM / EWRAM /
/// IWRAM (colonnes ARM/ROM 0000, ARM/WRAM, ARM/IWRAM de l'oracle).
///
/// Dérivation des attentes (ancrages du cadrage) : le harnais de la suite
/// (`swi.s`, 7 `mov` sans accès de données + calibration partagée) ne
/// dépend que du `S` de fetch — retrait :
///
/// | colonne | attendu suite | − harnais (7 × (1 + S)) | SWI isolé |
/// |---|---|---|---|
/// | ARM/ROM 0000 | 3453 | 7 × 6 = 42 | 3411 |
/// | ARM/WRAM    | 3449 | 7 × 6 = 42 | 3407 |
/// | ARM/IWRAM   | 3397 | 7 × 1 = 7  | 3390 |
///
/// → Δ ROM−IWRAM = **21**, EWRAM−IWRAM = **17**, ROM−EWRAM = **4**, soit
/// exactement `Δ[45 + N16 + N32 + S32 + fetch S]` des tables WAITCNT=0 de
/// `gba-mem` (`(4+7+5) + 5 = 21`, `(2+5+5) + 5 = 17`, `21 − 17 = 4`).
///
/// **RED constaté à la rédaction, avant la livraison** : Δ ROM−IWRAM mesuré 7
/// (corps constant + pénalité `N − S` de la région programme au lieu d'un
/// contexte BIOS).
#[test]
fn cpuset_couts_varient_par_region() {
    let mut rom = machine_copie(ROM_BASE, SWI_CPUFASTSET_ARM, 0x100, 0x0000);
    let mut ewram = machine_copie(BASE_EWRAM, SWI_CPUFASTSET_ARM, 0x100, 0x0000);
    let mut iwram = machine_copie(BASE_IWRAM, SWI_CPUFASTSET_ARM, 0x100, 0x0000);

    let cout_rom = cout_premiere_instruction(&mut rom);
    let cout_ewram = cout_premiere_instruction(&mut ewram);
    let cout_iwram = cout_premiere_instruction(&mut iwram);

    let delta_rom =
        i64::try_from(cout_rom).unwrap_or(i64::MAX) - i64::try_from(cout_iwram).unwrap_or(i64::MAX);
    assert_eq!(
        delta_rom, DELTA_ROM_IWARM_ARM,
        "Δ ROM − IWRAM du SWI CpuFastSet doit valoir 21 cycles \
         (45 + N16 + N32 + S32 + fetch, cf. tableau de dérivation) — \
         mesuré {cout_rom} vs {cout_iwram}"
    );

    let delta_ewram = i64::try_from(cout_ewram).unwrap_or(i64::MAX)
        - i64::try_from(cout_iwram).unwrap_or(i64::MAX);
    assert_eq!(
        delta_ewram, 17,
        "Δ EWRAM − IWRAM du SWI CpuFastSet doit valoir 17 cycles \
         (2 + 5 + 5 + fetch 5) — mesuré {cout_ewram} vs {cout_iwram}"
    );

    let delta_regions = delta_rom - delta_ewram;
    assert_eq!(
        delta_regions, 4,
        "Δ ROM − EWRAM du SWI CpuFastSet doit valoir 4 cycles \
         (N16 4−2 + N32 7−5, S32 identique) — mesuré {delta_rom} − \
         {delta_ewram}"
    );
}

/// **B3c — linéarité en la longueur** : `CpuSet` (0x0B, sans arrondi) avec
/// count = 0 / 0x100 / 0x200 **demi-mots** (src = dst EWRAM). La marge d'un
/// bloc de 0x100 demi-mots de plus vaut exactement leurs charges de bus
/// (lecture `N16 + 2 = 4` + écriture `N16 + 1 = 3` → 0x100 × **7**) et ne
/// dépend ni de la longueur déjà copiée ni de la région — « Δ indépendant
/// de 0x100 demi-mots » (cadrage). Le déficit de 73/71/59 du cadrage est
/// donc un **surcoût fixe**, pas un surcoût proportionnel.
///
/// **RED constaté à la rédaction, avant la livraison** : la pénalité `N − S`
/// de la région programme était ajoutée **une fois** dès qu'il y a accès →
/// la marge du premier bloc (1794) excédait celle du second (1792) de 2 cycles.
#[test]
fn cpuset_couts_sont_lineaires_en_la_longueur() {
    let mut nul = machine_copie(ROM_BASE, SWI_CPUSET_ARM, 0, 0x0000);
    let mut court = machine_copie(ROM_BASE, SWI_CPUSET_ARM, 0x100, 0x0000);
    let mut long = machine_copie(ROM_BASE, SWI_CPUSET_ARM, 0x200, 0x0000);

    let cout_nul = cout_premiere_instruction(&mut nul);
    let cout_court = cout_premiere_instruction(&mut court);
    let cout_long = cout_premiere_instruction(&mut long);

    let marge_courte =
        i64::try_from(cout_court).unwrap_or(i64::MAX) - i64::try_from(cout_nul).unwrap_or(i64::MAX);
    let marge_longue = i64::try_from(cout_long).unwrap_or(i64::MAX)
        - i64::try_from(cout_court).unwrap_or(i64::MAX);

    assert_eq!(
        marge_courte,
        0x100 * 7,
        "0x100 demi-mots EWRAM coûtent 0x100 × (lecture 4 + écriture 3) = \
         1792 cycles de bus, ni plus ni moins — mesuré {marge_courte} \
         (couts {cout_court} − {cout_nul})"
    );
    assert_eq!(
        marge_longue, marge_courte,
        "linéarité : la marge d'un bloc de 0x100 demi-mots est la même pour \
         le premier et le second bloc (Δ indépendant de 0x100 demi-mots) — \
         mesuré {marge_longue} vs {marge_courte}"
    );
}

// ============================================================================
// B4 — SWI sans stall : base HLE 45 + N16 + refill de retour
// ============================================================================

/// **B4 (ARM)** : un SWI neutre (`0x3F`, inconnu du HLE → `_ => {}`) doit
/// facturer la base mGBA du chemin sans stall — `45 + activeNonseqCycles16`
/// (« 8 bit load for SWI # », `ldrb r12, [lr, #-2]` du prologue BIOS) **+**
/// le refill de retour `N32 + S32` de la **région programme** — là où
/// `exec_swi` ne rend aujourd'hui que `1 + 2`.
///
/// Mesure : **delta ROM − IWRAM** (le 45 s'annule) :
/// `N16(ROM)=4 + N32(ROM)=7 + S32(ROM)=5 + fetch S32(ROM)=5 = 21` ;
/// IWRAM : tout vaut 0 → delta attendu **21** (aujourd'hui : delta = fetch
/// seul = **5**).
#[test]
fn swi_sans_stall_facture_la_base_hle_et_le_refill_de_retour() {
    let mut rom = machine_rom(&[SWI_NEUTRE_ARM]);
    let mut iwram = machine_en(BASE_IWRAM, &[SWI_NEUTRE_ARM], false);

    let cout_rom = cout_premiere_instruction(&mut rom);
    let cout_iwram = cout_premiere_instruction(&mut iwram);

    let delta =
        i64::try_from(cout_rom).unwrap_or(i64::MAX) - i64::try_from(cout_iwram).unwrap_or(i64::MAX);
    assert_eq!(
        delta, DELTA_ROM_IWARM_ARM,
        "delta ROM − IWRAM d'un SWI neutre ARM doit valoir 21 cycles = \
         N16(4) + N32 + S32(7 + 5) + fetch S32(5) de la région programme \
         (base 45 annulée) — mesuré {cout_rom} vs {cout_iwram}"
    );
}

/// **B4 (Thumb)** : même contrat, refill de retour Thumb `N16 + S16` —
/// delta ROM − IWRAM = `N16(4) + N16 + S16(4 + 2) + fetch S16(2) = 12`
/// (aujourd'hui : delta = fetch S16 seul = **2**).
#[test]
fn swi_sans_stall_thumb_facture_le_refill_de_retour_en_n16_s16() {
    let mut rom = machine_rom(&[SWI_NEUTRE_THUMB]);
    rom.registers_mut().set_flag(FLAG_T, true);
    let mut iwram = machine_en(BASE_IWRAM, &[SWI_NEUTRE_THUMB], true);

    let cout_rom = cout_premiere_instruction(&mut rom);
    let cout_iwram = cout_premiere_instruction(&mut iwram);

    let delta =
        i64::try_from(cout_rom).unwrap_or(i64::MAX) - i64::try_from(cout_iwram).unwrap_or(i64::MAX);
    assert_eq!(
        delta, DELTA_ROM_IWARM_THUMB,
        "delta ROM − IWRAM d'un SWI neutre Thumb doit valoir 12 cycles = \
         N16(4) + N16 + S16(4 + 2) + fetch S16(2) de la région programme \
         (base 45 annulée) — mesuré {cout_rom} vs {cout_iwram}"
    );
}
