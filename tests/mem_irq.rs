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
    // Boucle explicite : depuis S2-10 une ROM qui déborde de son image lit
    // le bus cartouche (formule hors bornes) — plus de nop-slide de zéros.
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    rom[0..4].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes()); // b .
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
    // Boucle explicite : depuis S2-10 une ROM qui déborde de son image lit
    // le bus cartouche (formule hors bornes) — plus de nop-slide de zéros.
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    rom[0..4].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes()); // b .
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    // Le test pose explicitement CPSR.I pour vérifier le masque,
    // indépendamment de l'état CPSR laissé par le BIOS à l'entrée du cartouche.
    cpu.registers_mut().set_flag(FLAG_I, true);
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

#[test]
fn bios_contient_le_dispatch_irq_documente_par_gbatek() {
    // GBATEK « BIOS Interrupt handling » : le vecteur 0x18 saute au vrai
    // handler du BIOS, qui push le contexte, appelle l'handler UTILISATEUR
    // installé en [03007FFCh], restaure et retourne par SUBS PC, LR, #4.
    // Sans ce dispatch, toute IRQ part en exécution de zéros (BIOS vide) —
    // blocage S2-10 de suite.gba.
    //
    // Lectures en mode **exécution** : hors exécution, la protection BIOS
    // (GBATEK « BIOS Readonly Memory », S2-10) ne restitue que le dernier
    // opcode fetché — le contenu de l'image n'est lisible que par le CPU
    // qui y exécute (couvert par tests/mem_bios.rs).
    let mut map = MemoryMap::new();
    map.set_bios_exec(true, 0);
    assert_eq!(map.read32(0x0000_0018), 0xEA00_0042, "b 0x128");
    assert_eq!(
        map.read32(0x0000_0128),
        0xE92D_500F,
        "stmfd sp!, {{r0-r3, r12, lr}}"
    );
    assert_eq!(map.read32(0x0000_012C), 0xE3A0_0301, "mov r0, #0x04000000");
    assert_eq!(map.read32(0x0000_0130), 0xE28F_E000, "add lr, pc, #0");
    assert_eq!(
        map.read32(0x0000_0134),
        0xE510_F004,
        "ldr pc, [r0, #-4] -> [03007FFC]"
    );
    assert_eq!(
        map.read32(0x0000_0138),
        0xE8BD_500F,
        "ldmfd sp!, {{r0-r3, r12, lr}}"
    );
    assert_eq!(map.read32(0x0000_013C), 0xE25E_F004, "subs pc, lr, #4");
    // Les adresses hors dispatch restent vierges dans le stub (vecteurs
    // Reset / Prefetch Abort non installés).
    assert_eq!(map.read32(0x0000_0000), 0, "vecteur Reset intact");
    assert_eq!(map.read32(0x0000_0010), 0, "vecteur Prefetch Abort intact");
}

#[test]
fn lirq_appelle_le_handler_utilisateur_puis_retourne_en_arriere_plan() {
    // Bout en bout : IRQ -> dispatch BIOS (stub documenté) -> handler
    // UTILISATEUR en [03007FFC] -> retour -> REPRISE à l'instruction
    // interrompue. Le handler incrémente r4 (hors liste poussée par le
    // BIOS : r0-r3/r12/lr sont restaurés) et termine par BX LR.
    let mut map = MemoryMap::new();
    map.write32(0x0300_0100, 0xE284_4001); // add r4, r4, #1
    map.write32(0x0300_0104, 0xE12F_FF1E); // bx lr
    map.write32(0x0300_7FFC, 0x0300_0100); // vecteur utilisateur (GBATEK)
    map.write16(DISPSTAT, VBLANK_ENABLE);
    map.write16(IE, 0x0001); // IE0 : VBlank
    map.write32(IME, 1);

    // Boucle ARM en ROM : add r1, r1, #1 / b (retour au début).
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    rom[0..4].copy_from_slice(&0xE281_1001u32.to_le_bytes());
    rom[4..8].copy_from_slice(&0xEAFF_FFFDu32.to_le_bytes());

    let mut cpu = Cpu::new(map);
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.registers_mut().set_flag(FLAG_I, false);

    // 1. Entrée en IRQ : on retient l'instruction qui n'a PAS été exécutée.
    let mut entree = None;
    for _ in 0..300_000 {
        let pc = cpu.registers().pc();
        cpu.step_instruction();
        if cpu.registers().mode() == CpuMode::Irq {
            entree = Some((pc, cpu.registers().get(4).unwrap_or(0)));
            break;
        }
    }
    let (pc_entree, r4_entree) = entree.expect("aucune entrée IRQ");

    // 2. Le dispatch + le handler tournent en mode IRQ, puis SUBS PC, LR, #4
    //    restaure le contexte système.
    for _ in 0..64 {
        cpu.step_instruction();
        if cpu.registers().mode() == CpuMode::System {
            break;
        }
    }
    assert_eq!(
        cpu.registers().mode(),
        CpuMode::System,
        "retour au contexte d'origine"
    );
    assert_eq!(
        cpu.registers().pc(),
        pc_entree,
        "REPRISE à l'instruction interrompue (LR = interrompue + 4)"
    );
    assert_eq!(
        cpu.registers().get(4),
        Some(r4_entree + 1),
        "le handler UTILISATEUR a bien tourné (r4 incrémenté)"
    );
    // Le contexte poussé par le BIOS (r0-r3, r12) doit être restauré à
    // l'identique : r1 a été incrémenté par la boucle APRÈS le retour,
    // r0/r2/r3 n'ont jamais bougé — on vérifie r2 (témoin intact).
    assert_eq!(
        cpu.registers().get(2),
        Some(0),
        "r2 (contexte poussé/restauré par le BIOS) intact"
    );
}
