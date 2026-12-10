//! Contrats TDD — fenêtre desktop et durcissement F-A du snapshot (S3-06, W6).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : **GBATEK** via
//! `gba-core::constants` — 1232 cycles par scanline, 228 scanlines par frame,
//! 160 lignes visibles, écran 240 × 160 demi-mots RGB555. Le temps reste
//! **injecté** dans le noyau : `eframe` n'est qu'un adaptateur GUI, l'horloge
//! réelle n'entre jamais dans `App::advance_cycles`.
//!
//! Ces contrats ont été rédigés avant l'implémentation (W6) avec
//! `#[ignore = "WIP"]` ; la branche `feat/app-gui` les a réarmés en retirant
//! uniquement cet attribut, sans modifier la moindre assertion. Ils ne sont
//! **jamais** appelés avec `run()` : aucun test n'ouvre de fenêtre. Le binaire
//! inclut la source de `gba-app` par `#[path]` (le crate racine ne déclare pas
//! `gba-app` en dépendance de test, hors périmètre QA).

// L'amorce est un crate autonome : ses items `pub` sont publics dans
// `gba-app`, mais inclus ici comme module privé du binaire de test.
#[allow(unreachable_pub)]
#[path = "../crates/gba-app/src/lib.rs"]
mod app_stub;

use app_stub::App;
use gba_core::constants::{CYCLES_PER_SCANLINE, SCANLINES_PER_FRAME, SCREEN_HEIGHT, SCREEN_WIDTH};
use serde_json::json;

/// Masque `KEYINPUT` d'observation (bits 3 et 9) : aucune ancre de suite,
/// aucun test ne privilégie la touche A (bit 0).
const MASQUE_CLAVIER: u16 = (1_u16 << 3) | (1_u16 << 9);

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust : les interdits sont cités en documentation,
/// seuls les usages réels doivent être vérifiés.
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

/// Retire les commentaires TOML (`#`) : les dépendances différées sont
/// documentées en commentaire, sans être activées.
fn sans_commentaires_toml(source: &str) -> String {
    source
        .lines()
        .filter(|ligne| !ligne.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Construit un snapshot JSON complet : tous les champs d'état sont
/// sérialisés (aucun `#[serde(skip)]`) pour garantir le Time-Travel.
fn snapshot(scanline: u16) -> serde_json::Value {
    json!({
        "ppu": {
            "vram": vec![0u8; 0x1_8000],
            "framebuffer": vec![0u16; usize::from(SCREEN_WIDTH) * usize::from(SCREEN_HEIGHT)],
            "mode": 0,
            "bg0_cnt": 0,
            "bg0_x": 0,
            "bg0_y": 0,
            "palette": vec![0u8; 1024],
            "oam": vec![0u8; 128 * 8],
            "dispcnt": 3,
        },
        "cycle_remainder": 0,
        "frame_count": 0,
        "keypad": 0,
        "scanline": scanline,
    })
}

/// C1 — dépendances et point d'entrée GUI : `App::run(&mut self)` doit être
/// déclaré ; `eframe` est autorisé au workspace et dans `gba-app`. `cpal` est
/// admis dans `gba-app` uniquement comme paquet optionnel derrière la feature
/// `audio` (révision QA sous porte humaine G0, amendée en révision QA sous
/// porte humaine G1 : feature activée par défaut).
#[test]
fn run_est_declare_et_eframe_sans_cpal() {
    // Révision QA sous porte humaine G0, amendée en révision QA sous porte
    // humaine G1 : la sortie audio `cpal` est admise dans `gba-app` uniquement
    // comme paquet optionnel derrière la feature `audio`, désormais activée
    // par défaut (`default = ["audio"]`).
    // Signature vérifiée aussi à la compilation : aucun appel, aucune fenêtre.
    let _signature: fn(&mut App) = App::run;

    let code = sans_commentaires(&lire("crates/gba-app/src/lib.rs"));
    assert_eq!(
        u8::from(code.contains("pub fn run(")),
        1,
        "App::run doit être déclaré dans crates/gba-app/src/lib.rs"
    );

    let workspace = sans_commentaires_toml(&lire("Cargo.toml")).to_lowercase();
    assert_eq!(
        u8::from(workspace.contains("eframe")),
        1,
        "eframe doit être déclaré dans le workspace (fenêtre W6)"
    );
    assert_eq!(
        u8::from(workspace.contains("cpal")),
        0,
        "cpal reste reporté en W7, aucune déclaration au workspace"
    );

    let manifeste = sans_commentaires_toml(&lire("crates/gba-app/Cargo.toml")).to_lowercase();
    assert_eq!(
        u8::from(manifeste.contains("eframe")),
        1,
        "eframe doit être déclaré dans gba-app (adaptateur GUI)"
    );
    assert_eq!(
        u8::from(
            !(manifeste.contains("cpal = { version = \"0.15.3\", optional = true }")
                && manifeste.contains("audio = [\"dep:cpal\"]"))
        ),
        0,
        "la sortie audio cpal est admise sous G0 uniquement comme dépendance optionnelle littérale derrière la feature audio"
    );
    assert_eq!(
        u8::from(manifeste.contains("default = [\"audio\"]")),
        1,
        "révision QA sous porte humaine G1 : la feature audio de gba-app est activée par défaut"
    );
    assert_eq!(
        u8::from(manifeste.contains("sortie_audio")),
        0,
        "aucun alias de paquet résiduel sortie_audio ne doit rester dans gba-app"
    );
}

/// C2 — F-A : un instantané Time-Travel portant `scanline = 65535` (valeur
/// 16 bits saturée, hors de `[0, 228)`) doit être accepté. La valeur est
/// ramenée dans la plage matérielle sans débordement ; la frame en cours est
/// complétée **exactement une** fois. Ni saut silencieux en release, ni
/// compteur gonflé des frames entières contenues dans 65535.
#[test]
fn snapshot_scanline_hors_plage_sans_panique_ni_saut_de_frame() {
    let mut app: App = serde_json::from_value(snapshot(65535)).unwrap_or_default();
    app.advance_cycles(CYCLES_PER_SCANLINE);

    assert_eq!(
        app.frame_count(),
        1,
        "la scanline de saturation complète une frame, sans saut ni débordement"
    );
    assert_eq!(
        app.cycle_remainder(),
        0,
        "GBATEK : 1232 cycles = une scanline entière, aucun cycle résiduel"
    );
}

/// C3 — non-régression de l'API headless : l'adaptateur GUI ne modifie ni le
/// cadencement injecté, ni le framebuffer pré-alloué, ni le clavier. Le noyau
/// reste déterministe : aucune horloge système, aucun aléa, aucune panique.
#[test]
fn api_headless_inchangee_et_noyau_sans_horloge() {
    let mut app = App::new();
    let pixels = usize::from(SCREEN_WIDTH) * usize::from(SCREEN_HEIGHT);
    assert_eq!(
        app.framebuffer().len(),
        pixels,
        "framebuffer RGB555 pré-alloué à 240 × 160"
    );

    app.set_keypad(MASQUE_CLAVIER);
    app.advance_cycles(CYCLES_PER_SCANLINE * u64::from(SCANLINES_PER_FRAME));
    assert_eq!(app.frame_count(), 1, "228 scanlines = une frame GBATEK");
    assert_eq!(app.cycle_remainder(), 0, "aucun cycle résiduel");
    assert_eq!(
        app.keypad_state(),
        MASQUE_CLAVIER,
        "set_keypad / keypad_state conservent KEYINPUT"
    );

    let code = sans_commentaires(&lire("crates/gba-app/src/lib.rs"));
    for interdit in [
        ".unwrap(",
        ".expect(",
        "panic!",
        "unsafe",
        "std::time::Instant",
        "Instant::now",
        "SystemTime",
        "rand::",
        "std::net",
        "TcpStream",
        "UdpSocket",
        "reqwest",
        "std::fs",
    ] {
        assert_eq!(
            u8::from(code.contains(interdit)),
            0,
            "gba-app ne doit pas introduire {interdit} dans le noyau déterministe"
        );
    }
}
