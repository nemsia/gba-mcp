//! Tests d'acceptation du contrat `Bus` (Sprint 1).
//!
//! Périmètre `@qa-reviewer`. L'implémentation réelle du bus arrive au Sprint 2
//! (`gba-mem`) : ces tests verrouillent ici la **forme et la sémantique** du
//! trait `gba_core::Bus` livré par `@architect`, en le consommant exactement
//! comme le fera le CPU (`<B: Bus>`, dispatch statique).

use gba_core::Bus;

/// Mémoire plate de 1 Ko, little-endian, sans waitstates.
///
/// Sert uniquement de lot de tests pour le contrat : la vraie carte mémoire
/// (BIOS, IWRAM, EWRAM, GamePak) est portée par `gba-mem`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct StubBus {
    ram: [u8; 1024],
}

impl StubBus {
    fn new() -> Self {
        Self { ram: [0; 1024] }
    }

    /// Index physique : miroir modulaire, comme un bus réel masque ses adresses.
    fn offset(addr: u32) -> usize {
        let wrapped = addr % 1024;
        wrapped as usize
    }
}

impl Bus for StubBus {
    fn read8(&mut self, addr: u32) -> u8 {
        let index = Self::offset(addr);
        self.ram[index]
    }

    fn read16(&mut self, addr: u32) -> u16 {
        let base = Self::offset(addr);
        let low = u16::from(self.ram[base]);
        let high = u16::from(self.ram[base + 1]);
        low | (high << 8)
    }

    fn read32(&mut self, addr: u32) -> u32 {
        let base = Self::offset(addr);
        let mut word = u32::from(self.ram[base]);
        word |= u32::from(self.ram[base + 1]) << 8;
        word |= u32::from(self.ram[base + 2]) << 16;
        word |= u32::from(self.ram[base + 3]) << 24;
        word
    }

    fn write8(&mut self, addr: u32, value: u8) {
        let index = Self::offset(addr);
        self.ram[index] = value;
    }

    fn write16(&mut self, addr: u32, value: u16) {
        let base = Self::offset(addr);
        self.ram[base] = u8::try_from(value & 0xFF).unwrap_or(0);
        self.ram[base + 1] = u8::try_from((value >> 8) & 0xFF).unwrap_or(0);
    }

    fn write32(&mut self, addr: u32, value: u32) {
        let base = Self::offset(addr);
        self.ram[base] = u8::try_from(value & 0xFF).unwrap_or(0);
        self.ram[base + 1] = u8::try_from((value >> 8) & 0xFF).unwrap_or(0);
        self.ram[base + 2] = u8::try_from((value >> 16) & 0xFF).unwrap_or(0);
        self.ram[base + 3] = u8::try_from((value >> 24) & 0xFF).unwrap_or(0);
    }
}

/// Le CPU et le PPU consomment le bus par générique statique : ce helper
/// garantit que le contrat reste utilisable `<B: Bus>` sans dispatch dynamique.
fn access_generique<B: Bus>(bus: &mut B, addr: u32) -> u32 {
    bus.write32(addr, 0xDEAD_BEEF);
    bus.read32(addr)
}

#[test]
fn ecriture_lecture_16_bits_little_endian() {
    let mut bus = StubBus::new();
    bus.write16(0x0100, 0x1234);

    assert_eq!(bus.read8(0x0100), 0x34);
    assert_eq!(bus.read8(0x0101), 0x12);
    assert_eq!(bus.read16(0x0100), 0x1234);
}

#[test]
fn ecriture_lecture_32_bits_little_endian() {
    let mut bus = StubBus::new();
    bus.write32(0x0200, 0xDEAD_BEEF);

    assert_eq!(bus.read32(0x0200), 0xDEAD_BEEF);
    assert_eq!(bus.read8(0x0200), 0xEF);
    assert_eq!(bus.read8(0x0203), 0xDE);
    assert_eq!(bus.read16(0x0202), 0xDEAD);
}

#[test]
fn contrat_utilisable_avec_une_generique_statique() {
    let mut bus = StubBus::new();
    assert_eq!(access_generique(&mut bus, 0x0040), 0xDEAD_BEEF);
}

#[test]
fn determinisme_meme_sequence_meme_lecture() {
    let mut first = StubBus::new();
    let mut second = StubBus::new();

    for offset in (0..256).step_by(4) {
        let addr = u32::try_from(offset).unwrap_or_default();
        let pattern = u32::from(u8::try_from(offset).unwrap_or(0)).wrapping_mul(0x0101_0101);
        first.write32(addr, pattern);
        second.write32(addr, pattern);
    }

    let first_reads: Vec<u32> = (0..16)
        .map(|index| first.read32(u32::try_from(index * 4).unwrap_or_default()))
        .collect();
    let second_reads: Vec<u32> = (0..16)
        .map(|index| second.read32(u32::try_from(index * 4).unwrap_or_default()))
        .collect();

    assert_eq!(first_reads, second_reads);
}

#[test]
fn load_rom_remplit_la_fenetre_rom_via_le_chemin_par_defaut() {
    // `Bus::load_rom` (défaut) : remplissage octet par octet à ROM_BASE —
    // le CPU ne doit plus dépendre des écritures bus pour charger une image
    // (les écritures ROM applicatives sont ignorées, GBATEK Write « - »).
    let mut bus = StubBus::new();
    bus.load_rom(&[0xAA, 0xBB, 0xCC, 0xDD]);

    assert_eq!(bus.read8(0x0800_0000), 0xAA, "octet 0");
    assert_eq!(bus.read8(0x0800_0001), 0xBB, "octet 1");
    assert_eq!(bus.read16(0x0800_0002), 0xDDCC, "demi-mot final");
}
