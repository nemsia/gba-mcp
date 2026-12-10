//! Contrats TDD — le PPU doit lire VRAM, palette et OAM sur le **bus partagé**
//! (W13 / cadrage, suite de l'audit W12).
//!
//! Périmètre `@qa-reviewer`, branche `test/w13-ppu-contracts`. Fichier ajouté
//! AVANT l'implémentation : ses contrats sont restés `#[ignore = "WIP"]` et
//! devaient être Rouges pour la raison matérielle attendue, jamais pour une
//! erreur de compilation ou une fixture absente (état à la rédaction).
//!
//! Depuis la livraison, les contrats sont armés et verts : l'attribut a déjà
//! été retiré, sans modifier la moindre vérification.
//!
//! # Dérivation matérielle (GBATEK, aucune valeur d'oracle ni ancre de score)
//!
//! GBATEK « Internal Memory Map » : il existe **une seule** RAM de palette à
//! `05000000h-050003FFh` (1 Ko), **une seule** VRAM à `06000000h-06017FFFh`
//! (96 Ko utiles) et **une seule** OAM à `07000000h-070003FFh` (1 Ko). Le CPU
//! y écrit par `strh`/`str` ; le PPU doit y lire les mêmes octets au moment de
//! composer une scanline. Le registre `DISPCNT` bit 12 (`04000000h`) active
//! les objets ; ATTR0/ATTR1/ATTR2/ATTR3 occupent 8 octets par entrée OAM ; une
//! tuile OBJ 4bpp 8×8 occupe 32 octets à `06010000h + 32 × tuile`, ses dots
//! sont des nibbles (bas à gauche) indexant 16 couleurs RGB555 little-endian
//! dans la banque OBJ `05000200h + 32 × banque`.
//!
//! # Fait constaté à l'audit W12 (depuis corrigé)
//!
//! À l'audit W12, `MemoryMap` possédait bien les trois régions (les écritures
//! CPU y arrivaient) ; mais `Ppu` détenait ses **propres** `vram`, `palette` et
//! `oam` (vecteurs privés) et `render_scanline`, `composer_sprites` et
//! `rendre_mode0` lisaient ces copies. Aucune écriture CPU ne traversait donc
//! la frontière jusqu'au framebuffer : le rendu pouvait être correct en boucle
//! fermée (`tests/ppu_sprites.rs`) et complètement faux sur une ROM réelle. Le
//! PPU consomme désormais le bus partagé et le contrat est armé et vert.
//!
//! # Forme des contrats
//!
//! Le mécanisme de partage (méthode de `gba-core` / constructeur de `gba-ppu`,
//! passage du bus par l'hôte) n'existe pas encore : l'appeler ici empêcherait
//! la compilation. Les contrats vérifient donc (a) sur le **vrai bus** que les
//! écritures GBATEK atterrissent dans ses régions, et (b) dans le **source**
//! que le PPU ne détient plus de copie privée et consomme le trait `Bus`.
//! Un contrat d'affichage (`écriture CPU → pixel du framebuffer`) sera ajouté
//! quand l'API bus-backed existera ; il ne doit pas être simulé ici en
//! recopiant à la main les régions du bus dans le PPU — ce serait contourner
//! le contrat au lieu de le satisfaire.
//!
//! Aucune assertion existante n'est modifiée, supprimée ou reformulée : ce
//! fichier est nouveau. Aucun `#[ignore]` n'est ajouté hors WIP, aucune
//! valeur de la suite de référence n'est recopiée.

use gba_core::Bus;
use gba_mem::MemoryMap;

/// GBATEK `05000000h` — entrée 0 de la palette BG (couleur de fond).
const PALETTE_BG_BASE: u32 = 0x0500_0000;
/// GBATEK `05000200h` — première entrée de la palette OBJ (256 couleurs BG).
const PALETTE_OBJ_BASE: u32 = 0x0500_0200;
/// GBATEK `06000000h` — base de la VRAM (fenêtre 128 Ko, 96 Ko utiles).
const VRAM_BASE: u32 = 0x0600_0000;
/// GBATEK `06010000h` — base des tuiles OBJ (`VRAM_BASE + 0x1_0000`).
const VRAM_OBJ_BASE: u32 = VRAM_BASE + 0x0001_0000;
/// GBATEK `07000000h` — base de l'OAM (128 entrées × 8 octets).
const OAM_BASE: u32 = 0x0700_0000;
/// GBATEK `04000000h` — `DISPCNT`, bit 12 = affichage des objets.
const DISPCNT: u32 = 0x0400_0000;
/// `DISPCNT` bit 12 (GBATEK « OBJ Display »), repris de `tests/ppu_sprites.rs`.
const DISPCNT_OBJ_ON: u16 = 0x1000;

/// Fixture GBATEK reprise de `tests/ppu_sprites.rs` : entrée 0, sprite 8×8 4bpp
/// à (24, 8), tuile 3, banque OBJ 5, priorité 2.
const ENTREE_OAM: u16 = 0;
const SPRITE_X: u16 = 24;
const SPRITE_Y: u16 = 8;
const TUILLE: u16 = 3;
const BANQUE: u16 = 5;
const PRIORITE: u16 = 2;
/// RGB555 : couleur de fond et quatre indexes opaques du sprite (GBATEK).
const FOND: u16 = 0x7FFF;
const C5: u16 = 0x001F;
const C9: u16 = 0x03E0;
const C10: u16 = 0x7C00;
const C15: u16 = 0x0400;

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust : seuls les usages réels du code sont vérifiés.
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

/// Corps d'une définition (`struct X`, `fn x(`), borné par les accolades, sans
/// indexation non bornée. Une définition absente donne une chaîne vide : le
/// contrat échoue alors par assertion, pas par panique.
fn corps<'a>(source: &'a str, entete: &str) -> &'a str {
    let Some(debut) = source.find(entete) else {
        return "";
    };
    let Some(accolade) = source[debut..].find('{') else {
        return "";
    };
    let debut_corps = debut + accolade + 1;
    let mut profondeur = 1_usize;
    for (decalage, caractere) in source[debut_corps..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return &source[debut_corps..debut_corps + decalage];
                }
            }
            _ => {}
        }
    }
    &source[debut_corps..]
}

/// Adresse GBATEK d'une couleur de la palette OBJ : 256 entrées BG précèdent
/// la banque de 16 couleurs.
fn adresse_palette_obj(banque: u16, index: u16) -> u32 {
    PALETTE_OBJ_BASE + 2 * (u32::from(banque) * 16 + u32::from(index))
}

/// Adresse GBATEK d'un demi-mot d'une tuile OBJ 4bpp 8×8.
fn adresse_tuile_obj(tuile: u16, demi_mot: u16) -> u32 {
    VRAM_OBJ_BASE + 32 * u32::from(tuile) + 2 * u32::from(demi_mot)
}

/// Adresse GBATEK d'un attribut d'une entrée OAM (ATTR0..ATTR3).
fn adresse_oam(entree: u16, attribut: u16) -> u32 {
    OAM_BASE + 8 * u32::from(entree) + 2 * u32::from(attribut)
}

/// Écrit sur le bus la scène de `tests/ppu_sprites.rs` : fond, palette OBJ,
/// tuile OBJ et entrée OAM. Tout passe par les adresses GBATEK et par des
/// accès 16 bits (palette/VRAM/OAM sont des bus 16 bits).
fn ecrire_scene_sur_le_bus(bus: &mut MemoryMap) {
    bus.write16(PALETTE_BG_BASE, FOND);
    for (index, couleur) in [(5_u16, C5), (9, C9), (10, C10), (15, C15)] {
        bus.write16(adresse_palette_obj(BANQUE, index), couleur);
    }

    // GBATEK 4bpp : nibbles 5, 9, 10, 15 → octets 0x95 et 0xFA (little-endian).
    let mut tuile = [0_u8; 32];
    if tuile.len() >= 4 {
        tuile[0] = 0x95;
        tuile[1] = 0xFA;
    }
    for (rang, paire) in tuile.chunks_exact(2).enumerate() {
        let bas = u16::from(paire.first().copied().unwrap_or_default());
        let haut = u16::from(paire.get(1).copied().unwrap_or_default());
        let demi_mot = u16::try_from(rang).unwrap_or_default();
        bus.write16(adresse_tuile_obj(TUILLE, demi_mot), bas | (haut << 8));
    }

    let attr0 = SPRITE_Y & 0x00FF;
    let attr1 = SPRITE_X & 0x01FF;
    let attr2 = (TUILLE & 0x03FF) | ((PRIORITE & 0x03) << 10) | ((BANQUE & 0x0F) << 12);
    bus.write16(adresse_oam(ENTREE_OAM, 0), attr0);
    bus.write16(adresse_oam(ENTREE_OAM, 1), attr1);
    bus.write16(adresse_oam(ENTREE_OAM, 2), attr2);
    bus.write16(adresse_oam(ENTREE_OAM, 3), 0);
    bus.write16(DISPCNT, DISPCNT_OBJ_ON);
}

/// Préalable matériel : les écritures CPU sont bien reçues par le bus, aux
/// adresses GBATEK. Côté PPU, c'est l'inverse qui est exigé et encore faux.
#[test]
fn bus_recoit_les_ecritures_video_et_ppu_ne_doit_pas_dupliquer_les_regions() {
    let mut bus = MemoryMap::new();
    ecrire_scene_sur_le_bus(&mut bus);

    let attendu_attr2 = (TUILLE & 0x03FF) | ((PRIORITE & 0x03) << 10) | ((BANQUE & 0x0F) << 12);
    assert_eq!(
        bus.read16(PALETTE_BG_BASE),
        FOND,
        "GBATEK : la couleur de fond écrite par le CPU est dans la RAM de palette du bus"
    );
    assert_eq!(
        bus.read16(adresse_palette_obj(BANQUE, 5)),
        C5,
        "GBATEK `05000200h + 32 × banque` : la palette OBJ est dans le bus"
    );
    assert_eq!(
        bus.read16(adresse_tuile_obj(TUILLE, 0)),
        0xFA95,
        "GBATEK `06010000h + 32 × tuile` : la tuile OBJ est dans la VRAM du bus"
    );
    assert_eq!(
        bus.read16(adresse_oam(ENTREE_OAM, 2)),
        attendu_attr2,
        "GBATEK `07000000h + 8 × entrée` : ATTR2 est dans l'OAM du bus"
    );

    let carte = sans_commentaires(&lire("crates/gba-mem/src/map.rs"));
    let regions = corps(&carte, "struct MemoryMap");
    assert!(!regions.is_empty(), "structure MemoryMap introuvable");
    for champ in ["vram:", "palette:", "oam:"] {
        assert!(
            regions.contains(champ),
            "gba-mem doit rester propriétaire de la région video {champ} (GBATEK : une seule instance)"
        );
    }

    let ppu = sans_commentaires(&lire("crates/gba-ppu/src/lib.rs"));
    let etat = corps(&ppu, "struct Ppu");
    assert!(!etat.is_empty(), "structure Ppu introuvable");
    for copie in ["vram:", "palette:", "oam:"] {
        assert!(
            !etat.contains(copie),
            "audit W12 : Ppu ne doit pas détenir sa copie privée de {copie} — la source est le bus partagé"
        );
    }
}

/// Les trois chemins de rendu doivent lire la vidéo sur le bus. Tant qu'ils
/// lisent `self.vram` / `self.palette` / `self.oam`, une écriture CPU dans
/// `MemoryMap` ne peut pas atteindre le framebuffer.
#[test]
fn rendu_ne_doit_lire_aucune_copie_privee_de_video() {
    let ppu = sans_commentaires(&lire("crates/gba-ppu/src/lib.rs"));
    for fonction in ["render_scanline", "composer_sprites", "rendre_mode0"] {
        let corps_fonction = corps(&ppu, &format!("fn {fonction}("));
        assert!(
            !corps_fonction.is_empty(),
            "chemin de rendu {fonction} introuvable dans gba-ppu"
        );
        for copie in ["self.vram", "self.palette", "self.oam"] {
            assert!(
                !corps_fonction.contains(copie),
                "{fonction} lit {copie} : le framebuffer ignore les écritures CPU sur le bus (GBATEK : RAM video unique)"
            );
        }
    }
}

/// Le PPU doit consommer le contrat partagé de `gba-core` (dispatch statique,
/// ADR-001/ADR-002) et rester sérialisable pour le Time-Travel : supprimer les
/// copies privées ne doit pas supprimer l'état rejouable.
#[test]
fn ppu_doit_consommer_le_trait_bus_et_rester_serialisable() {
    let ppu = sans_commentaires(&lire("crates/gba-ppu/src/lib.rs"));
    assert!(
        ppu.contains("gba_core::Bus"),
        "gba-ppu doit dépendre du trait gba_core::Bus : la video vient du bus, pas d'un vecteur local"
    );
    assert!(
        ppu.contains("serde::Serialize") && ppu.contains("serde::Deserialize"),
        "l'état du Ppu doit conserver Serialize + Deserialize (Time-Travel ADR-001)"
    );
    for interdit in [
        ".unwrap(",
        ".expect(",
        "panic!",
        "unsafe",
        "Instant::now",
        "rand::",
    ] {
        assert_eq!(
            u8::from(ppu.contains(interdit)),
            0,
            "gba-ppu ne doit pas introduire {interdit}"
        );
    }

    // Garde anti-contournement : l'hôte ne doit pas réimporter les régions du
    // bus dans les anciens accesseurs mutables du PPU (ce serait encore une
    // copie privée, et le rendu resterait déconnecté du CPU).
    let hote = sans_commentaires(&lire("crates/gba-app/src/lib.rs"));
    for accesseur in ["vram_mut(", "palette_mut(", "oam_mut("] {
        assert_eq!(
            u8::from(hote.contains(accesseur)),
            0,
            "l'hôte ne doit pas recopier la video du bus dans Ppu::{accesseur} — le rendu lit le bus"
        );
    }
}
