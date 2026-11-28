//! Tests d'acceptation du fichier de registres ARM7TDMI (ticket S1-02).
//!
//! Périmètre `@qa-reviewer`. Ces tests consomment l'API publique de `gba-cpu`
//! (banques, CPSR/SPSR, mode) telle que livrée par `@architect`/`@dev-core`.

use gba_cpu::{CpuMode, FLAG_C, FLAG_N, FLAG_V, FLAG_Z, Registers};

#[test]
fn reset_gbatek_mode_superviseur_et_pcs_a_zero() {
    let registers = Registers::new();

    assert_eq!(registers.mode(), CpuMode::Supervisor);
    assert_eq!(registers.pc(), 0);
    assert_eq!(registers.sp(), 0);
    assert_eq!(registers.lr(), 0);
    assert_eq!(registers.get(0), Some(0));
}

#[test]
fn acces_registre_hors_bornes_signale_sans_panic() {
    let mut registers = Registers::new();

    assert_eq!(registers.get(16), None);
    assert!(!registers.set(16, 0x1234));
    // Les valeurs écrites restent lisibles à l'identique.
    assert!(registers.set(15, 0x0800_0000));
    assert_eq!(registers.pc(), 0x0800_0000);
}

#[test]
fn bascule_de_modes_ne_perd_aucune_valeur() {
    let mut registers = Registers::new();

    // Banque « utilisateur ».
    registers.switch_mode(CpuMode::System);
    registers.set(13, 0x1000);
    registers.set(14, 0x2000);
    registers.set(8, 0x3000);

    // Banque IRQ : R13/R14 neufs, R8 partagé.
    registers.switch_mode(CpuMode::Irq);
    assert_eq!(registers.get(13), Some(0));
    assert_eq!(registers.get(8), Some(0x3000));
    registers.set(13, 0x4000);

    // Banque FIQ : R8..R14 privés.
    registers.switch_mode(CpuMode::Fiq);
    assert_eq!(registers.get(8), Some(0));
    assert_eq!(registers.get(13), Some(0));
    registers.set(8, 0x5000);

    // Retour : chaque banque est restaurée à l'identique.
    registers.switch_mode(CpuMode::Irq);
    assert_eq!(registers.get(13), Some(0x4000));
    assert_eq!(registers.get(8), Some(0x3000));

    registers.switch_mode(CpuMode::System);
    assert_eq!(registers.get(13), Some(0x1000));
    assert_eq!(registers.get(14), Some(0x2000));
    assert_eq!(registers.get(8), Some(0x3000));
}

#[test]
fn drapeaux_cpsr_lire_et_ecrire() {
    let mut registers = Registers::new();
    assert!(!registers.flag(FLAG_N));
    assert!(!registers.flag(FLAG_Z));
    assert!(!registers.flag(FLAG_C));
    assert!(!registers.flag(FLAG_V));

    registers.set_flag(FLAG_N, true);
    registers.set_flag(FLAG_C, true);
    assert!(registers.flag(FLAG_N));
    assert!(registers.flag(FLAG_C));
    assert!(!registers.flag(FLAG_Z));

    // Masques d'interruption posés au reset.
    assert!(registers.flag(gba_cpu::FLAG_I));
    assert!(registers.flag(gba_cpu::FLAG_F));
}

#[test]
fn spsr_en_mode_a_interruption_uniquement() {
    let mut registers = Registers::new();

    assert_eq!(registers.spsr(), Some(0));
    assert!(registers.set_spsr(0x1F0_0010));

    registers.switch_mode(CpuMode::Fiq);
    assert!(registers.set_spsr(0x200_0010));

    registers.switch_mode(CpuMode::System);
    assert_eq!(registers.spsr(), None);
    assert!(!registers.set_spsr(0));

    // Les SPSR des modes à interruption restent intacts.
    registers.switch_mode(CpuMode::Supervisor);
    assert_eq!(registers.spsr(), Some(0x1F0_0010));
    registers.switch_mode(CpuMode::Fiq);
    assert_eq!(registers.spsr(), Some(0x200_0010));
}

#[test]
fn mode_reserve_ignote_les_bits_de_mode() {
    let mut registers = Registers::new();
    registers.set_flag(FLAG_Z, true);

    // 0b10100 est réservé : le mode courant est conservé.
    registers.set_cpsr(0b10_100);

    assert_eq!(registers.mode(), CpuMode::Supervisor);
    assert!(!registers.flag(FLAG_Z));
}
