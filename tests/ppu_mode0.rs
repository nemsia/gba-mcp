//! Contrats TDD — rendu **mode 0** d'une scanline (S3-02, vague W3).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : **GBATEK** — tuiles 4bpp
//! 8×8, `BG0CNT` (base de tuiles / de screen, 16 couleurs), entrées de la
//! carte de fond (numéro de tuile + banque de palette), RAM de palette RGB555
//! little-endian et registres `BG0HOFS`/`BG0VOFS`.
//!
//! Rédigés avant toute implémentation, ces contrats sont restés
//! `#[ignore = "WIP"]` jusqu'à la branche `feat/ppu-mode0` : seul le retrait
//! de l'attribut est alors autorisé, aucune assertion n'est à modifier.
//!
//! Depuis la livraison, les contrats sont armés et verts : l'attribut a déjà
//! été retiré, sans modifier la moindre vérification.

use gba_core::constants::{SCREEN_HEIGHT, SCREEN_WIDTH};
use gba_ppu::Ppu;

/// Pixel mode 3 servant de témoin : en mode 0, ces octets sont des données de
/// tuiles et ne doivent pas être recopiés tels quels dans le framebuffer.
const X_TEMOIN: u16 = 12;
const Y: u16 = 34;

/// Couleurs RGB555 choisies distinctes pour rendre l'indexation observable.
const FOND: u16 = 0x7FFF; // palette bank 0, index 0 (couleur de fond)
const P1: u16 = 0x001F; // palette bank 3, index 1
const P2: u16 = 0x03E0; // palette bank 3, index 2
const P15: u16 = 0x7C00; // palette bank 3, index 15
const ATTENDU: [u16; 4] = [FOND, P1, P2, P15];

/// Décalage octet d'un pixel en mode 3 (GBATEK) : `2 * (y * 240 + x)`.
fn decalage_mode3(x: u16, y: u16) -> usize {
    2 * (usize::from(y) * usize::from(SCREEN_WIDTH) + usize::from(x))
}

/// Écrit des octets dans une tranche sans indexation non bornée.
fn ecrire_octets(cible: &mut [u8], base: usize, valeurs: &[u8]) {
    for (emplacement, &valeur) in cible.iter_mut().skip(base).zip(valeurs) {
        *emplacement = valeur;
    }
}

/// Écrit un demi-mot RGB555 little-endian dans la RAM de palette (GBATEK).
fn ecrire_couleur(palette: &mut [u8], index: usize, couleur: u16) {
    let bas = u8::try_from(couleur & 0x00FF).unwrap_or_default();
    let haut = u8::try_from((couleur >> 8) & 0x00FF).unwrap_or_default();
    ecrire_octets(palette, 2 * index, &[bas, haut]);
}

/// Scène GBATEK minimale : `BG0CNT = 0x0000` (base de tuiles 0, base de
/// screen 0, 4bpp, 32×32), entrée de carte `0x3001` (tuile 1, banque 3),
/// tuile 1 dont la première ligne vaut les nibble `0, 1, 2, 15`.
fn preparer_mode0(ppu: &mut Ppu) {
    ppu.set_mode(0);
    ppu.set_bg0_control(0x0000);

    // Entrée de la carte : tuile 1, banque de palette 3, little-endian.
    ecrire_octets(ppu.vram_mut(), 0, &[0x01, 0x30]);
    // Tuile 1 (32 octets en 4bpp) : ligne 0 = nibbles 0,1,2,15.
    // GBATEK : dans un octet 4bpp, le nibble bas est le pixel gauche et le
    // nibble haut le pixel droit ; 0x10 donne [0,1] et 0xF2 donne [2,15].
    ecrire_octets(ppu.vram_mut(), 32, &[0x10, 0xF2, 0x00, 0x00]);

    ecrire_couleur(ppu.palette_mut(), 0, FOND); // couleur de fond
    ecrire_couleur(ppu.palette_mut(), 3 * 16 + 1, P1);
    ecrire_couleur(ppu.palette_mut(), 3 * 16 + 2, P2);
    ecrire_couleur(ppu.palette_mut(), 3 * 16 + 15, P15);
}

/// Premiers pixels d'une ligne, sans indexation non bornée.
fn debut(scanline: &[u16], nombre: usize) -> Vec<u16> {
    (0..nombre)
        .map(|index| scanline.get(index).copied().unwrap_or_default())
        .collect()
}

/// Lit un fichier du dépôt ; un fichier absent donne une chaîne vide, jamais
/// une panique (garde de structure, même style que `tests/mem_bench.rs`).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires pour ne contrôler que le code (les commentaires
/// peuvent légitimement citer les interdits pour les documenter).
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

#[test]
fn m0_selection_du_mode_sans_toucher_au_framebuffer() {
    let mut ppu = Ppu::default();
    assert_eq!(
        ppu.mode(),
        3,
        "préalable : le reset GBATEK sélectionne le mode 3"
    );

    let framebuffer_avant = ppu.framebuffer().to_vec();
    ecrire_octets(ppu.vram_mut(), decalage_mode3(X_TEMOIN, Y), &[0x34, 0x12]);

    ppu.set_mode(0);
    assert_eq!(ppu.mode(), 0, "set_mode(0) doit être conservé dans l'état");
    assert_eq!(
        ppu.framebuffer(),
        framebuffer_avant.as_slice(),
        "set_mode(0) seul ne doit pas modifier le framebuffer"
    );

    let scanline = ppu.render_scanline(Y);
    assert_eq!(
        scanline.len(),
        usize::from(SCREEN_WIDTH),
        "une scanline rendue doit comporter 240 demi-mots"
    );
    assert_eq!(
        u8::from(
            scanline
                .get(usize::from(X_TEMOIN))
                .copied()
                .unwrap_or_default()
                != 0x1234
        ),
        1,
        "en mode 0, les octets écrits à l'emplacement mode 3 ne doivent pas être recopiés tels quels"
    );
}

#[test]
fn m0_tuile_4bpp_indexe_la_ram_de_palette() {
    let mut ppu = Ppu::default();
    preparer_mode0(&mut ppu);

    let scanline = ppu.render_scanline(0);
    assert_eq!(
        scanline.len(),
        usize::from(SCREEN_WIDTH),
        "une scanline mode 0 doit comporter 240 demi-mots"
    );
    assert_eq!(
        debut(&scanline, ATTENDU.len()),
        ATTENDU,
        "les nibbles 0,1,2,15 de la tuile 1 doivent donner fond/banque 3 index 1/2/15 en RGB555 little-endian"
    );
}

#[test]
fn m0_defilement_bg0_sans_reallocation_du_framebuffer() {
    let mut ppu = Ppu::default();
    preparer_mode0(&mut ppu);

    let pointeur_avant = ppu.framebuffer().as_ptr();
    let scanline_avant = ppu.render_scanline(0);
    assert_eq!(
        debut(&scanline_avant, 4),
        ATTENDU,
        "préalable : sans défilement, la ligne commence par la tuile 1"
    );

    // GBATEK : BG0HOFS décale l'échantillonnage de la carte de 2 pixels ;
    // l'écran x=0 lit alors le pixel 2 de la tuile, puis 3, puis la tuile 0.
    ppu.set_bg0_offset(2, 0);
    let scanline = ppu.render_scanline(0);
    let attendu_decale = [P2, P15, FOND, FOND];
    assert_eq!(
        debut(&scanline, attendu_decale.len()),
        attendu_decale,
        "BG0HOFS = 2 doit décaler la ligne rendue de deux pixels"
    );
    assert_eq!(
        ppu.framebuffer().len(),
        usize::from(SCREEN_WIDTH) * usize::from(SCREEN_HEIGHT),
        "le framebuffer doit conserver exactement 240 x 160 demi-mots"
    );
    assert_eq!(
        ppu.framebuffer().as_ptr(),
        pointeur_avant,
        "le défilement ne doit pas réallouer le framebuffer pré-alloué"
    );
    let ligne_framebuffer: Vec<u16> = (0..attendu_decale.len())
        .map(|index| ppu.framebuffer().get(index).copied().unwrap_or_default())
        .collect();
    assert_eq!(
        ligne_framebuffer,
        debut(&scanline, attendu_decale.len()),
        "la ligne décalée doit être écrite dans le framebuffer existant"
    );
}

#[test]
fn m0_garde_serde_et_source_saine() {
    let mut ppu = Ppu::default();
    preparer_mode0(&mut ppu);
    // GBATEK : BG0VOFS décale la ligne de carte lue ; VOFS = 0 conserve la
    // ligne 0 de la tuile. BG0HOFS = 3 décale l'échantillonnage horizontal :
    // l'écran x=0 lit le dot 3 (index 15), puis les dots de la tuile vide 0.
    ppu.set_bg0_offset(3, 0);

    let vram_avant = ppu.vram().to_vec();
    let palette_avant = ppu.palette().to_vec();
    let serialisation = serde_json::to_string(&ppu);
    assert!(
        serialisation.is_ok(),
        "Ppu doit rester sérialisable en JSON (Time-Travel)"
    );
    let Ok(json) = serialisation else {
        return;
    };
    let deserialisation = serde_json::from_str::<Ppu>(&json);
    assert!(deserialisation.is_ok(), "Ppu doit rester désérialisable");
    let Ok(mut restaure) = deserialisation else {
        return;
    };

    assert_eq!(restaure.mode(), 0, "l'aller-retour doit conserver le mode");
    assert_eq!(
        restaure.vram(),
        vram_avant.as_slice(),
        "l'aller-retour doit conserver la VRAM (tuiles et carte)"
    );
    assert_eq!(
        restaure.palette(),
        palette_avant.as_slice(),
        "l'aller-retour doit conserver la RAM de palette"
    );
    let attendu_restaure = [P15, FOND, FOND, FOND];
    assert_eq!(
        debut(&restaure.render_scanline(0), attendu_restaure.len()),
        attendu_restaure,
        "VOFS = 0 : après restauration, HOFS = 3 lit le dot 15 puis le fond"
    );

    let code = sans_commentaires(&lire("crates/gba-ppu/src/lib.rs"));
    for interdit in [
        ".unwrap(",
        ".expect(",
        "panic!",
        "std::time::Instant",
        "Instant::now",
        "rand::",
        "unsafe",
    ] {
        assert_eq!(
            u8::from(code.contains(interdit)),
            0,
            "gba-ppu ne doit pas introduire {interdit}"
        );
    }
    assert_eq!(
        u8::from(code.contains("serde::Serialize") && code.contains("serde::Deserialize")),
        1,
        "l'état du Ppu doit dériver Serialize et Deserialize"
    );
}
