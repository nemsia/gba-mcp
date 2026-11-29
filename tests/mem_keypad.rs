//! Tests d'acceptation du registre clavier **`KEYINPUT`** (ticket S2-10).
//!
//! Périmètre `@qa-reviewer`. GBATEK « GBA Keypad Input » :
//! `KEYINPUT` (0x04000130) est **lecture seule** (« R »), 10 bits **actifs à
//! 0** (0 = pressée) — donc `0x03FF` = aucune touche — bits 10..15 « Not used ».
//! `KEYCNT` (0x04000132) reste, lui, en lecture/écriture.
//!
//! Sans ce registre, la fenêtre I/O valant 0 se lit « **toutes touches
//! pressées** » et les menus de `suite.gba` s'exécutent seuls : le verdict
//! n'était alors pas piloté par l'harnais.

use gba_core::Bus;
use gba_mem::{KEY_A, KEY_B, KEY_DOWN, MemoryMap};

/// `KEYINPUT` — lecture seule.
const KEYINPUT: u32 = 0x0400_0130;
/// `KEYCNT` — contrôle d'interruption clavier (R/W).
const KEYCNT: u32 = 0x0400_0132;

fn keyinput(map: &mut MemoryMap) -> u16 {
    map.read16(KEYINPUT)
}

#[test]
fn keyinput_par_defaut_aucune_touche() {
    let mut map = MemoryMap::new();
    assert_eq!(
        keyinput(&mut map),
        0x03FF,
        "10 bits actifs à 0 : aucune touche pressée"
    );
    // Octet par octet (le registre est accessible en 8 bits) :
    assert_eq!(map.read8(KEYINPUT), 0xFF, "octet bas : bits 0..7");
    assert_eq!(
        map.read8(KEYINPUT + 1),
        0x03,
        "octet haut : bits 8..9 à 1, bits 10..15 « Not used » à 0"
    );
}

#[test]
fn set_keys_inverse_le_registre() {
    let mut map = MemoryMap::new();

    map.set_keys(KEY_A);
    assert_eq!(keyinput(&mut map), 0x03FE, "A pressé -> bit 0 à 0");

    // A (bit 0), B (bit 1), DOWN (bit 7).
    map.set_keys(KEY_A | KEY_B | KEY_DOWN);
    assert_eq!(
        keyinput(&mut map),
        0x03FF ^ (KEY_A | KEY_B | KEY_DOWN),
        "masque actif à haut converti en actif à bas"
    );

    map.set_keys(0);
    assert_eq!(keyinput(&mut map), 0x03FF, "relâchement complet");
}

#[test]
fn keyinput_est_lecture_seule() {
    let mut map = MemoryMap::new();
    map.set_keys(KEY_A);

    // GBATEK : « 4000130h 2 R KEYINPUT » — l'écriture ne doit pas coller.
    map.write16(KEYINPUT, 0x0000);
    assert_eq!(
        keyinput(&mut map),
        0x03FE,
        "écriture ignorée : l'état injecté est préservé"
    );

    map.write32(KEYINPUT, 0xFFFF_FFFF);
    assert_eq!(
        keyinput(&mut map),
        0x03FE,
        "écriture 32 bits également ignorée"
    );
}

#[test]
fn keyinput_masque_les_bits_non_utilises() {
    let mut map = MemoryMap::new();
    // Toutes les touches pressées : les bits 10..15 restent à 0 (GBATEK).
    map.set_keys(0xFFFF);
    assert_eq!(
        keyinput(&mut map),
        0x03FF ^ 0x03FF,
        "10 bits seulement : tous à 0 quand tout est pressé"
    );
}

#[test]
fn keycnt_restaure_un_etat_entrant() {
    // Contrôle de non-régression : seul KEYINPUT est en lecture seule.
    let mut map = MemoryMap::new();
    assert_eq!(map.read16(KEYCNT), 0, "valeur de réinitialisation");
    map.write16(KEYCNT, 0xC000); // IRQ de touche (bits 14..15)
    assert_eq!(map.read16(KEYCNT), 0xC000, "KEYCNT reste R/W");
}
