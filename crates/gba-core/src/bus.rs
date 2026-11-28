//! Contrat de bus mémoire ([`Bus`]).
//!
//! Toutes les accès mémoire du CPU, du PPU et du DMA transitent par ce trait.
//! L'implémentation de référence est portée par `gba-mem` (carte mémoire
//! complète, waitstates, DMA et Timers).
//!
//! Les adresses sont des adresses **bus** 32 bits (déjà masquées par le
//! décodeur d'accès) : voir GBATEK « Internal Memory Map ».

/// Bus mémoire de la console.
///
/// Décrit le minimum vital de lecture/écriture sur le bus. Les implémentations
/// doivent être déterministes : la même séquence d'accès sur le même état
/// produit toujours les mêmes valeurs et les mêmes effets de bord.
///
/// La généricité statique `<B: Bus>` est privilégiée sur `dyn Bus` dans les
/// boucles critiques (CPU/PPU) afin d'éviter tout dispatch dynamique.
pub trait Bus {
    /// Lit un octet à `addr`.
    fn read8(&mut self, addr: u32) -> u8;

    /// Lit un demi-mot (16 bits) à `addr` — accès aligné sur 2 octets.
    fn read16(&mut self, addr: u32) -> u16;

    /// Lit un mot (32 bits) à `addr` — accès aligné sur 4 octets.
    fn read32(&mut self, addr: u32) -> u32;

    /// Écrit un octet à `addr`.
    fn write8(&mut self, addr: u32, value: u8);

    /// Écrit un demi-mot (16 bits) à `addr`.
    fn write16(&mut self, addr: u32, value: u16);

    /// Écrit un mot (32 bits) à `addr`.
    fn write32(&mut self, addr: u32, value: u32);
}
