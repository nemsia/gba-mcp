//! Tests d'acceptation du **contrôleur d'interruptions** (ticket S2-04).
//!
//! Périmètre `@qa-reviewer`. `IE`/`IF`/`IME` en fenêtre I/O, requêtes
//! conditionnées par les *enables* de `DISPSTAT`, `IF` en écriture
//! « 1 pour effacer », entrée en mode IRQ (vecteur `0x18`) et retour par
//! `SUBS PC, LR, #4`.

use gba_core::{Bus, CYCLES_PER_SCANLINE, Machine, VISIBLE_SCANLINES};
use gba_cpu::{Cpu, CpuMode, FLAG_I, FLAG_T, ROM_BASE};
use gba_mem::MemoryMap;

const DISPSTAT: u32 = 0x0400_0004;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;
/// Enable IRQ VBlank (DISPSTAT bit 3).
const VBLANK_ENABLE: u16 = 0x0008;
/// Enable IRQ HBlank (DISPSTAT bit 4).
const HBLANK_ENABLE: u16 = 0x0010;

fn carte_pret_pour_vblank() -> MemoryMap {
    let mut map = MemoryMap::new();
    map.write16(DISPSTAT, VBLANK_ENABLE);
    map.write16(IE, 0x0001); // IE0 : VBlank
    map.write32(IME, 1);
    map
}

fn cycle_vblank() -> u64 {
    u64::from(VISIBLE_SCANLINES) * CYCLES_PER_SCANLINE
}

#[test]
fn la_ligne_requiert_l_enregistrement_dispstat() {
    // Sans enable DISPSTAT : l'événement a lieu mais aucune requête (IF = 0).
    let mut map = MemoryMap::new();
    map.write16(IE, 0x0001);
    map.write32(IME, 1);
    map.tick(cycle_vblank());
    assert!(!map.irq_pending(), "pas de requête sans enable DISPSTAT");

    // Avec enable : la ligne tombe.
    let mut map = carte_pret_pour_vblank();
    map.tick(cycle_vblank());
    assert!(map.irq_pending(), "IME && (IE && IF) doit être vrai");
    assert_eq!(map.read16(IF) & 0x0001, 0x0001, "IF0 posé par le VBlank");
}

#[test]
fn ime_ou_ie_a_zero_bloque_la_ligne() {
    let mut map = carte_pret_pour_vblank();
    map.write32(IME, 0);
    map.tick(cycle_vblank());
    assert!(!map.irq_pending(), "IME = 0");

    let mut map = carte_pret_pour_vblank();
    map.write16(IE, 0);
    map.tick(cycle_vblank());
    assert!(!map.irq_pending(), "IE = 0 (IF reste posé)");
    assert_eq!(map.read16(IF) & 0x0001, 0x0001, "IF indépendant de IE");
}

#[test]
fn if_se_vide_par_ecriture_un() {
    let mut map = carte_pret_pour_vblank();
    map.tick(cycle_vblank());
    assert_eq!(map.read16(IF) & 0x0001, 0x0001);

    map.write16(IF, 0x0001); // « 1 pour effacer » (GBATEK)
    assert_eq!(map.read16(IF) & 0x0001, 0, "effacé");
    assert!(!map.irq_pending(), "IME/IE intacts mais IF vide");
}

#[test]
fn hblank_renvoie_le_bit1() {
    let mut map = MemoryMap::new();
    map.write16(DISPSTAT, HBLANK_ENABLE);
    map.write16(IE, 0x0002); // IE1 : HBlank
    map.write32(IME, 1);

    map.tick(CYCLES_PER_SCANLINE - gba_core::CYCLES_PER_HBLANK);
    assert!(map.irq_pending(), "HBlank à +960");
    assert_eq!(map.read16(IF) & 0x0002, 0x0002, "IF1 posé par le HBlank");
}

#[test]
fn entree_en_mode_irq_sur_le_vecteur_0x18() {
    let mut cpu = Cpu::new(carte_pret_pour_vblank());
    let rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.registers_mut().set_flag(FLAG_I, false);
    let cpsr_attendu = 0x0000_005F; // System | F (I effacé avant l'entrée)

    let mut entree = None;
    for _ in 0..250_000 {
        let avant = cpu.registers().pc();
        cpu.step_instruction();
        if cpu.registers().mode() == CpuMode::Irq {
            entree = Some((avant, cpu.registers().lr(), cpu.registers().cpsr()));
            break;
        }
    }
    let (avant, lr, cpsr) = entree.expect("aucune entrée IRQ");

    assert_eq!(cpu.registers().pc(), 0x18, "vecteur IRQ");
    // ARM7TDMI TRM DDI 0029, Table 2-3 : IRQ -> r14 = PC+4 où PC est
    // l'adresse de l'instruction NON exécutée (celle sur laquelle le PC
    // pointait à l'entrée) — `subs pc,lr,#4` doit la ré-exécuter.
    assert_eq!(
        lr,
        avant + 4,
        "LR = instruction non exécutée + 4 (TRM Table 2-3)"
    );
    assert_eq!(cpsr & 0x1F, CpuMode::Irq.bits(), "mode IRQ");
    assert_ne!(cpsr & FLAG_I, 0, "masque I posé");
    assert_eq!(cpsr & FLAG_T, 0, "retour en ARM");
    assert_eq!(
        cpu.registers().spsr(),
        Some(cpsr_attendu),
        "SPSR = contexte sauvé"
    );
}

#[test]
fn le_masque_cpsr_i_empeche_l_entree() {
    let mut cpu = Cpu::new(carte_pret_pour_vblank());
    let rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    // CPSR.I reste posé (état de réinitialisation) : pas d'entrée.
    for _ in 0..250_000 {
        cpu.step_instruction();
    }
    assert_ne!(cpu.registers().mode(), CpuMode::Irq, "entrée masquée");
    assert!(cpu.registers().flag(FLAG_I), "masque conservé");
}

#[test]
fn retour_depuis_le_handler_par_subs_pc_lr_4() {
    // En tête du handler simulé : la ROM contient une boucle puis la
    // séquence de retour `SUBS PC, LR, #4` (en RAM, la ROM est en lecture
    // seule côté MemoryMap) — l'entrée est simulée en replaçant le PC.
    //
    // Régression S2-10 : le retour doit reprendre À L'INSTRUCTION
    // INTERROMPUE (celle qui n'avait pas été exécutée à l'entrée), et non
    // l'instruction suivante — un LR à +8 la sautait à chaque IRQ.
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    rom[0..4].copy_from_slice(&0xEAFF_FFEFu32.to_le_bytes()); // b .
    rom[4..8].copy_from_slice(&0xE25E_F004u32.to_le_bytes()); // SUBS PC, LR, #4

    let mut cpu = Cpu::new(carte_pret_pour_vblank());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.registers_mut().set_flag(FLAG_I, false);
    let cpsr_sauve = 0x0000_005F;

    let mut entree = None;
    for _ in 0..250_000 {
        let avant = cpu.registers().pc();
        cpu.step_instruction();
        if cpu.registers().mode() == CpuMode::Irq {
            entree = Some((avant, cpu.registers().lr()));
            break;
        }
    }
    let (avant, lr) = entree.expect("aucune entrée IRQ");
    assert_eq!(
        cpu.registers().cpsr(),
        0x0000_00D2,
        "contexte IRQ : mode + masque I posé"
    );
    assert_eq!(lr, avant + 4, "LR = instruction non exécutée + 4");

    // Retour : la restauration vient de SPSR (contexte système sauvé).
    cpu.registers_mut().set(15, ROM_BASE + 4);
    cpu.step_instruction();

    assert_eq!(cpu.registers().mode(), CpuMode::System, "contexte restauré");
    assert_eq!(cpu.registers().pc(), lr - 4, "cible = LR - 4");
    assert_eq!(
        cpu.registers().pc(),
        avant,
        "REPRISE à l'instruction interrompue (jamais sautée)"
    );
    assert_eq!(cpu.registers().cpsr(), cpsr_sauve, "CPSR = SPSR");
    assert!(
        !cpu.registers().flag(FLAG_I),
        "le masque revient au contexte sauvé"
    );
}
