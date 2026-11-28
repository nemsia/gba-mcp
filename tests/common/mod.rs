//! Bus à mémoire plate des tests d'acceptation (**ADR-003**).
//!
//! Chaque région est contiguë, pré-allouée à la construction (aucune allocation
//! dans les accès) et miroitée comme sur le matériel :
//!
//! | Région | Base | Taille |
//! | :--- | :--- | :--- |
//! | BIOS | `0x0000_0000` | 16 Ko (zéros : pas de dump BIOS au Sprint 1) |
//! | EWRAM | `0x0200_0000` | 256 Ko |
//! | IWRAM | `0x0300_0000` | 32 Ko |
//! | I/O | `0x0400_0000` | 1 Ko (DISPSTAT : front VBlank alternant) |
//! | GamePak ROM | `0x0800_0000` | 8 Mo |
//!
//! Toute autre adresse est **ignorée** en écriture et lit `0` en lecture
//! (pas d'*open bus* au Sprint 1). Le bus est sérialisable : il entre dans
//! l'état de la machine pour le *Time-Travel* (ADR-001).

use gba_core::Bus;
use serde::{Deserialize, Serialize};

/// Base de la RAM interne (IWRAM).
pub(crate) const IWRAM_BASE: u32 = 0x0300_0000;
/// Taille du BIOS (16 Ko).
const BIOS_SIZE: usize = 0x4000;
/// Taille de l'EWRAM (256 Ko).
const EWRAM_SIZE: usize = 0x4_0000;
/// Taille de l'IWRAM (32 Ko).
const IWRAM_SIZE: usize = 0x8000;
/// Offset de DISPSTAT (`STAT_VBLANK_FLG = 1 shl 0`) dans la fenêtre I/O.
const DISPSTAT_OFFSET: usize = 4;
/// Taille de la fenêtre d'I/O mappée (1 Ko).
const IO_SIZE: usize = 0x400;
/// Base du GamePak ROM.
const ROM_BASE: u32 = 0x0800_0000;
/// Taille du GamePak ROM mappée par ce bus (8 Mo).
const ROM_SIZE: usize = 0x80_0000;
/// Masque de miroir du GamePak (8 Mo - 1), identique aux masques des autres
/// régions mais en `u32` pour l'arithmétique d'adresse.
const ROM_MASK: u32 = 0x007F_FFFF;

/// Bus mémoire de test, régions contiguës, sérialisable.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct FlatBus {
    bios: Vec<u8>,
    ewram: Vec<u8>,
    iwram: Vec<u8>,
    rom: Vec<u8>,
    io: Vec<u8>,
}

impl FlatBus {
    /// Construit un bus vide, toutes régions à zéro.
    pub(crate) fn new() -> Self {
        Self {
            bios: vec![0; BIOS_SIZE],
            ewram: vec![0; EWRAM_SIZE],
            iwram: vec![0; IWRAM_SIZE],
            rom: vec![0; ROM_SIZE],
            io: vec![0; IO_SIZE],
        }
    }

    /// Région physique + offset miroir, `None` si l'adresse n'est pas mappée.
    fn locate(addr: u32) -> Option<(Region, usize)> {
        match addr >> 24 {
            0x00 => Some((Region::Bios, masked(addr, 0x3FFF))),
            0x02 => Some((Region::Ewram, masked(addr, 0x3FFFF))),
            0x03 => Some((Region::Iwram, masked(addr, 0x7FFF))),
            0x04 => Some((Region::Io, masked(addr, 0x3FF))),
            // GamePak : miroirs des 8 Mo sur toute la plage 0x08..0x0D.
            0x08..=0x0D => Some((Region::Rom, masked(addr.wrapping_sub(ROM_BASE), ROM_MASK))),
            _ => None,
        }
    }

    fn slice_of(&mut self, region: Region) -> &mut [u8] {
        match region {
            Region::Bios => &mut self.bios,
            Region::Ewram => &mut self.ewram,
            Region::Iwram => &mut self.iwram,
            Region::Rom => &mut self.rom,
            Region::Io => &mut self.io,
        }
    }
}

/// Régions mappées par [`FlatBus`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Region {
    Bios,
    Ewram,
    Iwram,
    Io,
    Rom,
}

/// Masque d'adresse sur `mask` bits (miroirs matériels), converti sans panic.
fn masked(addr: u32, mask: u32) -> usize {
    usize::try_from(addr & mask).unwrap_or(0)
}

impl Bus for FlatBus {
    fn read8(&mut self, addr: u32) -> u8 {
        match Self::locate(addr) {
            // DISPSTAT : le bit VBlank (STAT_VBLANK_FLG = 1 shl 0) alterne à
            // chaque lecture, ce qui débloque la macro `m_vsync` des ROMs de
            // test (leur boucle attend un front montant puis descendant).
            // Le vrai registre arrive avec le PPU au Sprint 3 (ADR-003).
            Some((Region::Io, DISPSTAT_OFFSET)) => {
                let toggled = self.io.get(DISPSTAT_OFFSET).copied().unwrap_or(0) ^ 0b1;
                if let Some(slot) = self.io.get_mut(DISPSTAT_OFFSET) {
                    *slot = toggled;
                }
                toggled
            }
            Some((region, offset)) => self.slice_of(region).get(offset).copied().unwrap_or(0),
            None => 0,
        }
    }

    fn read16(&mut self, addr: u32) -> u16 {
        let low = u16::from(self.read8(addr));
        let high = u16::from(self.read8(addr.wrapping_add(1)));
        low | (high << 8)
    }

    fn read32(&mut self, addr: u32) -> u32 {
        let low = u32::from(self.read16(addr));
        let high = u32::from(self.read16(addr.wrapping_add(2)));
        low | (high << 16)
    }

    fn write8(&mut self, addr: u32, value: u8) {
        if let Some((region, offset)) = Self::locate(addr) {
            if let Some(slot) = self.slice_of(region).get_mut(offset) {
                *slot = value;
            }
        }
    }

    fn write16(&mut self, addr: u32, value: u16) {
        self.write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
        self.write8(addr.wrapping_add(1), u8::try_from(value >> 8).unwrap_or(0));
    }

    fn write32(&mut self, addr: u32, value: u32) {
        self.write16(addr, u16::try_from(value & 0xFFFF).unwrap_or(0));
        self.write16(
            addr.wrapping_add(2),
            u16::try_from(value >> 16).unwrap_or(0),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{FlatBus, IWRAM_BASE};
    use gba_core::Bus;

    #[test]
    fn les_registres_de_memoire_sont_independants() {
        let mut bus = FlatBus::new();

        bus.write32(IWRAM_BASE + 0x10, 0xDEAD_BEEF);
        bus.write32(0x0200_0004, 0x0000_0001); // EWRAM
        bus.write32(0x0F00_0000, 0x1234_5678); // non mappé : écriture ignorée

        assert_eq!(bus.read32(IWRAM_BASE + 0x10), 0xDEAD_BEEF);
        assert_eq!(bus.read32(0x0200_0004), 1);
        assert_eq!(bus.read32(0x0F00_0000), 0);
    }

    #[test]
    fn les_miroirs_fonctionnent() {
        let mut bus = FlatBus::new();
        bus.write32(IWRAM_BASE + 0x10, 0x0BAD_F00D);
        // IWRAM miroité toutes les 32 Ko dans la plage 0x03.
        assert_eq!(bus.read32(IWRAM_BASE + 0x8010), 0x0BAD_F00D);
    }

    #[test]
    fn lecture_sur_une_adresse_non_mappee_retourne_zero() {
        let mut bus = FlatBus::new();
        assert_eq!(bus.read8(0x0400_0000), 0);
        assert_eq!(bus.read16(0x1000_0000), 0);
        assert_eq!(bus.read32(0xFFFF_FFFC), 0);
    }
}
