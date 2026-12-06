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
//! TM0/TM1 puis `swi IntrWait`, `sio-timing.c` L65-79) et doit émerger du
//! modèle de cycles existant, sans constante calée (décision CP S2-17).
//!
//! Aucun attendu ne dépend du nom `suite.gba`, du PC ou de `KEY_A`. Tous les
//! tests sont `#[ignore = "WIP"]` : ils compilent sur la base et deviennent
//! rouges avant l'implémentation S2-24.

use gba_core::Bus;
use gba_core::constants::MASTER_CLOCK_HZ;
use gba_mem::MemoryMap;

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

/// T8 — à l'échéance du transfert, la levée `SIO` doit être **prête au
/// réveil** : `irq_pending()` (ligne `IE & IF`) mais aussi
/// [`Bus::wake_dispatchable()`] et [`Bus::irq_dispatchable()`] (échéance de
/// dispatch consommée — mGBA `_triggerIRQ`, `gba.c` L1035-1047, et contrat
/// S2-18 lot A). Sans cela, le `swi IntrWait` du harnais (`sio-timing.c` L79)
/// reste bloqué malgré `IF` bit 7 posé, et le chronomètre du test ne peut
/// pas être lu.
#[test]
fn revelation_sio_due_a_lecheance_du_transfert() {
    for scenario in SCENARIOS.iter().filter(|scenario| !scenario.timed_out) {
        let mut map = carte(scenario);
        map.tick(scenario.cycles_transfert);

        assert_eq!(
            map.read16(IF) & SIO_BIT,
            SIO_BIT,
            "L{} {} : IF bit 7 latché à l'échéance",
            scenario.ligne,
            scenario.nom
        );
        assert!(
            map.irq_pending(),
            "L{} {} : ligne SIO haute (IE/IME armés)",
            scenario.ligne,
            scenario.nom
        );
        assert!(
            map.wake_dispatchable(),
            "L{} {} : réveil d'attente dû à l'échéance du transfert",
            scenario.ligne,
            scenario.nom
        );
        assert!(
            map.irq_dispatchable(),
            "L{} {} : échéance de dispatch IRQ consommée",
            scenario.ligne,
            scenario.nom
        );
    }
}
