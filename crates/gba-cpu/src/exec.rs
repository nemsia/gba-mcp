//! **Exécuteur ARM7TDMI** (ticket S1-05).
//!
//! Consomme le contrat de décodage ([`crate::decode`]) produit par
//! [`crate::Cpu::next_instruction`] et fait progresser la machine :
//! ALU + Barrel Shifter avec sémantique complète des drapeaux NZCV,
//! mémoire (LDR/STR, LDM/STM, demi-mots, SWP), branches (B/BL/BX),
//! multiplications, MSR/MRS. Exécution **ARM uniquement** : le mode Thumb
//! est le ticket S1-06.
//!
//! # Invariants
//!
//! - **Déterminisme strict** : aucun accès à l'horloge système, aucun aléatoire.
//! - **Zéro panique** : indices bornés par `Option`, arithmétique `wrapping_*`.
//! - **Pipeline** : `R15` lu comme opérande vaut `fetch + 8` (ARM) ; le PC non
//!   écrit est avancé à `fetch + 4` avant l'exécution.
//! - **Timing** : [`CYCLES_PER_INSTRUCTION`] vaut 1 en mémoire plate — les
//!   *waitstates* arrivent avec `gba-mem` (Sprint 2), ce qui alimentera le
//!   décompte réel de [`Cpu::run_frame`].

use gba_core::Bus;

use crate::cpu::Cpu;
use crate::decode::{
    AluOp, ArmKind, BlockMode, HalfAccess, HalfOffset, Instruction, Operand, Shift, decode_arm,
    decode_thumb,
};
use crate::registers::{FLAG_C, FLAG_N, FLAG_T, FLAG_V, FLAG_Z};

/// Cycles par instruction en mémoire plate (placeholder Sprint 1).
const CYCLES_PER_INSTRUCTION: u64 = 1;

impl<B: Bus> Cpu<B> {
    /// Exécute la prochaine instruction et retourne les cycles consommés
    /// (ajoutés au compteur de [`Cpu::cycle`]).
    ///
    /// - **ARM** : exécuté (S1-05) ;
    /// - **Thumb** : retourne `0` (stub **S1-06**), sans effet ;
    /// - encodage indéfini : ignoré, le PC avance et la machine continue.
    pub fn step_instruction(&mut self) -> u64 {
        let fetch = self.registers.pc();
        let thumb = self.registers.flag(FLAG_T);

        let cycles = if thumb {
            let raw = self.bus.read16(fetch);
            match decode_thumb(raw) {
                // Stub S1-06 : l'exécuteur Thumb n'existe pas encore.
                Instruction::Thumb(_) => 0,
                Instruction::Undecoded(_) => {
                    self.set_pc(fetch.wrapping_add(2));
                    CYCLES_PER_INSTRUCTION
                }
                _ => 0,
            }
        } else {
            let raw = self.bus.read32(fetch);
            match decode_arm(raw) {
                Instruction::Arm { cond, kind } => {
                    if self.condition_passed(cond) {
                        self.execute_arm(kind, fetch, raw)
                    } else {
                        // Condition non vérifiée : le PCM avance, 1 cycle.
                        self.set_pc(fetch.wrapping_add(4));
                        CYCLES_PER_INSTRUCTION
                    }
                }
                Instruction::Undecoded(_) => {
                    self.set_pc(fetch.wrapping_add(4));
                    CYCLES_PER_INSTRUCTION
                }
                _ => 0,
            }
        };

        self.cycles = self.cycles.saturating_add(cycles);
        cycles
    }

    /// Exécute jusqu'à la fin de la trame courante ([`crate::CYCLES_PER_FRAME`]).
    ///
    /// Se rompt si [`Cpu::step_instruction`] retourne `0` (stub Thumb ou
    /// exécution bloquée) : jamais de boucle infinie.
    pub fn run_frame(&mut self) -> u64 {
        let target = crate::CYCLES_PER_FRAME;
        let mut consumed = 0_u64;
        while consumed < target {
            let cycles = self.step_instruction();
            if cycles == 0 {
                break;
            }
            consumed = consumed.saturating_add(cycles);
        }
        consumed
    }

    // --------------------------------------------------------------------
    // Cœur d'exécution ARM
    // --------------------------------------------------------------------

    /// Exécute une catégorie ARM déjà décodée. `raw` est le mot complet,
    /// conservé pour reconstruire la rotation de l'opérande immédiat.
    fn execute_arm(&mut self, kind: ArmKind, fetch: u32, raw: u32) -> u64 {
        // Par défaut, l'instruction suivante : une écriture de PC explicite
        // (branche, MOV vers R15, ...) écrase cette valeur.
        self.set_pc(fetch.wrapping_add(4));

        match kind {
            ArmKind::DataProcessing {
                op,
                set_flags,
                rn,
                rd,
                operand,
            } => self.exec_data_processing(op, set_flags, rn, rd, operand, fetch, raw),
            ArmKind::Multiply {
                accumulate,
                set_flags,
                rd,
                rn,
                rs,
                rm,
            } => self.exec_multiply(accumulate, set_flags, rd, rn, rs, rm, fetch),
            ArmKind::MultiplyLong {
                signed,
                accumulate,
                set_flags,
                rd_hi,
                rd_lo,
                rs,
                rm,
            } => {
                self.exec_multiply_long(signed, accumulate, set_flags, rd_hi, rd_lo, rs, rm, fetch)
            }
            ArmKind::SingleDataTransfer {
                load,
                byte,
                rd,
                rn,
                operand,
                pre_indexed,
                up,
                write_back,
            } => self.exec_single_data_transfer(
                load,
                byte,
                rd,
                rn,
                operand,
                pre_indexed,
                up,
                write_back,
                fetch,
                raw,
            ),
            ArmKind::HalfwordTransfer {
                access,
                rd,
                rn,
                offset,
                up,
                pre_indexed,
                write_back,
            } => self.exec_halfword_transfer(
                access,
                rd,
                rn,
                offset,
                up,
                pre_indexed,
                write_back,
                fetch,
            ),
            ArmKind::BlockTransfer {
                load,
                write_back,
                rn,
                registers,
                mode,
                user_bank: _, /* banque utilisateur : Sprint 2 avec gba-mem */
            } => self.exec_block_transfer(load, write_back, rn, registers, mode, fetch),
            ArmKind::Branch { link, offset } => {
                if link {
                    // BL : R14 = adresse de l'instruction suivante (alignée).
                    self.registers.set(14, fetch.wrapping_add(4));
                }
                let delta = u32::from_ne_bytes(offset.to_ne_bytes());
                self.set_pc(fetch.wrapping_add(8).wrapping_add(delta));
                CYCLES_PER_INSTRUCTION
            }
            ArmKind::BranchExchange { rm } => {
                let target = self.operand_reg(rm, fetch, 8);
                if target & 1 == 1 {
                    // Vers Thumb : bit 0 -> drapeau T, adresse demi-mot.
                    self.registers.set_flag(FLAG_T, true);
                    self.set_pc(target & !1);
                } else {
                    self.registers.set_flag(FLAG_T, false);
                    self.set_pc(target & !3);
                }
                CYCLES_PER_INSTRUCTION
            }
            ArmKind::Swap { byte, rd, rn, rm } => {
                let addr = self.operand_reg(rn, fetch, 8);
                let value = self.operand_reg(rm, fetch, 8);
                if byte {
                    let previous = self.bus.read8(addr);
                    self.bus
                        .write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
                    self.set_reg(rd, u32::from(previous));
                } else {
                    let previous = self.bus.read32(addr & !3);
                    self.bus.write32(addr & !3, value);
                    self.set_reg(rd, previous);
                }
                CYCLES_PER_INSTRUCTION
            }
            ArmKind::MoveFromStatus { to_spsr, rd } => {
                let value = if to_spsr {
                    self.registers
                        .spsr()
                        .unwrap_or_else(|| self.registers.cpsr())
                } else {
                    self.registers.cpsr()
                };
                self.set_reg(rd, value);
                CYCLES_PER_INSTRUCTION
            }
            ArmKind::MoveToStatus {
                from_spsr,
                operand,
                mask,
            } => {
                let (value, _) =
                    self.resolve_operand(operand, fetch, self.registers.flag(FLAG_C), raw);
                if from_spsr {
                    if let Some(spsr) = self.registers.spsr() {
                        let _ = self.registers.set_spsr(merge_psr(spsr, value, mask));
                    }
                } else {
                    self.registers
                        .set_cpsr(merge_psr(self.registers.cpsr(), value, mask));
                }
                CYCLES_PER_INSTRUCTION
            }
            // HLE BIOS au Sprint 2 : pour l'instant l'instruction est ignorée
            // (le PC a déjà avancé), ce qui laisse l'appelant continuer.
            ArmKind::SoftwareInterrupt { comment: _ } => CYCLES_PER_INSTRUCTION,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_data_processing(
        &mut self,
        op: AluOp,
        set_flags: bool,
        rn: u8,
        rd: u8,
        operand: Operand,
        fetch: u32,
        raw: u32,
    ) -> u64 {
        let left = self.operand_reg(rn, fetch, 8);
        let carry_in = self.registers.flag(FLAG_C);
        let (right, shifter_carry) = self.resolve_operand(operand, fetch, carry_in, raw);
        let (value, alu_carry, alu_overflow) = alu_compute(op, left, right, carry_in);

        if set_flags {
            self.registers.set_flag(FLAG_N, value >> 31 == 1);
            self.registers.set_flag(FLAG_Z, value == 0);
            // Logique : retenue du Barrel Shifter ; arithmétique : retenue ALU.
            self.registers
                .set_flag(FLAG_C, alu_carry.unwrap_or(shifter_carry));
            if let Some(overflow) = alu_overflow {
                self.registers.set_flag(FLAG_V, overflow);
            }
        }

        let is_test = matches!(op, AluOp::Tst | AluOp::Teq | AluOp::Cmp | AluOp::Cmn);
        if !is_test {
            if rd == 15 {
                if set_flags {
                    // Rd = PC avec S : restauration CPSR <- SPSR (changement de mode).
                    if let Some(spsr) = self.registers.spsr() {
                        self.registers.set_cpsr(spsr);
                    }
                }
                self.set_pc(value);
            } else {
                self.set_reg(rd, value);
            }
        }

        CYCLES_PER_INSTRUCTION
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_multiply(
        &mut self,
        accumulate: bool,
        set_flags: bool,
        rd: u8,
        rn: u8,
        rs: u8,
        rm: u8,
        fetch: u32,
    ) -> u64 {
        let multiplicand = self.operand_reg(rm, fetch, 8);
        let multiplier = self.operand_reg(rs, fetch, 8);
        let mut value = multiplicand.wrapping_mul(multiplier);
        if accumulate {
            value = value.wrapping_add(self.operand_reg(rn, fetch, 8));
        }
        self.set_reg(rd, value);

        if set_flags {
            self.registers.set_flag(FLAG_N, value >> 31 == 1);
            self.registers.set_flag(FLAG_Z, value == 0);
            // ARM7 : C et V sont imprévisibles sur MUL -> inchangés.
        }
        CYCLES_PER_INSTRUCTION
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_multiply_long(
        &mut self,
        signed: bool,
        accumulate: bool,
        set_flags: bool,
        rd_hi: u8,
        rd_lo: u8,
        rs: u8,
        rm: u8,
        fetch: u32,
    ) -> u64 {
        let left = self.operand_reg(rm, fetch, 8);
        let right = self.operand_reg(rs, fetch, 8);

        // Produit 64 bits (réinterprété par octets : pas de conversion de signe).
        let product = if signed {
            let a = i64::from(left as i32);
            let b = i64::from(right as i32);
            u64::from_le_bytes((a * b).to_le_bytes())
        } else {
            u64::from(left) * u64::from(right)
        };

        let mut value = product;
        if accumulate {
            let previous = (u64::from(self.operand_reg(rd_hi, fetch, 8)) << 32)
                | u64::from(self.operand_reg(rd_lo, fetch, 8));
            value = value.wrapping_add(previous);
        }

        self.set_reg(rd_lo, u32::try_from(value & 0xFFFF_FFFF).unwrap_or(0));
        self.set_reg(rd_hi, u32::try_from(value >> 32).unwrap_or(0));

        if set_flags {
            self.registers.set_flag(FLAG_N, value >> 63 == 1);
            self.registers.set_flag(FLAG_Z, value == 0);
        }
        CYCLES_PER_INSTRUCTION
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_single_data_transfer(
        &mut self,
        load: bool,
        byte: bool,
        rd: u8,
        rn: u8,
        operand: Operand,
        pre_indexed: bool,
        up: bool,
        write_back: bool,
        fetch: u32,
        raw: u32,
    ) -> u64 {
        let base = self.operand_reg(rn, fetch, 8);
        let (offset, _) = self.resolve_operand(operand, fetch, self.registers.flag(FLAG_C), raw);
        let offset = if up {
            offset
        } else {
            0_u32.wrapping_sub(offset)
        };
        let addr = if pre_indexed {
            base.wrapping_add(offset)
        } else {
            base
        };
        let final_base = base.wrapping_add(offset);

        if load {
            let value = if byte {
                u32::from(self.bus.read8(addr))
            } else {
                // ARM7 : lecture mot non alignée = mot aligné pivoté.
                self.read_word_unaligned(addr)
            };
            self.set_reg(rd, value);
        } else if byte {
            let value = self.operand_reg(rd, fetch, 8);
            self.bus
                .write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
        } else {
            let value = self.operand_reg(rd, fetch, 8);
            self.bus.write32(addr & !3, value);
        }

        // Write-back : post-indexé toujours, pré-indexé si W. Le chargement
        // dans Rn lui-même préserve la valeur chargée (spécification ARM).
        if (write_back || !pre_indexed) && !(load && rd == rn) && rn != 15 {
            self.set_reg(rn, final_base);
        }
        CYCLES_PER_INSTRUCTION
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_halfword_transfer(
        &mut self,
        access: HalfAccess,
        rd: u8,
        rn: u8,
        offset: HalfOffset,
        up: bool,
        pre_indexed: bool,
        write_back: bool,
        fetch: u32,
    ) -> u64 {
        let base = self.operand_reg(rn, fetch, 8);
        let raw_offset = match offset {
            HalfOffset::Immediate(value) => u32::from(value),
            HalfOffset::Register(index) => self.operand_reg(index, fetch, 8),
        };
        let offset = if up {
            raw_offset
        } else {
            0_u32.wrapping_sub(raw_offset)
        };
        let addr = if pre_indexed {
            base.wrapping_add(offset)
        } else {
            base
        };
        let final_base = base.wrapping_add(offset);

        let is_load = access != HalfAccess::StoreHalf;
        if is_load {
            let value = match access {
                HalfAccess::LoadHalf => u32::from(self.bus.read16(addr)),
                HalfAccess::LoadSignedByte => sign_extend8(self.bus.read8(addr)),
                HalfAccess::LoadSignedHalf => sign_extend16(self.bus.read16(addr)),
                HalfAccess::StoreHalf => 0, // exclu par `is_load`
            };
            self.set_reg(rd, value);
        } else {
            let value = self.operand_reg(rd, fetch, 8);
            self.bus
                .write16(addr, u16::try_from(value & 0xFFFF).unwrap_or(0));
        }

        if (write_back || !pre_indexed) && !(is_load && rd == rn) && rn != 15 {
            self.set_reg(rn, final_base);
        }
        CYCLES_PER_INSTRUCTION
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_block_transfer(
        &mut self,
        load: bool,
        write_back: bool,
        rn: u8,
        list: u16,
        mode: BlockMode,
        fetch: u32,
    ) -> u64 {
        let base = self.operand_reg(rn, fetch, 8);
        let count = list.count_ones();
        let span = count.wrapping_mul(4);

        let (first, final_base) = match mode {
            BlockMode::Ia => (base, base.wrapping_add(span)),
            BlockMode::Ib => (base.wrapping_add(4), base.wrapping_add(span)),
            BlockMode::Da => (
                base.wrapping_sub(span).wrapping_add(4),
                base.wrapping_sub(span),
            ),
            BlockMode::Db => (base.wrapping_sub(span), base.wrapping_sub(span)),
        };

        let mut addr = first;
        for index in 0..16_u32 {
            if list & (1_u16 << index) == 0 {
                continue;
            }
            let register = u8::try_from(index).unwrap_or(0);
            if load {
                let value = self.bus.read32(addr & !3);
                if index == 15 {
                    // LDM avec R15 : la cible est alignée sur mot.
                    self.set_pc(value & !3);
                } else {
                    self.set_reg(register, value);
                }
            } else {
                // STM lit le registre tel qu'il est vu dans la banque courante
                // (R15 lu comme opérande = fetch + 12 sur ARM7 pour LDM/STM,
                // approximation : fetch + 8 ici, documentée Sprint 2).
                let value = if index == 15 {
                    fetch.wrapping_add(8)
                } else {
                    self.operand_reg(register, fetch, 8)
                };
                self.bus.write32(addr & !3, value);
            }
            addr = addr.wrapping_add(4);
        }

        if write_back && rn != 15 {
            self.set_reg(rn, final_base);
        }
        CYCLES_PER_INSTRUCTION
    }

    // --------------------------------------------------------------------
    // Accès registres, pipeline et Barrel Shifter
    // --------------------------------------------------------------------

    /// Écrit `value` dans le registre `index` (hors PC, géré par l'appelant).
    fn set_reg(&mut self, index: u8, value: u32) {
        let _ = self.registers.set(usize::from(index), value);
    }

    /// Force le PC (adresse de fetch).
    fn set_pc(&mut self, value: u32) {
        let _ = self.registers.set(15, value);
    }

    /// Lit un registre : `R15` lu comme opérande vaut `fetch + delta`
    /// (pipeline à 3 étages : `+ 8` en ARM, `+ 4` en Thumb).
    fn operand_reg(&self, index: u8, fetch: u32, delta: u32) -> u32 {
        if index == 15 {
            fetch.wrapping_add(delta)
        } else {
            self.registers.get(usize::from(index)).unwrap_or(0)
        }
    }

    /// Résout un opérande décodé et retourne `(valeur, retenue sortante du
    /// Barrel Shifter)`.
    fn resolve_operand(
        &self,
        operand: Operand,
        fetch: u32,
        carry_in: bool,
        raw: u32,
    ) -> (u32, bool) {
        match operand {
            Operand::Immediate(value) => {
                // La rotation n'est conservée que dans le mot brut : si elle est
                // non nulle, la retenue sortante vaut le bit 31 du résultat.
                let rotate = (raw >> 8) & 0xF;
                let carry = if rotate == 0 {
                    carry_in
                } else {
                    value >> 31 == 1
                };
                (value, carry)
            }
            Operand::Register { rm, shift } => {
                let value = self.operand_reg(rm, fetch, 8);
                shift_with_carry(shift, value, carry_in)
            }
        }
    }

    /// Lit un mot avec la rotation de l'ARM7 pour les adresses non alignées.
    fn read_word_unaligned(&mut self, addr: u32) -> u32 {
        let aligned = self.bus.read32(addr & !3);
        let rotation = (addr & 3) * 8;
        if rotation == 0 {
            aligned
        } else {
            aligned.rotate_right(rotation)
        }
    }

    /// Teste la condition d'exécution d'une instruction ARM.
    fn condition_passed(&self, cond: crate::decode::Condition) -> bool {
        use crate::decode::Condition;
        let registers = &self.registers;
        let n = registers.flag(FLAG_N);
        let z = registers.flag(FLAG_Z);
        let c = registers.flag(FLAG_C);
        let v = registers.flag(FLAG_V);
        match cond {
            Condition::Eq => z,
            Condition::Ne => !z,
            Condition::Cs => c,
            Condition::Cc => !c,
            Condition::Mi => n,
            Condition::Pl => !n,
            Condition::Vs => v,
            Condition::Vc => !v,
            Condition::Hi => c && !z,
            Condition::Ls => !c || z,
            Condition::Ge => n == v,
            Condition::Lt => n != v,
            Condition::Gt => !z && n == v,
            Condition::Le => z || n != v,
            Condition::Al => true,
            Condition::Nv => false,
        }
    }
}

// ============================================================================
// ALU et Barrel Shifter (fonctions pures)
// ============================================================================

/// Fusionne les champs `c/x/s/f` d'un MSR dans `old`.
fn merge_psr(old: u32, new: u32, mask: u8) -> u32 {
    let mut result = old;
    if mask & 0b0001 != 0 {
        result = (result & 0xFFFF_FF00) | (new & 0x0000_00FF);
    }
    if mask & 0b0010 != 0 {
        result = (result & 0xFFFF_00FF) | (new & 0x0000_FF00);
    }
    if mask & 0b0100 != 0 {
        result = (result & 0xFF00_FFFF) | (new & 0x00FF_0000);
    }
    if mask & 0b1000 != 0 {
        result = (result & 0x00FF_FFFF) | (new & 0xFF00_0000);
    }
    result
}

/// Extension de signe d'un octet.
fn sign_extend8(value: u8) -> u32 {
    let raw = u32::from(value);
    if value >> 7 == 1 {
        raw | 0xFFFF_FF00
    } else {
        raw
    }
}

/// Extension de signe d'un demi-mot.
fn sign_extend16(value: u16) -> u32 {
    let raw = u32::from(value);
    if value >> 15 == 1 {
        raw | 0xFFFF_0000
    } else {
        raw
    }
}

/// Applique le Barrel Shifter et retourne `(valeur, retenue sortante)`.
fn shift_with_carry(shift: Shift, value: u32, carry_in: bool) -> (u32, bool) {
    match shift {
        // --- décalages immédiats (décodeur : Lsr/Asr 0 -> 32, Ror 0 -> RRX) ---
        Shift::Lsl(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else {
                (value << amount, (value >> (32 - amount)) & 1 == 1)
            }
        }
        Shift::Lsr(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else if amount >= 32 {
                (0, value >> 31 == 1)
            } else {
                (value >> amount, (value >> (amount - 1)) & 1 == 1)
            }
        }
        Shift::Asr(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else if amount >= 32 {
                (sign_mask(value), value >> 31 == 1)
            } else {
                let shifted = (value >> amount) | (u32::MAX << (32 - amount));
                (shifted, (value >> (amount - 1)) & 1 == 1)
            }
        }
        Shift::Ror(0) => {
            // RRX : retenue dans le bit 31, bit 0 -> retenue sortante.
            let rotated = (value >> 1) | (u32::from(carry_in) << 31);
            (rotated, value & 1 == 1)
        }
        Shift::Ror(amount) => {
            let amount = amount & 31;
            if amount == 0 {
                (value, value >> 31 == 1)
            } else {
                (
                    value.rotate_right(u32::from(amount)),
                    (value >> (amount - 1)) & 1 == 1,
                )
            }
        }

        // --- décalages par registre (quantité = Rs & 0xFF) ---
        Shift::LslByRegister(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else if amount < 32 {
                (value << amount, (value >> (32 - amount)) & 1 == 1)
            } else if amount == 32 {
                (0, value & 1 == 1)
            } else {
                (0, false)
            }
        }
        Shift::LsrByRegister(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else if amount < 32 {
                (value >> amount, (value >> (amount - 1)) & 1 == 1)
            } else if amount == 32 {
                (0, value >> 31 == 1)
            } else {
                (0, false)
            }
        }
        Shift::AsrByRegister(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else if amount >= 32 {
                (sign_mask(value), value >> 31 == 1)
            } else {
                let shifted = (value >> amount) | (u32::MAX << (32 - amount));
                (shifted, (value >> (amount - 1)) & 1 == 1)
            }
        }
        Shift::RorByRegister(amount) => {
            if amount == 0 {
                (value, carry_in)
            } else {
                let amount = amount & 31;
                if amount == 0 {
                    (value, value >> 31 == 1)
                } else {
                    (
                        value.rotate_right(u32::from(amount)),
                        (value >> (amount - 1)) & 1 == 1,
                    )
                }
            }
        }
    }
}

/// Masque de signe : `0xFFFF_FFFF` si négatif, sinon `0`.
fn sign_mask(value: u32) -> u32 {
    if value >> 31 == 1 { u32::MAX } else { 0 }
}

/// Calcule une opération ALU et retourne
/// `(valeur, retenue sortante, débordement signé)`.
///
/// Les opérations **logiques** retournent `None` pour la retenue et le
/// débordement : ils viennent respectivement du Barrel Shifter et restent
/// inchangés.
fn alu_compute(
    op: AluOp,
    left: u32,
    right: u32,
    carry_in: bool,
) -> (u32, Option<bool>, Option<bool>) {
    use AluOp::*;
    match op {
        And => (left & right, None, None),
        Tst => (left & right, None, None),
        Eor => (left ^ right, None, None),
        Teq => (left ^ right, None, None),
        Orr => (left | right, None, None),
        Mov => (right, None, None),
        Bic => (left & !right, None, None),
        Mvn => (!right, None, None),

        Add | Cmn => add_with_carry(left, right, false),
        Adc => add_with_carry(left, right, carry_in),
        Sub | Cmp => sub_with_borrow(left, right, false),
        Sbc => sub_with_borrow(left, right, !carry_in),
        Rsb => sub_with_borrow(right, left, false),
        Rsc => sub_with_borrow(right, left, !carry_in),
    }
}

/// Addition avec retenue entrante : `(valeur, retenue sortante, débordement)`.
fn add_with_carry(left: u32, right: u32, carry_in: bool) -> (u32, Option<bool>, Option<bool>) {
    let extended = u64::from(left) + u64::from(right) + u64::from(u32::from(carry_in));
    let value = left.wrapping_add(right).wrapping_add(u32::from(carry_in));
    let carry = extended > u64::from(u32::MAX);
    let overflow = (!(left ^ right) & (left ^ value)) >> 31 == 1;
    (value, Some(carry), Some(overflow))
}

/// Soustraction avec emprunt entrant. `borrow_in` désigne l'emprunt **à
/// soustraire** (0 ou 1) : C sort à 1 quand il n'y a pas d'emprunt.
fn sub_with_borrow(left: u32, right: u32, borrow_in: bool) -> (u32, Option<bool>, Option<bool>) {
    let borrow = u32::from(borrow_in);
    let extended_right = u64::from(right) + u64::from(borrow);
    let value = left.wrapping_sub(right).wrapping_sub(borrow);
    let carry = u64::from(left) >= extended_right;
    let effective = right.wrapping_add(borrow);
    let overflow = ((left ^ effective) & (left ^ value)) >> 31 == 1;
    (value, Some(carry), Some(overflow))
}
