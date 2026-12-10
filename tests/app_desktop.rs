//! Contrats TDD — noyau applicatif déterministe (S3-05, vague W5).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : **GBATEK** via les constantes
//! de `gba-core` — 1232 cycles par scanline, 228 scanlines par frame, 160
//! lignes visibles et un écran de 240 × 160 demi-mots RGB555. Le temps est
//! **injecté** par `advance_cycles` : aucune horloge système, aucun aléa,
//! aucune allocation par scanline.
//!
//! Le crate racine ne déclare pas encore `gba-app` en dépendance de test
//! (`Cargo.toml` appartient à `@architect`) : l'amorce est donc incluse depuis
//! sa source par `#[path]`, sans aucun changement hors de `tests/`. Lorsque la
//! dépendance sera déclarée, il suffira de remplacer cette inclusion par
//! `use gba_app::App`, sans toucher aux assertions ci-dessous.
//!
//! Contrats rédigés avant l'implémentation : ils sont restés sous attribut
//! `WIP` jusqu'à la branche `feat/app-core`, qui les a armés. Ils sont verts
//! depuis la livraison (attribut déjà retiré).

// L'amorce est un crate autonome : ses items `pub` sont volontairement publics
// dans `gba-app`, mais inclus ici comme module privé du binaire de test.
#[allow(unreachable_pub)]
#[path = "../crates/gba-app/src/lib.rs"]
mod app_stub;

use app_stub::App;
use gba_core::constants::{
    CYCLES_PER_SCANLINE, SCANLINES_PER_FRAME, SCREEN_HEIGHT, SCREEN_WIDTH, VISIBLE_SCANLINES,
};
use gba_ppu::Ppu;
use serde_json::json;

/// RGB555 blanc, valeur purement d'observation — aucune ancre de suite de
/// référence, aucun compteur de verdict.
const COULEUR_FOND: u16 = 0x7FFF;
/// GBATEK `KEYINPUT` : bits 3 et 9, sans privilégier la touche A (bit 0).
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

/// Retire les commentaires TOML (`#`), qui documentent les dépendances GUI
/// différées à W6 sans les activer.
fn sans_commentaires_toml(source: &str) -> String {
    source
        .lines()
        .filter(|ligne| !ligne.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Construit une `App` par désérialisation avec une couleur de fond connue :
/// l'amorce n'expose pas de mutateur sur son `Ppu`, mais son état est
/// sérialisable (Time-Travel). Un échec donne une `App` neutre, ce qui fait
/// échouer les assertions naturellement, sans aucune panique.
fn app_avec_fond(couleur: u16) -> App {
    let mut palette = vec![0u8; 1024];
    palette[0] = u8::try_from(couleur & 0x00FF).unwrap_or_default();
    palette[1] = u8::try_from((couleur >> 8) & 0x00FF).unwrap_or_default();
    let valeur = json!({
        "ppu": {
            "vram": vec![0u8; 0x1_8000],
            "framebuffer": vec![0u16; usize::from(SCREEN_WIDTH) * usize::from(SCREEN_HEIGHT)],
            "mode": 0,
            "bg0_cnt": 0,
            "bg0_x": 0,
            "bg0_y": 0,
            "palette": palette,
            "oam": vec![0u8; 128 * 8],
            "dispcnt": 3,
        },
        "cycle_remainder": 0,
        "frame_count": 0,
        "keypad": 0,
    });
    serde_json::from_value(valeur).unwrap_or_default()
}

/// C1 — cadencement dérivé de GBATEK : l'accumulateur consomme des scanlines
/// entières, compte les frames complètes et conserve le reste entre deux
/// appels (ni perte, ni double comptage).
#[test]
fn app_accumule_les_scanlines_et_les_frames_sans_perte() {
    let mut app = App::new();

    // Dérivation GBATEK : 1232 cycles = 960 cycles de HDraw + 272 cycles de
    // HBlank, soit exactement une scanline. Le reste est la fraction de la
    // scanline en cours **non encore consommée** : après 1232 cycles il est
    // nul, jamais une scanline entière déjà rendue (qui compterait la ligne
    // deux fois et produirait 229 lignes par frame au lieu de 228).
    app.advance_cycles(CYCLES_PER_SCANLINE);
    assert_eq!(
        app.cycle_remainder(),
        0,
        "GBATEK : 1232 cycles (960 HDraw + 272 HBlank) consomment une scanline entière ; reste 0"
    );
    assert_eq!(
        app.frame_count(),
        0,
        "une seule scanline ne complète pas une frame"
    );

    app.advance_cycles(CYCLES_PER_SCANLINE * u64::from(SCANLINES_PER_FRAME - 1));
    assert_eq!(
        app.frame_count(),
        1,
        "GBATEK : 228 × 1232 cycles = une frame complète"
    );
    assert_eq!(
        app.cycle_remainder(),
        0,
        "une frame exacte ne laisse aucun cycle résiduel"
    );

    let reste = CYCLES_PER_SCANLINE - 1;
    app.advance_cycles(reste);
    assert_eq!(
        app.cycle_remainder(),
        reste,
        "un reste inférieur à une scanline doit être conservé"
    );
    let frames = app.frame_count();
    app.advance_cycles(1);
    assert_eq!(
        app.cycle_remainder(),
        0,
        "le reste repris à l'appel suivant complète exactement une scanline"
    );
    assert_eq!(
        app.frame_count(),
        frames,
        "une scanline supplémentaire ne fait pas encore une frame"
    );
    // Après le cycle repris, une scanline est déjà écoulée dans la frame :
    // il en reste 227 (228 − 1) pour la compléter (GBATEK, accumulateur linéaire).
    app.advance_cycles(CYCLES_PER_SCANLINE * u64::from(SCANLINES_PER_FRAME - 1));
    assert_eq!(
        app.frame_count(),
        frames + 1,
        "les scanlines suivantes, avec le reste repris, complètent la frame"
    );
    assert_eq!(
        app.cycle_remainder(),
        0,
        "aucun double comptage du reste entre les appels"
    );
}

/// C2 — framebuffer : les 160 lignes visibles sont écrites via
/// `Ppu::render_scanline` ; les 68 lignes de VBlank/HBlank laissent le tampon
/// inchangé. La référence est produite par le PPU lui-même, pas par une
/// couleur codée en dur dans l'application.
#[test]
fn app_framebuffer_lignes_visibles_et_hblank() {
    let mut app = app_avec_fond(COULEUR_FOND);
    let pixels = usize::from(SCREEN_WIDTH) * usize::from(SCREEN_HEIGHT);
    assert_eq!(
        app.framebuffer().len(),
        pixels,
        "le framebuffer RGB555 est pré-alloué à 240 × 160 demi-mots"
    );

    let mut reference = Ppu::default();
    reference.set_mode(0);
    reference.palette_mut()[0] = u8::try_from(COULEUR_FOND & 0x00FF).unwrap_or_default();
    reference.palette_mut()[1] = u8::try_from(COULEUR_FOND >> 8).unwrap_or_default();
    let ligne_reference = reference.render_scanline(0);

    app.advance_cycles(CYCLES_PER_SCANLINE * u64::from(VISIBLE_SCANLINES));
    let apres_dessin = app.framebuffer().to_vec();
    for y in 0..usize::from(VISIBLE_SCANLINES) {
        let debut = y * usize::from(SCREEN_WIDTH);
        assert_eq!(
            apres_dessin[debut], COULEUR_FOND,
            "le premier pixel de la ligne visible {y} doit provenir du rendu PPU"
        );
        assert_eq!(
            &apres_dessin[debut..debut + usize::from(SCREEN_WIDTH)],
            ligne_reference.as_slice(),
            "la ligne visible {y} doit être écrite via Ppu::render_scanline"
        );
    }
    assert_eq!(
        app.cycle_remainder(),
        0,
        "160 scanlines entières ne laissent aucun reste"
    );

    app.advance_cycles(CYCLES_PER_SCANLINE * u64::from(SCANLINES_PER_FRAME - VISIBLE_SCANLINES));
    assert_eq!(
        app.framebuffer(),
        apres_dessin.as_slice(),
        "les lignes de HBlank/VBlank ne doivent pas modifier le framebuffer"
    );
    assert_eq!(
        app.frame_count(),
        1,
        "160 lignes visibles + 68 lignes de HBlank forment une frame"
    );
}

/// C3 — clavier et hooks : le masque `KEYINPUT` est conservé et l'état complet
/// de `App` (frames, reste de cycles, clavier) survit à un aller-retour serde.
#[test]
fn app_clavier_et_aller_retour_serde_preservent_letat() {
    let mut app = App::new();
    app.set_keypad(MASQUE_CLAVIER);
    assert_eq!(
        app.keypad_state(),
        MASQUE_CLAVIER,
        "set_keypad doit conserver le masque KEYINPUT {MASQUE_CLAVIER:#06x}"
    );

    app.advance_cycles(CYCLES_PER_SCANLINE * 2 + 17);
    let avant = (app.frame_count(), app.cycle_remainder(), app.keypad_state());
    assert_eq!(
        avant.1, 17,
        "deux scanlines complètes doivent laisser un reste de 17 cycles"
    );

    let serialisation = serde_json::to_string(&app);
    assert!(
        serialisation.is_ok(),
        "App doit rester sérialisable en JSON (Time-Travel)"
    );
    let Ok(texte) = serialisation else {
        return;
    };
    let restauration = serde_json::from_str::<App>(&texte);
    assert!(
        restauration.is_ok(),
        "App doit rester désérialisable en JSON"
    );
    let Ok(restauree) = restauration else {
        return;
    };
    assert_eq!(
        (
            restauree.frame_count(),
            restauree.cycle_remainder(),
            restauree.keypad_state()
        ),
        avant,
        "l'aller-retour serde doit préserver frames, reste de cycles et clavier"
    );
}

/// C4 — garde de non-régression : W6 autorise `eframe` au workspace et dans
/// `gba-app` (S3-06) ; `egui` direct reste interdit. `cpal` est admis
/// uniquement dans `gba-app`, comme paquet optionnel derrière la feature
/// `audio` (révision QA sous porte humaine G0, amendée en révision QA sous
/// porte humaine G1 : feature activée par défaut). Le noyau reste déterministe
/// et sans panique.
#[test]
fn app_garde_dependances_et_code_sans_horloge_ni_panique() {
    // Révision QA sous porte humaine G0 (F4), amendée en révision QA sous
    // porte humaine G1 : `cpal` est admis uniquement dans `gba-app`, comme
    // dépendance optionnelle littérale derrière la feature `audio`, désormais
    // activée par défaut (`default = ["audio"]`).
    for chemin in ["Cargo.toml", "crates/gba-app/Cargo.toml"] {
        let manifeste = sans_commentaires_toml(&lire(chemin)).to_lowercase();
        for interdit in ["egui", "cpal"] {
            if interdit == "cpal" && chemin != "Cargo.toml" {
                continue;
            }
            assert_eq!(
                u8::from(manifeste.contains(interdit)),
                0,
                "aucune dépendance GUI différée ({interdit}) ne doit être activée dans {chemin}"
            );
        }
        assert_eq!(
            u8::from(manifeste.contains("eframe")),
            1,
            "eframe doit rester déclaré dans {chemin} (adaptateur GUI W6)"
        );
        if chemin == "crates/gba-app/Cargo.toml" {
            assert_eq!(
                u8::from(
                    !(manifeste.contains("cpal = { version = \"0.15.3\", optional = true }")
                        && manifeste.contains("audio = [\"dep:cpal\"]"))
                ),
                0,
                "gba-app n'admet cpal que comme dépendance optionnelle littérale derrière la feature `audio`"
            );
            assert_eq!(
                u8::from(manifeste.contains("default = [\"audio\"]")),
                1,
                "révision QA sous porte humaine G1 : la feature `audio` est activée par défaut dans gba-app"
            );
            assert_eq!(
                u8::from(manifeste.contains("sortie_audio")),
                0,
                "aucun alias de paquet résiduel `sortie_audio` ne doit rester dans gba-app"
            );
        }
    }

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
            "gba-app ne doit pas introduire {interdit} dans le noyau applicatif"
        );
    }
    assert_eq!(
        u8::from(code.contains("serde::Serialize") && code.contains("serde::Deserialize")),
        1,
        "l'état complet de App doit dériver Serialize et Deserialize (Time-Travel)"
    );
}
