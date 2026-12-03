//! Contrats de **blocage du CPU pendant un transfert DMA** (ticket S2-19c).
//!
//! Périmètre `@qa-reviewer` — spec exécutable (étape 2 du pipeline, branche
//! `test/cpu-dma-block`) rédigée **avant** tout code d'émulation : les cinq
//! contrats sont `#[ignore = "WIP"]`, compilent contre le trait modifié par
//! la PR #76 (`gba-core/src/bus.rs`) et échouent sur la base actuelle parce
//! que `Bus::cpu_blocked()` répond `false` et `Bus::tick_until_cpu_ready()`
//! rend `0` (défauts neutres, `MemoryMap` ne surcharge pas encore ces méthodes).
//!
//! **RED vérifié** sur la base `adb43f5` : voir les valeurs `left`/`right`
//! relevées dans chaque contrat ci-dessous et le compte rendu d'étape 2. Aucune
//! assertion existante n'a été modifiée : ce fichier est nouveau, les autres
//! suites de `tests/` sont intactes.
//!
//! # Oracle (source de vérité : GBATEK, mesures : mGBA)
//!
//! - **GBATEK** « DMA » : pendant un transfert DMA le CPU est bloqué ; il ne
//!   décode aucune instruction tant que le transfert n'est pas achevé.
//! - mGBA `src/gba/gba.c` `GBAProcessEvents` L331-359 :
//!   `do { cycles = cpu->cycles; cpu->cycles = 0; nextEvent = mTimingTick(...); }
//!   while (gba->cpuBlocked && !earlyExit); ... if (gba->cpuBlocked)
//!   cpu->cycles = cpu->nextEvent;` — le `Scheduler` avance **seul** jusqu'à la
//!   fin du dernier service DMA ; le CPU reprend à cette échéance, sans
//!   décode supplémentaire.
//! - mGBA `src/gba/dma.c` : `GBADMAService` L270 pose `cpuBlocked = true` ;
//!   `GBADMAUpdate` L255 le remet à `false` quand plus aucun canal n'est actif.
//! - Coût DMA déjà livré en S2-19b (`tests/mem_dma_cycles.rs`, **non modifié**)
//!   : `GBADMAWriteCNT_HI` (`dma.c` L139) date le service à `t_enable + 3` ;
//!   `GBADMAService` (`dma.c` L259+) facture `2 + waitstates[src] +
//!   waitstates[dst]` pour le 1ᵉʳ mot, `2 + seq[src] + seq[dst]` pour les
//!   suivants ; `_dmaEvent` (`dma.c` L347-349) ajoute `+2` dès qu'une extrémité
//!   est sous `ROM0`.
//!
//! # Dérivation des quatre montages (WAITCNT = 0x0014, WS0 N=3 / S=1)
//!
//! Tables mGBA `src/gba/memory.c` : IWRAM `N32 = S32 = 0` ; ROM0 `N32 = 5`,
//! `S32 = 3`. La destination est toujours IWRAM (`0`). Avec `n` mots 32 bits :
//!
//! `fin = 3 + [2 + N_src] + (n−1) × [2 + S_src] + 2`
//!
//! | Source | n | Dérivation | `cycle_fin` |
//! | :--- | -: | :--- | -: |
//! | IWRAM→IWRAM | 1 | `3 + (2+0+0) + 0×2 + 2` | **7** |
//! | IWRAM→IWRAM | 16 | `3 + (2+0+0) + 15×(2+0+0) + 2` | **37** |
//! | ROM→IWRAM | 1 | `3 + (2+5+0) + 0×(2+3+0) + 2` | **12** |
//! | ROM→IWRAM | 16 | `3 + (2+5+0) + 15×(2+3+0) + 2` | **87** |
//!
//! Aucune valeur n'est inventée : chaque attente vient des tables GBATEK /
//! mGBA et de la formule S2-19b déjà verrouillée. Le code d'enable (`STRH`)
//! coûte **2** cycles en IWRAM (`1` interne + `1` d'écriture I/O, N=0), donc
//! à la fin de l'instruction d'enable `now = t_enable + 2 < t_enable + 3`
//! (premier service) : le blocage est bien encore visible au front suivant.
//!
//! `TM0CNT_L` (Timer0, préscaleur `/1`, activé avant le code et déjà tické
//! d'un cycle pour consommer le front d'enable du timer) donne une **seconde
//! horloge indépendante** : à `now`, il lit `now` (relevé : 0 → 0, 1 → 1,
//! 3 → 3, 8 → 8 sur la base actuelle). Cette garde prouve que l'horloge
//! observée à la reprise est bien l'horloge matérielle et non le seul
//! compteur `Cpu::cycles`.
//!
//! # Contrats
//!
//! | Id | Observable |
//! | :--- | :--- |
//! | **B1** | Front d'enable : `cpu_blocked() == true`, marqueur mémoire inchangé tant que le transfert n'est pas fini. |
//! | **B2** | Horloge de reprise exacte : 1 et 16 mots, IWRAM→IWRAM et ROM→IWRAM, `scheduler.now()` **et** `TM0CNT_L`. |
//! | **B3** | Comptabilité : `t1 − t0 == cycles retournés`, cycles déjà portés par le bus (pas de re-tick). |
//! | **B4** | Pas de double comptage avec `take_access_cycles` : chrono identique avec/sans accès CPU avec waitstates. |
//! | **B5** | Reprise fidèle : PC/registres conservés pendant le blocage, instruction suivante exécutée après. |
//!
//! Exécution : `cargo test --test cpu_dma_block -- --ignored --nocapture`.
//! Les `#[ignore = "WIP"]` sont retirés **uniquement** par la PR
//! d'implémentation `feat/cpu-dma-block` (aucune assertion à modifier).

use gba_core::{Bus, GBA_HEADER_SIZE};
use gba_cpu::Cpu;
use gba_mem::MemoryMap;

// Registres DMA1 (GBATEK `040000BCh`..`040000C6h`).
const DMA1_SAD: u32 = 0x0400_00BC;
const DMA1_DAD: u32 = 0x0400_00C0;
const DMA1_CNT_L: u32 = 0x0400_00C4;
const DMA1_CNT_H: u32 = 0x0400_00C6;

const WAITCNT: u32 = 0x0400_0204;
/// `TM0CNT_L` / `TM0CNT_H` (GBATEK `04000100h` / `04000102h`).
const TM0CNT_L: u32 = 0x0400_0100;
const TM0CNT_H: u32 = 0x0400_0102;

/// Code exécuté depuis l'IWRAM (`fetch = 0`, aucun prefetch Game Pak).
const CODE: u32 = 0x0300_0000;
/// Source de données IWRAM (hors code, hors piles du BIOS).
const SRC_IWRAM: u32 = 0x0300_1000;
/// Destination IWRAM (hors code, hors source).
const DST: u32 = 0x0300_2000;
/// Marqueur mémoire : `STR r5, [r4]` y dépose `0x42`.
const MARQUEUR_ADDR: u32 = 0x0300_3000;
/// Accès CPU de données avec waitstates (EWRAM, N32 = 5, +2).
const EWRAM: u32 = 0x0200_0000;
/// Source ROM (fenêtre `0x0800_0000`).
const SRC_ROM: u32 = 0x0800_0000;

/// `WAITCNT = 0x0014` : WS0 N = 3 (bits 2-3), S = 1 (bit 4), comme dans
/// `tests/mem_dma_cycles.rs`.
const WS0_NS: u16 = 0x0014;
/// `CNT_H` : enable (bit 15) + transfert 32 bits (bit 10), timing NOW (0).
const ENABLE_WORD32: u16 = 0x8000 | 0x0400;
/// `TM0CNT_H` : enable, préscaleur `/1`.
const TIMER_ENABLE: u16 = 0x0080;

/// `STRH r3, [r2]` — r2 = `DMA1_CNT_H`, r3 = `ENABLE | WORD32`.
/// Front 0→1 de l'enable matérialisé par une instruction CPU (pas une écriture
/// directe du harnais) : c'est le scénario de `GBAProcessEvents`.
const OP_ENABLE: u32 = 0xE1C2_30B0;
/// `STR r5, [r4]` — r4 = `MARQUEUR_ADDR`, r5 = `0x42`. Instruction qui ne doit
/// **pas** être décodée pendant le blocage (observable B1/B5).
const OP_MARQUEUR: u32 = 0xE584_5000;
/// `ADD r0, r0, #1` — instruction de reprise (B5).
const OP_REPRISE: u32 = 0xE280_0001;
/// `LDR r6, [r7]` — accès de données avec waitstates EWRAM (`N32 = 5`, `+2`)
/// utilisé par B4 pour faire varier `take_access_cycles`.
const OP_LDR_EWRAM: u32 = 0xE597_6000;
/// `MOV r0, r0` — remplissage du pipeline (fetch à `PC + 8` en ARM).
const OP_NOP: u32 = 0xE1A0_0000;

const MARQUEUR: u32 = 0x42;
/// Le timer est activé puis tické d'un cycle pendant le montage : l'horloge
/// matérielle vaut donc 1 à l'entrée de l'instruction d'enable.
const T_DEPART: u64 = 1;

/// Origine du transfert : interne (`N32 = S32 = 0`) ou GamePak WS0
/// (`N32 = 5`, `S32 = 3` sous `WAITCNT = 0x0014`).
#[derive(Clone, Copy)]
enum Source {
    Iwram,
    Rom,
}

impl Source {
    /// Attente du premier mot (`N`) puis des suivants (`S`), côté source ;
    /// la destination IWRAM contribue 0.
    fn attentes(self) -> (u64, u64) {
        match self {
            Self::Iwram => (0, 0),
            Self::Rom => (5, 3),
        }
    }

    /// Adresse `SAD` latched au front d'enable.
    fn adresse(self) -> u32 {
        match self {
            Self::Iwram => SRC_IWRAM,
            Self::Rom => SRC_ROM,
        }
    }
}

/// Échéance **finale** du dernier service DMA, relative au front d'enable :
/// `3` de setup + 1ᵉʳ mot + `(n−1)` mots suivants + `2` de pénalité
/// (`src` et `dst` sont toujours sous ROM0 ici).
fn cycle_fin(source: Source, mots: u16) -> u64 {
    let (n, s) = source.attentes();
    3 + (2 + n) + u64::from(mots.saturating_sub(1)) * (2 + s) + 2
}

/// Mot de sonde (distinct de zéro et du marqueur).
fn motif(index: u64) -> u32 {
    0x1100_0000_u32.wrapping_add(u32::try_from(index).unwrap_or(0))
}

/// Machine IWRAM → IWRAM ou ROM → IWRAM, Timer0 `/1` actif et code ARM en
/// IWRAM. Aucune écriture de données ne suit l'enable : le harnais ne fait
/// qu'appeler `Cpu::step_instruction()`.
fn machine(source: Source, mots: u16) -> Cpu<MemoryMap> {
    let mut map = MemoryMap::new();
    map.write16(WAITCNT, WS0_NS);

    for (index, opcode) in [OP_ENABLE, OP_MARQUEUR, OP_REPRISE, OP_NOP]
        .iter()
        .enumerate()
    {
        let offset = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
        map.write32(CODE.wrapping_add(offset), *opcode);
    }

    match source {
        Source::Iwram => {
            for index in 0..u64::from(mots) {
                let offset = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
                map.write32(SRC_IWRAM.wrapping_add(offset), motif(index));
            }
        }
        Source::Rom => {
            let octets = usize::from(mots) * 4;
            let mut image = vec![0_u8; GBA_HEADER_SIZE + octets];
            for index in 0..usize::from(mots) {
                let bytes = motif(u64::try_from(index).unwrap_or(0)).to_le_bytes();
                let debut = index * 4;
                if let Some(fenetre) = image.get_mut(debut..debut + 4) {
                    fenetre.copy_from_slice(&bytes);
                }
            }
            map.load_rom(&image);
        }
    }

    // Horloge indépendante : Timer0 `/1`, recharge 0. Le `tick(1)` consomme
    // le front d'enable du timer (S2-16 : premier chunk ignoré) et recale la
    // phase ; `TM0CNT_L` suit alors l'horloge au cycle près (`= now`).
    map.write16(TM0CNT_L, 0);
    map.write16(TM0CNT_H, TIMER_ENABLE);
    map.tick(1);

    map.write32(DMA1_SAD, source.adresse());
    map.write32(DMA1_DAD, DST);
    map.write16(DMA1_CNT_L, mots);

    let mut cpu = Cpu::new(map);
    let _ = cpu.registers_mut().set(2, DMA1_CNT_H);
    let _ = cpu.registers_mut().set(3, u32::from(ENABLE_WORD32));
    let _ = cpu.registers_mut().set(4, MARQUEUR_ADDR);
    let _ = cpu.registers_mut().set(5, MARQUEUR);
    let _ = cpu.registers_mut().set(15, CODE);
    cpu
}

/// Variante B4 : l'instruction suivant l'enable est un `LDR` EWRAM (7 cycles
/// de waitstates) au lieu du `STR` IWRAM. Tout le reste est identique,
/// notamment `t_enable = 1` et le DMA d'un mot IWRAM→IWRAM.
fn machine_avec_acces() -> Cpu<MemoryMap> {
    let mut cpu = machine(Source::Iwram, 1);
    cpu.bus_mut().write32(CODE.wrapping_add(4), OP_LDR_EWRAM);
    let _ = cpu.registers_mut().set(7, EWRAM);
    cpu
}

// ============================================================================
// B1 — front d'enable : blocage visible + aucune instruction décodée
// ============================================================================

/// **B1** : l'écriture `STRH` pose le front d'enable du DMA NOW (16 mots
/// IWRAM→IWRAM, fin à `1 + 37 = 38`). Les gardes de valeur (enable posité,
/// source intacte, premier mot copié, marqueur encore à zéro) passent **en
/// RED** : seul le blocage manque.
///
/// **RED vérifié sur `adb43f5`** : `left: (false, 66)` / `right: (true, 0)` —
/// `cpu_blocked()` vaut `false` (défaut du trait) et le `STR r5, [r4]` a été
/// décodé (marqueur `0x42`). En GREEN : `(true, 0)`.
#[test]
#[ignore = "WIP"]
fn b1_le_front_d_enable_bloque_le_cpu_et_le_marqueur_reste_intact() {
    let mut cpu = machine(Source::Iwram, 16);
    let t_enable = cpu.bus().scheduler().now();
    let fin = t_enable + cycle_fin(Source::Iwram, 16);

    // Valeurs qui doivent rester vraies AVANT l'assertion de blocage.
    assert_eq!(
        cpu.bus_mut().read16(DMA1_CNT_H) & 0x8000,
        0,
        "B1 : l'enable doit être à 0 avant l'instruction d'enable"
    );
    assert_eq!(
        cpu.bus_mut().read32(MARQUEUR_ADDR),
        0,
        "B1 : marqueur initial"
    );
    assert_eq!(cpu.bus_mut().read32(DST), 0, "B1 : destination initiale");

    let _ = cpu.step_instruction(); // `STRH` d'enable (2 cycles).

    // En RED comme en GREEN : front d'enable effectif, 1er mot servi à +3.
    assert_eq!(
        cpu.bus_mut().read16(DMA1_CNT_H) & 0x8000,
        0x8000,
        "B1 : le bit ENABLE de CNT_H est posé par le STRH"
    );
    assert_eq!(
        cpu.bus_mut().read32(SRC_IWRAM),
        motif(0),
        "B1 : la source IWRAM est intacte"
    );
    assert!(
        cpu.bus().scheduler().now() < fin,
        "B1 : le service final (t_enable+37) n'est pas encore dû"
    );
    let bloque = cpu.bus().cpu_blocked();

    let _ = cpu.step_instruction(); // doit être consommée par le blocage.

    // Le premier mot a été servi (à +3), mais les 15 autres ne le sont pas
    // encore à +4 : le transfert est bien en cours, pas terminé.
    assert_eq!(
        cpu.bus_mut().read32(DST),
        motif(0),
        "B1 : seul le premier mot est servi au moment observé"
    );

    let marqueur = cpu.bus_mut().read32(MARQUEUR_ADDR);
    assert_eq!(
        (bloque, marqueur),
        (true, 0),
        "B1 : cpu_blocked() doit être vrai au front d'enable et le CPU \
         ne doit pas décoder `STR r5,[r4]` pendant le DMA ({bloque}, {marqueur:#x})"
    );
}

// ============================================================================
// B2 — horloge exacte à la reprise (4 montages, formules mGBA)
// ============================================================================

/// **B2** : après l'étape bloquée, l'horloge vaut la fin du dernier service
/// DMA ; `TM0CNT_L` (horloge indépendante) le confirme. Aucune lecture du bus
/// n'est faite entre l'enable et cette étape : elle ajouterait des
/// waitstates au compteur de la fenêtre suivante et masquerait la RED.
///
/// **RED vérifié sur `adb43f5`** (4 montages, `(now, TM0CNT_L)`) :
/// `[(5, 5), (5, 5), (5, 5), (5, 5)]` au lieu de
/// `[(8, 8), (38, 38), (13, 13), (88, 88)]` — le CPU décode le marqueur
/// (2 cycles) au lieu d'attendre la fin du DMA.
#[test]
#[ignore = "WIP"]
fn b2_l_horloge_de_reprise_est_la_fin_du_dernier_service_dma() {
    let cas: [(Source, u16, u64); 4] = [
        (Source::Iwram, 1, 7),   // 3 + 2 + 2
        (Source::Iwram, 16, 37), // 3 + 2 + 15×2 + 2
        (Source::Rom, 1, 12),    // 3 + 7 + 2
        (Source::Rom, 16, 87),   // 3 + 7 + 15×5 + 2
    ];
    let mut observe: Vec<(u64, u64)> = Vec::with_capacity(cas.len());

    for (source, mots, cout) in cas {
        let mut cpu = machine(source, mots);
        let _ = cpu.step_instruction(); // `STRH` d'enable : now = 3.

        // Équivalence dérivée et non écrite en dur deux fois : `cycle_fin`
        // doit reproduire l'ancre de la table ci-dessus.
        assert_eq!(
            cycle_fin(source, mots),
            cout,
            "B2 : la dérivation mGBA doit donner l'ancre documentée"
        );
        let _ = cpu.step_instruction(); // étape bloquée.
        let maintenant = cpu.bus().scheduler().now();
        let timer = u64::from(cpu.bus_mut().read16(TM0CNT_L));
        observe.push((maintenant, timer));
    }

    let attendu: Vec<(u64, u64)> = cas
        .iter()
        .map(|(_, _, cout)| (T_DEPART + cout, T_DEPART + cout))
        .collect();
    assert_eq!(
        observe, attendu,
        "B2 : scheduler.now() = t_enable + fin DMA et TM0CNT_L = now"
    );
}

// ============================================================================
// B3 — comptabilité des cycles (une seule fois, pas de re-tick)
// ============================================================================

/// **B3** : l'étape bloquée ne décode pas (B1) et rapporte exactement les
/// cycles déjà avancés par le bus (`tick_until_cpu_ready`), sans les
/// repasser à `Bus::tick`. `t1 − t0 == cycles` et `Cpu::cycle()` suivi.
///
/// **RED vérifié sur `adb43f5`** : `left: 2 / right: 35` sur la durée
/// retournée. Le `t1` observé vaut 5 au lieu de 38 (`t0 = 3`, 16 mots IWRAM,
/// fin à 38 — même mesure que B2) : l'étape n'a consommé aucun blocage.
#[test]
#[ignore = "WIP"]
fn b3_les_cycles_de_blocage_sont_rapportes_une_seule_fois() {
    let mut cpu = machine(Source::Iwram, 16);
    let _ = cpu.step_instruction(); // enable : 2 cycles, now = 3.

    let t0 = cpu.bus().scheduler().now();
    let cycle0 = cpu.cycle();
    let duree_blocage = cycle_fin(Source::Iwram, 16) - 2; // 37 − 2 = 35

    // Gardes de valeur (vertes en RED) : point de départ cohérent.
    assert_eq!(t0, T_DEPART + 2, "B3 : l'enable s'achève à t_enable+2");
    assert_eq!(cycle0, 2, "B3 : Cpu::cycle() suit l'enable");

    let cycles = cpu.step_instruction(); // étape bloquée.
    let t1 = cpu.bus().scheduler().now();
    let cycle1 = cpu.cycle();

    // `t1 − t0 == cycles` interdit le double tick ; `cycles == durée`
    // interdit de rendre la main sans avoir consommé le blocage.
    assert_eq!(
        t1.saturating_sub(t0),
        cycles,
        "B3 : les cycles retournés ne doivent pas être re-tickés par le CPU"
    );
    assert_eq!(
        cycle1.saturating_sub(cycle0),
        cycles,
        "B3 : le compteur CPU doit suivre exactement les cycles retournés"
    );
    assert_eq!(
        cycles, duree_blocage,
        "B3 : les cycles du blocage sont déjà dans la valeur retournée ({cycles} au lieu de {duree_blocage})"
    );
    assert_eq!(
        t1,
        T_DEPART + cycle_fin(Source::Iwram, 16),
        "B3 : l'horloge s'arrête à la fin du dernier service DMA"
    );
}

// ============================================================================
// B4 — pas de double comptage avec take_access_cycles / waitstates
// ============================================================================

/// **B4** : l'instruction qui suit l'enable est soit un `STR` IWRAM (sans
/// waitstate), soit un `LDR` EWRAM (`N32 = 5`, `+2`, soit 7 cycles dans
/// `take_access_cycles`). Les deux runs ont le **même** `t_enable` relatif :
/// la durée `t1 − t0` de l'étape bloquée doit être identique et égale à
/// `fin − 2` (1 mot IWRAM→IWRAM : `7 − 2 = 5`). Une implémentation qui
/// re-tickerait les waitstates ou qui les laisserait fuir dans l'attente
/// du bus casse l'égalité.
///
/// **RED vérifié sur `adb43f5`** : durée mesurée **2** sans accès et **8**
/// avec accès — `left: 8 / right: 2` sur l'égalité des durées : le `LDR`
/// EWRAM s'exécute pendant le « blocage » et paie ses 7 waitstates.
#[test]
#[ignore = "WIP"]
fn b4_pas_de_double_comptage_avec_les_waitstates_cpu() {
    /// Mesure `(t1 − t0, cycles retournés, marqueur)` de l'étape qui doit
    /// être bloquée.
    fn mesure(avec_acces_ewram: bool) -> (u64, u64, u32) {
        let mut cpu = if avec_acces_ewram {
            machine_avec_acces()
        } else {
            machine(Source::Iwram, 1)
        };
        let _ = cpu.step_instruction(); // enable, now = 3.
        let t0 = cpu.bus().scheduler().now();
        let cycles = cpu.step_instruction(); // doit être bloquée.
        let t1 = cpu.bus().scheduler().now();
        (
            t1.saturating_sub(t0),
            cycles,
            cpu.bus_mut().read32(MARQUEUR_ADDR),
        )
    }

    let sans = mesure(false);
    let avec = mesure(true);

    // Prérequis de valeur : les deux scénarios démarrent du même cycle et
    // le compteur CPU suit le scheduler dans chaque run.
    assert_eq!(sans.1, sans.0, "B4 : garde de comptabilité, run sans accès");
    assert_eq!(avec.1, avec.0, "B4 : garde de comptabilité, run avec accès");
    assert_eq!(
        avec.0, sans.0,
        "B4 : le chrono de la reprise est identique avec/sans accès CPU"
    );
    assert_eq!(
        sans.0,
        cycle_fin(Source::Iwram, 1) - 2,
        "B4 : la durée bloquée vaut fin − fin_de_l_enable"
    );
}

// ============================================================================
// B5 — reprise fidèle (PC, registres, instruction suivante)
// ============================================================================

/// **B5** : pendant le blocage (16 mots ROM→IWRAM, fin à 88), PC et les
/// registres sont conservés ; l'instruction `STR r5,[r4]` s'exécute à la
/// reprise, puis le PC avance d'un pas de 4 octets, avec `t3 − t2 == cycles`.
///
/// **RED vérifié sur `adb43f5`** : `(PC+4, PC+8)` au lieu de `(PC, PC+4)` —
/// le marqueur est écrit **pendant** le blocage (première étape) et le PC a
/// déjà avancé de deux instructions à la fin des deux étapes.
#[test]
#[ignore = "WIP"]
fn b5_la_reprise_execute_l_instruction_suivante_sans_perte_de_cycles() {
    let mut cpu = machine(Source::Rom, 16);
    let _ = cpu.step_instruction(); // enable.

    let pc = cpu.registers().get(15).unwrap_or(0);
    let r0 = cpu.registers().get(0).unwrap_or(0);
    let r5 = cpu.registers().get(5).unwrap_or(0);
    assert_eq!(pc, CODE.wrapping_add(4), "B5 : PC après l'enable");
    assert_eq!(
        cpu.bus_mut().read32(MARQUEUR_ADDR),
        0,
        "B5 : marqueur initial"
    );
    let t1 = cpu.bus().scheduler().now();

    let _ = cpu.step_instruction(); // étape bloquée.

    let pc_apres_bloc = cpu.registers().get(15).unwrap_or(0);
    assert_eq!(
        (pc_apres_bloc, cpu.registers().get(0).unwrap_or(0), r5),
        (pc, r0, MARQUEUR),
        "B5 : PC et registres sont conservés pendant le DMA"
    );

    let t2 = cpu.bus().scheduler().now();
    let cycles = cpu.step_instruction(); // `STR r5,[r4]` à la reprise.
    let t3 = cpu.bus().scheduler().now();

    let marqueur = cpu.bus_mut().read32(MARQUEUR_ADDR);
    let pc_reprise = cpu.registers().get(15).unwrap_or(0);
    assert_eq!(
        marqueur, MARQUEUR,
        "B5 : le marqueur est écrit par l'instruction suivant le blocage"
    );
    assert_eq!(
        (pc_apres_bloc, pc_reprise),
        (pc, pc.wrapping_add(4)),
        "B5 : une seule instruction est décodée après la levée du blocage"
    );
    assert_eq!(
        t3.saturating_sub(t2),
        cycles,
        "B5 : aucun cycle perdu dans l'instruction de reprise"
    );
    assert_eq!(t1, T_DEPART + 2, "B5 : point de départ de l'étape bloquée");
}
