//! Carte mémoire complète de la GBA (ticket **S2-02**, ADR-004).
//!
//! Régions contiguës, miroirs matériels, fenêtre I/O — implémente
//! [`gba_core::Bus`]. **Aucun timing** ici (ADR-004 §3) : le compteur
//! d'accès reste à 0 jusqu'à S2-03/S2-12.

use gba_core::{
    Bus, CYCLES_PER_HBLANK, CYCLES_PER_SCANLINE, CycleCount, Event, SCANLINES_PER_FRAME, Scheduler,
    VISIBLE_SCANLINES,
};
use serde::{Deserialize, Serialize};

/// Taille du BIOS (16 Ko).
const BIOS_SIZE: usize = 0x4000;
/// Taille de l'EWRAM (256 Ko).
const EWRAM_SIZE: usize = 0x4_0000;
/// Taille de l'IWRAM (32 Ko).
const IWRAM_SIZE: usize = 0x8000;
/// Fenêtre d'I/O (1 Ko).
const IO_SIZE: usize = 0x400;
/// DISPSTAT (bits 0..7) : drapeaux matériels + bits d'enregistrement.
const DISPSTAT_OFFSET: usize = 4;
/// VCOUNT (bit 0..7) : numéro de scanline courant — lecture seule (S2-08).
const VCOUNT_OFFSET: usize = 6;
/// Offset `IE` (16 bits) — masque d'interruptions autorisées.
const IE_OFFSET: usize = 0x200;
/// Offset `IF` (16 bits) — **écriture « 1 pour effacer »** (GBATEK).
const IF_OFFSET: usize = 0x202;
/// Offset `IME` (bit 0) — validation globale.
const IME_OFFSET: usize = 0x208;
/// DISPSTAT : enable IRQ VBlank (bit 3) / HBlank (bit 4) / VCount (bit 5).
const DISPSTAT_VBLANK_IRQ: u8 = 0b0000_1000;
const DISPSTAT_HBLANK_IRQ: u8 = 0b0001_0000;
const DISPSTAT_VCOUNT_IRQ: u8 = 0b0010_0000;
/// Masque des bits matériels en écriture (lecture seule).
const DISPSTAT_HARDWARE_BITS: u8 = 0b0000_0111;
/// Palette (1 Ko).
const PALETTE_SIZE: usize = 0x400;
/// VRAM : 96 Ko utiles.
const VRAM_SIZE: usize = 0x18_000;
/// OAM (1 Ko).
const OAM_SIZE: usize = 0x400;
/// SRAM/Flash (64 Ko, bus 8 bits).
const SRAM_SIZE: usize = 0x1_0000;
/// Fenêtre GamePak : 32 Mo (miroirs 0x08/0x0A/0x0C).
const ROM_WINDOW: u32 = 0x0200_0000;

/// Régions physiques mappées.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Region {
    Bios,
    Ewram,
    Iwram,
    Io,
    Palette,
    Vram,
    Oam,
    Rom,
    Sram,
}

/// Carte mémoire complète, sérialisable (état *Time-Travel*, ADR-001).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryMap {
    bios: Vec<u8>,
    ewram: Vec<u8>,
    iwram: Vec<u8>,
    io: Vec<u8>,
    palette: Vec<u8>,
    vram: Vec<u8>,
    oam: Vec<u8>,
    rom: Vec<u8>,
    sram: Vec<u8>,
    /// Ordonnanceur partagé (ADR-004 §1 : le bus en est propriétaire).
    scheduler: Scheduler,
    /// Prochaine scanline dont le HBlank sera émis (0..228).
    hblank_index: u64,
    /// VBlank déjà émis pour la trame courante.
    vblank_emitted: bool,
    /// Cycle de début de trame courant (repère absolu).
    frame_base: CycleCount,
    /// Événements émis et en attente de consommation.
    pending: Vec<Event>,
    /// Dernière scanline observée (détection du front VCount, S2-08).
    last_line: u8,
}

impl Default for MemoryMap {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryMap {
    /// Carte vide, toutes les régions à zéro (la ROM grossit à la demande
    /// lors du chargement — aucune allocation dans les lectures).
    pub fn new() -> Self {
        Self {
            bios: vec![0; BIOS_SIZE],
            ewram: vec![0; EWRAM_SIZE],
            iwram: vec![0; IWRAM_SIZE],
            io: vec![0; IO_SIZE],
            palette: vec![0; PALETTE_SIZE],
            vram: vec![0; VRAM_SIZE],
            oam: vec![0; OAM_SIZE],
            rom: Vec::new(),
            sram: vec![0; SRAM_SIZE],
            scheduler: Scheduler::new(),
            hblank_index: 0,
            vblank_emitted: false,
            frame_base: 0,
            pending: Vec::new(),
            last_line: 0,
        }
    }

    /// Numéro de scanline courant (0..=227).
    fn vcount(&self) -> u8 {
        let pos = self.scheduler.now().saturating_sub(self.frame_base);
        let line = pos / CYCLES_PER_SCANLINE;
        u8::try_from(line.min(u64::from(SCANLINES_PER_FRAME) - 1)).unwrap_or(0)
    }

    /// Octet de poids faible de DISPSTAT (S2-08) : drapeaux matériels
    /// synthétisés depuis l'horloge + bits d'enregistrement (3..7).
    fn read_dispstat_low(&self) -> u8 {
        let stored = self.io.get(DISPSTAT_OFFSET).copied().unwrap_or(0) & !DISPSTAT_HARDWARE_BITS;
        let pos = self.scheduler.now().saturating_sub(self.frame_base);
        let line = pos / CYCLES_PER_SCANLINE;
        let line_pos = pos % CYCLES_PER_SCANLINE;

        let vblank =
            u8::from(line >= u64::from(VISIBLE_SCANLINES) && line < u64::from(SCANLINES_PER_FRAME));
        let hblank = u8::from(line_pos >= CYCLES_PER_SCANLINE - CYCLES_PER_HBLANK);
        let setting = self.io.get(DISPSTAT_OFFSET + 1).copied().unwrap_or(0);
        let vcount = u8::from(line == u64::from(setting) && line < u64::from(SCANLINES_PER_FRAME));

        stored | vblank | (hblank << 1) | (vcount << 2)
    }

    /// Ordonnanceur partagé (lecture seule).
    pub fn scheduler(&self) -> &Scheduler {
        &self.scheduler
    }

    /// Ordonnanceur partagé (mutation — planification d'événements externes).
    pub fn scheduler_mut(&mut self) -> &mut Scheduler {
        &mut self.scheduler
    }

    /// Fait avancer le temps matériel et **émet les événements arrivés à
    /// échéance** (HBlank à `ligne × 1232 + 960`, VBlank à la ligne 160,
    /// fin de trame à `228 × 1232`) — ADR-004 §1.
    pub fn tick(&mut self, cycles: u64) {
        self.scheduler.advance(cycles);
        while let Some((_, event)) = self.next_event() {
            self.pending.push(event);
            self.record(event);
        }

        // IRQ VCount (DISPSTAT bit 5) : front à chaque changement de ligne.
        let line = self.vcount();
        if line != self.last_line {
            let setting = self.io.get(DISPSTAT_OFFSET + 1).copied().unwrap_or(0);
            let enabled = self.io.get(DISPSTAT_OFFSET).copied().unwrap_or(0) & DISPSTAT_VCOUNT_IRQ;
            if line == setting && enabled != 0 {
                self.set_interrupt_flag(2);
            }
            self.last_line = line;
        }
    }

    /// Pose le bit `bit` dans `IF`.
    fn set_interrupt_flag(&mut self, bit: u8) {
        let offset = IF_OFFSET + usize::from(bit / 8);
        let mask = 1_u8 << (bit % 8);
        if let Some(slot) = self.io.get_mut(offset) {
            *slot |= mask;
        }
    }

    /// Lit un registre I/O de 16 bits (`IE`, `IF`...).
    fn read_io16(&self, offset: usize) -> u16 {
        let low = u16::from(self.io.get(offset).copied().unwrap_or(0));
        let high = u16::from(self.io.get(offset + 1).copied().unwrap_or(0));
        low | (high << 8)
    }

    /// Retire et retourne les événements émis depuis le dernier appel.
    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.pending)
    }

    /// Prochain événement si son cycle d'échéance est atteint.
    fn next_event(&self) -> Option<(CycleCount, Event)> {
        let now = self.scheduler.now();
        let frame_len = u64::from(SCANLINES_PER_FRAME) * CYCLES_PER_SCANLINE;

        let mut best: Option<(CycleCount, Event)> = None;
        if self.hblank_index < u64::from(SCANLINES_PER_FRAME) {
            let at = self.frame_base
                + self.hblank_index * CYCLES_PER_SCANLINE
                + (CYCLES_PER_SCANLINE - CYCLES_PER_HBLANK);
            best = Some((at, Event::HBlankStart));
        }
        if !self.vblank_emitted {
            let at = self.frame_base + u64::from(VISIBLE_SCANLINES) * CYCLES_PER_SCANLINE;
            if best.map(|(cycle, _)| at < cycle).unwrap_or(true) {
                best = Some((at, Event::VBlankStart));
            }
        }
        let frame_end = self.frame_base + frame_len;
        if best.map(|(cycle, _)| frame_end <= cycle).unwrap_or(true) {
            best = Some((frame_end, Event::FrameComplete));
        }
        best.filter(|(cycle, _)| *cycle <= now)
    }

    /// Comptabilise un événement émis et fait avancer l'état du séquenceur.
    fn record(&mut self, event: Event) {
        match event {
            Event::HBlankStart => {
                self.hblank_index = self.hblank_index.saturating_add(1);
                // Le bit d'enregistrement DISPSTAT conditionne la requête (S2-04).
                if self.io.get(DISPSTAT_OFFSET).copied().unwrap_or(0) & DISPSTAT_HBLANK_IRQ != 0 {
                    self.set_interrupt_flag(1);
                }
            }
            Event::VBlankStart => {
                self.vblank_emitted = true;
                if self.io.get(DISPSTAT_OFFSET).copied().unwrap_or(0) & DISPSTAT_VBLANK_IRQ != 0 {
                    self.set_interrupt_flag(0);
                }
            }
            Event::FrameComplete => {
                self.frame_base = self
                    .frame_base
                    .saturating_add(u64::from(SCANLINES_PER_FRAME) * CYCLES_PER_SCANLINE);
                self.hblank_index = 0;
                self.vblank_emitted = false;
            }
            _ => {}
        }
    }

    /// Région + offset (miroirs appliqués) ; `None` = non mappé.
    fn locate(addr: u32) -> Option<(Region, usize)> {
        match addr >> 24 {
            0x00 => Some((Region::Bios, masked(addr, 0x3FFF))),
            0x02 => Some((Region::Ewram, masked(addr, 0x3_FFFF))),
            0x03 => Some((Region::Iwram, masked(addr, 0x7FFF))),
            0x04 => Some((Region::Io, masked(addr, 0x3FF))),
            0x05 => Some((Region::Palette, masked(addr, 0x3FF))),
            0x06 => Some((Region::Vram, vram_offset(masked(addr, 0x1_FFFF)))),
            0x07 => Some((Region::Oam, masked(addr, 0x3FF))),
            // GamePak : miroirs des fenêtres 0x08 / 0x0A / 0x0C (32 Mo chacune).
            0x08..=0x0D => Some((Region::Rom, rom_offset(addr))),
            0x0E => Some((Region::Sram, masked(addr, 0xFFFF))),
            _ => None,
        }
    }

    fn slice_of(&mut self, region: Region) -> &mut [u8] {
        match region {
            Region::Bios => &mut self.bios,
            Region::Ewram => &mut self.ewram,
            Region::Iwram => &mut self.iwram,
            Region::Io => &mut self.io,
            Region::Palette => &mut self.palette,
            Region::Vram => &mut self.vram,
            Region::Oam => &mut self.oam,
            Region::Rom => &mut self.rom,
            Region::Sram => &mut self.sram,
        }
    }
}

/// Masque d'adresse (miroirs matériels), conversion sans panic.
fn masked(addr: u32, mask: u32) -> usize {
    usize::try_from(addr & mask).unwrap_or(0)
}

/// Offset dans la fenêtre VRAM (fenêtre matérielle de 128 Ko) : les 32 Ko
/// supérieures (0x0601_8000+) miroitent les 32 Ko initiales — règle à
/// confirmer sur les démos TONC (Sprint 3).
fn vram_offset(raw: usize) -> usize {
    if raw >= VRAM_SIZE {
        raw - VRAM_SIZE
    } else {
        raw
    }
}

/// Offset GamePak dans la fenêtre de 32 Mo.
fn rom_offset(addr: u32) -> usize {
    usize::try_from(addr.wrapping_sub(0x0800_0000) % ROM_WINDOW).unwrap_or(0)
}

impl Bus for MemoryMap {
    fn read8(&mut self, addr: u32) -> u8 {
        match Self::locate(addr) {
            // DISPSTAT réel (S2-08) : drapeaux VBlank/HBlank/VCount calculés
            // depuis l'horloge — remplace le hack temporaire de l'ADR-003.
            Some((Region::Io, DISPSTAT_OFFSET)) => self.read_dispstat_low(),
            // VCOUNT : scanline courant, lecture seule.
            Some((Region::Io, VCOUNT_OFFSET)) => self.vcount(),
            Some((Region::Rom, offset)) => self.rom.get(offset).copied().unwrap_or(0),
            Some((region, offset)) => self.slice_of(region).get(offset).copied().unwrap_or(0),
            None => 0,
        }
    }

    fn read16(&mut self, addr: u32) -> u16 {
        // Bus 8 bits du SRAM : l'octet est DUPliqué sur les deux lanes
        // (GBATEK) — à confirmer par les save tests (S2-10).
        if matches!(Self::locate(addr), Some((Region::Sram, _))) {
            let byte = self.read8(addr);
            return u16::from(byte) | (u16::from(byte) << 8);
        }
        let low = u16::from(self.read8(addr));
        let high = u16::from(self.read8(addr.wrapping_add(1)));
        low | (high << 8)
    }

    fn read32(&mut self, addr: u32) -> u32 {
        if matches!(Self::locate(addr), Some((Region::Sram, _))) {
            let byte = u32::from(self.read8(addr));
            return byte | (byte << 8) | (byte << 16) | (byte << 24);
        }
        let low = u32::from(self.read16(addr));
        let high = u32::from(self.read16(addr.wrapping_add(2)));
        low | (high << 16)
    }

    fn write8(&mut self, addr: u32, value: u8) {
        // DISPSTAT : bits 0..2 en lecture seule ; VCOUNT : lecture seule (S2-08).
        if let Some((Region::Io, offset)) = Self::locate(addr) {
            if offset == DISPSTAT_OFFSET {
                if let Some(slot) = self.io.get_mut(DISPSTAT_OFFSET) {
                    *slot = value & !DISPSTAT_HARDWARE_BITS;
                }
                return;
            }
            if offset == VCOUNT_OFFSET {
                return;
            }
        }
        // IF : écriture « 1 pour effacer » (GBATEK).
        if let Some((Region::Io, offset)) = Self::locate(addr) {
            if offset == IF_OFFSET || offset == IF_OFFSET + 1 {
                if let Some(slot) = self.io.get_mut(offset) {
                    *slot &= !value;
                }
                return;
            }
        }
        match Self::locate(addr) {
            // BIOS = ROM : les écritures sont ignorées (GBATEK).
            Some((Region::Bios, _)) => {}
            Some((Region::Rom, offset)) => {
                if offset >= self.rom.len() {
                    self.rom.resize(offset + 1, 0);
                }
                self.rom[offset] = value;
            }
            Some((region, offset)) => {
                if let Some(slot) = self.slice_of(region).get_mut(offset) {
                    *slot = value;
                }
            }
            None => {}
        }
    }

    fn write16(&mut self, addr: u32, value: u16) {
        // IF : écriture « 1 pour effacer » (GBATEK).
        if let Some((Region::Io, offset)) = Self::locate(addr) {
            if offset == IF_OFFSET || offset == IF_OFFSET + 1 {
                let shift = (offset - IF_OFFSET) * 8;
                let mask = value << shift;
                if let Some(low) = self.io.get_mut(IF_OFFSET) {
                    *low &= !u8::try_from(mask & 0xFF).unwrap_or(0);
                }
                if let Some(high) = self.io.get_mut(IF_OFFSET + 1) {
                    *high &= !u8::try_from(mask >> 8).unwrap_or(0);
                }
                return;
            }
        }
        if matches!(Self::locate(addr), Some((Region::Sram, _))) {
            // Bus 8 bits : seul l'octet de poids faible est écrit (GBATEK).
            self.write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
            return;
        }
        self.write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
        self.write8(addr.wrapping_add(1), u8::try_from(value >> 8).unwrap_or(0));
    }

    fn tick(&mut self, cycles: u64) {
        // Appel explicite à la méthode inhérente (éviter l'auto-récursion).
        MemoryMap::tick(self, cycles);
    }

    /// `IME && (IE & IF)` — ticket S2-04.
    fn irq_pending(&self) -> bool {
        let enabled = self
            .io
            .get(IME_OFFSET)
            .map(|value| value & 1 == 1)
            .unwrap_or(false);
        if !enabled {
            return false;
        }
        self.read_io16(IE_OFFSET) & self.read_io16(IF_OFFSET) != 0
    }

    fn write32(&mut self, addr: u32, value: u32) {
        if matches!(Self::locate(addr), Some((Region::Sram, _))) {
            self.write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
            return;
        }
        self.write16(addr, u16::try_from(value & 0xFFFF).unwrap_or(0));
        self.write16(
            addr.wrapping_add(2),
            u16::try_from(value >> 16).unwrap_or(0),
        );
    }
}
