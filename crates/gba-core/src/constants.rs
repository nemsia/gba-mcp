//! Constantes matérielles — source de vérité : spécification **GBATEK**.

/// Horloge maître de la GBA : 16,78 MHz (2²⁴ Hz).
pub const MASTER_CLOCK_HZ: u64 = 16_777_216;

/// Largeur de l'écran en pixels (résolution native).
pub const SCREEN_WIDTH: u16 = 240;

/// Hauteur de l'écran en pixels (résolution native).
pub const SCREEN_HEIGHT: u16 = 160;

/// Nombre de cycles (16,78 MHz) par scanline : 960 de dessin + 272 de HBlank.
pub const CYCLES_PER_SCANLINE: u64 = 1232;

/// Cycles de HBlank en fin de scanline (fenêtre pendant laquelle le DMA et le PPU sont actifs).
pub const CYCLES_PER_HBLANK: u64 = 272;

/// Scanlines visibles à l'écran.
pub const VISIBLE_SCANLINES: u16 = 160;

/// Nombre total de scanlines par trame : 160 visibles + 68 de VBlank.
pub const SCANLINES_PER_FRAME: u16 = 228;

/// Base des registres `TMnCNT_L` (`0x0400_0100 + 4n`), GBATEK « Timers ».
/// Valeur de recharge du timer `n` (demi-mot en écriture seule).
pub const TMNCNT_L_BASE: u32 = 0x0400_0100;

/// Base des registres `TMnCNT_H` (`0x0400_0102 + 4n`), GBATEK « Timers ».
/// Bit 7 = validation du timer, bits 0-1 = préscaleur (0 = /1, 1 = /64,
/// 2 = /256, 3 = /1024).
pub const TMNCNT_H_BASE: u32 = 0x0400_0102;

/// Masque du bit 7 de `TMnCNT_H` : validation du timer (GBATEK).
pub const TIMER_ENABLE_MASK: u16 = 0x0080;

/// Masque des bits 0-1 de `TMnCNT_H` : préscaleur (GBATEK).
pub const TIMER_PRESCALER_MASK: u16 = 0x0003;
