//! Fichier de registres `ARM7TDMI` : R0..R15, banques de registres, CPSR/SPSR.
//!
//! Source : GBATEK / ARM ARM. Chaque mode possède sa propre banque :
//!
//! | Mode | R8..R14 privés | SPSR |
//! | :--- | :--- | :--- |
//! | `User` / `System` | R13, R14 (partagés) | aucun |
//! | `FIQ` | **R8..R14** | oui |
//! | `IRQ`, `SVC`, `ABT`, `UND` | R13, R14 | oui |
//!
//! Les banques sont échangées par **permutation** avec la vue active : aucun
//! recopiage global, aucune allocation, zéro panique (les indices invalides
//! sont signalés par `Option`/`bool`).

use serde::{Deserialize, Serialize};

/// Drapeau N (résultat négatif) — CPSR bit 31.
pub const FLAG_N: u32 = 1 << 31;
/// Drapeau Z (résultat nul) — CPSR bit 30.
pub const FLAG_Z: u32 = 1 << 30;
/// Drapeau C (retenue) — CPSR bit 29.
pub const FLAG_C: u32 = 1 << 29;
/// Drapeau V (débordement signé) — CPSR bit 28.
pub const FLAG_V: u32 = 1 << 28;
/// Masque d'interruption IRQ — CPSR bit 7.
pub const FLAG_I: u32 = 1 << 7;
/// Masque d'interruption Fiq — CPSR bit 6.
pub const FLAG_F: u32 = 1 << 6;
/// État Thumb — CPSR bit 5.
pub const FLAG_T: u32 = 1 << 5;

/// Masque des bits de mode du CPSR.
const MODE_MASK: u32 = 0x1F;

/// Modes processeur (`CPSR[4:0]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum CpuMode {
    /// Mode utilisateur (pas de SPSR).
    User = 0b10_000,
    /// Fast Interrupt : banque R8..R14 complète.
    Fiq = 0b10_001,
    /// Interrupt.
    Irq = 0b10_010,
    /// Supervisor (état de réinitialisation).
    Supervisor = 0b10_011,
    /// Abort mémoire.
    Abort = 0b10_111,
    /// Instruction indéfinie.
    Undefined = 0b11_011,
    /// Mode système (registres utilisateur, instructions privilégiées).
    System = 0b11_111,
}

impl CpuMode {
    /// Bits bruts du mode (CPSR[4:0]).
    pub const fn bits(self) -> u32 {
        self as u32
    }

    /// Décode les bits de mode ; `None` si le motif est réservé/indéfini.
    pub fn from_bits(bits: u32) -> Option<Self> {
        match bits & MODE_MASK {
            0b10_000 => Some(Self::User),
            0b10_001 => Some(Self::Fiq),
            0b10_010 => Some(Self::Irq),
            0b10_011 => Some(Self::Supervisor),
            0b10_111 => Some(Self::Abort),
            0b11_011 => Some(Self::Undefined),
            0b11_111 => Some(Self::System),
            _ => None,
        }
    }
}

/// Index de banque R13/R14 pour les modes **hors** FIQ.
fn bank_index(mode: CpuMode) -> Option<usize> {
    match mode {
        CpuMode::User | CpuMode::System => Some(0),
        CpuMode::Irq => Some(1),
        CpuMode::Supervisor => Some(2),
        CpuMode::Abort => Some(3),
        CpuMode::Undefined => Some(4),
        CpuMode::Fiq => None,
    }
}

/// Bornes de la banque R13/R14 d'un mode non-FIQ dans `banked_sp`
/// (2 registres par banque : l'index doit être multiplié par 2).
fn bank_slot(index: usize) -> core::ops::Range<usize> {
    let start = index * 2;
    start..start + 2
}

/// Index de SPSR pour les modes qui en possèdent un.
fn spsr_index(mode: CpuMode) -> Option<usize> {
    match mode {
        CpuMode::Fiq => Some(0),
        CpuMode::Irq => Some(1),
        CpuMode::Supervisor => Some(2),
        CpuMode::Abort => Some(3),
        CpuMode::Undefined => Some(4),
        CpuMode::User | CpuMode::System => None,
    }
}

/// Permute deux tranches de même longueur (les longueurs sont garanties par
/// les appelants : banques de tailles correspondantes).
fn swap_banks(left: &mut [u32], right: &mut [u32]) {
    for (left_slot, right_slot) in left.iter_mut().zip(right.iter_mut()) {
        core::mem::swap(left_slot, right_slot);
    }
}

/// Fichier de registres complet de l'ARM7TDMI.
///
/// La vue active (`gpr`) est permutée avec la banque du mode quitté puis avec
/// celle du mode entrant : `User`/`System` partagent R13/R14, `FIQ` possède
/// R8..R14 privés, R8..R12 sont partagés par tous les modes sauf `FIQ`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registers {
    /// Vue active : R0..R15 (R15 = PC).
    gpr: [u32; 16],
    /// R8..R12 partagés par tous les modes sauf FIQ.
    shared_r8_r12: [u32; 5],
    /// R8..R14 privés du mode FIQ.
    fiq_r8_r14: [u32; 7],
    /// R13, R14 banqués : 5 banques × 2 registres
    /// \[User/System, IRQ, SVC, ABT, UND\], voir [`bank_slot`].
    banked_sp: [u32; 10],
    /// SPSR : \[FIQ, IRQ, SVC, ABT, UND\].
    spsr: [u32; 5],
    /// CPSR courant (drapeaux + masques + mode).
    cpsr: u32,
}

impl Default for Registers {
    fn default() -> Self {
        Self::new()
    }
}

impl Registers {
    /// État de réinitialisation (GBATEK) : mode Supervisor, IRQ et Fiq masqués,
    /// tous les registres à zéro.
    pub fn new() -> Self {
        Self {
            gpr: [0; 16],
            shared_r8_r12: [0; 5],
            fiq_r8_r14: [0; 7],
            banked_sp: [0; 10],
            spsr: [0; 5],
            cpsr: CpuMode::Supervisor.bits() | FLAG_I | FLAG_F,
        }
    }

    /// Lit le registre `index` (0..=15) ; `None` hors bornes.
    pub fn get(&self, index: usize) -> Option<u32> {
        self.gpr.get(index).copied()
    }

    /// Écrit le registre `index` (0..=15) ; `false` hors bornes.
    pub fn set(&mut self, index: usize, value: u32) -> bool {
        match self.gpr.get_mut(index) {
            Some(slot) => {
                *slot = value;
                true
            }
            None => false,
        }
    }

    /// Compteur de programme (R15).
    pub fn pc(&self) -> u32 {
        self.gpr[15]
    }

    /// Pointeur de pile courant (R13).
    pub fn sp(&self) -> u32 {
        self.gpr[13]
    }

    /// Registre de lien courant (R14).
    pub fn lr(&self) -> u32 {
        self.gpr[14]
    }

    /// CPSR complet.
    pub fn cpsr(&self) -> u32 {
        self.cpsr
    }

    /// Mode courant ; un mode réservé ne peut pas survenir (repli Supervisor).
    pub fn mode(&self) -> CpuMode {
        CpuMode::from_bits(self.cpsr).unwrap_or(CpuMode::Supervisor)
    }

    /// Teste un drapeau/masque du CPSR (ex. [`FLAG_Z`]).
    pub fn flag(&self, mask: u32) -> bool {
        self.cpsr & mask != 0
    }

    /// Pose ou efface un drapeau/masque du CPSR.
    pub fn set_flag(&mut self, mask: u32, set: bool) {
        if set {
            self.cpsr |= mask;
        } else {
            self.cpsr &= !mask;
        }
    }

    /// Écrit le CPSR complet ; un mode réservé est ignoré (bits de mode
    /// conservés) mais les drapeaux sont toujours appliqués.
    pub fn set_cpsr(&mut self, value: u32) {
        match CpuMode::from_bits(value) {
            Some(mode) => {
                self.switch_mode(mode);
                self.cpsr = value;
            }
            None => {
                self.cpsr = (value & !MODE_MASK) | (self.cpsr & MODE_MASK);
            }
        }
    }

    /// SPSR du mode courant ; `None` en `User`/`System`.
    pub fn spsr(&self) -> Option<u32> {
        spsr_index(self.mode()).map(|index| self.spsr[index])
    }

    /// Écrit le SPSR du mode courant ; `false` en `User`/`System`.
    pub fn set_spsr(&mut self, value: u32) -> bool {
        match spsr_index(self.mode()) {
            Some(index) => {
                self.spsr[index] = value;
                true
            }
            None => false,
        }
    }

    /// Change de mode en permutant les banques nécessaires.
    ///
    /// Invariants :
    /// - `User` et `System` partagent R13/R14 (aucune permutation) ;
    /// - la bascule `FIQ` ↔ autre mode permute R8..R14 (FIQ) contre
    ///   R8..R12 partagés + R13/R14 du mode cible ;
    /// - un changement entre deux modes non-FIQ ne permute que R13/R14.
    pub fn switch_mode(&mut self, new_mode: CpuMode) {
        let old_mode = self.mode();
        if old_mode == new_mode {
            return;
        }

        let old_bank = bank_index(old_mode);
        let new_bank = bank_index(new_mode);

        if old_bank.is_none() || new_bank.is_none() {
            // Bascule impliquant FIQ.
            if old_mode == CpuMode::Fiq {
                swap_banks(&mut self.gpr[8..15], &mut self.fiq_r8_r14);
                swap_banks(&mut self.gpr[8..13], &mut self.shared_r8_r12);
                if let Some(index) = new_bank {
                    swap_banks(&mut self.gpr[13..15], &mut self.banked_sp[bank_slot(index)]);
                }
            } else {
                if let Some(index) = old_bank {
                    swap_banks(&mut self.gpr[13..15], &mut self.banked_sp[bank_slot(index)]);
                }
                swap_banks(&mut self.gpr[8..13], &mut self.shared_r8_r12);
                swap_banks(&mut self.gpr[8..15], &mut self.fiq_r8_r14);
            }
        } else if old_bank != new_bank {
            // Deux modes non-FIQ distincts : seule la banque R13/R14 bouge.
            if let (Some(old_index), Some(new_index)) = (old_bank, new_bank) {
                swap_banks(
                    &mut self.gpr[13..15],
                    &mut self.banked_sp[bank_slot(old_index)],
                );
                swap_banks(
                    &mut self.gpr[13..15],
                    &mut self.banked_sp[bank_slot(new_index)],
                );
            }
        }

        self.cpsr = (self.cpsr & !MODE_MASK) | new_mode.bits();
    }
}

#[cfg(test)]
mod tests {
    use super::{CpuMode, FLAG_C, FLAG_Z, Registers};

    #[test]
    fn etat_de_reset_gbatek() {
        let registers = Registers::new();

        assert_eq!(registers.mode(), CpuMode::Supervisor);
        assert_eq!(registers.pc(), 0);
        assert_eq!(registers.get(0), Some(0));
        assert_eq!(registers.get(16), None);
        // IRQ et Fiq masqués au démarrage.
        assert!(registers.flag(super::FLAG_I));
        assert!(registers.flag(super::FLAG_F));
    }

    #[test]
    fn bascule_fiq_et_retour_preserve_r8_r14() {
        let mut registers = Registers::new();
        registers.switch_mode(CpuMode::System);

        // Banque « utilisateur » : R8..R14 = 8..14.
        for index in 8..15 {
            let value = u32::try_from(index).unwrap_or_default();
            assert!(registers.set(index, value));
        }

        // Entrée en FIQ : la banque privée est neuve (zéro).
        registers.switch_mode(CpuMode::Fiq);
        assert_eq!(registers.get(8), Some(0));
        assert_eq!(registers.get(14), Some(0));

        registers.set(13, 0xDEAD_BEEF);
        registers.set(14, 0xCAFE_BABE);

        // Retour : la banque utilisateur est restaurée à l'identique.
        registers.switch_mode(CpuMode::System);
        assert_eq!(registers.get(8), Some(8));
        assert_eq!(registers.get(13), Some(13));
        assert_eq!(registers.get(14), Some(14));

        // Re-entry : les valeurs FIQ sont toujours là.
        registers.switch_mode(CpuMode::Fiq);
        assert_eq!(registers.get(13), Some(0xDEAD_BEEF));
        assert_eq!(registers.get(14), Some(0xCAFE_BABE));
    }

    #[test]
    fn r13_r14_sont_banques_par_mode() {
        let mut registers = Registers::new();

        registers.switch_mode(CpuMode::Supervisor);
        registers.set(13, 0x1111_1111);

        registers.switch_mode(CpuMode::Irq);
        assert_eq!(registers.get(13), Some(0));
        registers.set(13, 0x2222_2222);

        registers.switch_mode(CpuMode::Abort);
        registers.set(13, 0x3333_3333);

        registers.switch_mode(CpuMode::Irq);
        assert_eq!(registers.get(13), Some(0x2222_2222));

        registers.switch_mode(CpuMode::Supervisor);
        assert_eq!(registers.get(13), Some(0x1111_1111));
    }

    #[test]
    fn user_et_system_partagent_leur_banque() {
        let mut registers = Registers::new();
        registers.switch_mode(CpuMode::System);
        registers.set(13, 0x1234_5678);

        registers.switch_mode(CpuMode::User);
        assert_eq!(registers.get(13), Some(0x1234_5678));
        assert_eq!(registers.mode(), CpuMode::User);
    }

    #[test]
    fn spsr_disponible_uniquement_en_mode_a_interruption() {
        let mut registers = Registers::new();
        assert_eq!(registers.spsr(), Some(0));
        assert!(registers.set_spsr(0x0000_00A0));

        registers.switch_mode(CpuMode::System);
        assert_eq!(registers.spsr(), None);
        assert!(!registers.set_spsr(0x1234_5678));

        registers.switch_mode(CpuMode::Supervisor);
        assert_eq!(registers.spsr(), Some(0x0000_00A0));
    }

    #[test]
    fn drapeaux_cpsr_lecture_et_ecriture() {
        let mut registers = Registers::new();
        assert!(!registers.flag(FLAG_Z));

        registers.set_flag(FLAG_Z, true);
        registers.set_flag(FLAG_C, true);
        assert!(registers.flag(FLAG_Z));
        assert!(registers.flag(FLAG_C));

        // Un mode réservé (0b10100) ne remplace pas le mode courant,
        // mais les bits de drapeaux de la valeur écrite sont appliqués.
        registers.set_cpsr(FLAG_C | 0b10_100);
        assert_eq!(registers.mode(), CpuMode::Supervisor);
        assert!(registers.flag(FLAG_C));
        assert!(!registers.flag(FLAG_Z));
    }

    #[test]
    fn toutes_les_banques_r13_r14_sont_independantes() {
        // Régression : les banques se chevauchaient (slot = index au lieu de
        // index * 2) et un changement de mode écrasait la banque voisine.
        let mut registers = Registers::new();
        let modes = [
            CpuMode::System,
            CpuMode::Irq,
            CpuMode::Supervisor,
            CpuMode::Abort,
            CpuMode::Undefined,
        ];

        for (position, mode) in modes.iter().enumerate() {
            registers.switch_mode(*mode);
            let marker = u32::try_from(position + 1).unwrap_or_default() * 0x1111_1111;
            registers.set(13, marker);
        }

        for (position, mode) in modes.iter().enumerate().rev() {
            registers.switch_mode(*mode);
            let marker = u32::try_from(position + 1).unwrap_or_default() * 0x1111_1111;
            assert_eq!(registers.get(13), Some(marker), "banque {mode:?} perdue");
        }
    }
}
