//! Contrats TDD — sprites OAM et compositing par scanline (S3-03, vague W4).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : **GBATEK**. RAM OAM à
//! `0x07000000`, 128 entrées de 8 octets : ATTR0 (Y, forme, mode, 4/8 bpp),
//! ATTR1 (X, taille), ATTR2 (tuile, priorité 0-3, banque de palette OBJ 0-15),
//! ATTR3 (matrice affine, inutilisée en mode normal). Tuile OBJ 4bpp 8×8 =
//! 32 octets à `0x06010000 + 32 × tuile` ; palette OBJ à `0x05000200 +
//! 32 × banque`, demi-mots RGB555 little-endian, index 0 transparent.
//! `DISPCNT` bit 12 active l'affichage des objets ; la priorité **0** est la
//! plus haute (GBATEK : les objets de priorité faible sont dessinés en premier).
//!
//! Rédigés avant toute implémentation, ces contrats sont restés
//! `#[ignore = "WIP"]` jusqu'à la branche `feat/ppu-sprites` : seul le retrait
//! de l'attribut est alors autorisé, aucune assertion n'est à modifier.
//!
//! Depuis la livraison, les contrats sont armés et verts : l'attribut a déjà
//! été retiré, sans modifier la moindre vérification.
//!
//! ## Révision F2 (PR A de la vague W5, décision du Chef de Projet)
//!
//! Un contrat 8bpp est ajouté d'après GBATEK (« LCD OBJ — OAM Attributes ») :
//! ATTR0 bit 13 sélectionne 256 couleurs, une tuile OBJ occupe alors 64 octets,
//! et le numéro de tuile de ATTR2 est compté en unités 4bpp — le pas entre deux
//! tuiles 8bpp est donc **2**. En mapping 2D (DISPCNT bit 6 = 0), les quatre
//! tuiles d'un sprite 16×16 sont 04h/06h puis 24h/26h ; en mapping 1D
//! (bit 6 = 1), elles sont 04h/06h puis 08h/0Ah. Aucune assertion existante
//! n'est modifiée ni supprimée.

use gba_core::constants::{SCREEN_HEIGHT, SCREEN_WIDTH};
use gba_ppu::Ppu;

const ENTREE_OAM: usize = 2;
const SPRITE_X: u16 = 24;
const SPRITE_Y: u16 = 8;
const TUILLE: u16 = 3;
const BANQUE: u16 = 5;
const PRIORITE: u16 = 2;
/// `DISPCNT` bit 12 (GBATEK « OBJ Display »).
const DISPCNT_OBJ_ON: u16 = 0x1000;
/// `0x06010000 − 0x06000000` : base des tuiles OBJ dans la VRAM du PPU.
const VRAM_OBJ: usize = 0x1_0000;
/// `0x05000200` : première banque de palette OBJ dans la RAM de palette.
const PALETTE_OBJ: usize = 0x0200;
/// Couleur de fond (index 0 de la palette BG).
const FOND: u16 = 0x7FFF;
const C5: u16 = 0x001F;
const C6: u16 = 0x0010;
const C9: u16 = 0x03E0;
const C10: u16 = 0x7C00;
const C12: u16 = 0x7C20;
const C15: u16 = 0x0400;
/// GBATEK : ATTR0 bit 13 = 256 couleurs (8bpp) au lieu de 16 (4bpp).
const ATTR0_8BPP: u16 = 0x2000;
/// GBATEK : DISPCNT bit 6 = 1 → tuiles OBJ en mapping 1D, 0 → mapping 2D.
const DISPCNT_OBJ_1D: u16 = 0x0040;
/// GBATEK : une tuile 8bpp 8×8 = 64 octets = deux emplacements 4bpp de 32.
const OCTETS_TUILE_8BPP: usize = 64;
/// Numéro de tuile de départ (04h) exprimé en unités 4bpp (GBATEK 8bpp).
const TUILLE_8BPP_BASE: u16 = 0x0004;

/// Écrit des octets dans une tranche sans indexation non bornée.
fn ecrire_octets(cible: &mut [u8], base: usize, valeurs: &[u8]) {
    for (emplacement, &valeur) in cible.iter_mut().skip(base).zip(valeurs) {
        *emplacement = valeur;
    }
}

/// Écrit un demi-mot little-endian (format natif GBATEK de la VRAM/OAM/palette).
fn ecrire_demi_mot(cible: &mut [u8], base: usize, valeur: u16) {
    let bas = u8::try_from(valeur & 0x00FF).unwrap_or_default();
    let haut = u8::try_from((valeur >> 8) & 0x00FF).unwrap_or_default();
    ecrire_octets(cible, base, &[bas, haut]);
}

fn lire_demi_mot(memoire: &[u8], base: usize) -> u16 {
    let bas = u16::from(memoire.get(base).copied().unwrap_or_default());
    let haut = u16::from(memoire.get(base + 1).copied().unwrap_or_default());
    bas | (haut << 8)
}

fn ecrire_couleur(palette: &mut [u8], index: usize, couleur: u16) {
    ecrire_demi_mot(palette, 2 * index, couleur);
}

fn pixel(scanline: &[u16], x: usize) -> u16 {
    scanline.get(x).copied().unwrap_or_default()
}

/// Fond uniforme : carte BG0 vide (tuile 0, tous les dots à l'index 0) et
/// couleur de fond. Le mode 0 est déjà livré par `tests/ppu_mode0.rs`.
fn preparer_fond(ppu: &mut Ppu) {
    ppu.set_mode(0);
    ppu.set_bg0_control(0x0000);
    ecrire_couleur(ppu.palette_mut(), 0, FOND);
}

/// Écrit une entrée OAM GBATEK 8×8 4bpp normale et sa tuile OBJ de 32 octets.
/// ATTR0 = Y (bits 0-7), ATTR1 = X (bits 0-8) + taille 8×8 (bits 14-15 = 0),
/// ATTR2 = tuile (bits 0-9) | priorité (bits 10-11) | banque (bits 12-15).
fn preparer_sprite(
    ppu: &mut Ppu,
    entree: usize,
    coordonnees: (u16, u16),
    tuile: u16,
    banque: u16,
    priorite: u16,
    dots: &[u8],
) {
    let (x, y) = coordonnees;
    let base = entree * 8;
    ecrire_demi_mot(ppu.oam_mut(), base, y & 0x00FF);
    ecrire_demi_mot(ppu.oam_mut(), base + 2, x & 0x01FF);
    let attr2 = (tuile & 0x03FF) | ((priorite & 0x03) << 10) | ((banque & 0x0F) << 12);
    ecrire_demi_mot(ppu.oam_mut(), base + 4, attr2);
    ecrire_demi_mot(ppu.oam_mut(), base + 6, 0);
    ppu.set_dispcnt((ppu.dispcnt() & !DISPCNT_OBJ_ON) | DISPCNT_OBJ_ON);

    ecrire_octets(ppu.vram_mut(), VRAM_OBJ + usize::from(tuile) * 32, dots);
}

fn ecrire_palette_obj(ppu: &mut Ppu, banque: u16, paires: &[(usize, u16)]) {
    for &(index, couleur) in paires {
        // `PALETTE_OBJ / 2` = 256 entrées BG avant la première entrée OBJ.
        let global = PALETTE_OBJ / 2 + 16 * usize::from(banque) + index;
        ecrire_couleur(ppu.palette_mut(), global, couleur);
    }
}

/// Écrit une entrée OAM 16×16 8bpp (ATTR0 bit 13) et quatre tuiles de 64
/// octets. Les numéros de tuile sont ceux de ATTR2, comptés en unités 4bpp :
/// l'adresse VRAM d'une tuile 8bpp est `0x06010000 + 32 × numero`.
fn preparer_sprite_8bpp(
    ppu: &mut Ppu,
    entree: usize,
    coordonnees: (u16, u16),
    tuile_base: u16,
    banque: u16,
    priorite: u16,
    tuiles: [(u16, u8); 4],
) {
    let (x, y) = coordonnees;
    let base = entree * 8;
    // ATTR0 : Y (bits 0-7), 256 couleurs (bit 13), forme carrée (bits 14-15 = 0).
    ecrire_demi_mot(ppu.oam_mut(), base, (y & 0x00FF) | ATTR0_8BPP);
    // ATTR1 : X (bits 0-8), taille 16×16 (bits 14-15 = 1).
    ecrire_demi_mot(ppu.oam_mut(), base + 2, (x & 0x01FF) | (1 << 14));
    let attr2 = (tuile_base & 0x03FF) | ((priorite & 0x03) << 10) | ((banque & 0x0F) << 12);
    ecrire_demi_mot(ppu.oam_mut(), base + 4, attr2);
    ecrire_demi_mot(ppu.oam_mut(), base + 6, 0);
    ppu.set_dispcnt((ppu.dispcnt() & !DISPCNT_OBJ_ON) | DISPCNT_OBJ_ON);

    for &(numero, index) in &tuiles {
        let mut tuile = [0u8; OCTETS_TUILE_8BPP];
        tuile[0] = index;
        ecrire_octets(ppu.vram_mut(), VRAM_OBJ + usize::from(numero) * 32, &tuile);
    }
}

/// Palette OBJ 256 couleurs : GBATEK `0x05000200 + 2 × index`, sans banque.
fn ecrire_palette_obj_256(ppu: &mut Ppu, paires: &[(usize, u16)]) {
    for &(index, couleur) in paires {
        let global = PALETTE_OBJ / 2 + index;
        ecrire_couleur(ppu.palette_mut(), global, couleur);
    }
}

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires : seuls les usages réels sont vérifiés.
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
fn p0_entree_oam_gbatek_et_bit_12_de_dispcnt() {
    let mut ppu = Ppu::default();
    assert_eq!(
        ppu.oam().len(),
        128 * 8,
        "GBATEK : 128 entrées OAM de 8 octets"
    );

    preparer_sprite(
        &mut ppu,
        ENTREE_OAM,
        (SPRITE_X, SPRITE_Y),
        TUILLE,
        BANQUE,
        PRIORITE,
        &[0x95, 0xFA, 0x00, 0x00],
    );

    let base = ENTREE_OAM * 8;
    assert_eq!(
        lire_demi_mot(ppu.oam(), base),
        SPRITE_Y,
        "ATTR0 bits 0-7 = coordonnée Y du sprite"
    );
    assert_eq!(
        lire_demi_mot(ppu.oam(), base + 2),
        SPRITE_X,
        "ATTR1 bits 0-8 = coordonnée X du sprite"
    );
    let attendu_attr2 = (TUILLE & 0x03FF) | ((PRIORITE & 0x03) << 10) | ((BANQUE & 0x0F) << 12);
    assert_eq!(
        lire_demi_mot(ppu.oam(), base + 4),
        attendu_attr2,
        "ATTR2 doit porter tuile {TUILLE}, banque OBJ {BANQUE} et priorité {PRIORITE}"
    );
    assert_eq!(
        lire_demi_mot(ppu.oam(), base + 6),
        0,
        "ATTR3 (matrice affine) reste nulle pour un sprite normal 8×8"
    );

    ppu.set_dispcnt(0x0003 | DISPCNT_OBJ_ON);
    assert_eq!(
        ppu.dispcnt() & DISPCNT_OBJ_ON,
        DISPCNT_OBJ_ON,
        "DISPCNT bit 12 active les objets"
    );
    ppu.set_dispcnt(0x0003);
    assert_eq!(
        ppu.dispcnt() & DISPCNT_OBJ_ON,
        0,
        "DISPCNT bit 12 à 0 masque les objets"
    );
}

#[test]
fn p1_sprite_opaque_remplace_le_fond_sur_ses_pixels() {
    let mut ppu = Ppu::default();
    preparer_fond(&mut ppu);
    // GBATEK 4bpp : nibble bas à gauche, nibble haut à droite. Les nibbles
    // 5, 9, 10, 15 donnent les octets 0x95 et 0xFA.
    preparer_sprite(
        &mut ppu,
        0,
        (SPRITE_X, SPRITE_Y),
        TUILLE,
        BANQUE,
        PRIORITE,
        &[0x95, 0xFA, 0x00, 0x00],
    );
    ecrire_palette_obj(&mut ppu, BANQUE, &[(5, C5), (9, C9), (10, C10), (15, C15)]);

    let scanline = ppu.render_scanline(SPRITE_Y);
    assert_eq!(
        scanline.len(),
        usize::from(SCREEN_WIDTH),
        "une scanline rendue comporte 240 demi-mots RGB555"
    );
    let attendu = [C5, C9, C10, C15];
    for (decalage, couleur) in attendu.iter().enumerate() {
        assert_eq!(
            pixel(&scanline, usize::from(SPRITE_X) + decalage),
            *couleur,
            "le dot {decalage} du sprite opaque doit remplacer le fond"
        );
    }
    assert_eq!(
        pixel(&scanline, 0),
        FOND,
        "hors du sprite, la couche de fond reste visible"
    );
    assert_eq!(
        pixel(
            ppu.framebuffer(),
            usize::from(SPRITE_Y) * usize::from(SCREEN_WIDTH) + usize::from(SPRITE_X)
        ),
        C5,
        "la ligne compositée doit être écrite dans le framebuffer pré-alloué"
    );
}

#[test]
fn p2_index_zero_du_sprite_est_transparent() {
    let mut ppu = Ppu::default();
    preparer_fond(&mut ppu);
    // Octet 0x60 = nibbles [0, 6] : le premier dot est transparent.
    preparer_sprite(
        &mut ppu,
        0,
        (SPRITE_X, SPRITE_Y),
        TUILLE,
        BANQUE,
        PRIORITE,
        &[0x60, 0x00, 0x00, 0x00],
    );
    ecrire_palette_obj(&mut ppu, BANQUE, &[(6, C6)]);

    let scanline = ppu.render_scanline(SPRITE_Y);
    assert_eq!(
        pixel(&scanline, usize::from(SPRITE_X)),
        FOND,
        "l'index 0 d'une tuile OBJ est transparent : le fond reste visible"
    );
    assert_eq!(
        pixel(&scanline, usize::from(SPRITE_X) + 1),
        C6,
        "l'index 6 du sprite est opaque et doit être affiché"
    );
    assert_eq!(
        pixel(&scanline, usize::from(SPRITE_X) + 2),
        FOND,
        "l'index 0 suivant doit lui aussi rester transparent"
    );
}

#[test]
fn p3_priorite_gbatek_zero_lemporte_sur_trois() {
    let mut ppu = Ppu::default();
    preparer_fond(&mut ppu);
    // Entrée 0 : priorité 3 (faible), tuile 3, dot index 2.
    preparer_sprite(
        &mut ppu,
        0,
        (SPRITE_X, SPRITE_Y),
        3,
        BANQUE,
        3,
        &[0x02, 0, 0, 0],
    );
    ecrire_palette_obj(&mut ppu, BANQUE, &[(2, C5)]);
    // Entrée 1 : priorité 0 (plus haute), tuile 4, dot index 3, même position.
    preparer_sprite(
        &mut ppu,
        1,
        (SPRITE_X, SPRITE_Y),
        4,
        BANQUE,
        0,
        &[0x03, 0, 0, 0],
    );
    ecrire_palette_obj(&mut ppu, BANQUE, &[(3, C10)]);

    let scanline = ppu.render_scanline(SPRITE_Y);
    assert_eq!(
        pixel(&scanline, usize::from(SPRITE_X)),
        C10,
        "la priorité 0 (plus haute selon GBATEK) doit recouvrir la priorité 3"
    );
    assert_ne!(
        pixel(&scanline, usize::from(SPRITE_X)),
        C5,
        "la couleur du sprite de priorité 3 ne doit pas rester visible au recouvrement"
    );
}

#[test]
fn p4_sprite_hors_ecran_est_ignore() {
    let mut ppu = Ppu::default();
    preparer_fond(&mut ppu);
    preparer_sprite(
        &mut ppu,
        0,
        (SPRITE_X, SPRITE_Y),
        TUILLE,
        BANQUE,
        PRIORITE,
        &[0x95, 0xFA, 0x00, 0x00],
    );
    ecrire_palette_obj(&mut ppu, BANQUE, &[(5, C5)]);
    let visible = ppu.render_scanline(SPRITE_Y);
    assert_eq!(
        pixel(&visible, usize::from(SPRITE_X)),
        C5,
        "préalable : le même sprite est bien visible à X = {SPRITE_X}"
    );

    // GBATEK : ATTR1 X est sur 9 bits (0-511) ; 500 est hors de l'écran 240.
    ecrire_demi_mot(ppu.oam_mut(), 2, 500);
    let ligne = ppu.render_scanline(SPRITE_Y);
    assert_eq!(
        u8::from(ligne.iter().all(|&couleur| couleur == FOND)),
        1,
        "un sprite entièrement hors de l'écran ne doit peindre aucun pixel"
    );

    // Attr0 Y est sur 8 bits (0-255) ; 200 est sous les 160 lignes visibles.
    ecrire_demi_mot(ppu.oam_mut(), 4, SPRITE_X);
    ecrire_demi_mot(ppu.oam_mut(), 0, 200);
    let ligne_visible = ppu.render_scanline(SPRITE_Y);
    assert_eq!(
        u8::from(ligne_visible.iter().all(|&couleur| couleur == FOND)),
        1,
        "un sprite situé sous la zone visible ne doit pas apparaître sur une ligne visible"
    );
    assert_eq!(
        ppu.render_scanline(SCREEN_HEIGHT).len(),
        usize::from(SCREEN_WIDTH),
        "une ligne hors écran reste bornée et rend une ligne de 240 pixels"
    );
}

#[test]
fn p5_garde_serde_framebuffer_pre_alloue_et_source_saine() {
    let mut ppu = Ppu::default();
    preparer_fond(&mut ppu);
    preparer_sprite(
        &mut ppu,
        0,
        (SPRITE_X, SPRITE_Y),
        TUILLE,
        BANQUE,
        PRIORITE,
        &[0x95, 0xFA, 0x00, 0x00],
    );
    ecrire_palette_obj(&mut ppu, BANQUE, &[(5, C5), (9, C9), (10, C10), (15, C15)]);

    let pointeur = ppu.framebuffer().as_ptr();
    let _ = ppu.render_scanline(SPRITE_Y);
    assert_eq!(
        ppu.framebuffer().as_ptr(),
        pointeur,
        "le rendu d'une ligne ne doit pas réallouer le framebuffer pré-alloué"
    );
    assert_eq!(
        ppu.framebuffer().len(),
        usize::from(SCREEN_WIDTH) * usize::from(SCREEN_HEIGHT),
        "le framebuffer conserve exactement 240 × 160 demi-mots"
    );

    let oam_avant = ppu.oam().to_vec();
    let vram_avant = ppu.vram().to_vec();
    let palette_avant = ppu.palette().to_vec();
    let dispcnt_avant = ppu.dispcnt();
    let serialisation = serde_json::to_string(&ppu);
    assert!(
        serialisation.is_ok(),
        "Ppu doit rester sérialisable en JSON (Time-Travel)"
    );
    let Ok(json) = serialisation else {
        return;
    };
    let restauration = serde_json::from_str::<Ppu>(&json);
    assert!(
        restauration.is_ok(),
        "Ppu doit rester désérialisable en JSON"
    );
    let Ok(restauree) = restauration else {
        return;
    };
    assert_eq!(
        restauree.oam(),
        oam_avant.as_slice(),
        "l'aller-retour doit conserver l'OAM"
    );
    assert_eq!(
        restauree.vram(),
        vram_avant.as_slice(),
        "l'aller-retour doit conserver la VRAM OBJ"
    );
    assert_eq!(
        restauree.palette(),
        palette_avant.as_slice(),
        "l'aller-retour doit conserver la RAM de palette OBJ"
    );
    assert_eq!(
        restauree.dispcnt(),
        dispcnt_avant,
        "l'aller-retour doit conserver DISPCNT (bit 12)"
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
        "#[serde(skip)]",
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

/// Révision F2 (W5) : en 256 couleurs, le numéro de tuile GBATEK est compté en
/// unités 4bpp (pas de 2). On vérifie les deux tuiles hautes et les deux tuiles
/// basses dans les deux mappings, ainsi que la transparence de l'index 0.
#[test]
fn p6_sprite_8bpp_pas_de_tuile_2_en_2d_et_en_1d() {
    let mut ppu = Ppu::default();
    preparer_fond(&mut ppu);
    ecrire_palette_obj_256(
        &mut ppu,
        &[(5, C5), (9, C9), (10, C10), (12, C12), (15, C15)],
    );

    // Mapping 2D (DISPCNT bit 6 = 0) : 04h/06h sur la première ligne de tuiles,
    // 24h/26h (= 04h + 32, 06h + 32) sur la seconde (GBATEK).
    ppu.set_dispcnt(ppu.dispcnt() & !DISPCNT_OBJ_1D);
    preparer_sprite_8bpp(
        &mut ppu,
        0,
        (SPRITE_X, SPRITE_Y),
        TUILLE_8BPP_BASE,
        BANQUE,
        PRIORITE,
        [(0x04, 5), (0x06, 10), (0x24, 15), (0x26, 12)],
    );
    assert_eq!(
        lire_demi_mot(ppu.oam(), 0) & ATTR0_8BPP,
        ATTR0_8BPP,
        "ATTR0 bit 13 doit sélectionner 256 couleurs (8bpp)"
    );
    let haut_2d = ppu.render_scanline(SPRITE_Y);
    assert_eq!(
        pixel(&haut_2d, usize::from(SPRITE_X)),
        C5,
        "2D : le premier dot de la tuile 04h (index 5) doit être opaque"
    );
    assert_eq!(
        pixel(&haut_2d, usize::from(SPRITE_X) + 8),
        C10,
        "2D : le premier dot de la tuile 06h (index 10) doit être distinct de 04h"
    );
    assert_eq!(
        pixel(&haut_2d, usize::from(SPRITE_X) + 1),
        FOND,
        "8bpp : l'index 0 de la tuile 04h reste transparent"
    );
    let bas_2d = ppu.render_scanline(SPRITE_Y + 8);
    assert_eq!(
        pixel(&bas_2d, usize::from(SPRITE_X)),
        C15,
        "2D : la seconde ligne utilise 24h, pas 06h (pas de tuile 2)"
    );
    assert_eq!(
        pixel(&bas_2d, usize::from(SPRITE_X) + 8),
        C12,
        "2D : la seconde ligne utilise 26h, distincte de 24h"
    );

    // Mapping 1D (DISPCNT bit 6 = 1) : 04h/06h puis 08h/0Ah (GBATEK).
    ppu.set_dispcnt((ppu.dispcnt() & !DISPCNT_OBJ_1D) | DISPCNT_OBJ_1D);
    preparer_sprite_8bpp(
        &mut ppu,
        0,
        (SPRITE_X, SPRITE_Y),
        TUILLE_8BPP_BASE,
        BANQUE,
        PRIORITE,
        [(0x04, 5), (0x06, 10), (0x08, 9), (0x0A, 12)],
    );
    let haut_1d = ppu.render_scanline(SPRITE_Y);
    assert_eq!(
        pixel(&haut_1d, usize::from(SPRITE_X)),
        C5,
        "1D : le premier dot de la tuile 04h (index 5) doit être opaque"
    );
    assert_eq!(
        pixel(&haut_1d, usize::from(SPRITE_X) + 8),
        C10,
        "1D : le premier dot de la tuile 06h (index 10) doit être distinct de 04h"
    );
    assert_eq!(
        pixel(&haut_1d, usize::from(SPRITE_X) + 1),
        FOND,
        "8bpp : l'index 0 reste transparent en mapping 1D"
    );
    let bas_1d = ppu.render_scanline(SPRITE_Y + 8);
    assert_eq!(
        pixel(&bas_1d, usize::from(SPRITE_X)),
        C9,
        "1D : la seconde ligne utilise 08h, pas 06h (pas de tuile 2)"
    );
    assert_eq!(
        pixel(&bas_1d, usize::from(SPRITE_X) + 8),
        C12,
        "1D : la seconde ligne utilise 0Ah, distincte de 08h"
    );
}
