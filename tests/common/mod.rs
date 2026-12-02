//! Bus des tests d'acceptation — **la duplication ADR-003 est levée (S2-09)** :
//! les suites utilisent directement [`gba_mem::MemoryMap`], l'unique bus du
//! dépôt (régions, miroirs, bus 8 bits, DISPSTAT/VCOUNT réels, IRQ, Timers,
//! DMA). Ce module ne fournit plus que des alias pour les tests, plus un
//! **bus de traçage** pour les observables non chronométriques.

#![allow(unused_imports)] // re-exports utilisés à la carte par chaque suite
#![allow(dead_code)] // chaque binaire de test compile sa propre copie du module

pub(crate) use gba_mem::IWRAM_BASE;
pub(crate) use gba_mem::MemoryMap as FlatBus;

use gba_core::Bus;

/// Adresse du registre `IF` (GBATEK, `04000202h`) — seules les écritures
/// 16 bits à cette adresse sont tracées.
const IF_IO: u32 = 0x0400_0202;
/// Demande d'interruption Timer0 (IF bit 3).
const IF_TIMER0: u16 = 0x0008;

/// Bus de **traçage des écritures sur `IF`** (ADR-004 §3, « Observable du
/// repli `simule` »).
///
/// Enveloppe une carte intérieure et lui **délègue l'intégralité du trait
/// [`Bus`]** : aucune sémantique n'est modifiée (les défauts du trait
/// contourneraient `MemoryMap` et changeraient le comportement). Le seul
/// ajout est l'enregistrement des `write16` reçues à l'adresse d'`IF`, dans
/// l'ordre.
///
/// C'est l'observable **non chronométrique** de l'acquittement d'`IF3` : la
/// valeur écrite sur `IF` est le masque « 1 pour effacer » (GBATEK), donc
/// `value & 0x0008 != 0` prouve que le bit 3 a été acquitté, quel que soit
/// le moment où le test relit le registre.
///
/// `Serialize`/`Deserialize` (règle projet « sérialisation universelle ») :
/// requis pour que `Cpu<TraceBus<MemoryMap>>` satisfasse `Machine` (donc
/// `Cpu::load_rom`), sans quoi le wrapper ne serait pas substituable.
///
/// ⚠️ **Complétude de la délégation** : les 27 méthodes **actuelles** du
/// trait [`Bus`] sont déléguées ci-dessous, sans exception. Une **nouvelle**
/// méthode du trait (même à défaut) doit être ajoutée ici : un défaut hérité
/// contournerait `MemoryMap` et modifierait silencieusement le scénario —
/// aucun test ne détecte cette omission (le code compilerait).
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct TraceBus<B> {
    inner: B,
    /// Écritures 16 bits reçues à l'adresse d'`IF`, dans l'ordre.
    if_writes: Vec<u16>,
}

impl<B> TraceBus<B> {
    pub(crate) fn new(inner: B) -> Self {
        Self {
            inner,
            if_writes: Vec::new(),
        }
    }

    /// Carte intérieure : assertions existantes (`scheduler()`, `read16`,
    /// `write16`, `set_keys`...).
    pub(crate) fn inner(&self) -> &B {
        &self.inner
    }

    /// Carte intérieure (mutation).
    pub(crate) fn inner_mut(&mut self) -> &mut B {
        &mut self.inner
    }

    /// Écritures 16 bits reçues sur `IF`, dans l'ordre.
    pub(crate) fn if_writes(&self) -> &[u16] {
        &self.if_writes
    }

    /// **Preuve du repli `simule`** : au moins une écriture sur `IF` portait
    /// le bit 3 (masque « 1 pour effacer ») — un handler qui n'écrit jamais
    /// `IF` ne peut pas produire cette trace.
    pub(crate) fn if3_efface_au_moins_une_fois(&self) -> bool {
        self.if_writes.iter().any(|value| value & IF_TIMER0 != 0)
    }
}

/// Délégation **complète** du trait [`Bus`] à la carte intérieure (mêmes
/// signatures, mêmes valeurs de retour, aucun défaut court-circuité).
impl<B: Bus> Bus for TraceBus<B> {
    fn read8(&mut self, addr: u32) -> u8 {
        self.inner.read8(addr)
    }

    fn read16(&mut self, addr: u32) -> u16 {
        self.inner.read16(addr)
    }

    fn read32(&mut self, addr: u32) -> u32 {
        self.inner.read32(addr)
    }

    fn write8(&mut self, addr: u32, value: u8) {
        self.inner.write8(addr, value);
    }

    fn write16(&mut self, addr: u32, value: u16) {
        if addr == IF_IO {
            self.if_writes.push(value);
        }
        self.inner.write16(addr, value);
    }

    fn write32(&mut self, addr: u32, value: u32) {
        self.inner.write32(addr, value);
    }

    fn tick(&mut self, cycles: u64) {
        self.inner.tick(cycles);
    }

    fn tick_during_instruction(&mut self, cycles: u64) {
        self.inner.tick_during_instruction(cycles);
    }

    fn take_access_cycles(&mut self) -> u64 {
        self.inner.take_access_cycles()
    }

    fn reset_access_cycles(&mut self) {
        self.inner.reset_access_cycles();
    }

    fn enter_nested_execution(&mut self) {
        self.inner.enter_nested_execution();
    }

    fn exit_nested_execution(&mut self) {
        self.inner.exit_nested_execution();
    }

    fn fetch_cycles(&mut self, addr: u32, thumb: bool) -> u64 {
        self.inner.fetch_cycles(addr, thumb)
    }

    fn branch_refill_cycles(&mut self, addr: u32, thumb: bool) -> u64 {
        self.inner.branch_refill_cycles(addr, thumb)
    }

    fn access_penalty_cycles(&mut self, addr: u32, thumb: bool) -> u64 {
        self.inner.access_penalty_cycles(addr, thumb)
    }

    fn set_exec_context(&mut self, pc: u32, thumb: bool) {
        self.inner.set_exec_context(pc, thumb);
    }

    fn prefetch_stall(&mut self, wait: i64) -> i64 {
        self.inner.prefetch_stall(wait)
    }

    fn set_speculative(&mut self, speculative: bool) {
        self.inner.set_speculative(speculative);
    }

    fn set_open_bus(&mut self, value: u16) {
        self.inner.set_open_bus(value);
    }

    fn load_rom(&mut self, image: &[u8]) {
        self.inner.load_rom(image);
    }

    fn load_bios(&mut self, image: &[u8]) {
        self.inner.load_bios(image);
    }

    fn set_bios_exec(&mut self, in_bios: bool, prefetch: u32) {
        self.inner.set_bios_exec(in_bios, prefetch);
    }

    fn note_swi(&mut self) {
        self.inner.note_swi();
    }

    fn irq_pending(&self) -> bool {
        self.inner.irq_pending()
    }

    fn wake_pending(&self) -> bool {
        self.inner.wake_pending()
    }

    fn irq_dispatchable(&self) -> bool {
        self.inner.irq_dispatchable()
    }

    fn wake_dispatchable(&self) -> bool {
        self.inner.wake_dispatchable()
    }
}
