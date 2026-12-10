//! Contrats de **blocage du CPU pendant un transfert DMA** (ticket S2-19c).
//!
//! Périmètre `@qa-reviewer` — spec exécutable (étape 2 du pipeline) rédigée
//! **avant** tout code d'émulation, fusionnée sur `main` par la PR #78 avec
//! cinq `#[ignore = "WIP"]`. **Révision QA (option A, PR dédiée)** : les cinq
//! contrats sont réalignés sur le modèle mGBA-faithful livré par `@dev-core`
//! au commit `08e8405` (`feat/cpu-dma-block`). Le développeur n'a aucun droit
//! sur `tests/` : c'est cette PR QA qui porte les changements d'assertions.
//! Les cinq attributs `WIP` étaient **en place** à la rédaction : ils ont été
//! retirés par la PR d'implémentation. Les contrats sont armés et verts depuis
//! la livraison. Aucun fichier de `crates/` n'est modifié.
//!
//! # Oracle (source de vérité : GBATEK, mesures : mGBA)
//!
//! - **GBATEK** « DMA » : pendant un transfert DMA le CPU est bloqué ; il ne
//!   décode aucune instruction tant que le transfert n'est pas achevé.
//! - mGBA `src/gba/dma.c` `GBADMAWriteCNT_HI` L139 : l'écriture de `CNT_H`
//!   **ne bloque pas** le CPU ; elle date seulement le premier service à
//!   `when = now + 3`. Le blocage au front d'enable (modèle initial) faisait
//!   régresser le verdict 14 suites de **5910 → 5866/7002** (Timing 1542 →
//!   1498) ; le modèle révisé le restaure à **5910/7002**, Timing **1542**,
//!   PC final `0x0800298A` identique et journal SRAM octet pour octet égal.
//! - mGBA `src/gba/gba.c` `GBAProcessEvents` L331-359 : `cpuBlocked` est lu
//!   **après** l'instruction en cours. Le CPU continue donc d'exécuter
//!   l'instruction qui suit l'enable pendant les 3 cycles de setup : à la fin
//!   de l'enable (`now = 3`) `cpu_blocked()` est encore `false`.
//! - mGBA `src/gba/dma.c` `GBADMAService` L270 pose `cpuBlocked = true` au
//!   **premier mot réellement servi** (`now = 4` ici) ; `GBADMAUpdate` L255 le
//!   lève quand plus aucun canal n'est actif (finalisation datée, pénalité
//!   `+2` de `_dmaEvent` incluse).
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
//! | Source | n | Dérivation | `cycle_fin` | Horloge absolue (`t_enable = 1`) |
//! | :--- | -: | :--- | -: | -: |
//! | IWRAM→IWRAM | 1 | `3 + (2+0+0) + 0×2 + 2` | **7** | **8** |
//! | IWRAM→IWRAM | 16 | `3 + (2+0+0) + 15×(2+0+0) + 2` | **37** | **38** |
//! | ROM→IWRAM | 1 | `3 + (2+5+0) + 0×(2+3+0) + 2` | **12** | **13** |
//! | ROM→IWRAM | 16 | `3 + (2+5+0) + 15×(2+3+0) + 2` | **87** | **88** |
//!
//! Aucune valeur n'est inventée : chaque attente vient des tables GBATEK /
//! mGBA et de la formule S2-19b déjà verrouillée. Le code d'enable (`STRH`)
//! coûte **2** cycles en IWRAM (`1` interne + `1` d'écriture I/O, N=0), donc
//! à la fin de l'instruction d'enable `now = t_enable + 2 = 3`, alors que le
//! premier service n'est dû qu'à `t_enable + 3 = 4`. L'instruction qui suit
//! l'enable s'exécute normalement dans cet écart : un `STR r5,[r4]` IWRAM
//! coûte **2** cycles (`3 → 5`), un `MOV r0,r0` **1** cycle (`3 → 4`). Dans
//! ce dernier montage, l'étape bloquée part du premier service (`now = 4`) et
//! dure `37 − 3 = 34` cycles — au lieu des `37 − 2 = 35` du modèle initial
//! qui bloquait dès la fin de l'enable. L'horloge absolue de reprise reste
//! `t_enable + fin` dans tous les cas : le CPU récupère l'instruction de
//! setup « gratuitement », sans décaler le service matériel.
//!
//! `TM0CNT_L` (Timer0, préscaleur `/1`, activé avant le code et déjà tické
//! d'un cycle pour consommer le front d'enable du timer) donne une **seconde
//! horloge indépendante** : à `now`, il lit `now` (relevé : 0 → 0, 1 → 1,
//! 3 → 3, 8 → 8 sur la base actuelle). Cette garde prouve que l'horloge
//! observée à la reprise est bien l'horloge matérielle et non le seul
//! compteur `Cpu::cycles`.
//!
//! # Contrats révisés
//!
//! | Id | Observable |
//! | :--- | :--- |
//! | **B1** | Fin de l'enable (`now = 3`) : `cpu_blocked() == false`, marqueur encore à 0 ; l'instruction suivante s'exécute normalement (`0x42` écrit) ; le blocage devient `true` au premier service (`now = 4`) puis se lève à la finalisation (`38`). |
//! | **B2** | Horloge de reprise **inchangée** : `[(8,8),(38,38),(13,13),(88,88)]` pour 1/16 mots IWRAM→IWRAM et 1/16 mots ROM→IWRAM, `scheduler.now()` **et** `TM0CNT_L`. |
//! | **B3** | Comptabilité : l'étape bloquée (1ᵉʳ service à `now = 4`, fin à `38`) rapporte **34** cycles, `t1 − t0 == cycles` et `Cpu::cycle()` suivi. |
//! | **B4** | Ne plus comparer la **durée** de l'étape (elle dépend de l'instruction jouée dans l'écart : `STR` IWRAM 2 cycles, `LDR` EWRAM 8), mais **l'horloge finale `fin`** : identique avec et sans `LDR` EWRAM. |
//! | **B5** | Reprise : PC conservé pendant le blocage, PC + 4 après l'instruction de reprise, marqueur `0x42` écrit à la reprise ; registres conservés. |
//!
//! # Journal RED historique (non rejoué) de la révision
//!
//! Exécution de l'époque : `cargo test --test cpu_dma_block -- --ignored --nocapture`.
//! Le RED initial (PR #78, `adb43f5`) venait du défaut neutre du trait
//! (`cpu_blocked() == false`, `tick_until_cpu_ready() == 0`). Le **RED révisé**
//! sur la base `8875d2f` donne **5 échecs** : B1 `left: (false, 66)` /
//! `right: (true, 66)` ; B2 `left: [(6, 6), (6, 6), (6, 6), (6, 6)]` /
//! `right: [(8, 8), (38, 38), (13, 13), (88, 88)]` ; B3 `left: (false, 4)` /
//! `right: (true, 4)` ; B4 `left: (false, false)` / `right: (true, true)` ;
//! B5 `left: (false, 4)` / `right: (true, 4)`. Le **GREEN** est **5 passed /
//! 0 failed** avec le patch `crates/` de `08e8405` appliqué sur un worktree
//! jetable, sans modifier le worktree de développement.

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
/// `STR r5, [r4]` — r4 = `MARQUEUR_ADDR`, r5 = `0x42`. Instruction de setup
/// (B1) ou de reprise (B5) : elle s'exécute normalement hors blocage.
const OP_MARQUEUR: u32 = 0xE584_5000;
/// `ADD r0, r0, #1` — instruction de reprise dans le montage d'origine.
const OP_REPRISE: u32 = 0xE280_0001;
/// `LDR r6, [r7]` — accès de données avec waitstates EWRAM (`N32 = 5`, `+2`)
/// utilisé par B4 pour faire varier `take_access_cycles`.
const OP_LDR_EWRAM: u32 = 0xE597_6000;
/// `MOV r0, r0` — remplissage du pipeline (fetch à `PC + 8` en ARM), **1 cycle**
/// en IWRAM : montage B3/B5 où l'écart d'enable coïncide avec le 1ᵉʳ service.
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
/// (`_dmaEvent`, extrémité sous `ROM0`).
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

/// Variante B3/B5 : l'instruction qui suit l'enable est un `MOV r0,r0`
/// (1 cycle en IWRAM au lieu des 2 du `STR`). Le premier service à
/// `t_enable + 3 = 4` coïncide avec la fin de cette étape : l'étape bloquée
/// suivante part de `now = 4` et le marqueur est exécuté à la reprise.
fn machine_avec_gap_nop(source: Source, mots: u16) -> Cpu<MemoryMap> {
    let mut cpu = machine(source, mots);
    cpu.bus_mut().write32(CODE.wrapping_add(4), OP_NOP);
    cpu.bus_mut().write32(CODE.wrapping_add(8), OP_MARQUEUR);
    cpu
}

/// Variante B4 : l'instruction suivant l'enable est un `LDR` EWRAM (8 cycles
/// au total : 1 interne + 7 de waitstates) au lieu du `STR` IWRAM (2 cycles).
/// Le transfert est ROM→IWRAM d'**un** mot (`fin = 13`) : l'écart vaut donc
/// assez pour que les deux instructions tombent **avant** la finalisation,
/// qui reste à la même horloge matérielle dans les deux runs.
fn machine_avec_acces() -> Cpu<MemoryMap> {
    let mut cpu = machine(Source::Rom, 1);
    cpu.bus_mut().write32(CODE.wrapping_add(4), OP_LDR_EWRAM);
    let _ = cpu.registers_mut().set(7, EWRAM);
    cpu
}

// ============================================================================
// B1 — front d'enable : pas de blocage, instruction de setup exécutée
// ============================================================================

/// **B1** : l'écriture `STRH` pose le front d'enable du DMA NOW (16 mots
/// IWRAM→IWRAM, fin absolue `1 + 37 = 38`) mais **ne bloque pas** le CPU
/// (`GBADMAWriteCNT_HI`, `dma.c` L139 : `when = now + 3`). À `now = 3` le
/// marqueur est encore à zéro ; l'instruction suivante s'exécute normalement
/// (`0x42` écrit à `now = 5`) tandis que le 1ᵉʳ service, à `now = 4`, pose
/// `cpuBlocked`. La troisième étape est bloquée puis le drapeau est levé à la
/// finalisation (`GBADMAUpdate`, L255).
#[test]
fn b1_le_front_d_enable_ne_bloque_pas_le_cpu_et_le_marqueur_s_execute() {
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

    let _ = cpu.step_instruction(); // `STRH` d'enable (2 cycles : now = 3).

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
    assert_eq!(
        cpu.bus().scheduler().now(),
        t_enable + 2,
        "B1 : fin de l'enable à t_enable+2, avant le 1er service à +3"
    );
    assert_eq!(
        (cpu.bus().cpu_blocked(), cpu.bus_mut().read32(MARQUEUR_ADDR)),
        (false, 0),
        "B1 : CNT_H ne bloque pas le CPU (`when = now + 3`)"
    );

    let pc = cpu.registers().get(15).unwrap_or(0);
    let _ = cpu.step_instruction(); // instruction de setup : `STR r5,[r4]`.

    // Le premier mot a été servi (à +3 = 4), mais les 15 autres ne le sont
    // pas encore à +4 : le transfert est bien en cours, pas terminé.
    assert_eq!(
        cpu.bus_mut().read32(DST),
        motif(0),
        "B1 : seul le premier mot est servi au moment observé"
    );
    assert!(
        cpu.bus().scheduler().now() < fin,
        "B1 : service final non dû"
    );
    assert_eq!(
        cpu.registers().get(15).unwrap_or(0),
        pc.wrapping_add(4),
        "B1 : l'instruction de setup est décodée normalement"
    );
    let bloque = cpu.bus().cpu_blocked();
    let marqueur = cpu.bus_mut().read32(MARQUEUR_ADDR);
    assert_eq!(
        (bloque, marqueur),
        (true, MARQUEUR),
        "B1 : le 1er service (now = 4) pose cpu_blocked et le marqueur a été écrit \
         par l'instruction de setup ({bloque}, {marqueur:#x})"
    );

    let _ = cpu.step_instruction(); // étape bloquée.
    assert_eq!(
        cpu.bus().scheduler().now(),
        fin,
        "B1 : reprise à la finalisation datée"
    );
    assert!(
        !cpu.bus().cpu_blocked(),
        "B1 : plus aucun canal actif à la finalisation (`GBADMAUpdate`)"
    );
}

// ============================================================================
// B2 — horloge exacte à la reprise (4 montages, formules mGBA)
// ============================================================================

/// **B2** : après l'instruction de setup puis l'étape bloquée, l'horloge vaut
/// la fin du dernier service DMA ; `TM0CNT_L` (horloge indépendante) le
/// confirme. Les **attendus sont inchangés** par la révision : le CPU gagne
/// une instruction pendant les 3 cycles de setup, mais la reprise reste à
/// `t_enable + fin` (`gba.c` L331-359 lit `cpuBlocked` après l'instruction).
/// Aucune lecture du bus n'est faite entre l'enable et cette étape : elle
/// ajouterait des waitstates au compteur de la fenêtre suivante et masquerait
/// la RED.
#[test]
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
        let _ = cpu.step_instruction(); // instruction de setup (écart 3 → 5).
        let _ = cpu.step_instruction(); // étape bloquée (5 → fin).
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
// B3 — comptabilité des cycles depuis le premier service
// ============================================================================

/// **B3** : l'écart d'enable est ici un `MOV r0,r0` d'**1** cycle (`3 → 4`) :
/// le 1ᵉʳ service tombe exactement à la fin de cette étape et pose
/// `cpuBlocked`. L'étape bloquée suivante rapporte `37 − 3 = 34` cycles
/// (au lieu des `37 − 2 = 35` du modèle initial bloqué dès la fin de
/// l'enable) et n'est pas re-tickée par le bus : `t1 − t0 == cycles`, avec
/// `Cpu::cycle()` suivi.
#[test]
fn b3_les_cycles_de_blocage_sont_rapportes_une_seule_fois() {
    let mut cpu = machine_avec_gap_nop(Source::Iwram, 16);
    let _ = cpu.step_instruction(); // enable : 2 cycles, now = 3.

    let t0 = cpu.bus().scheduler().now();
    let cycle0 = cpu.cycle();

    // Gardes de valeur (vertes en RED) : point de départ cohérent.
    assert_eq!(t0, T_DEPART + 2, "B3 : l'enable s'achève à t_enable+2");
    assert_eq!(cycle0, 2, "B3 : Cpu::cycle() suit l'enable");

    let _ = cpu.step_instruction(); // écart `MOV r0,r0` : 1 cycle, now = 4.
    let t_service = cpu.bus().scheduler().now();
    assert_eq!(
        t_service,
        t0 + 1,
        "B3 : le 1er service est dû à t_enable+3 = 4"
    );
    assert_eq!(
        (cpu.bus().cpu_blocked(), t_service),
        (true, T_DEPART + 3),
        "B3 : le 1er service à now=4 pose cpuBlocked (`GBADMAService`)"
    );

    let t1_avant = cpu.bus().scheduler().now();
    let cycle1_avant = cpu.cycle();
    let duree_blocage = cycle_fin(Source::Iwram, 16) - 3; // 37 − 3 = 34

    let cycles = cpu.step_instruction(); // étape bloquée.
    let t1 = cpu.bus().scheduler().now();
    let cycle1 = cpu.cycle();

    // `t1 − t0 == cycles` interdit le double tick ; `cycles == durée`
    // interdit de rendre la main sans avoir consommé le blocage.
    assert_eq!(
        t1.saturating_sub(t1_avant),
        cycles,
        "B3 : les cycles retournés ne doivent pas être re-tickés par le CPU"
    );
    assert_eq!(
        cycle1.saturating_sub(cycle1_avant),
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
    assert!(
        !cpu.bus().cpu_blocked(),
        "B3 : le drapeau est levé à la finalisation"
    );
}

// ============================================================================
// B4 — horloge finale identique avec / sans waitstates CPU dans l'écart
// ============================================================================

/// **B4** : l'instruction qui suit l'enable est soit un `STR` IWRAM (2
/// cycles), soit un `LDR` EWRAM (`N32 = 5`, `+2`, soit 8 cycles) ; le
/// transfert est ROM→IWRAM d'un mot (`fin = 13`), donc dans les deux cas
/// l'écart se termine **avant** la finalisation et l'étape suivante est
/// bien bloquée. La **durée** de cette étape change (`13−5 = 8` vs
/// `13−11 = 2`) : on ne la compare plus. L'observable est l'**horloge finale
/// `fin`**, identique dans les deux runs et égale à la dérivation mGBA.
#[test]
fn b4_l_horloge_finale_est_identique_avec_et_sans_waitstates_cpu() {
    /// Mesure `(bloqué avant l'étape, cycles retournés, t_avant, t_final)`
    /// de l'étape qui doit être bloquée.
    fn mesure(avec_acces_ewram: bool) -> (bool, u64, u64, u64) {
        let mut cpu = if avec_acces_ewram {
            machine_avec_acces()
        } else {
            machine(Source::Rom, 1)
        };
        let _ = cpu.step_instruction(); // enable, now = 3.
        let _ = cpu.step_instruction(); // écart : STR IWRAM ou LDR EWRAM.
        let bloque = cpu.bus().cpu_blocked();
        let t_avant = cpu.bus().scheduler().now();
        let cycles = cpu.step_instruction(); // étape bloquée.
        let t_final = cpu.bus().scheduler().now();
        (bloque, cycles, t_avant, t_final)
    }

    let sans = mesure(false);
    let avec = mesure(true);

    // Prérequis de valeur : les deux scénarios sont réellement bloqués à
    // l'entrée de l'étape et le compteur CPU suit le scheduler dans chaque run.
    assert_eq!(
        (sans.0, avec.0),
        (true, true),
        "B4 : les deux runs sont bloqués à l'entrée de l'étape"
    );
    assert_eq!(
        sans.1,
        sans.3.saturating_sub(sans.2),
        "B4 : garde de comptabilité, run sans accès"
    );
    assert_eq!(
        avec.1,
        avec.3.saturating_sub(avec.2),
        "B4 : garde de comptabilité, run avec accès"
    );

    // C'est l'horloge finale qui est invariant, pas la durée de l'étape.
    assert_eq!(
        avec.3, sans.3,
        "B4 : l'horloge de reprise est identique avec/sans accès CPU"
    );
    assert_eq!(
        sans.3,
        T_DEPART + cycle_fin(Source::Rom, 1),
        "B4 : fin datée = 1 + (3 + 7 + 2) = 13"
    );
}

// ============================================================================
// B5 — reprise fidèle (PC, registres, instruction suivante)
// ============================================================================

/// **B5** : pendant le blocage (16 mots ROM→IWRAM, fin absolue `1 + 87 =
/// 88`), PC (tel qu'à la fin de l'écart d'un cycle) et les registres sont
/// conservés ; l'instruction `STR r5,[r4]`, repoussée après cet écart,
/// s'exécute à la reprise, écrit `0x42` et avance le PC d'un pas de 4 octets.
#[test]
fn b5_la_reprise_execute_l_instruction_suivante_sans_perte_de_cycles() {
    let mut cpu = machine_avec_gap_nop(Source::Rom, 16);
    let _ = cpu.step_instruction(); // enable.

    assert_eq!(
        cpu.bus_mut().read32(MARQUEUR_ADDR),
        0,
        "B5 : marqueur initial"
    );
    let t1 = cpu.bus().scheduler().now();

    let _ = cpu.step_instruction(); // écart `MOV r0,r0` (1 cycle) : now = 4.
    assert_eq!(
        (cpu.bus().cpu_blocked(), cpu.bus().scheduler().now()),
        (true, T_DEPART + 3),
        "B5 : le 1er service à now=4 pose cpuBlocked"
    );

    // Le PC de référence est celui de fin d'écart (CODE+8) : c'est
    // l'instruction située à CODE+8 qui doit être décodée à la reprise.
    let pc = cpu.registers().get(15).unwrap_or(0);
    let r0 = cpu.registers().get(0).unwrap_or(0);
    let r4 = cpu.registers().get(4).unwrap_or(0);
    let r5 = cpu.registers().get(5).unwrap_or(0);
    assert_eq!(pc, CODE.wrapping_add(8), "B5 : PC à la fin de l'écart");

    let _ = cpu.step_instruction(); // étape bloquée.

    let pc_apres_bloc = cpu.registers().get(15).unwrap_or(0);
    assert_eq!(
        (pc_apres_bloc, cpu.registers().get(0).unwrap_or(0), r4, r5),
        (pc, r0, MARQUEUR_ADDR, MARQUEUR),
        "B5 : PC et registres sont conservés pendant le DMA"
    );

    let t2 = cpu.bus().scheduler().now();
    assert_eq!(
        t2,
        T_DEPART + cycle_fin(Source::Rom, 16),
        "B5 : reprise à la finalisation datée (88)"
    );
    assert!(
        !cpu.bus().cpu_blocked(),
        "B5 : le drapeau est levé à la reprise"
    );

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
    assert_eq!(t1, T_DEPART + 2, "B5 : point de départ de l'écart d'enable");
}
