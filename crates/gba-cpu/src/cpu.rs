//! Type concret [`Cpu`] : cœur `ARM7TDMI` générique sur le bus ([`gba_core::Bus`]).
//!
//! # Contrat d'exécution (ADR-001, tickets S1-02 et S1-05)
//!
//! L'exécution proprement dite vit dans [`crate::exec`] (implémentation de
//! [`Cpu::step_instruction`] et [`Cpu::run_frame`]).
//!
//! | Élément | Rôle | Statut |
//! | :--- | :--- | :--- |
//! | [`Cpu::new`] / [`Cpu::reset`] | Instanciation et repli électrique | ✅ |
//! | [`Machine::load_rom`] | Écrit l'image à [`ROM_BASE`] et amorce le CPU | ✅ |
//! | [`Cpu::next_instruction`] | Lecture + décodage de l'instruction à `PC` | ✅ |
//! | [`Cpu::step_instruction`] | Exécution d'une instruction (retourne les cycles) | ✅ (`exec` : S1-05 ARM + S1-06 Thumb) |
//! | [`Cpu::run_frame`] | Exécution d'une trame ([`CYCLES_PER_FRAME`] cycles) | ✅ (`exec` : S1-05) |
//!
//! # Modèle de pipeline
//!
//! `registers.pc()` porte l'**adresse de fetch courante**. L'exécuteur devra
//! présenter `PC + 8` (ARM) ou `PC + 4` (Thumb) comme opérande quand `R15` est
//! lu, conformément au pipeline à 3 étages (`docs/agents/dev-core.md`).

use gba_core::{Bus, GBA_HEADER_SIZE, Machine, RomError, Savestate};
use serde::{Deserialize, Serialize};

use crate::decode::{Instruction, decode_arm, decode_thumb};
// `FLAG_I` reste importé pour le module de tests et les API IRQ ; l’amorçage BIOS ne le pose plus.
#[allow(unused_imports)]
use crate::registers::{CpuMode, FLAG_F, FLAG_I, FLAG_T, Registers};

/// Adresse de base du GamePak ROM (Sprint 1 : mémoire plate, ADR-003).
pub const ROM_BASE: u32 = 0x0800_0000;

/// Pile utilisateur (`SP_usr`) telle que la laisse le BIOS avant le saut
/// vers `0x0800_0000`.
pub const USER_STACK: u32 = 0x0300_7F00;
/// Pile banquée `SP_fiq` (BIOS HLE — voir GBATEK).
pub const FIQ_STACK: u32 = 0x0300_7F00;
/// Pile banquée `SP_irq` (BIOS HLE).
pub const IRQ_STACK: u32 = 0x0300_7FA0;
/// Pile banquée `SP_svc` (BIOS HLE).
pub const SVC_STACK: u32 = 0x0300_7FE0;
/// Pile banquée `SP_abt` (BIOS HLE).
pub const ABT_STACK: u32 = 0x0300_7D00;
/// Pile banquée `SP_und` (BIOS HLE).
pub const UND_STACK: u32 = 0x0300_7E00;

/// Cycles par trame : 228 scanlines × 1232 cycles = 280 896 (≈ 59,73 Hz).
pub const CYCLES_PER_FRAME: u64 = 280_896;

/// Observation passive d'une instruction exécutée (W15-02) : `(PC,
/// mnémonique, cycles)`. Cette empreinte est publiée par
/// [`crate::exec::Cpu::step_instruction`] à chaque instruction et relu par
/// l'accesseur [`Cpu::last_observation`] pour les harnais de trace.
///
/// Le type est `Copy` et ne contient aucun texte possédé : une suite
/// d'observations peut être collectée sans allocation. Il ne modifie ni le
/// calcul des cycles ni le `Scheduler` : il ne fait que reporter un résultat
/// déjà calculé par l'exécuteur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionObservation {
    /// Adresse de fetch de l'instruction (avant exécution).
    pub pc: u32,
    /// Mnémonique statique, issu du décodeur pur (`&'static str`, sans allocation).
    pub mnemonic: &'static str,
    /// Cycles consommés par l'instruction, tels que retournés par le pas.
    pub cycles: u64,
}

/// Cœur `ARM7TDMI` paramétré par son bus mémoire.
///
/// La généricité statique `<B: Bus>` est privilégiée sur `dyn Bus` dans les
/// boucles critiques (voir `docs/architecture/workspace-and-rules.md`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cpu<B: Bus> {
    // `pub(crate)` : le module `exec` manipule directement ces champs
    // (aucune surcouche d'appel dans la boucle d'exécution).
    pub(crate) bus: B,
    pub(crate) registers: Registers,
    /// Compteur de cycles machine, aligné sur le `Scheduler` partagé.
    pub(crate) cycles: u64,
    /// **Pré-fetch assemblé** de l'instruction en cours (S2-10) : ARM =
    /// mot à `fetch + 8` ; Thumb = demi-mot à `fetch + 4` dupliqué.
    /// Restitué par les lectures de données vers les mémoires
    /// inutilisées (GBATEK « Unpredictable Things »).
    pub(crate) prefetch: u32,
    /// **Profondeur d'imbrication des fenêtres d'exécution** (garde anti
    /// débordement de pile native — audit PR #44) : nombre de fenêtres
    /// `enter_nested_execution` actuellement ouvertes par
    /// [`crate::exec::PROFONDEUR_MAX_IMBRIQUEE`]. Compteur **transitoire**
    /// : incrémenté à l'ouverture et décrémenté à la fermeture (paire
    /// stricte dans `execution_imbriquee`), il vaut donc toujours `0`
    /// hors fenêtre — sérialisé à `0` aux bornes de snapshot Time-Travel,
    /// aucun état persistant.
    pub(crate) profondeur_imbriquee: u32,
    /// **Dernière observation d'instruction** (W15-02) : enregistrement
    /// `Copy` purement passif. État transitoire non sérialisé — les
    /// instantanés Time-Travel gardent exactement le même format.
    #[serde(skip)]
    pub(crate) last_observation: InstructionObservation,
}

impl<B: Bus> Cpu<B> {
    /// Crée un CPU branché sur `bus`, en état de réinitialisation
    /// (mode Supervisor, `PC = 0` = BIOS, cycle 0).
    pub fn new(bus: B) -> Self {
        Self {
            bus,
            registers: Registers::new(),
            cycles: 0,
            prefetch: 0,
            profondeur_imbriquee: 0,
            last_observation: InstructionObservation::default(),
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

    /// Cycle courant de la machine (compteur incrémenté par l'exécuteur).
    pub fn cycle(&self) -> u64 {
        self.cycles
    }

    /// Dernière observation publiée par [`Cpu::step_instruction`] : tuple
    /// `(PC, mnémonique, cycles)` de la dernière instruction exécutée.
    ///
    /// Retourne une valeur `Copy` (aucune allocation) ; avant le premier pas,
    /// l'observation est nulle (`pc = 0`, mnémonique vide, `cycles = 0`).
    pub fn last_observation(&self) -> InstructionObservation {
        self.last_observation
    }

    /// Repli électrique : registres à l'état du BIOS (`PC = 0`, mode
    /// Supervisor) et compteur de cycles remis à zéro. L'état de la mémoire
    /// appartient au bus et n'est pas touché.
    pub fn reset(&mut self) {
        self.registers = Registers::new();
        self.cycles = 0;
        // État transitoire : aucune fenêtre ne survit à un repli électrique.
        self.profondeur_imbriquee = 0;
        self.last_observation = InstructionObservation::default();
    }

    /// Lit et **décode** l'instruction à l'adresse de fetch courante (`PC`),
    /// sans modifier aucun état (seule la lecture du bus a lieu).
    ///
    /// Le mode ARM ou Thumb est sélectionné par le drapeau `T` du CPSR.
    /// C'est la porte d'entrée du désassembleur live de `gba-mcp`.
    pub fn next_instruction(&mut self) -> Instruction {
        let pc = self.registers.pc();
        if self.registers.flag(FLAG_T) {
            decode_thumb(self.bus.read16(pc))
        } else {
            decode_arm(self.bus.read32(pc))
        }
    }
}

/// Porte d'entrée machine d'un CPU branché sur un bus sérialisable
/// (garantie *Time-Travel*, voir ADR-001).
impl<B> Machine for Cpu<B>
where
    B: Bus + Savestate,
{
    fn load_rom(&mut self, rom: &[u8]) -> Result<(), RomError> {
        if rom.len() < GBA_HEADER_SIZE {
            return Err(RomError::TooSmall { len: rom.len() });
        }

        // Chargement par le chemin dédié du contrat : les écritures bus
        // vers la ROM sont ignorées (GBATEK Write « - »), le remplissage
        // est donc porté par `Bus::load_rom` (S2-10).
        self.bus.load_rom(rom);

        // Amorçage : le BIOS rend la main au cartouche en mode System avec
        // CPSR 0x5F (IRQ activé, FIQ masqué), pile utilisateur initialisée,
        // puis saute en `0x0800_0000` (séquence `reset_modes` du BIOS GBA).
        self.registers = Registers::new();
        self.registers.set_cpsr(CpuMode::System.bits() | FLAG_F);

        // Piles de tous les modes, telles que les laisse le BIOS : un test
        // qui bascule en FIQ/IRQ/SVC (ref n°~230 « msr cpsr_c ») doit trouver
        // une pile valide — sinon sous-flow et PC chargé depuis la mémoire
        // libre (divergence observée sur arm.gba).
        for (mode, stack) in [
            (CpuMode::Fiq, FIQ_STACK),
            (CpuMode::Irq, IRQ_STACK),
            (CpuMode::Supervisor, SVC_STACK),
            (CpuMode::Abort, ABT_STACK),
            (CpuMode::Undefined, UND_STACK),
            (CpuMode::System, USER_STACK),
        ] {
            self.registers.switch_mode(mode);
            let _ = self.registers.set(13, stack);
        }

        let _ = self.registers.set(15, ROM_BASE);
        self.cycles = 0;
        self.last_observation = InstructionObservation::default();
        Ok(())
    }

    fn step_instruction(&mut self) -> u64 {
        Cpu::step_instruction(self)
    }

    fn run_frame(&mut self) -> u64 {
        Cpu::run_frame(self)
    }

    fn cycle(&self) -> u64 {
        Cpu::cycle(self)
    }

    fn reset(&mut self) {
        Cpu::reset(self);
    }
}

#[cfg(test)]
mod tests {
    use gba_core::{Bus, Machine, RomError};

    use super::{Cpu, InstructionObservation, ROM_BASE, USER_STACK};
    use crate::decode::{AluOp, ArmKind, Condition, Instruction, Operand};
    use crate::registers::{CpuMode, FLAG_F, FLAG_I, FLAG_T};

    /// Bus de test : 64 Ko mappés sur la zone GamePak ROM.
    #[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
    struct TestBus {
        mem: Vec<u8>,
        /// Dernière valeur poussée par `Cpu::step_instruction` (open bus).
        last_open_bus: u16,
    }

    impl TestBus {
        fn new() -> Self {
            Self {
                mem: vec![0; 0x1_0000],
                last_open_bus: 0,
            }
        }

        fn index(addr: u32) -> usize {
            let offset = addr.wrapping_sub(ROM_BASE) % 0x1_0000;
            usize::try_from(offset).unwrap_or(0)
        }
    }

    impl gba_core::Bus for TestBus {
        fn read8(&mut self, addr: u32) -> u8 {
            let index = Self::index(addr);
            self.mem.get(index).copied().unwrap_or(0)
        }

        fn read16(&mut self, addr: u32) -> u16 {
            let index = Self::index(addr);
            let low = u16::from(self.read8(addr));
            let high = u16::from(self.mem.get(index + 1).copied().unwrap_or(0));
            low | (high << 8)
        }

        fn read32(&mut self, addr: u32) -> u32 {
            let low = u32::from(self.read16(addr));
            let high = u32::from(self.read16(addr.wrapping_add(2)));
            low | (high << 16)
        }

        fn write8(&mut self, addr: u32, value: u8) {
            let index = Self::index(addr);
            if let Some(slot) = self.mem.get_mut(index) {
                *slot = value;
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

        fn set_open_bus(&mut self, value: u16) {
            self.last_open_bus = value;
        }
    }

    /// Construit une image valide (≥ 192 octets) contenant `code`.
    fn une_rom(code: &[u8]) -> Vec<u8> {
        let mut rom = vec![0; gba_core::GBA_HEADER_SIZE];
        for (index, byte) in code.iter().enumerate() {
            if let Some(slot) = rom.get_mut(index) {
                *slot = *byte;
            }
        }
        rom
    }

    #[test]
    fn une_image_trop_courte_est_rejetee() {
        let mut cpu = Cpu::new(TestBus::new());
        let court = vec![0; gba_core::GBA_HEADER_SIZE - 1];

        assert_eq!(
            cpu.load_rom(&court),
            Err(RomError::TooSmall {
                len: gba_core::GBA_HEADER_SIZE - 1
            })
        );
        assert_eq!(cpu.registers().pc(), 0);
    }

    #[test]
    fn le_chargement_amorce_le_processeur() {
        // MOV r0, #0x42 (little-endian) en tête d'image.
        let mut cpu = Cpu::new(TestBus::new());
        assert_eq!(cpu.load_rom(&une_rom(&[0x42, 0x00, 0xA0, 0xE3])), Ok(()));

        assert_eq!(cpu.registers().pc(), ROM_BASE);
        assert_eq!(cpu.registers().mode(), CpuMode::System);
        assert!(!cpu.registers().flag(FLAG_I));
        assert!(cpu.registers().flag(FLAG_F));
        assert_eq!(cpu.registers().sp(), USER_STACK);
        assert_eq!(cpu.cycle(), 0);
        // L'image est bien placée à 0x0800_0000.
        assert_eq!(cpu.bus_mut().read8(ROM_BASE), 0x42);
        assert_eq!(cpu.bus_mut().read8(ROM_BASE + 3), 0xE3);
    }

    #[test]
    fn next_instruction_decode_le_code_arm() {
        let mut cpu = Cpu::new(TestBus::new());
        assert_eq!(cpu.load_rom(&une_rom(&[0x42, 0x00, 0xA0, 0xE3])), Ok(()));

        assert_eq!(
            cpu.next_instruction(),
            Instruction::Arm {
                cond: Condition::Al,
                kind: ArmKind::DataProcessing {
                    op: AluOp::Mov,
                    set_flags: false,
                    rn: 0,
                    rd: 0,
                    operand: Operand::Immediate(0x42),
                },
            }
        );
        // Aucun effet de bord : le PC n'a pas bougé.
        assert_eq!(cpu.registers().pc(), ROM_BASE);
        assert_eq!(cpu.cycle(), 0);
    }

    #[test]
    fn next_instruction_decode_le_code_thumb_sans_modifier_le_bus() {
        // MOV r0, #0 (encodage Thumb 0x2000, little-endian).
        let mut cpu = Cpu::new(TestBus::new());
        assert_eq!(cpu.load_rom(&une_rom(&[0x00, 0x20])), Ok(()));
        cpu.registers_mut().set_flag(FLAG_T, true);

        assert_eq!(
            cpu.next_instruction(),
            Instruction::Thumb(crate::decode::ThumbKind::MoveCompareAddSubtract {
                op: AluOp::Mov,
                rd: 0,
                imm: 0,
            })
        );
        assert_eq!(cpu.registers().pc(), ROM_BASE);
    }

    /// L'observation est une projection passive : elle suit le PC de fetch
    /// et le coût retourné, sans déplacer le compteur de cycles.
    #[test]
    fn observation_suit_pc_et_cycles_a_chaque_pas() {
        use crate::decode::{decode_arm, decode_thumb, instruction_mnemonic};

        let mut cpu = Cpu::new(TestBus::new());
        // MOV r0, #0x42 ; MOV r1, #0x01 (ARM, little-endian).
        let code = [0x42, 0x00, 0xA0, 0xE3, 0x01, 0x00, 0xA1, 0xE3];
        assert_eq!(cpu.load_rom(&une_rom(&code)), Ok(()));
        assert_eq!(cpu.last_observation().pc, 0);
        assert_eq!(cpu.last_observation().cycles, 0);

        let cycles = cpu.step_instruction();
        let observation = cpu.last_observation();
        assert_eq!(observation.pc, ROM_BASE);
        assert_eq!(observation.mnemonic, "mov");
        assert_eq!(observation.cycles, cycles);
        assert_eq!(cpu.cycle(), cycles);
        // Copie sans allocation : le type est `Copy`.
        let copie = observation;
        assert_eq!(copie, observation);

        let cycles_suivants = cpu.step_instruction();
        let suivante = cpu.last_observation();
        assert_eq!(suivante.pc, ROM_BASE.wrapping_add(4));
        assert_eq!(suivante.mnemonic, "mov");
        assert_eq!(suivante.cycles, cycles_suivants);
        assert_eq!(cpu.cycle(), cycles.saturating_add(cycles_suivants));

        // Le mnémonique vient du décodeur pur, jamais d'une ROM de référence.
        assert_eq!(instruction_mnemonic(&decode_arm(0xE3A00042)), "mov");
        assert_eq!(instruction_mnemonic(&decode_thumb(0x4770)), "bx");
    }

    /// Verrou nominatif (W16-03) : l'observation non nulle publiée par un pas
    /// doit revenir à `default()` sur les deux chemins de repli du CPU.
    #[test]
    fn reset_et_load_rom_remettent_l_observation_a_zero() {
        let rom = une_rom(&[0x42, 0x00, 0xA0, 0xE3]);

        let mut cpu = Cpu::new(TestBus::new());
        assert_eq!(cpu.load_rom(&rom), Ok(()));
        cpu.step_instruction();
        assert_ne!(cpu.last_observation(), InstructionObservation::default());

        cpu.reset();
        assert_eq!(cpu.last_observation(), InstructionObservation::default());

        // Repli d'amorçage : même observation non nulle, même retour à zéro.
        assert_eq!(cpu.load_rom(&rom), Ok(()));
        cpu.step_instruction();
        assert_ne!(cpu.last_observation(), InstructionObservation::default());
        assert_eq!(cpu.load_rom(&rom), Ok(()));
        assert_eq!(cpu.last_observation(), InstructionObservation::default());
    }

    #[test]
    fn step_instruction_pousse_l_open_bus_depuis_le_prefetch() {
        // Thumb : le bus reçoit le demi-mot à `fetch + 4` (pipeline à deux
        // profondeurs — ADR-004 §2, revue sur preuve S2-10).
        let mut cpu = Cpu::new(TestBus::new());
        // MOV r0, #0 ; NOP ; 0xBEEF (literal à fetch + 4) ; NOP.
        let code = [0x00, 0x20, 0x00, 0x00, 0xEF, 0xBE, 0x00, 0x00];
        assert_eq!(cpu.load_rom(&une_rom(&code)), Ok(()));
        cpu.registers_mut().set_flag(FLAG_T, true);

        cpu.step_instruction();
        assert_eq!(
            cpu.bus.last_open_bus, 0xBEEF,
            "Thumb : open bus = demi-mot à fetch + 4"
        );

        // ARM : le mot à `fetch + 8`, poids faible (le bus expose u16).
        let mut cpu = Cpu::new(TestBus::new());
        let mut code = vec![0xE1, 0xA0, 0x00, 0x00]; // MOV r0, r0
        code.extend_from_slice(&[0_u8; 4]); // fetch + 4
        code.extend_from_slice(&0x0000_DEADu32.to_le_bytes()); // fetch + 8
        assert_eq!(cpu.load_rom(&une_rom(&code)), Ok(()));

        cpu.step_instruction();
        assert_eq!(
            cpu.bus.last_open_bus, 0xDEAD,
            "ARM : open bus = poids faible du mot à fetch + 8"
        );
    }
}
