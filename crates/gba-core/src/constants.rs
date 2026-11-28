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
