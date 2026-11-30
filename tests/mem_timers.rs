//! Tests d'acceptation des **4 Timers** (ticket S2-06).
//!
//! Périmètre `@qa-reviewer`. `TMxCNT_L` (recharge en écriture, compteur en
//! lecture), `TMxCNT_H` (enable / IRQ / cascade / préscaleur), débordement
//! avec rechargement et IF bits 3..6 (GBATEK).

use gba_core::Bus;
use gba_mem::MemoryMap;

// Carte GBATEK : 4 Timers de 4 octets, `TMxCNT_H` à +2 (et non pas de 8
// à +4 — revue `fix/mem-timer-map`, révélée par la suite « Timer count-up »).
const T0_L: u32 = 0x0400_0100;
const T0_H: u32 = 0x0400_0102;
const T1_L: u32 = 0x0400_0104;
const T1_H: u32 = 0x0400_0106;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;

const ENABLE: u16 = 0x0080;
const IRQ: u16 = 0x0040;
const CASCADE: u16 = 0x0004;

#[test]
fn ecriture_32_bits_sur_tm0cnt_demarre_le_timer() {
    // Motif exact de `suite.gba` (timers.c : `str rX, [r4]` sur
    // `0x04000100`) — la suite « Timer count-up » démarrait ses Timers
    // par un MOT 32 bits (recharge + contrôle d'un coup) : la lecture du
    // contrôle doit démarrer le comptage et le débordement lever IF bit 3.
    let mut map = MemoryMap::new();
    map.write32(0x0400_0100, 0x00C0_FFFF); // recharge FFFF, /1, IRQ, enable

    map.tick(10);
    assert_eq!(
        map.read16(IF) & 0x0008,
        0x0008,
        "débordement (recharge FFFF = 1 tick) -> IF bit 3"
    );
    assert_eq!(
        map.read16(T0_H) & ENABLE,
        ENABLE,
        "contrôle relu à TM0CNT_H (0x04000102)"
    );
}

#[test]
fn compteur_incree_au_prescaler_1() {
    let mut map = MemoryMap::new();
    map.write16(T0_H, ENABLE);

    map.tick(5);
    assert_eq!(map.read16(T0_L), 5);
    map.tick(10);
    assert_eq!(map.read16(T0_L), 15);
}

#[test]
fn prescaler_64_divise_l_horloge() {
    let mut map = MemoryMap::new();
    map.write16(T0_H, ENABLE | 0x0001); // préscaleur 64

    map.tick(63);
    assert_eq!(map.read16(T0_L), 0, "63/64 = 0 (fraction conservée)");
    map.tick(1);
    assert_eq!(map.read16(T0_L), 1, "la fraction précédente compte");
}

#[test]
fn demarrage_recharge_le_compteur() {
    let mut map = MemoryMap::new();
    map.write16(T0_L, 0x1234); // écriture = RECHARGE
    assert_eq!(map.read16(T0_L), 0, "compteur intact avant démarrage");

    map.write16(T0_H, ENABLE);
    assert_eq!(map.read16(T0_L), 0x1234, "enable -> compteur = recharge");
    map.tick(1);
    assert_eq!(map.read16(T0_L), 0x1235);
}

#[test]
fn arret_et_redemarrage() {
    let mut map = MemoryMap::new();
    map.write16(T0_L, 0x0040);
    map.write16(T0_H, ENABLE);
    map.tick(10);
    assert_eq!(map.read16(T0_L), 0x4A);

    map.write16(T0_H, 0); // arrêt
    map.tick(100);
    assert_eq!(map.read16(T0_L), 0x4A, "arrêt : compteur figé");

    map.write16(T0_H, ENABLE); // redémarrage : la recharge est rechargée
    assert_eq!(map.read16(T0_L), 0x40, "redémarrage -> recharge");
}

#[test]
fn debordement_recharge_la_valeur_ecrite() {
    let mut map = MemoryMap::new();
    map.write16(T0_L, 0xFFFE);
    map.write16(T0_H, ENABLE);

    map.tick(3);
    // 0xFFFE -> +1 = 0xFFFF -> +1 = débordement -> recharge 0xFFFE -> +1
    assert_eq!(
        map.read16(T0_L),
        0xFFFF,
        "recharge appliquée au débordement"
    );
}

#[test]
fn debordement_avec_irq_pose_if_bit3() {
    let mut map = MemoryMap::new();
    map.write16(T0_L, 0xFFFF);
    map.write16(T0_H, ENABLE | IRQ);
    map.write16(IE, 0x0008); // IE3 : Timer0 (GBATEK : IF bits 3..6)
    map.write32(IME, 1);

    map.tick(1); // 0xFFFF + 1 -> débordement
    assert_eq!(map.read16(IF) & 0x0008, 0x0008, "IF3 posé");
    assert!(map.irq_pending());
    assert_eq!(map.read16(T0_L), 0xFFFF, "rechargé");
}

#[test]
fn cascade_compte_les_debordements_du_timer_precedent() {
    let mut map = MemoryMap::new();
    map.write16(T0_L, 0xFFFF); // déborde à chaque +1
    map.write16(T1_L, 0x0010); // recharge du Timer1
    map.write16(T1_H, ENABLE | CASCADE);
    map.write16(T0_H, ENABLE);

    // L'enable a rechargé le Timer1 (0x10) : +1 par débordement de T0.
    map.tick(1);
    assert_eq!(map.read16(T0_L), 0xFFFF);
    assert_eq!(map.read16(T1_L), 0x11, "0x10 (rechargé) + 1");

    // 65536 débordements du Timer0 : le Timer1 traverse 65536 et recharge 0x10.
    map.tick(65_536);
    assert_eq!(
        map.read16(T1_L),
        0x21,
        "0x11 + 65536 -> overflow -> 0x10 + 17"
    );
}

#[test]
fn un_timer_desactive_ne_compte_pas() {
    let mut map = MemoryMap::new();
    map.tick(1_000);
    assert_eq!(map.read16(T0_L), 0, "désactivé par défaut");

    map.write16(T1_L, 0x0042); // recharge
    map.write16(T1_H, ENABLE); // démarrage -> compteur = 0x42
    map.tick(5);
    assert_eq!(map.read16(T1_L), 0x47, "actif : recharge + 5");

    map.write16(T1_H, 0); // arrêt
    map.tick(1_000);
    assert_eq!(
        map.read16(T1_L),
        0x47,
        "désactivé : compteur figé (la recharge n'est pas lisible)"
    );
}
