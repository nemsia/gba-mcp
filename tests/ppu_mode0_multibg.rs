//! Contrats TDD — compositing **multi-fonds** en mode 0 (issue #193, point 1 P0).
//!
//! Périmètre `@qa-reviewer` : **ce seul fichier**. Ajouté avant toute
//! implémentation `@dev-media` : ses deux sondes portent `#[ignore = "WIP"]`,
//! aucune assertion existante n'est modifiée, aucun `#[ignore]` existant n'est
//! retiré. Aucune ROM n'est ouverte : le bus est `gba_mem::MemoryMap`, rempli
//! par écritures 16 bits aux adresses GBATEK.
//!
//! # Dérivation matérielle (GBATEK, sans valeur de verdict ni ancre de score)
//!
//! `DISPCNT` (`04000000h`) : bits 0-2 = mode 0, bits 8-11 = activation de
//! BG0-BG3, bit 6 = mapping OBJ 1D, bit 12 = activation des objets.
//! `BGxCNT` : bits 0-1 = priorité (0 = plus haute), bits 2-3 = base des tuiles
//! (pas de 16 Ko), bits 8-12 = base de la carte (pas de 2 Ko). Une entrée de
//! carte 4bpp 32×32 est un demi-mot `tuile | banque << 12` ; la tuile 1 occupe
//! 32 octets à la base des tuiles ; dans chaque octet le nibble bas est le dot
//! gauche. L'index de palette 0 est transparent pour un fond : un pixel d'un
//! fond ne couvre l'écran que si son index est non nul.
//!
//! GBATEK « LCD BG Control » : pour chaque pixel, le fond **non transparent**
//! de priorité la plus basse gagne ; à priorité égale, l'**indice de fond le
//! plus bas** gagne. Les OBJ s'insèrent selon leur priorité ATTR2, et à
//! priorité égale un OBJ est **devant** le fond. Le cas BG0 seul doit rester
//! valide.
//!
//! # État Rouge attendu (compilation intacte)
//!
//! `cargo test --test ppu_mode0_multibg -- --ignored` : la première sonde
//! échoue sur le pixel HUD de BG2 (le rendu ne compose que BG0) ; la seconde
//! échoue sur l'égalité de priorité BG1/BG2 (BG0 désactivé est rendu quand même,
//! BG1/BG2 sont ignorés). Le test OBJ à priorité plus faible que le fond échoue
//! aussi : les sprites sont aujourd'hui posés après le fond sans comparaison de
//! priorité.
//!
//! Aucune adresse VRAM n'est figée hors des bases GBATEK dérivées des registres
//! `BGxCNT` (et des bases de tuiles/palette OBJ GBATEK). Aucun calage, aucune
//! valeur de la suite de référence, aucun contournement.

use gba_core::Bus;
use gba_mem::MemoryMap;
use gba_ppu::PpuGenerique;

/// GBATEK `04000000h` — `DISPCNT`.
const DISPCNT: u32 = 0x0400_0000;
/// GBATEK `04000008h`, `0400000Ah`, `0400000Ch`, `0400000Eh` — `BG0CNT`..`BG3CNT`.
const BG0CNT: u32 = 0x0400_0008;
const BG1CNT: u32 = 0x0400_000A;
const BG2CNT: u32 = 0x0400_000C;
/// GBATEK `04000010h`, `04000014h`, `04000018h` — `BGxHOFS` (pas de 4 octets).
const BG0HOFS: u32 = 0x0400_0010;
const BG1HOFS: u32 = 0x0400_0014;
const BG2HOFS: u32 = 0x0400_0018;
/// GBATEK `05000000h` — RAM de palette ; `05000200h` — banque OBJ.
const PALETTE_BASE: u32 = 0x0500_0000;
const PALETTE_OBJ_BASE: u32 = PALETTE_BASE + 0x0000_0200;
/// GBATEK `06000000h` — VRAM ; `06010000h` — tuiles OBJ ; `07000000h` — OAM.
const VRAM_BASE: u32 = 0x0600_0000;
const VRAM_OBJ_BASE: u32 = VRAM_BASE + 0x0001_0000;
const OAM_BASE: u32 = 0x0700_0000;

const MODE0: u16 = 0;
/// `DISPCNT` bits 8, 9, 10 : BG0, BG1, BG2 actifs.
const BG0_ON: u16 = 0x0100;
const BG1_ON: u16 = 0x0200;
const BG2_ON: u16 = 0x0400;
/// `DISPCNT` bit 6 (mapping OBJ 1D) et bit 12 (objets actifs).
const OBJ_1D: u16 = 0x0040;
const OBJ_ON: u16 = 0x1000;

/// Couleurs RGB555 distinctes : fond (index 0), BG0, BG1, HUD/BG2, OBJ.
const FOND: u16 = 0x7FFF;
const COULEUR_BG0: u16 = 0x001F;
const COULEUR_BG1: u16 = 0x03E0;
const COULEUR_HUD: u16 = 0x7C00;
const COULEUR_OBJ: u16 = 0x0400;

/// Sprite 4bpp 8×8 à (24, 8), tuile OBJ 5, palette OBJ banque 0.
const SPRITE_X: u16 = 24;
const SPRITE_Y: u16 = 8;
const TUILE_OBJ: u16 = 5;
const INDEX_OBJ: u8 = 5;
const X_SPRITE: usize = 24;

/// Bus synthétique : aucun fichier, aucune ROM, aucune horloge — seulement des
/// écritures déterministes dans les régions partagées GBATEK.
fn initialiser_bus() -> MemoryMap {
    let mut bus = MemoryMap::new();
    bus.write16(PALETTE_BASE, FOND);
    bus
}

/// Adresse GBATEK d'une entrée de carte 4bpp 32×32 (bloc de 2 Ko).
fn adresse_carte(map_bloc: u16, tuile_x: u16, tuile_y: u16) -> u32 {
    VRAM_BASE
        + u32::from(map_bloc & 0x001F) * 0x0800
        + 2 * (u32::from(tuile_y % 32) * 32 + u32::from(tuile_x % 32))
}

/// Adresse GBATEK d'une tuile 4bpp 8×8 (32 octets) dans son bloc de 16 Ko.
fn adresse_tuile(tuile_bloc: u16, tuile: u16) -> u32 {
    VRAM_BASE + u32::from(tuile_bloc & 0x0003) * 0x4000 + 32 * u32::from(tuile & 0x03FF)
}

/// Configure un fond : contrôle, défilement nul, entrée de carte, première
/// ligne de la tuile 1 (quatre dots) et couleurs d'index utilisés.
#[allow(clippy::too_many_arguments)]
fn configurer_fond(
    bus: &mut MemoryMap,
    cnt: u32,
    hofs: u32,
    map_bloc: u16,
    tuile_bloc: u16,
    priorite: u16,
    dots: [u8; 4],
    couleurs: &[(u8, u16)],
) {
    let bg_cnt = (priorite & 0x0003) | ((tuile_bloc & 0x0003) << 2) | ((map_bloc & 0x001F) << 8);
    bus.write16(cnt, bg_cnt);
    bus.write16(hofs, 0);
    bus.write16(adresse_carte(map_bloc, 0, 0), 0x0001);
    let bas = (dots[0] & 0x0F) | ((dots[1] & 0x0F) << 4);
    let haut = (dots[2] & 0x0F) | ((dots[3] & 0x0F) << 4);
    bus.write16(
        adresse_tuile(tuile_bloc, 1),
        u16::from(bas) | (u16::from(haut) << 8),
    );
    for &(index, couleur) in couleurs {
        bus.write16(PALETTE_BASE + 2 * u32::from(index & 0x0F), couleur);
    }
}

/// Pose l'unique OBJ de la scène, avec sa priorité ATTR2 propre.
fn ecrire_obj(bus: &mut MemoryMap, priorite: u16) {
    bus.write16(OAM_BASE, SPRITE_Y & 0x00FF);
    bus.write16(OAM_BASE + 2, SPRITE_X & 0x01FF);
    bus.write16(OAM_BASE + 4, TUILE_OBJ | ((priorite & 0x0003) << 10));
    bus.write16(OAM_BASE + 6, 0);
    bus.write16(
        VRAM_OBJ_BASE + 32 * u32::from(TUILE_OBJ),
        u16::from(INDEX_OBJ),
    );
    bus.write16(PALETTE_OBJ_BASE + 2 * u32::from(INDEX_OBJ), COULEUR_OBJ);
}

/// Rend la ligne sur le bus partagé et lit un pixel, sans indexation non bornée.
fn pixel(ppu: &mut PpuGenerique<MemoryMap>, bus: &MemoryMap, y: u16, x: usize) -> u16 {
    ppu.render_scanline_from(y, bus)
        .get(x)
        .copied()
        .unwrap_or_default()
}

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide et l'assertion
/// concernée échoue par cause matérielle, jamais par panique.
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust en préservant chaînes et sauts de ligne :
/// l'inspection source ne porte que sur le code réellement compilé.
fn sans_commentaires(source: &str) -> String {
    let mut sortie = String::with_capacity(source.len());
    let mut caracteres = source.chars().peekable();
    let mut en_bloc = false;
    let mut en_ligne = false;
    let mut en_chaine = false;
    let mut echappement = false;

    while let Some(caractere) = caracteres.next() {
        let suivant = caracteres.peek().copied();
        if en_ligne {
            if caractere == '\n' {
                en_ligne = false;
                sortie.push('\n');
            }
            continue;
        }
        if en_bloc {
            if caractere == '*' && suivant == Some('/') {
                caracteres.next();
                en_bloc = false;
            } else if caractere == '\n' {
                sortie.push('\n');
            }
            continue;
        }
        if en_chaine {
            sortie.push(caractere);
            if echappement {
                echappement = false;
            } else if caractere == '\\' {
                echappement = true;
            } else if caractere == '"' {
                en_chaine = false;
            }
            continue;
        }
        if caractere == '/' && suivant == Some('/') {
            en_ligne = true;
            caracteres.next();
            continue;
        }
        if caractere == '/' && suivant == Some('*') {
            en_bloc = true;
            caracteres.next();
            continue;
        }
        if caractere == '"' {
            en_chaine = true;
        }
        sortie.push(caractere);
    }
    sortie
}

/// Corps d'une définition (`struct Registres`, `fn ...(`), borné par les
/// accolades ; chaîne vide si la définition est absente.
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

/// Compare la structure du code indépendamment de sa mise en forme.
fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Quatre jeux de contrôle/défilements : tableaux `[4]` ou noms explicites
/// `bg0_..` à `bg3_..` (équivalent nominal admis par le contrat).
fn porte_quatre_jeux(registres: &str) -> bool {
    let source = compact(&registres.to_ascii_lowercase());
    let tableaux = ["bg_cnt[4]", "bg_x[4]", "bg_y[4]"].iter().all(|tableau| {
        source.contains(tableau) || source.contains(&tableau.replace("[4]", ":[u16;4]"))
    });
    let explicites = [
        "bg0_cnt", "bg1_cnt", "bg2_cnt", "bg3_cnt", "bg0_x", "bg1_x", "bg2_x", "bg3_x", "bg0_y",
        "bg1_y", "bg2_y", "bg3_y",
    ]
    .iter()
    .all(|champ| source.contains(champ));
    tableaux || explicites
}

/// Trace de l'exploitation des bits 8-11 de `DISPCNT` dans le code compilé :
/// masque `0x0F00`, boucle `1 << (8 + i)` ou décalage d'un bit de fond.
fn exploite_bits_8_a_11(source: &str) -> bool {
    let code = compact(&source.to_ascii_lowercase());
    code.contains("0x0f00")
        || code.contains("1<<(8")
        || code.contains("0x0100<<")
        || code.contains("0x100<<")
}

/// BG2 (HUD) a une priorité plus basse que BG0 : son pixel non transparent
/// doit être composité devant le fond principal, et BG0 doit rester visible
/// là où le HUD est transparent. Le cas BG0 seul reste valide.
#[test]
#[ignore = "WIP"]
fn hud_bg2_de_priorite_basse_est_composite_sur_bg0() {
    let mut bus = initialiser_bus();
    // BG0 : priorité 1, bloc de tuiles 0, bloc de carte 0 ; dots 1,1 puis 0.
    configurer_fond(
        &mut bus,
        BG0CNT,
        BG0HOFS,
        0,
        0,
        1,
        [1, 1, 0, 0],
        &[(1, COULEUR_BG0)],
    );
    // HUD/BG2 : priorité 0, bloc de tuiles 1, bloc de carte 2 ; seul le dot 0
    // est opaque (index 3), le dot 1 est transparent (index 0).
    configurer_fond(
        &mut bus,
        BG2CNT,
        BG2HOFS,
        2,
        1,
        0,
        [3, 0, 0, 0],
        &[(3, COULEUR_HUD)],
    );
    bus.write16(DISPCNT, MODE0 | BG0_ON | BG2_ON);

    let mut ppu = PpuGenerique::<MemoryMap>::default();
    assert_eq!(
        pixel(&mut ppu, &bus, 0, 0),
        COULEUR_HUD,
        "GBATEK : à priorité égale ou plus basse, le fond non transparent gagne — \
         le pixel HUD de BG2 (priorité 0) doit être devant BG0 (priorité 1)"
    );
    assert_eq!(
        pixel(&mut ppu, &bus, 0, 1),
        COULEUR_BG0,
        "GBATEK : index 0 = transparent — là où BG2 ne couvre pas, BG0 doit rester composité"
    );

    // Garde de non-régression : avec BG0 seul actif, le rendu historique reste valide.
    bus.write16(DISPCNT, MODE0 | BG0_ON);
    assert_eq!(
        pixel(&mut ppu, &bus, 0, 0),
        COULEUR_BG0,
        "le cas BG0 seul doit rester valide : aucun changement du rendu historique"
    );

    let source = sans_commentaires(&lire("crates/gba-ppu/src/lib.rs"));
    let registres = corps(&source, "struct Registres");
    assert!(
        porte_quatre_jeux(registres),
        "Registres doit porter quatre jeux de contrôle/offsets (bg_cnt[4], bg_x[4], bg_y[4] \
         ou noms explicites bg0..bg3) : BG1/BG2/BG3 doivent être observables au début de la ligne"
    );
}

/// À priorité égale, l'indice de fond le plus bas gagne ; un OBJ est devant le
/// fond à priorité égale, mais derrière un fond de priorité plus basse.
#[test]
#[ignore = "WIP"]
fn egalite_priorite_et_insertion_des_obj_selon_priorite() {
    let mut bus = initialiser_bus();
    // BG0 est écrit mais désactivé dans DISPCNT : il ne doit pas être rendu.
    configurer_fond(
        &mut bus,
        BG0CNT,
        BG0HOFS,
        0,
        0,
        0,
        [1, 0, 0, 0],
        &[(1, COULEUR_BG0)],
    );
    // BG1 et BG2 ont la même priorité et tous deux un dot opaque en (0, 0).
    configurer_fond(
        &mut bus,
        BG1CNT,
        BG1HOFS,
        1,
        2,
        0,
        [2, 0, 0, 0],
        &[(2, COULEUR_BG1)],
    );
    configurer_fond(
        &mut bus,
        BG2CNT,
        BG2HOFS,
        2,
        1,
        0,
        [3, 0, 0, 0],
        &[(3, COULEUR_HUD)],
    );
    bus.write16(DISPCNT, MODE0 | BG1_ON | BG2_ON);

    let mut ppu = PpuGenerique::<MemoryMap>::default();
    assert_eq!(
        pixel(&mut ppu, &bus, 0, 0),
        COULEUR_BG1,
        "à priorité égale, l'indice de fond le plus bas gagne (BG1 devant BG2) et \
         BG0 désactivé par DISPCNT ne doit pas être composité"
    );

    // OBJ et BG0 de même priorité : l'OBJ est devant le fond (GBATEK).
    let mut bus_obj = initialiser_bus();
    configurer_fond(
        &mut bus_obj,
        BG0CNT,
        BG0HOFS,
        0,
        0,
        0,
        [1, 0, 0, 0],
        &[(1, COULEUR_BG0)],
    );
    bus_obj.write16(adresse_carte(0, 3, 1), 0x0001);
    ecrire_obj(&mut bus_obj, 0);
    bus_obj.write16(DISPCNT, MODE0 | BG0_ON | OBJ_1D | OBJ_ON);
    assert_eq!(
        pixel(&mut ppu, &bus_obj, SPRITE_Y, X_SPRITE),
        COULEUR_OBJ,
        "OBJ de priorité 0 et BG0 de priorité 0 : à égalité l'OBJ est devant le fond"
    );

    // OBJ de priorité plus faible que BG0 : c'est le fond qui doit rester.
    let mut bus_obj = initialiser_bus();
    configurer_fond(
        &mut bus_obj,
        BG0CNT,
        BG0HOFS,
        0,
        0,
        0,
        [1, 0, 0, 0],
        &[(1, COULEUR_BG0)],
    );
    bus_obj.write16(adresse_carte(0, 3, 1), 0x0001);
    ecrire_obj(&mut bus_obj, 1);
    bus_obj.write16(DISPCNT, MODE0 | BG0_ON | OBJ_1D | OBJ_ON);
    assert_eq!(
        pixel(&mut ppu, &bus_obj, SPRITE_Y, X_SPRITE),
        COULEUR_BG0,
        "un OBJ de priorité 1 doit être inséré derrière un BG0 de priorité 0"
    );

    let source = sans_commentaires(&lire("crates/gba-ppu/src/lib.rs"));
    assert!(
        exploite_bits_8_a_11(&source),
        "le compositeur mode 0 doit parcourir les fonds actifs via les bits 8-11 de DISPCNT"
    );
}
