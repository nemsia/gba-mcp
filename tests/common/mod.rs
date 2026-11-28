//! Bus des tests d'acceptation — **la duplication ADR-003 est levée (S2-09)** :
//! les suites utilisent directement [`gba_mem::MemoryMap`], l'unique bus du
//! dépôt (régions, miroirs, bus 8 bits, DISPSTAT/VCOUNT réels, IRQ, Timers,
//! DMA). Ce module ne fournit plus que des alias pour les tests.

#![allow(unused_imports)] // re-exports utilisés à la carte par chaque suite

pub(crate) use gba_mem::IWRAM_BASE;
pub(crate) use gba_mem::MemoryMap as FlatBus;
