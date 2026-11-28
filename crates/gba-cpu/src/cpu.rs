//! Type concret [`Cpu`] : cœur ARM7TDMI générique sur le bus ([`gba_core::Bus`]).
//!
//! # État d'avancement (Sprint 1)
//!
//! Le squelette fournit l'instanciation, l'accès au bus et au fichier de
//! registres (ticket **S1-02**). L'exécution (`step_instruction`, pipeline à
//! 3 étages, appels mémoire) arrive au ticket **S1-05** : elle consomme
//! [`decode::decode_arm`] / [`decode::decode_thumb`] et le trait
//! [`gba_core::Machine`].

use gba_core::Bus;

use crate::registers::Registers;

/// Cœur `ARM7TDMI` paramétré par son bus mémoire.
///
/// La généricité statique `<B: Bus>` est privilégiée sur `dyn Bus` dans les
/// boucles critiques (voir `docs/architecture/workspace-and-rules.md`).
#[derive(Debug, Clone)]
pub struct Cpu<B: Bus> {
    bus: B,
    registers: Registers,
}

impl<B: Bus> Cpu<B> {
    /// Crée un CPU branché sur `bus`, en état de réinitialisation (SVC, PC = 0).
    pub fn new(bus: B) -> Self {
        Self {
            bus,
            registers: Registers::new(),
        }
    }

    /// Bus mémoire (accès en lecture seule).
    pub fn bus(&self) -> &B {
        &self.bus
    }

    /// Bus mémoire (accès en écriture).
    pub fn bus_mut(&mut self) -> &mut B {
        &mut self.bus
    }

    /// Fichier de registres (lecture seule).
    pub fn registers(&self) -> &Registers {
        &self.registers
    }

    /// Fichier de registres (écriture — utilisation par les tests et l'exécuteur).
    pub fn registers_mut(&mut self) -> &mut Registers {
        &mut self.registers
    }

    /// Remet le CPU en état de réinitialisation (registres uniquement ;
    /// l'état de la mémoire appartient au bus).
    pub fn reset(&mut self) {
        self.registers = Registers::new();
    }
}
