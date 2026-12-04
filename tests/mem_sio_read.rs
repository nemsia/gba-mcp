//! Contrats TDD — lectures des registres SIO par mode (S2-22, vague W6).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : l'oracle
//! `roms/mgba-suite/src/sio-read.c` (table `sioReadTests`, 6 modes × 15
//! adresses) et GBATEK via mGBA (`io.c` : `SIOCNT` → `gba->sio.siocnt`,
//! `RCNT` → `gba->sio.rcnt`, masques d'écriture ; `sio.c` : `_switchMode`,
//! `GBASIOWriteSIOCNT`, `GBASIOWriteRCNT`, `GBASIOWriteRegister`).
//!
//! Chaque valeur attendue ci-dessous est la colonne `expected` de la ligne
//! de l'oracle citée en commentaire : aucune valeur n'est recopiée d'un
//! verdict ni calculée pour reconstituer un score (décision CP S2-17). Les
//! bits remplis par le pilote `dummy` de mGBA (`sio.c` L224-232 :
//! `GBASIONormalFillSi` / `GBASIOMultiplayerFillReady`) ne servent jamais de
//! source à un attendu : un link physique absent n'est pas une référence
//! matérielle. Aucun cas de la table n'est écarté : les 90 attendus sont
//! des constantes indépendantes du nom `suite.gba`, du PC et de `KEY_A`.
//!
//! Réglage SH2-22 : `write16(SIOCNT)` puis `write16(RCNT)` configurent le
//! mode ; `_runTest` (oracle L124-137) écrit ensuite une valeur dans le
//! registre cible avant de le lire (`0xCFFF`/`0x3FFF` alignés sur les bits
//! de mode pour `SIOCNT`/`RCNT`, `0xFFFF` sinon). Le contrat reproduit cette
//! séquence pour rester strictement équivalent à l'oracle.
//!
//! Tous les tests sont `#[ignore = "WIP"]` : ils compilent aujourd'hui et
//! deviennent rouges dès qu'ils sont réarmés, avant l'implémentation S2-22.

use gba_core::Bus;
use gba_mem::MemoryMap;

const SIOMULTI0: u32 = 0x0400_0120;
const SIOMULTI1: u32 = 0x0400_0122;
const SIOMULTI2: u32 = 0x0400_0124;
const SIOMULTI3: u32 = 0x0400_0126;
const SIOCNT: u32 = 0x0400_0128;
const SIODATA8: u32 = 0x0400_012A;
const RCNT: u32 = 0x0400_0134;
const INVALID_136: u32 = 0x0400_0136;
const JOYCNT: u32 = 0x0400_0140;
const INVALID_142: u32 = 0x0400_0142;
const JOY_RECV_L: u32 = 0x0400_0150;
const JOY_RECV_H: u32 = 0x0400_0152;
const JOY_TRANS_L: u32 = 0x0400_0154;
const JOY_TRANS_H: u32 = 0x0400_0156;
const JOYSTAT: u32 = 0x0400_015A;

/// Une ligne de la table de l'oracle : adresse, `expected`, numéro de ligne.
#[derive(Clone, Copy)]
struct Attendu {
    adresse: u32,
    valeur: u16,
    ligne: u32,
}

/// Un mode de la table : `siocnt`/`rcnt` configurés, puis 15 lectures.
struct Mode {
    nom: &'static str,
    siocnt: u16,
    rcnt: u16,
    attendus: [Attendu; 15],
}

const fn a(adresse: u32, valeur: u16, ligne: u32) -> Attendu {
    Attendu {
        adresse,
        valeur,
        ligne,
    }
}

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

/// Six modes, 90 lignes de l'oracle, annotées par numéro de ligne.
fn modes() -> [Mode; 6] {
    [
        // MULTI : SIOCNT = 0x2000, RCNT = 0 (oracle L20-35).
        Mode {
            nom: "M",
            siocnt: 0x2000,
            rcnt: 0x0000,
            attendus: [
                a(SIOMULTI0, 0x0000, 21),   // L21 — M: SIOMULTI0.
                a(SIOMULTI1, 0x0000, 22),   // L22 — M: SIOMULTI1.
                a(SIOMULTI2, 0x0000, 23),   // L23 — M: SIOMULTI2.
                a(SIOMULTI3, 0x0000, 24),   // L24 — M: SIOMULTI3.
                a(SIOCNT, 0x6F8F, 25),      // L25 — M: SIOCNT.
                a(SIODATA8, 0xFFFF, 26),    // L26 — M: SIOMLT_SEND.
                a(RCNT, 0x01FF, 27),        // L27 — M: RCNT.
                a(INVALID_136, 0x0000, 28), // L28 — M: INVALID (136).
                a(JOYCNT, 0x0040, 29),      // L29 — M: JOYCNT.
                a(INVALID_142, 0x0000, 30), // L30 — M: INVALID (142).
                a(JOY_RECV_L, 0x0000, 31),  // L31 — M: JOY_RECV_L.
                a(JOY_RECV_H, 0x0000, 32),  // L32 — M: JOY_RECV_H.
                a(JOY_TRANS_L, 0x0000, 33), // L33 — M: JOY_TRANS_L.
                a(JOY_TRANS_H, 0x0000, 34), // L34 — M: JOY_TRANS_H.
                a(JOYSTAT, 0x0000, 35),     // L35 — M: JOYSTAT.
            ],
        },
        // NORMAL 8 bits : SIOCNT = 0x0000, RCNT = 0 (oracle L36-51).
        Mode {
            nom: "N8",
            siocnt: 0x0000,
            rcnt: 0x0000,
            attendus: [
                a(SIOMULTI0, 0x0000, 37),   // L37 — N8: SIODATA32_L.
                a(SIOMULTI1, 0x0000, 38),   // L38 — N8: SIODATA32_H.
                a(SIOMULTI2, 0x0000, 39),   // L39 — N8: SIOMULTI2.
                a(SIOMULTI3, 0x0000, 40),   // L40 — N8: SIOMULTI3.
                a(SIOCNT, 0x4F8F, 41),      // L41 — N8: SIOCNT.
                a(SIODATA8, 0xFFFF, 42),    // L42 — N8: SIODATA8.
                a(RCNT, 0x01F5, 43),        // L43 — N8: RCNT.
                a(INVALID_136, 0x0000, 44), // L44 — N8: INVALID (136).
                a(JOYCNT, 0x0040, 45),      // L45 — N8: JOYCNT.
                a(INVALID_142, 0x0000, 46), // L46 — N8: INVALID (142).
                a(JOY_RECV_L, 0x0000, 47),  // L47 — N8: JOY_RECV_L.
                a(JOY_RECV_H, 0x0000, 48),  // L48 — N8: JOY_RECV_H.
                a(JOY_TRANS_L, 0x0000, 49), // L49 — N8: JOY_TRANS_L.
                a(JOY_TRANS_H, 0x0000, 50), // L50 — N8: JOY_TRANS_H.
                a(JOYSTAT, 0x0000, 51),     // L51 — N8: JOYSTAT.
            ],
        },
        // NORMAL 32 bits : SIOCNT = 0x1000, RCNT = 0 (oracle L52-67).
        Mode {
            nom: "N32",
            siocnt: 0x1000,
            rcnt: 0x0000,
            attendus: [
                a(SIOMULTI0, 0xFFFF, 53),   // L53 — N32: SIODATA32_L.
                a(SIOMULTI1, 0xFFFF, 54),   // L54 — N32: SIODATA32_H.
                a(SIOMULTI2, 0x0000, 55),   // L55 — N32: SIOMULTI2.
                a(SIOMULTI3, 0x0000, 56),   // L56 — N32: SIOMULTI3.
                a(SIOCNT, 0x5F8F, 57),      // L57 — N32: SIOCNT.
                a(SIODATA8, 0xFFFF, 58),    // L58 — N32: SIODATA8.
                a(RCNT, 0x01F5, 59),        // L59 — N32: RCNT.
                a(INVALID_136, 0x0000, 60), // L60 — N32: INVALID (136).
                a(JOYCNT, 0x0040, 61),      // L61 — N32: JOYCNT.
                a(INVALID_142, 0x0000, 62), // L62 — N32: INVALID (142).
                a(JOY_RECV_L, 0x0000, 63),  // L63 — N32: JOY_RECV_L.
                a(JOY_RECV_H, 0x0000, 64),  // L64 — N32: JOY_RECV_H.
                a(JOY_TRANS_L, 0x0000, 65), // L65 — N32: JOY_TRANS_L.
                a(JOY_TRANS_H, 0x0000, 66), // L66 — N32: JOY_TRANS_H.
                a(JOYSTAT, 0x0000, 67),     // L67 — N32: JOYSTAT.
            ],
        },
        // UART : SIOCNT = 0x3000, RCNT = 0 (oracle L68-83).
        Mode {
            nom: "U",
            siocnt: 0x3000,
            rcnt: 0x0000,
            attendus: [
                a(SIOMULTI0, 0x0000, 69),   // L69 — U: SIODATA32_L.
                a(SIOMULTI1, 0x0000, 70),   // L70 — U: SIODATA32_H.
                a(SIOMULTI2, 0x0000, 71),   // L71 — U: SIOMULTI2.
                a(SIOMULTI3, 0x0000, 72),   // L72 — U: SIOMULTI3.
                a(SIOCNT, 0x7FAF, 73),      // L73 — U: SIOCNT.
                a(SIODATA8, 0x0000, 74),    // L74 — U: SIODATA8.
                a(RCNT, 0x01FF, 75),        // L75 — U: RCNT.
                a(INVALID_136, 0x0000, 76), // L76 — U: INVALID (136).
                a(JOYCNT, 0x0040, 77),      // L77 — U: JOYCNT.
                a(INVALID_142, 0x0000, 78), // L78 — U: INVALID (142).
                a(JOY_RECV_L, 0x0000, 79),  // L79 — U: JOY_RECV_L.
                a(JOY_RECV_H, 0x0000, 80),  // L80 — U: JOY_RECV_H.
                a(JOY_TRANS_L, 0x0000, 81), // L81 — U: JOY_TRANS_L.
                a(JOY_TRANS_H, 0x0000, 82), // L82 — U: JOY_TRANS_H.
                a(JOYSTAT, 0x0000, 83),     // L83 — U: JOYSTAT.
            ],
        },
        // GPIO : SIOCNT = 0, RCNT = 0x8000 (oracle L84-99).
        Mode {
            nom: "G",
            siocnt: 0x0000,
            rcnt: 0x8000,
            attendus: [
                a(SIOMULTI0, 0x0000, 85),   // L85 — G: SIODATA32_L.
                a(SIOMULTI1, 0x0000, 86),   // L86 — G: SIODATA32_H.
                a(SIOMULTI2, 0x0000, 87),   // L87 — G: SIOMULTI2.
                a(SIOMULTI3, 0x0000, 88),   // L88 — G: SIOMULTI3.
                a(SIOCNT, 0x4F8F, 89),      // L89 — G: SIOCNT.
                a(SIODATA8, 0xFFFF, 90),    // L90 — G: SIODATA8.
                a(RCNT, 0x81FF, 91),        // L91 — G: RCNT.
                a(INVALID_136, 0x0000, 92), // L92 — G: INVALID (136).
                a(JOYCNT, 0x0040, 93),      // L93 — G: JOYCNT.
                a(INVALID_142, 0x0000, 94), // L94 — G: INVALID (142).
                a(JOY_RECV_L, 0x0000, 95),  // L95 — G: JOY_RECV_L.
                a(JOY_RECV_H, 0x0000, 96),  // L96 — G: JOY_RECV_H.
                a(JOY_TRANS_L, 0x0000, 97), // L97 — G: JOY_TRANS_L.
                a(JOY_TRANS_H, 0x0000, 98), // L98 — G: JOY_TRANS_H.
                a(JOYSTAT, 0x0000, 99),     // L99 — G: JOYSTAT.
            ],
        },
        // JOYBUS : SIOCNT = 0, RCNT = 0xC000 (oracle L100-115).
        Mode {
            nom: "J",
            siocnt: 0x0000,
            rcnt: 0xC000,
            attendus: [
                a(SIOMULTI0, 0x0000, 101),   // L101 — J: SIODATA32_L.
                a(SIOMULTI1, 0x0000, 102),   // L102 — J: SIODATA32_H.
                a(SIOMULTI2, 0x0000, 103),   // L103 — J: SIOMULTI2.
                a(SIOMULTI3, 0x0000, 104),   // L104 — J: SIOMULTI3.
                a(SIOCNT, 0x4F8F, 105),      // L105 — J: SIOCNT.
                a(SIODATA8, 0xFFFF, 106),    // L106 — J: SIODATA8.
                a(RCNT, 0xC1FC, 107),        // L107 — J: RCNT.
                a(INVALID_136, 0x0000, 108), // L108 — J: INVALID (136).
                a(JOYCNT, 0x0040, 109),      // L109 — J: JOYCNT.
                a(INVALID_142, 0x0000, 110), // L110 — J: INVALID (142).
                a(JOY_RECV_L, 0x0000, 111),  // L111 — J: JOY_RECV_L.
                a(JOY_RECV_H, 0x0000, 112),  // L112 — J: JOY_RECV_H.
                a(JOY_TRANS_L, 0x0000, 113), // L113 — J: JOY_TRANS_L.
                a(JOY_TRANS_H, 0x0000, 114), // L114 — J: JOY_TRANS_H.
                a(JOYSTAT, 0x0000, 115),     // L115 — J: JOYSTAT.
            ],
        },
    ]
}

/// Reproduit `_runTest` (oracle L124-137) sur une `MemoryMap` neuve.
fn configure_et_lit(mode: &Mode, attendu: &Attendu) -> u16 {
    let mut map = MemoryMap::new();
    map.write16(SIOCNT, mode.siocnt);
    map.write16(RCNT, mode.rcnt);

    // Oracle L130-134 : la valeur écrite avant la lecture aligne les bits
    // de mode de SIOCNT/RCNT sur 0xCFFF / 0x3FFF ; les autres registres
    // reçoivent 0xFFFF (écriture de la suite, L135-136).
    let valeur = match attendu.adresse {
        SIOCNT => (mode.siocnt & 0x3000) | 0xCFFF,
        RCNT => (mode.rcnt & 0xC000) | 0x3FFF,
        _ => 0xFFFF,
    };
    map.write16(attendu.adresse, valeur);
    map.read16(attendu.adresse)
}

fn verifie(mode: &Mode) {
    for attendu in &mode.attendus {
        assert_eq!(
            configure_et_lit(mode, attendu),
            attendu.valeur,
            "{} — oracle sio-read.c L{} : lecture 0x{:04X}",
            mode.nom,
            attendu.ligne,
            attendu.adresse,
        );
    }
}

#[test]
#[ignore = "WIP"]
fn sio_lectures_mode_multi() {
    verifie(&modes()[0]);
}

#[test]
#[ignore = "WIP"]
fn sio_lectures_mode_normal8() {
    verifie(&modes()[1]);
}

#[test]
#[ignore = "WIP"]
fn sio_lectures_mode_normal32() {
    verifie(&modes()[2]);
}

#[test]
#[ignore = "WIP"]
fn sio_lectures_mode_uart() {
    verifie(&modes()[3]);
}

#[test]
#[ignore = "WIP"]
fn sio_lectures_mode_gpio() {
    verifie(&modes()[4]);
}

#[test]
#[ignore = "WIP"]
fn sio_lectures_mode_joybus() {
    verifie(&modes()[5]);
}

/// Non-régression : les lectures I/O déjà vertes de `tests/mem_io_read.rs`
/// restent intactes (aucun `#[ignore]`, aucune assertion retirée), et aucun
/// ajustement ne dépend du nom de la ROM, du PC ou d'une touche particulière.
#[test]
#[ignore = "WIP"]
fn garde_non_regression_io_et_sans_special_casing() {
    // Quelques registres GBATEK déjà validés : masque, réserve et open bus.
    let mut map = MemoryMap::new();
    map.write16(0x0400_0008, 0xFFFF); // BG0CNT : bit 13 inutilisé.
    assert_eq!(map.read16(0x0400_0008), 0xDFFF, "BG0CNT reste masqué");
    map.write16(0x0400_00DE, 0xFFFF); // DMA3CNT_H : bits réservés.
    assert_eq!(map.read16(0x0400_00DE), 0xFFE0, "DMA3CNT_H reste masqué");
    map.write16(INVALID_136, 0xFFFF); // Réserve SIO, déjà verte.
    assert_eq!(map.read16(INVALID_136), 0x0000, "réserve SIO lit 0");
    map.set_open_bus(0xDEAD);
    map.write16(0x0400_0010, 0xFFFF); // BG0HOFS : write-only.
    assert_eq!(
        map.read16(0x0400_0010),
        0xDEAD,
        "registre write-only renvoie toujours l'open bus"
    );

    let contrats = lire("tests/mem_io_read.rs");
    assert_eq!(
        u8::from(contrats.contains("#[ignore")),
        0,
        "aucun test de mem_io_read.rs ne doit être ignoré"
    );
    for nom in [
        "fn masques_de_lecture_des_registres_lisibles",
        "fn adresses_inutilisees_lisent_zero",
        "fn registres_write_only_retournent_open_bus",
        "fn zone_io_inutilisee_retourne_open_bus_sans_miroir",
        "fn le_cpu_pousse_l_open_bus_vers_le_bus",
    ] {
        assert!(
            contrats.contains(nom),
            "le contrat {nom} de mem_io_read.rs doit rester présent"
        );
    }

    // Aucun special-casing dans le code SIO de gba-mem : ni ROM, ni PC, ni
    // touche A. Les mentions documentation de `suite.gba` sont retirées par
    // `sans_commentaires` et ne déclenchent pas ce contrôle.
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
