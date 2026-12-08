//! Contrats TDD — timing des transferts SIO (S2-24, vague W8).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : l'oracle
//! `roms/mgba-suite/src/sio-timing.c` (table `sioTimingTests`, L25-34, 8
//! scénarios) et mGBA `GBASIOTransferCycles` (`sio.c` L351-366) :
//!
//! ```text
//! 8/32 × MASTER_CLOCK_HZ / ((InternalSc ? 2048 : 256) × 1024) cycles
//! ```
//!
//! où `InternalSc` est le **bit 1** de `SIOCNT` (`sio.h` :
//! `DECL_BIT(GBASIONormal, InternalSc, 1)`), le **bit 7** `Start` lance le
//! transfert (`GBASIOWriteSIOCNT`, `sio.c` L158-160) et le **bit 14** `Irq`
//! arme la requête `SIO` levée à l'achèvement (`sio.c` L394-405,
//! `GBARaiseIRQ(..., GBA_IRQ_SIO, cyclesLate)` → `IF` bit 7).
//!
//! Les quatre lignes Multi ont `timedOut = true` : sans liaison physique,
//! aucun transfert n'achève et aucune IRQ n'est levée — leurs colonnes
//! `cycles` sont ignorées par l'oracle (`sio-timing.c` L102-105). Les quatre
//! lignes Normal portent une durée **de transfert seul**, dérivée de la
//! formule mGBA ci-dessus ; les valeurs de l'oracle (`0x279`, `0xB9`,
//! `0x879`, `0x179`) ne sont PAS des attendus ici : leur surcoût d'environ
//! 121 cycles provient de la séquence d'instructions du harnais (écritures
//! TM0/TM1 puis `swi 0x20000` = `Halt` — SWI 0x02, `sio-timing.c` L65-79,
//! instruction L79) et doit émerger du modèle de cycles existant, sans
//! constante calée (décision CP S2-17).
//!
//! Aucun attendu ne dépend du nom `suite.gba`, du PC ou de `KEY_A`. Les
//! contrats T4–T7 ont été réarmés en W8. T8 (réveil/dispatch à `at + 7`) et
//! la sonde SRAM restent `#[ignore = "WIP"]` : T8 doit être rouge avant
//! l'implémentation S2-25 ; la sonde est un outil diagnostique permanent.

mod common;

use common::FlatBus;
use gba_core::Bus;
use gba_core::Machine;
use gba_core::constants::MASTER_CLOCK_HZ;
use gba_cpu::Cpu;
use gba_mem::MemoryMap;
use gba_mem::{KEY_A, KEY_B, KEY_DOWN};

const SIOCNT: u32 = 0x0400_0128;
const RCNT: u32 = 0x0400_0134;
const SIOMULTI0: u32 = 0x0400_0120;
const SIOMULTI1: u32 = 0x0400_0122;
const SIOMULTI2: u32 = 0x0400_0124;
const SIOMULTI3: u32 = 0x0400_0126;
const SIODATA8: u32 = 0x0400_012A;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;
const BG0CNT: u32 = 0x0400_0008;
const DMA3CNT_H: u32 = 0x0400_00DE;
const INVALID_136: u32 = 0x0400_0136;
const BG0HOFS: u32 = 0x0400_0010;

/// Bit 7 de `SIOCNT` (`GBASIONormalStart`, `sio.h`).
const START: u16 = 1 << 7;
/// Bit 14 de `SIOCNT` (`GBASIONormalIrq`, `sio.h`).
const IRQ: u16 = 1 << 14;
/// Bit 1 de `SIOCNT` : horloge interne (diviseur 2048) contre externe (256).
const INTERNAL_SC: u16 = 1 << 1;
/// `IE` bit 7 / `IF` bit 7 : requête `SIO` (GBATEK « Interrupt Control »).
const SIO_BIT: u16 = 1 << 7;

/// Borne généreuse pour observer un timeout Multi : largement au-dessus du
/// plus long délai de la table (`0x7D61`, L26). Aucune valeur de l'oracle
/// n'est ici érigée en durée de transfert.
const BORNE_TIMEOUT: u64 = 100_000;

/// Durée mGBA d'un transfert Normal, en cycles horloge maître.
const fn duree_normal(siocnt: u16, bits: u64) -> u64 {
    let diviseur: u64 = if siocnt & INTERNAL_SC != 0 { 2048 } else { 256 };
    bits * MASTER_CLOCK_HZ / (diviseur * 1024)
}

/// Une ligne de `sioTimingTests` (oracle L25-34).
#[derive(Debug, Clone, Copy)]
struct Scenario {
    /// Numéro de ligne dans `roms/mgba-suite/src/sio-timing.c`.
    ligne: u32,
    nom: &'static str,
    siocnt: u16,
    rcnt: u16,
    /// `timedOut` de l'oracle : sans liaison, aucun transfert n'achève.
    timed_out: bool,
    /// Durée du transfert seul (0 pour les lignes Multi).
    cycles_transfert: u64,
}

const SCENARIOS: [Scenario; 8] = [
    // L26 — « Multi/9.6k » : oracle { 0x6000, 0x0000, { 0x7D61, true } } ;
    // timeout attendu, aucune durée à véhiculer.
    Scenario {
        ligne: 26,
        nom: "Multi/9.6k",
        siocnt: 0x6000,
        rcnt: 0x0000,
        timed_out: true,
        cycles_transfert: 0,
    },
    // L27 — « Multi/38.4k » : oracle { 0x6001, 0x0000, { 0x2133, true } }.
    Scenario {
        ligne: 27,
        nom: "Multi/38.4k",
        siocnt: 0x6001,
        rcnt: 0x0000,
        timed_out: true,
        cycles_transfert: 0,
    },
    // L28 — « Multi/57.6k » : oracle { 0x6002, 0x0000, { 0x16EF, true } }.
    Scenario {
        ligne: 28,
        nom: "Multi/57.6k",
        siocnt: 0x6002,
        rcnt: 0x0000,
        timed_out: true,
        cycles_transfert: 0,
    },
    // L29 — « Multi/115.2k » : oracle { 0x6003, 0x0000, { 0x0CBD, true } }.
    Scenario {
        ligne: 29,
        nom: "Multi/115.2k",
        siocnt: 0x6003,
        rcnt: 0x0000,
        timed_out: true,
        cycles_transfert: 0,
    },
    // L30 — « Normal8/256k » : oracle { 0x4001, 0x0000, { 0x0279, false } }
    // (0x0279 NON attendu : horloge externe → 8 × 2^24 / (256 × 1024) = 512).
    Scenario {
        ligne: 30,
        nom: "Normal8/256k",
        siocnt: 0x4001,
        rcnt: 0x0000,
        timed_out: false,
        cycles_transfert: duree_normal(0x4001, 8),
    },
    // L31 — « Normal8/2M » : oracle { 0x4003, 0x0000, { 0x00B9, false } }
    // (0x00B9 NON attendu : bit 1 posé → 8 × 2^24 / (2048 × 1024) = 64).
    Scenario {
        ligne: 31,
        nom: "Normal8/2M",
        siocnt: 0x4003,
        rcnt: 0x0000,
        timed_out: false,
        cycles_transfert: duree_normal(0x4003, 8),
    },
    // L32 — « Normal32/256k » : oracle { 0x5001, 0x0000, { 0x0879, false } }
    // (0x0879 NON attendu : 32 × 2^24 / (256 × 1024) = 2048).
    Scenario {
        ligne: 32,
        nom: "Normal32/256k",
        siocnt: 0x5001,
        rcnt: 0x0000,
        timed_out: false,
        cycles_transfert: duree_normal(0x5001, 32),
    },
    // L33 — « Normal32/2M » : oracle { 0x5003, 0x0000, { 0x0179, false } }
    // (0x0179 NON attendu : 32 × 2^24 / (2048 × 1024) = 256).
    Scenario {
        ligne: 33,
        nom: "Normal32/2M",
        siocnt: 0x5003,
        rcnt: 0x0000,
        timed_out: false,
        cycles_transfert: duree_normal(0x5003, 32),
    },
];

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust : les interdits sont cités en documentation,
/// seuls les usages réels du code sont vérifiés.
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

/// Reproduit la séquence de l'oracle : `IE`/`IME` armés, configuration du
/// mode hors `Start` (L72-73), puis écriture du bit 7 (L78).
fn carte(scenario: &Scenario) -> MemoryMap {
    let mut map = MemoryMap::new();
    map.write16(IE, SIO_BIT);
    map.write32(IME, 1);
    map.write16(RCNT, scenario.rcnt);
    map.write16(SIOCNT, scenario.siocnt);
    map.write16(SIOCNT, scenario.siocnt | START);
    map
}

/// T4 — une échéance exacte est armée sur le `Scheduler` à l'écriture du
/// bit `Start`, à la durée mGBA du transfert (jamais au compteur de l'oracle).
#[test]
fn echeance_du_transfert_a_la_duree_mgba() {
    for scenario in SCENARIOS.iter().filter(|scenario| !scenario.timed_out) {
        assert_eq!(
            scenario.siocnt & IRQ,
            IRQ,
            "L{} : le scénario doit armer l'IRQ SIO (bit 14)",
            scenario.ligne
        );
        let map = carte(scenario);
        let debut = map.scheduler().now();
        assert_eq!(
            map.scheduler().next_cycle(),
            Some(debut + scenario.cycles_transfert),
            "L{} {} : échéance du transfert = {} cycles (mGBA sio.c L351-366)",
            scenario.ligne,
            scenario.nom,
            scenario.cycles_transfert
        );
    }
}

/// T5 — l'IRQ `SIO` est latchée dans `IF` bit 7 **à l'échéance**, pas avant.
#[test]
fn irq_sio_levee_a_lecheance_du_transfert() {
    for scenario in SCENARIOS.iter().filter(|scenario| !scenario.timed_out) {
        let mut avant = carte(scenario);
        avant.tick(scenario.cycles_transfert.saturating_sub(1));
        assert_eq!(
            avant.read16(IF) & SIO_BIT,
            0,
            "L{} {} : aucune IRQ avant l'échéance",
            scenario.ligne,
            scenario.nom
        );
        assert!(
            !avant.irq_pending(),
            "L{} {} : ligne SIO basse avant l'échéance",
            scenario.ligne,
            scenario.nom
        );

        let mut map = carte(scenario);
        map.tick(scenario.cycles_transfert);
        assert_eq!(
            map.read16(IF) & SIO_BIT,
            SIO_BIT,
            "L{} {} : IF bit 7 posé à l'échéance",
            scenario.ligne,
            scenario.nom
        );
        assert!(
            map.irq_pending(),
            "L{} {} : IE/IME armés, la ligne SIO est haute",
            scenario.ligne,
            scenario.nom
        );
    }
}

/// T6 — les quatre lignes Multi sans liaison ne transfèrent rien et ne
/// lèvent aucune IRQ, quelle que soit la baudrate (oracle `timedOut = true`).
#[test]
fn multi_sans_liaison_ne_transfere_ni_ne_leve_d_irq() {
    for scenario in SCENARIOS.iter().filter(|scenario| scenario.timed_out) {
        let mut map = carte(scenario);
        map.tick(BORNE_TIMEOUT);

        assert_eq!(
            map.read16(IF) & SIO_BIT,
            0,
            "L{} {} : aucun achèvement sans liaison physique",
            scenario.ligne,
            scenario.nom
        );
        assert!(
            !map.irq_pending(),
            "L{} {} : aucune IRQ SIO sans transfert",
            scenario.ligne,
            scenario.nom
        );
        for adresse in [SIOMULTI0, SIOMULTI1, SIOMULTI2, SIOMULTI3, SIODATA8] {
            assert_eq!(
                map.read16(adresse),
                0,
                "L{} {} : registre SIO 0x{adresse:04X} intact",
                scenario.ligne,
                scenario.nom
            );
        }
    }
}

/// T7 — non-régression des contrats SIO/IO déjà verts et absence de
/// special-casing (ROM, PC, touche A) dans le code SIO de `gba-mem`.
#[test]
fn non_regression_sio_io_et_sans_special_casing() {
    let gardes: [(&str, &[&str]); 2] = [
        (
            "tests/mem_sio_read.rs",
            &[
                "fn sio_lectures_mode_multi",
                "fn sio_lectures_mode_normal8",
                "fn sio_lectures_mode_normal32",
                "fn sio_lectures_mode_uart",
                "fn sio_lectures_mode_gpio",
                "fn sio_lectures_mode_joybus",
                "fn garde_non_regression_io_et_sans_special_casing",
            ],
        ),
        (
            "tests/mem_io_read.rs",
            &[
                "fn masques_de_lecture_des_registres_lisibles",
                "fn adresses_inutilisees_lisent_zero",
                "fn registres_write_only_retournent_open_bus",
                "fn zone_io_inutilisee_retourne_open_bus_sans_miroir",
                "fn le_cpu_pousse_l_open_bus_vers_le_bus",
            ],
        ),
    ];
    for (fichier, noms) in gardes {
        let contrats = sans_commentaires(&lire(fichier));
        assert_eq!(
            u8::from(contrats.contains("#[ignore =") || contrats.contains("#[ignore]")),
            0,
            "aucun test de {fichier} ne doit être ignoré"
        );
        for nom in noms {
            assert!(
                contrats.contains(nom),
                "le contrat {nom} de {fichier} doit rester présent"
            );
        }
    }

    // Quelques lectures GBATEK déjà verrouillées par mem_io_read/mem_sio_read.
    let mut map = MemoryMap::new();
    map.write16(BG0CNT, 0xFFFF);
    assert_eq!(map.read16(BG0CNT), 0xDFFF, "BG0CNT reste masqué");
    map.write16(DMA3CNT_H, 0xFFFF);
    assert_eq!(map.read16(DMA3CNT_H), 0xFFE0, "DMA3CNT_H reste masqué");
    map.write16(INVALID_136, 0xFFFF);
    assert_eq!(map.read16(INVALID_136), 0x0000, "réserve SIO lit 0");

    let mut map_sio = MemoryMap::new();
    map_sio.write16(SIOCNT, 0x0000); // Normal 8 bits (oracle sio-read.c L36-51).
    map_sio.write16(RCNT, 0x0000);
    map_sio.write16(SIOCNT, 0xCFFF); // oracle L130-134 : écriture avant lecture.
    assert_eq!(map_sio.read16(SIOCNT), 0x4F8F, "oracle sio-read.c L41");
    map_sio.write16(RCNT, 0x3FFF);
    assert_eq!(map_sio.read16(RCNT), 0x01F5, "oracle sio-read.c L43");

    map_sio.set_open_bus(0xDEAD);
    map_sio.write16(BG0HOFS, 0xFFFF);
    assert_eq!(
        map_sio.read16(BG0HOFS),
        0xDEAD,
        "registre write-only renvoie l'open bus"
    );

    let code = sans_commentaires(&lire("crates/gba-mem/src/map.rs"));
    for ligne in code.lines().filter(|ligne| {
        ligne.contains("SIOCNT")
            || ligne.contains("RCNT")
            || ligne.contains("SIOMULTI")
            || ligne.contains("JOYCNT")
            || ligne.contains("0x0400_0128")
            || ligne.contains("0x0400_0134")
    }) {
        for interdit in ["suite.gba", "mgba-suite", "KEY_A", ".pc", "pc("] {
            assert_eq!(
                u8::from(ligne.contains(interdit)),
                0,
                "aucun special-casing {interdit} dans le code SIO de gba-mem"
            );
        }
    }
}

/// T8 (W9) — à l'achèvement `at` du transfert, `IF` bit 7 est **latché**, mais
/// le réveil de l'attente et le dispatch IRQ ne sont dus qu'à `at + 7`.
///
/// Dérivation matérielle (sans constante calée) :
///
/// - `roms/mgba-suite/src/sio-timing.c` **L79** : `swi 0x20000`. L'immédiat
///   `0x20000` code le **SWI 0x02 = `Halt`** (GBATEK « BIOS Functions »), et
///   non `IntrWait` (SWI 0x04) : le harnais attend `IE & IF`, réveil dont
///   `IME` est indifférent (GBATEK HALTCNT).
/// - mGBA `GBASIONormal8FinishTransfer` / `GBASIONormal32FinishTransfer`
///   (`sio.c` L391-405, appelés par `_sioFinish` L408+) effacent `Start` puis
///   lèvent `GBA_IRQ_SIO` `cyclesLate` après l'échéance de
///   `GBASIOTransferCycles` (`sio.c` L351-366) : `IF` est posé à `at`.
/// - mGBA `GBATestIRQ` (`gba.c` L591-597) programme l'événement IRQ à
///   `GBA_IRQ_DELAY − cyclesLate` avec `GBA_IRQ_DELAY = 7` (`gba.c` L28),
///   soit **`at + 7`**. `_triggerIRQ` (`gba.c` L1035-1047) n'y pose
///   `halted = 0` et ne re-teste `IE & IF` qu'à cette échéance.
///
/// Le contrat exige donc : ligne haute (`irq_pending()`) dès `at` — latch,
/// déjà vérifié par T5 —, mais [`Bus::wake_dispatchable()`] et
/// [`Bus::irq_dispatchable()`] faux à `at` et `at + 6`, vrais à `at + 7`
/// (contrat S2-18 lot A appliqué à la levée SIO). RED avec l'implémentation
/// W8 : `sio_acheve_transfert` y appelle `consume_irq_deadline(at + 7)` dès
/// `at` (`crates/gba-mem/src/map.rs`, fonction `sio_acheve_transfert`), ce
/// qui rend les deux prédicats vrais immédiatement.
#[test]
fn revelation_sio_due_a_lecheance_du_transfert() {
    for scenario in SCENARIOS.iter().filter(|scenario| !scenario.timed_out) {
        let at = scenario.cycles_transfert;
        let mut map = carte(scenario);
        map.tick(at);

        assert_eq!(
            map.read16(IF) & SIO_BIT,
            SIO_BIT,
            "L{} {} : IF bit 7 latché à l'échéance {at} du transfert",
            scenario.ligne,
            scenario.nom
        );
        assert!(
            map.irq_pending(),
            "L{} {} : ligne SIO haute dès {at} (IE/IME armés)",
            scenario.ligne,
            scenario.nom
        );
        assert_eq!(
            u8::from(map.wake_dispatchable()),
            0,
            "L{} {} : Halt (SWI 0x02) non réveillé à l'achèvement {at} \
             — réveil à at + 7 (gba.c L1035-1047)",
            scenario.ligne,
            scenario.nom
        );
        assert_eq!(
            u8::from(map.irq_dispatchable()),
            0,
            "L{} {} : dispatch IRQ non dû à l'achèvement {at} \
             — échéance matérielle at + 7 (gba.c L591-597)",
            scenario.ligne,
            scenario.nom
        );

        map.tick(6); // at + 6 : latence de 7 cycles, pas de 6.
        assert_eq!(
            u8::from(map.wake_dispatchable()),
            0,
            "L{} {} : réveil toujours différé à at + 6",
            scenario.ligne,
            scenario.nom
        );
        assert_eq!(
            u8::from(map.irq_dispatchable()),
            0,
            "L{} {} : dispatch toujours différé à at + 6",
            scenario.ligne,
            scenario.nom
        );

        map.tick(1); // at + 7 : GBATestIRQ / _triggerIRQ.
        assert_eq!(
            u8::from(map.wake_dispatchable()),
            1,
            "L{} {} : Halt réveillé à at + 7",
            scenario.ligne,
            scenario.nom
        );
        assert_eq!(
            u8::from(map.irq_dispatchable()),
            1,
            "L{} {} : dispatch IRQ dû à at + 7",
            scenario.ligne,
            scenario.nom
        );
    }
}

// ============================================================================
// Sonde diagnostique W9 — ventilation de la suite SIO timing de `suite.gba`.
// Outil permanent : `#[ignore = "WIP"]` ne doit PAS être retiré par S2-25.
// ============================================================================

/// Journal `savprintf` (`sio-timing.c` L101-118, L166-167), SRAM à `0E000000`.
const SONDE_SRAM: u32 = 0x0E00_0000;
/// Table `suites[]` de `suite.elf` (14 pointeurs, ROM épinglée ADR-003).
const SONDE_SUITES_TABLE: u32 = 0x0803_D868;
/// `struct ActiveInfo` (IWRAM, 8 octets) : `testId` à +6, `suiteId` à +7.
const SONDE_ACTIVE_INFO: u32 = 0x0300_00AC;
const SONDE_TEST_ID: u32 = SONDE_ACTIVE_INFO + 6;
const SONDE_SUITE_ID: u32 = SONDE_ACTIVE_INFO + 7;
/// `-1` stocké en `u8` : menu, aucune suite active.
const SONDE_IDLE: u8 = 0xFF;
/// `textGrid` global de `suite.elf` : le `>` de colonne 0 désigne la suite.
const SONDE_TEXT_GRID: u32 = 0x0300_2EA8;
const SONDE_GRID_STRIDE: u32 = 32;
/// SIO Timing = 11 (`main.c` ; `sio-timing.c` L220-228 porte le nom).
const SONDE_SIO_INDEX: u8 = 11;
const SONDE_SUITE_NOM: &str = "SIO timing tests";

/// Plafonds de navigation (instructions), calqués sur `ref_mgba_suite.rs`.
const SONDE_BOOT_MAX: u64 = 3_000_000;
const SONDE_IDLE_STEPS: u64 = 600_000;
const SONDE_ENTER_MAX: u64 = 1_000_000;
const SONDE_RUN_START_MAX: u64 = 10_000_000;
const SONDE_DOWN_PULSE: u64 = 45_000;
const SONDE_DOWN_RELAIS: u64 = 150_000;
const SONDE_SETTLE: u64 = 8_000;
const SONDE_DOWN_PULSATIONS_MAX: u32 = 40;
const SONDE_BUDGET_MIN: u64 = 100_000_000;

/// Budget borné et surchargeable (`GBA_REF_MAX_STEPS`), jamais descendant.
fn sonde_budget() -> u64 {
    std::env::var("GBA_REF_MAX_STEPS")
        .ok()
        .and_then(|valeur| valeur.parse::<u64>().ok())
        .unwrap_or(SONDE_BUDGET_MIN)
        .max(SONDE_BUDGET_MIN)
}

/// Raison d'un arrêt de phase dans le pilotage du menu.
enum SondeAttente {
    Budget,
    Timeout(&'static str),
}

/// Avance au plus `count` instructions, sans dépasser le budget global.
fn sonde_spin(cpu: &mut Cpu<FlatBus>, used: &mut u64, budget: u64, count: u64) {
    let pas = count.min(budget.saturating_sub(*used));
    for _ in 0..pas {
        cpu.step_instruction();
    }
    *used = used.saturating_add(pas);
}

/// Attente bornée d'une condition lue sur le bus (même motif que la suite
/// de référence : le `KEY_A`/`KEY_B` n'est vu que sur une arête `keysDown`).
fn sonde_attend(
    cpu: &mut Cpu<FlatBus>,
    used: &mut u64,
    budget: u64,
    max: u64,
    phase: &'static str,
    condition: impl Fn(&mut FlatBus) -> Option<u8>,
) -> Result<u8, SondeAttente> {
    for _ in 0..max {
        if *used >= budget {
            return Err(SondeAttente::Budget);
        }
        if let Some(valeur) = condition(cpu.bus_mut()) {
            return Ok(valeur);
        }
        cpu.step_instruction();
        *used = used.saturating_add(1);
    }
    Err(SondeAttente::Timeout(phase))
}

fn sonde_read8(bus: &mut FlatBus, adresse: u32) -> u8 {
    bus.read8(adresse)
}

/// Mot 32 bits little-endian (quatre lectures octet, IWRAM comprise).
fn sonde_read32_le(bus: &mut FlatBus, adresse: u32) -> u32 {
    (0..4_u32).fold(0_u32, |valeur, decalage| {
        valeur | (u32::from(sonde_read8(bus, adresse.wrapping_add(decalage))) << (decalage * 8))
    })
}

/// Fenêtre complète du journal `savprintf` (32 Ko, plafond de la ROM).
fn sonde_journal(bus: &mut FlatBus) -> String {
    (0..0x8000_u32)
        .map(|index| sonde_read8(bus, SONDE_SRAM.wrapping_add(index)))
        .map(|octet| if octet == 0 { '\0' } else { char::from(octet) })
        .collect::<String>()
        .replace('\0', "\n")
}

/// Nom de la suite sélectionnée, lu dans le `textGrid` du menu.
fn sonde_curseur(cpu: &mut Cpu<FlatBus>) -> String {
    for ligne in 0..20_u32 {
        let base = SONDE_TEXT_GRID.wrapping_add(ligne * SONDE_GRID_STRIDE);
        if sonde_read8(cpu.bus_mut(), base) != b'>' {
            continue;
        }
        let mut nom = String::new();
        for colonne in 1..31_u32 {
            let octet = sonde_read8(cpu.bus_mut(), base.wrapping_add(colonne));
            if octet == 0 {
                break;
            }
            nom.push(char::from(octet));
        }
        return nom;
    }
    String::new()
}

/// Relecture bornée : le `memset` du `textGrid` laisse brièvement le curseur
/// invisible (motif `curseur_menu_stable` de `ref_mgba_suite.rs`).
fn sonde_curseur_stable(cpu: &mut Cpu<FlatBus>, used: &mut u64, budget: u64) -> String {
    for _ in 0..16 {
        let nom = sonde_curseur(cpu);
        if !nom.is_empty() {
            return nom;
        }
        sonde_spin(cpu, used, budget, SONDE_SETTLE);
    }
    sonde_curseur(cpu)
}

/// Machine fraîche : `suite.gba` + BIOS officiel (ADR-003, placement manuel).
fn sonde_machine() -> Cpu<FlatBus> {
    let rom = std::fs::read("roms/suite.gba").unwrap_or_default();
    let bios = std::fs::read("roms/gba_bios.bin").unwrap_or_default();
    assert!(
        !rom.is_empty(),
        "roms/suite.gba absente — construire avec : ./scripts/fetch-roms.sh --suite"
    );
    assert!(
        !bios.is_empty(),
        "roms/gba_bios.bin absente — déposer le BIOS GBA 16 Ko (ADR-003)"
    );
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()), "chargement de suite.gba");
    cpu.bus_mut().load_bios(&bios);
    cpu
}

/// DOWN vérifiés sur le curseur du menu, avec relâche entre pulsations.
fn sonde_navigue(cpu: &mut Cpu<FlatBus>, used: &mut u64, budget: u64, cible: &str) {
    let mut pulsations = 0_u32;
    let mut nom = sonde_curseur_stable(cpu, used, budget);
    while nom != cible && pulsations < SONDE_DOWN_PULSATIONS_MAX {
        cpu.bus_mut().set_keys(KEY_DOWN);
        sonde_spin(cpu, used, budget, SONDE_DOWN_PULSE);
        cpu.bus_mut().set_keys(0);
        sonde_spin(cpu, used, budget, SONDE_DOWN_RELAIS);
        pulsations = pulsations.saturating_add(1);
        nom = sonde_curseur_stable(cpu, used, budget);
    }
    assert_eq!(
        nom, cible,
        "curseur sur « {nom} » après {pulsations} pulsation(s) DOWN — arêtes \
         `keysDown` non observées ou `textGrid` déplacé"
    );
}

/// `KEY_A` → `runSuite(index)` → `KEY_B` jusqu'au retour menu.
fn sonde_pilote_suite(
    cpu: &mut Cpu<FlatBus>,
    used: &mut u64,
    budget: u64,
    index: u8,
) -> Result<(), SondeAttente> {
    cpu.bus_mut().set_keys(KEY_A);
    let entre = sonde_attend(
        cpu,
        used,
        budget,
        SONDE_ENTER_MAX,
        "KEY_A -> suite SIO timing",
        |bus| {
            let id = sonde_read8(bus, SONDE_SUITE_ID);
            (id != SONDE_IDLE).then_some(id)
        },
    )?;
    assert_eq!(
        entre, index,
        "la sélection doit viser la suite SIO timing ({index})"
    );
    cpu.bus_mut().set_keys(0);

    sonde_attend(
        cpu,
        used,
        budget,
        SONDE_RUN_START_MAX,
        "run() -> testId actif",
        |bus| {
            let id = sonde_read8(bus, SONDE_TEST_ID);
            (id != SONDE_IDLE).then_some(id)
        },
    )?;

    loop {
        if *used >= budget {
            return Err(SondeAttente::Budget);
        }
        sonde_spin(cpu, used, budget, SONDE_SETTLE);
        cpu.bus_mut().set_keys(KEY_B);
        let sortie = sonde_attend(
            cpu,
            used,
            budget,
            SONDE_SETTLE * 4,
            "KEY_B -> retour menu",
            |bus| {
                let id = sonde_read8(bus, SONDE_SUITE_ID);
                (id == SONDE_IDLE).then_some(id)
            },
        );
        match sortie {
            Ok(_) => break,
            Err(SondeAttente::Budget) => return Err(SondeAttente::Budget),
            Err(SondeAttente::Timeout(_)) => {} // run() toujours en cours
        }
    }
    cpu.bus_mut().set_keys(0);
    Ok(())
}

/// **Sonde W9 (diagnostic SIO permanent, jamais réarmée)** — outil de ventilation SRAM conservé en permanence, pas un contrat WIP : isole la suite 11
/// « SIO timing tests » sur une machine fraîche pour lire son journal SRAM
/// avant la troncature à 32 Ko des autres suites. Chacune des 8 lignes
/// (`sio-timing.c` L25-34) est ventilée en `Timed out` (L108) contre
/// `Got X vs Y` (L111), avec les lignes `SKIPPED` (L103) et les réussites
/// (aucune ligne `FAIL`) distinguées.
///
/// Aucun attendu de cycles n'est recopié, aucun score n'est figé, aucune
/// constante n'est calée : la sonde imprime les lignes brutes pour expliquer
/// le 0/8 sans jamais valider ni invalider le ticket S2-25. Exécution :
/// `GBA_REF_ROMS=1 cargo test --release --test mem_sio_timing sonde -- --ignored --nocapture`.
#[test]
#[cfg_attr(test, ignore = "diagnostic SIO permanent")]
fn sonde_suite_sio_timing_ventile_le_journal_sram() {
    let actif = std::env::var("GBA_REF_ROMS")
        .map(|valeur| valeur == "1")
        .unwrap_or(false);
    if !actif {
        eprintln!("ignoré : posez GBA_REF_ROMS=1 (ADR-003) pour exécuter suite.gba");
        return;
    }

    let mut cpu = sonde_machine();
    let budget = sonde_budget();
    let mut used = 0_u64;

    sonde_spin(&mut cpu, &mut used, budget, SONDE_BOOT_MAX);
    let amorcage = sonde_journal(cpu.bus_mut());
    assert!(
        amorcage.contains("Game Boy Advance Test Suite"),
        "en-tête absent du journal SRAM après amorçage"
    );
    sonde_spin(&mut cpu, &mut used, budget, SONDE_IDLE_STEPS);
    assert_eq!(
        sonde_read8(cpu.bus_mut(), SONDE_ACTIVE_INFO),
        b'I',
        "magic activeTestInfo absent : le CRT0 n'a pas copié les données"
    );

    sonde_navigue(&mut cpu, &mut used, budget, SONDE_SUITE_NOM);
    let parcours = sonde_pilote_suite(&mut cpu, &mut used, budget, SONDE_SIO_INDEX);
    let bloque: Option<&'static str> = match &parcours {
        Ok(()) => None,
        Err(SondeAttente::Budget) => Some("budget"),
        Err(SondeAttente::Timeout(phase)) => Some(*phase),
    };
    assert!(
        bloque.is_none(),
        "phase « {} » jamais atteinte (used={used})",
        bloque.unwrap_or("inconnue")
    );

    // Garde-fou structurel (aucun score) : la table `suites[]` pointe bien
    // vers une structure à l'index 11.
    let structure = sonde_read32_le(
        cpu.bus_mut(),
        SONDE_SUITES_TABLE + u32::from(SONDE_SIO_INDEX) * 4,
    );
    assert_ne!(
        structure, 0,
        "structure de la suite 11 absente (table suites[] @ 0x{SONDE_SUITES_TABLE:08X} ?)"
    );

    let journal = sonde_journal(cpu.bus_mut());
    assert!(
        journal.contains("SIO timing test:"),
        "aucune ligne SIO dans le journal SRAM — la suite n'a pas tourné\n{journal}"
    );
    // Aucun compteur n'est lu ici : ils sont locaux à la suite et leur
    // lecture directe s'est révélée non fiable (pointeurs périmés) — seul le
    // journal SRAM, frais et non tronqué, sert de canal de diagnostic.
    eprintln!("=== sonde W9 — suite 11 « {SONDE_SUITE_NOM} » ===");
    eprintln!("=== journal SRAM (brut) ===\n{}", journal.trim_end());

    // Enrichissement W11 (S9-03) — lignes BRUTES, aucune assertion, aucun
    // score : pour chaque scénario Normal, le titre tel qu'il apparaît dans
    // le journal et la ligne brute qui le clôt sont imprimés avec leur
    // position. Les signaux matériels bruts des quatre phases sont relevés
    // séparément, sans interprétation : l'attribution manuelle d'un
    // `Got X vs Y: FAIL` à une phase s'appuie sur ces relevés, jamais sur un
    // compteur recalculé ni sur une valeur d'oracle figée.
    let lignes_journal: Vec<&str> = journal.lines().collect();
    for scenario in SCENARIOS.iter().filter(|scenario| !scenario.timed_out) {
        let titre = format!("SIO timing test: {}", scenario.nom);
        match lignes_journal
            .iter()
            .position(|ligne| *ligne == titre.as_str())
        {
            Some(index) => {
                let debut = index.saturating_sub(1);
                let fin = index.saturating_add(2).min(lignes_journal.len());
                eprintln!(
                    "=== W11 {} : L{} — lignes brutes {}..{} ===",
                    scenario.nom, scenario.ligne, debut, fin
                );
                for (decalage, ligne) in lignes_journal[debut..fin].iter().enumerate() {
                    eprintln!("[{:03}] {}", debut + decalage, ligne);
                }
            }
            None => eprintln!("=== W11 {} : titre absent du journal ===", scenario.nom),
        }
    }

    // Phase « achèvement SIO » : bits 7 de `SIOCNT` (Start) et de `IF` (SIO).
    let siocnt_brut = cpu.bus_mut().read16(SIOCNT);
    let if_brut = cpu.bus_mut().read16(IF);
    eprintln!(
        "=== W11 phase achèvement SIO (brut, état final) === SIOCNT={siocnt_brut:#06X} \
         Start={} IF={if_brut:#06X} IFbit7={}",
        u8::from(siocnt_brut & START != 0),
        u8::from(if_brut & SIO_BIT != 0)
    );
    // Phase « IRQ +7 » : file d'événements et prédicats de réveil/dispatch.
    eprintln!(
        "=== W11 phase IRQ +7 (brut, état final) === IE={:#06X} IME={:#010X} \
         irq_pending={} irq_dispatchable={} wake_dispatchable={} next_cycle={:?}",
        cpu.bus_mut().read16(IE),
        cpu.bus_mut().read32(IME),
        u8::from(cpu.bus_mut().irq_pending()),
        u8::from(cpu.bus_mut().irq_dispatchable()),
        u8::from(cpu.bus_mut().wake_dispatchable()),
        cpu.bus_mut().scheduler().next_cycle()
    );
    // Phase « lecture du compteur » : TM0/TM1 tels qu'ils sont en fin de suite.
    eprintln!(
        "=== W11 phase lecture compteur (brut, état final) === \
         TM0CNT_L={:#06X} TM0CNT_H={:#06X} TM1CNT_L={:#06X} TM1CNT_H={:#06X}",
        cpu.bus_mut().read16(W10_TM0_L),
        cpu.bus_mut().read16(W10_TM0_H),
        cpu.bus_mut().read16(W10_TM1_L),
        cpu.bus_mut().read16(W10_TM1_H)
    );
    // Phase « retour » : identifiants actifs et PC final.
    eprintln!(
        "=== W11 phase retour (brut, état final) === suiteId={:#04X} testId={:#04X} \
         PC={:#010X} used={used}",
        sonde_read8(cpu.bus_mut(), SONDE_SUITE_ID),
        sonde_read8(cpu.bus_mut(), SONDE_TEST_ID),
        cpu.registers().pc()
    );

    // Ventilation : une ligne `SIO timing test: <nom>` ouvre un scénario, la
    // ligne suivante (`Timed out: FAIL` L108 ou `Got ...: FAIL` L111) le
    // clôt. `SKIPPED` (L103) et l'absence de FAIL sont conservés tels quels.
    let mut statuts = vec![String::from("PASS (aucune ligne FAIL)"); SCENARIOS.len()];
    let mut courant: Option<usize> = None;
    for ligne in journal.lines() {
        if let Some(nom) = ligne.strip_prefix("SIO timing test: ") {
            courant = SCENARIOS.iter().position(|scenario| scenario.nom == nom);
            continue;
        }
        if let Some(nom) = ligne.strip_prefix("SKIPPED: ") {
            if let Some(index) = SCENARIOS.iter().position(|scenario| scenario.nom == nom) {
                statuts[index] = ligne.to_string();
            }
            continue;
        }
        if ligne.ends_with(": FAIL") {
            if let Some(index) = courant {
                statuts[index] = ligne.to_string();
            }
        }
    }

    let mut nb_timeout = 0_usize;
    let mut nb_got = 0_usize;
    let mut nb_autre = 0_usize;
    eprintln!("| scénario | catégorie | ligne SRAM |");
    eprintln!("|---|---|---|");
    for (scenario, statut) in SCENARIOS.iter().zip(statuts.iter()) {
        let categorie = if statut.contains("Timed out") {
            nb_timeout = nb_timeout.saturating_add(1);
            "Timed out"
        } else if statut.contains(": Got ") {
            nb_got = nb_got.saturating_add(1);
            "Got X vs Y"
        } else if statut.contains("SKIPPED") {
            "SKIPPED"
        } else {
            nb_autre = nb_autre.saturating_add(1);
            "PASS / absent"
        };
        eprintln!(
            "| L{} {} | {categorie} | {statut} |",
            scenario.ligne, scenario.nom
        );
    }
    eprintln!(
        "ventilation : {nb_timeout} Timed out, {nb_got} Got X vs Y, \
         {nb_autre} autre(s) — PC final = 0x{:08X} ({used} instructions)",
        cpu.registers().pc()
    );
}

// ============================================================================
// W10 (S9-02) — créneaux de lecture des compteurs et timeouts Multi matériels
// ============================================================================
//
// Dérivation (aucune valeur d'oracle, décision CP S2-17) :
//
// - mGBA `src/gba/io.c` **L776-L788** :
//   `GBAIORead` — « Reading this takes two cycles (1N+1I), so let's remove
//   them preemptively » — appelle `GBATimerUpdateRegister(gba, n, 2)` pour
//   `TM0CNT_LO` … `TM3CNT_LO`. Ces 2 cycles sont le **coût de l'accès I/O**
//   (`1N + 1I`), déjà facturé au niveau de l'instruction par
//   `Bus::take_access_cycles` (`N + 2` sur la fenêtre I/O, `map.rs`).
//   `advance_timer_read` ne doit donc ajouter aucun cycle supplémentaire :
//   ni au `Scheduler`, ni à la **valeur lue** de `TMxCNT_L` — sinon l'accès
//   est doublement facturé (arbitrage utilisateur W10, après régression du
//   verdict 14 suites).
// - GBATEK « Timers » : `TMxCNT_L` est recharge en écriture, compteur en
//   lecture, préscaleur /1 pour le garde ; `TM1CNT_H` bit 2 = cascade
//   (*count-up*), bit 6 = IRQ, bit 7 = enable (`sio-timing.c` L69).
// - `sio-timing.c` **L65-L79** : TM0 recharge 0 (déborde toutes les 65536
//   cycles), TM1 recharge `0xFFFE` en cascade → débordement du garde après
//   **2** débordements de TM0, soit `2 × 0x10000` cycles ; c'est la borne
//   matérielle du timeout Multi, sans liaison physique. Aucune colonne
//   `expected` de L26-L29 n'intervient.
// - Les quatre lignes Multi (`sio-timing.c` L26-L29) partagent le même
//   mécanisme : `IE = Timer1 | Serial` (L58), seul `testIrq` est enregistré
//   (L56), donc l'IRQ du garde exécute le handler et pose `timedOut` (L48).

/// Adresses des compteurs/contrôles TM0 et TM1 (GBATEK).
const W10_TM0_L: u32 = 0x0400_0100;
const W10_TM0_H: u32 = 0x0400_0102;
const W10_TM1_L: u32 = 0x0400_0104;
const W10_TM1_H: u32 = 0x0400_0106;
/// Recharge du garde Timer1 (`sio-timing.c` L69 : `0x00C4FFFE`).
const W10_RECHARGE_GARDE: u16 = 0xFFFE;
/// Contrôle Timer1 : enable | IRQ | count-up (`0xC4`, `sio-timing.c` L69).
const W10_CONTROLE_GARDE: u16 = 0x00C4;
/// `IE` : Timer1 (bit 4) | Serial (bit 7) (`sio-timing.c` L58).
const W10_IE_GARDE: u16 = 0x0090;
/// Bit 4 de `IF` : Timer1 (débordement du garde).
const W10_IF_TIMER1: u16 = 0x0010;
/// Échéance matérielle du garde : 2 débordements de TM0 (recharge 0, /1).
const W10_ECHEANCE_GARDE: u64 = 2 * 0x1_0000;
/// Latence de dispatch mGBA `GBA_IRQ_DELAY = 7`.
const W10_LATENCE_DISPATCH: u64 = 7;
/// Marqueur IWRAM posé par le handler (équivalent de `timedOut = true`).
const W10_MARQUEUR: u32 = 0x0300_0000;
/// Vecteur du handler utilisateur (GBATEK `03007FFCh`).
const W10_VECTEUR_HANDLER: u32 = 0x0300_7FFC;
/// Handler de test en IWRAM (rôle de `testIrq`, `sio-timing.c` L44-L49).
const W10_HANDLER: u32 = 0x0300_0100;
/// `IntrMain` de libgba (ROM épinglée, `suite.elf.map` L2041), identique au
/// fixture corrigé de `tests/cpu_halt_irq.rs`.
const W10_INTR_MAIN: u32 = 0x0300_2D88;
/// `IntrTable` de libgba (mot de pool de `IntrMain`).
const W10_INTR_TABLE: u32 = 0x0300_3358;
/// `testIrq` est enregistré sur `IRQ_TIMER1` (`sio-timing.c` L56) : bit 4 de
/// `IE`/`IF`, donc entrée 4 de `IntrTable` (libgba `irqSet`).
const W10_INDEX_TEST_IRQ: usize = 4;
/// `SWI Halt` (0x02) — `swi 0x20000` de `sio-timing.c` L79.
const W10_SWI_HALT: u32 = 0xEF02_0000;

/// Machine ARM exécutant `code` en tête de ROM (`Cpu::load_rom`).
fn w10_machine(code: &[u32]) -> gba_cpu::Cpu<gba_mem::MemoryMap> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + code.len() * 4];
    for (index, word) in code.iter().enumerate() {
        let debut = index * 4;
        if let Some(slot) = rom.get_mut(debut..debut + 4) {
            slot.copy_from_slice(&word.to_le_bytes());
        }
    }
    let mut cpu = gba_cpu::Cpu::new(gba_mem::MemoryMap::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu
}

/// BIOS factice minimal : vecteur IRQ `b irqBase` puis le stub GBATEK qui
/// charge `IntrMain` depuis `[03007FFCh]` et revient par `subs pc,lr,#4`.
fn w10_bios() -> Vec<u8> {
    let mut image = vec![0_u8; 0x4000];
    for (offset, word) in [
        (0x18_usize, 0xEA00_0042_u32), // b 0x128 (`b irqBase`, comme cpu_halt_irq.rs)
        (0x128, 0xE92D_500F),          // stmfd sp!, {r0-r3,r12,lr}
        (0x12C, 0xE3A0_0301),          // mov r0, #0x04000000
        (0x130, 0xE28F_E000),          // add lr, pc, #0
        (0x134, 0xE510_F004),          // ldr pc, [r0,#-4]
        (0x138, 0xE8BD_500F),          // ldmfd sp!, {r0-r3,r12,lr}
        (0x13C, 0xE25E_F004),          // subs pc, lr, #4
        (0x188, 0xE1B0_F00E),          // movs pc, lr (retour SWI)
        (0x190, 0xE3A0_2004),          // mov r2, #4
    ] {
        if let Some(slot) = image.get_mut(offset..offset + 4) {
            slot.copy_from_slice(&word.to_le_bytes());
        }
    }
    image
}

/// Code machine de `IntrMain` (libgba `InterruptDispatcher.s`, 45
/// instructions + le mot de pool `IntrTable`), identique au fixture corrigé
/// de `tests/cpu_halt_irq.rs`. C'est désormais lui qui acquitte `IF` dans
/// `no_handler` (L68) ou `jump_intr` (L89), avant d'appeler le handler.
const W10_INTR_MAIN_CODE: [u32; 46] = [
    0xE3A0_3301,    // mov r3, #0x04000000
    0xE593_2200,    // ldr r2, [r3,#0x200]  (IE)
    0xE593_1208,    // ldr r1, [r3,#0x208]  (IME)
    0xE583_3208,    // str r3, [r3,#0x208]
    0xE14F_0000,    // mrs r0, spsr
    0xE92D_400B,    // stmfd sp!, {r0,r1,r3,lr}
    0xE002_1822,    // and r1, r2, r2, lsr #16
    0xE153_20B8,    // ldrh r2, [r3,#-8]
    0xE182_2001,    // orr r2, r2, r1
    0xE143_20B8,    // strh r2, [r3,#-8]
    0xE59F_2084,    // ldr r2, [pc,#0x84]  (IntrTable)
    0xE283_3C02,    // add r3, r3, #0x200
    0xE592_0004,    // ldr r0, [r2,#4]      (findIRQ)
    0xE350_0000,    // cmp r0, #0
    0x0A00_0003,    // beq no_handler
    0xE010_0001,    // ands r0, r0, r1
    0x1A00_0005,    // bne jump_intr
    0xE282_2008,    // add r2, r2, #8
    0xEAFF_FFF8,    // b findIRQ
    0xE1C3_10B2,    // strh r1, [r3,#2]     (no_handler : IF)
    0xE8BD_400B,    // ldmfd sp!, {r0,r1,r3,lr}
    0xE583_1208,    // str r1, [r3,#0x208]
    0xE1A0_F00E,    // mov pc, lr
    0xE592_2000,    // ldr r2, [r2]         (jump_intr)
    0xE352_0000,    // cmp r2, #0
    0x0AFF_FFF8,    // beq no_handler
    0xE10F_1000,    // mrs r1, cpsr
    0xE3C1_10DF,    // bic r1, r1, #0xdf
    0xE381_101F,    // orr r1, r1, #0x1f
    0xE129_F001,    // msr cpsr, r1
    0xE1C3_00B2,    // strh r0, [r3,#2]     (IF acquitté)
    0xE52D_E004,    // str lr, [sp,#-4]!    (push {lr})
    0xE28F_E000,    // add lr, pc, #0       (IntrRet)
    0xE12F_FF12,    // bx r2
    0xE49D_E004,    // ldr lr, [sp], #4     (pop {lr})
    0xE3A0_3301,    // mov r3, #0x04000000
    0xE583_3208,    // str r3, [r3,#0x208]
    0xE10F_3000,    // mrs r3, cpsr
    0xE3C3_30DF,    // bic r3, r3, #0xdf
    0xE383_3092,    // orr r3, r3, #0x92
    0xE129_F003,    // msr cpsr, r3
    0xE8BD_400B,    // ldmfd sp!, {r0,r1,r3,lr}
    0xE583_1208,    // str r1, [r3,#0x208]
    0xE169_F000,    // msr spsr, r0
    0xE1A0_F00E,    // mov pc, lr
    W10_INTR_TABLE, // pool : IntrTable
];

/// `testIrq` de test : désarme TM0 (`sio-timing.c` L46), acquitte `IF` bit 4
/// (écriture conservée telle quelle dans ce fixture ; `IntrMain` acquitte
/// déjà `IE & IF` au passage) et pose le marqueur `timedOut` (L48), puis
/// `bx lr`.
const W10_HANDLER_CODE: [u32; 12] = [
    0xE3A0_0301, // mov r0, #0x04000000
    0xE280_0C01, // add r0, r0, #0x100    -> TM0CNT_L
    0xE3A0_1000, // mov r1, #0
    0xE1C0_10B2, // strh r1, [r0,#2]      -> TM0CNT_H = 0
    0xE3A0_1401, // mov r1, #0x04000000
    0xE281_1C02, // add r1, r1, #0x200    -> IE
    0xE3A0_2010, // mov r2, #0x10         -> masque Timer1
    0xE1C1_20B2, // strh r2, [r1,#2]      -> IF = 0x10 (acquittement)
    0xE3A0_2403, // mov r2, #0x03000000
    0xE3A0_3042, // mov r3, #0x42         -> timedOut
    0xE582_3000, // str r3, [r2]
    0xE12F_FF1E, // bx lr
];

/// Séquence matérielle de `sio-timing.c` L74-L79, réduite aux temps qui
/// comptent : armement TM0, `Start` SIO, `Halt`, désarmement TM0 au retour.
const W10_CODE_MULTI: [u32; 6] = [
    0xE3A0_0080,  // mov r0, #0x80
    0xE1C4_00B2,  // strh r0, [r4,#2]      -> TM0CNT_H = enable
    0xE1C4_12B8,  // strh r1, [r4,#0x28]   -> SIOCNT Start
    W10_SWI_HALT, // swi 0x20000           -> Halt
    0xE1C4_50B2,  // strh r5, [r4,#2]      -> TM0CNT_H = 0
    0xE1A0_5005,  // mov r5, r5
];

/// Machine Multi : `siocnt` configuré **sans** `Start`, garde Timer1 armé,
/// `IE = Timer1 | Serial`, `IME = 1`, `CPSR.I` libre. Le vecteur
/// `[03007FFCh]` pointe sur `IntrMain`, qui parcourt `IntrTable`, acquitte
/// `IF` et appelle le handler `testIrq` enregistré pour le bit Timer1 —
/// chemin matériel complet `irqBase` → `IntrMain` → `IntrTable` → handler,
/// et non plus l'ancien raccourci HLE. Le bus est tracé pour observer les
/// acquittements de `IF`.
fn w10_machine_multi(siocnt: u16) -> gba_cpu::Cpu<common::TraceBus<gba_mem::MemoryMap>> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + W10_CODE_MULTI.len() * 4];
    for (index, word) in W10_CODE_MULTI.iter().enumerate() {
        let debut = index * 4;
        if let Some(slot) = rom.get_mut(debut..debut + 4) {
            slot.copy_from_slice(&word.to_le_bytes());
        }
    }
    let mut cpu = gba_cpu::Cpu::new(common::TraceBus::new(gba_mem::MemoryMap::new()));
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.bus_mut().load_bios(&w10_bios());
    for (index, word) in W10_INTR_MAIN_CODE.iter().enumerate() {
        let decalage = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
        cpu.bus_mut()
            .write32(W10_INTR_MAIN.wrapping_add(decalage), *word);
    }
    for (index, word) in W10_HANDLER_CODE.iter().enumerate() {
        let decalage = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
        cpu.bus_mut()
            .write32(W10_HANDLER.wrapping_add(decalage), *word);
    }
    // `IntrTable` de libgba : un masque par bit d'IRQ. Seule l'entrée Timer1
    // porte le handler utilisateur ; les autres masques non nuls permettent
    // à `findIRQ` d'avancer jusqu'à elle (une entrée vide l'arrêterait).
    for index in 0..16_usize {
        let entree = W10_INTR_TABLE.wrapping_add(u32::try_from(index).unwrap_or(15) * 8);
        let handler = if index == W10_INDEX_TEST_IRQ {
            W10_HANDLER
        } else {
            0
        };
        cpu.bus_mut().write32(entree, handler);
        cpu.bus_mut()
            .write32(entree.wrapping_add(4), 1_u32 << index);
    }
    cpu.bus_mut().write32(W10_VECTEUR_HANDLER, W10_INTR_MAIN);
    cpu.bus_mut().write16(IE, W10_IE_GARDE);
    cpu.bus_mut().write32(IME, 1);
    cpu.bus_mut().write16(RCNT, 0);
    cpu.bus_mut().write16(SIOCNT, siocnt);
    cpu.bus_mut().write16(W10_TM0_L, 0);
    cpu.bus_mut().write32(
        W10_TM1_L,
        u32::from(W10_RECHARGE_GARDE) | (u32::from(W10_CONTROLE_GARDE) << 16),
    );
    cpu.registers_mut().set(4, 0x0400_0100);
    cpu.registers_mut()
        .set(1, u32::from(siocnt) | u32::from(START));
    cpu.registers_mut().set(5, 0);
    cpu.registers_mut().set_flag(gba_cpu::FLAG_I, false);
    cpu
}

/// **Créneau de lecture (W10-L1, révision après arbitrage)** — `TM0CNT_L` /
/// `TM1CNT_L` lus pendant une instruction reflètent les cycles **déjà écoulés**
/// (`S(fetch) + (N − S)` de la région d'exécution) avancés par
/// `advance_timer_read` avant de servir la valeur. Les `1N + 1I` de l'accès
/// I/O (mGBA `io.c` L776-L788) sont déjà facturés à l'instruction par
/// `Bus::take_access_cycles` (`N + 2`) : `advance_timer_read` n'ajoute aucun
/// cycle au temps ni à la valeur lue. La frontière suivante conserve
/// exactement les cycles de l'instruction : le pré-tick est inclus une seule
/// fois dans le total, jamais compté deux fois.
#[test]
fn w10_lecture_du_compteur_voit_les_deux_cycles_de_lacces_io() {
    for (adresse, controle) in [(W10_TM0_L, W10_TM0_H), (W10_TM1_L, W10_TM1_H)] {
        let mut cpu = w10_machine(&[0xE1D0_40B0]); // ldrh r4, [r0]
        cpu.registers_mut().set(0, adresse);
        cpu.bus_mut().write16(adresse, 0x0040);
        cpu.bus_mut().write16(controle, 0x0080); // enable, préscaleur /1
        cpu.bus_mut().tick(10);
        let depart = cpu.bus_mut().read16(adresse);
        assert_eq!(depart, 0x004A, "prérequis : recharge 0x40 + 10 cycles");

        let cycles = cpu.step_instruction();
        let lu = u64::from(cpu.registers().get(4).unwrap_or(0));
        // Cycles déjà écoulés dans l'instruction : S(fetch) + (N − S) de la
        // région d'exécution (tables mGBA memory.c L35-L38, déjà verrouillées
        // par le contrat C2 de mem_timer_granularity.rs). La latence propre de
        // la lecture I/O (1N + 1I, mGBA io.c L776-L788) est déjà portée par
        // `Bus::take_access_cycles` : elle ne s'ajoute ni au temps ni à la
        // valeur lue ici, sous peine de double facturation.
        let ecoules = cpu
            .bus_mut()
            .fetch_cycles(gba_cpu::ROM_BASE, false)
            .saturating_add(
                cpu.bus_mut()
                    .access_penalty_cycles(gba_cpu::ROM_BASE, false),
            );
        assert_eq!(
            lu,
            u64::from(depart) + ecoules,
            "0x{adresse:04X} : la lecture pendant l'instruction voit le \
             compteur après les {ecoules} cycles déjà écoulés ; les 2 cycles \
             (1N+1I) de l'accès I/O sont déjà facturés par take_access_cycles \
             et ne décalent pas la valeur lue (mGBA io.c L776-L788)"
        );
        assert_eq!(
            u64::from(cpu.bus_mut().read16(adresse)),
            u64::from(depart) + cycles,
            "0x{adresse:04X} : à la frontière suivante, le compteur cumule \
             exactement les cycles de l'instruction (anti-double-comptage)"
        );
    }
}

/// **Timeout matériel (W10-T1)** — les quatre scénarios Multi de
/// `sio-timing.c` L26-L29, sans liaison physique : aucun transfert ne
/// s'achève, aucune IRQ `SIO` n'est levée, le débordement du garde Timer1
/// (2 × 65536 cycles après l'armement de TM0) est la seule source de réveil,
/// et son handler pose `timedOut`.
#[test]
fn w10_quatre_timeouts_multi_sans_liaison_levent_le_garde_timer1() {
    for siocnt in [0x6000_u16, 0x6001, 0x6002, 0x6003] {
        let mut cpu = w10_machine_multi(siocnt);
        assert_eq!(cpu.bus_mut().read32(W10_MARQUEUR), 0, "timedOut vierge");

        // Préambule `sio-timing.c` L74-L78 : armement TM0 puis Start SIO.
        // Le SWI L79 est la 4ᵉ instruction : on l'exécute seul ci-dessous.
        for _ in 0..3 {
            let _ = cpu.step_instruction();
        }
        assert_eq!(
            cpu.registers().pc(),
            gba_cpu::ROM_BASE + 12,
            "le PC est sur le SWI Halt"
        );
        let t0 = cpu.bus().inner().scheduler().now();
        let cycles_avant = cpu.cycle();
        let cycles = cpu.step_instruction();
        let t1 = cpu.bus().inner().scheduler().now();

        assert!(
            t1 >= t0 + W10_ECHEANCE_GARDE + W10_LATENCE_DISPATCH,
            "SIOCNT {siocnt:#06X} : réveil à l'échéance matérielle du garde \
             (2 débordements TM0 + latence IRQ de 7 cycles)"
        );
        let ecritures = cpu.bus_mut().if_writes();
        assert!(
            ecritures.iter().any(|masque| masque & W10_IF_TIMER1 != 0),
            "SIOCNT {siocnt:#06X} : IF bit 4 a été latché puis acquitté par \
             le handler ({ecritures:?})"
        );
        assert!(
            ecritures.iter().all(|masque| masque & SIO_BIT == 0),
            "SIOCNT {siocnt:#06X} : aucune IRQ SIO sans liaison physique"
        );

        assert_eq!(
            cpu.bus_mut().read32(W10_MARQUEUR),
            0x42,
            "SIOCNT {siocnt:#06X} : le handler du garde Timer1 a posé \
             timedOut (sio-timing.c L48) — aucun transfert n'a achevé"
        );
        assert_eq!(
            cpu.bus_mut().read16(IF) & SIO_BIT,
            0,
            "SIOCNT {siocnt:#06X} : IF bit 7 reste bas"
        );
        for registre in [SIOMULTI0, SIOMULTI1, SIOMULTI2, SIOMULTI3, SIODATA8] {
            assert_eq!(
                cpu.bus_mut().read16(registre),
                0,
                "SIOCNT {siocnt:#06X} : registre SIO 0x{registre:04X} intact"
            );
        }
        assert_eq!(
            cpu.bus_mut().read16(W10_TM0_H) & 0x0080,
            0,
            "SIOCNT {siocnt:#06X} : testIrq a désarmé TM0 (L46)"
        );
        assert_eq!(t1 - t0, cycles, "invariant t1 - t0 == cycles");
        assert_eq!(cpu.cycle() - cycles_avant, cycles, "compteur CPU aligné");
    }
}

/// Garde anti-empirisme : le timeout est dérivé des timers, jamais d'une
/// reconnaissance de ROM, du PC ou d'une touche clavier dans `gba-mem`.
#[test]
fn w10_timeout_sans_special_casing_de_rom_pc_ou_touche() {
    let code = sans_commentaires(&lire("crates/gba-mem/src/map.rs"));
    for ligne in code.lines().filter(|ligne| {
        ligne.contains("SIOCNT")
            || ligne.contains("RCNT")
            || ligne.contains("SIOMULTI")
            || ligne.contains("timer_")
            || ligne.contains("0x0400_0128")
            || ligne.contains("0x0400_0100")
    }) {
        for interdit in ["suite.gba", "mgba-suite", "KEY_A", ".pc", "pc("] {
            assert_eq!(
                u8::from(ligne.contains(interdit)),
                0,
                "aucun special-casing {interdit} dans le code SIO/timer de gba-mem"
            );
        }
    }
}

/// La sonde diagnostique W9 n'est **jamais** réarmée : son attribut
/// `#[cfg_attr(test, ignore = "diagnostic SIO permanent")]` doit rester tel
/// quel, sans `#[ignore = "WIP"]` sur le chemin de sa déclaration.
#[test]
fn w10_sonde_sram_reste_un_diagnostic_permanent() {
    let source = lire("tests/mem_sio_timing.rs");
    let position = match source.find("fn sonde_suite_sio_timing_ventile_le_journal_sram") {
        Some(position) => position,
        None => return,
    };
    let debut = position.saturating_sub(320);
    let extrait = source.get(debut..position).unwrap_or("");
    assert_eq!(
        u8::from(extrait.contains("#[cfg_attr(test, ignore = \"diagnostic SIO permanent\")]")),
        1,
        "la sonde SRAM doit rester ignorée en permanence"
    );
    assert_eq!(
        u8::from(extrait.contains("#[ignore = \"WIP\"]")),
        0,
        "aucun réarmement WIP de la sonde SRAM"
    );
}
