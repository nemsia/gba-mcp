//! ADR-015 — quatrième preuve : contrat RED du store de tête de liste libre.
//!
//! Provenance de la cause (jamais une valeur numérique attendue) :
//! - GBATEK **THUMB.5**, « Hi register operations/branch exchange » :
//!   « Only CMP affects CPSR condition flags! » — un MOV à registres hauts
//!   ne modifie pas N/Z ;
//! - mGBA épinglé, `src/arm/isa-thumb.c:257-262` : `MOV3` copie le registre
//!   sans écrire `cpsr` ;
//! - chemin local, `gba-cpu/src/exec.rs:1201` : la branche `HiOp::Mov`
//!   appelle `set_flags_result`, donc écrase Z.
//!
//! La fixture est assemblée en mémoire (table de demi-mots) puis écrite en
//! IWRAM : aucune image de ROM n'est lue (ADR-003). Le `cmp` pose Z=false,
//! deux MOV à registres hauts copient zéro, puis le `bne` doit rester pris.
//! Sa cible charge la tête dans `r0`, émet le `str` 32 bits vers la tête de
//! liste libre en VRAM, puis le demi-mot est relu ; la voie de chute, elle,
//! stocke zéro. Sur le chemin local, le `bne` n'est pas pris : la tête n'est
//! jamais émise et l'assertion échoue exactement sur THUMB.5 / `exec.rs:1201`.

use gba_core::Bus;
use gba_cpu::{Cpu, FLAG_T, FLAG_Z};
use gba_mem::{IWRAM_BASE, MemoryMap};

/// Adresse locale du fragment (IWRAM, région exécutable).
const PROGRAMME: u32 = IWRAM_BASE + 0x100;
/// Tête de liste libre choisie pour la fixture (VRAM).
const TETE_LIBRE: u32 = 0x0600_0040;
/// Valeur de la tête émise par le `str` de la cible.
const TETE: u32 = 0xA5A5_1234;
/// Rang du `bne` dans la table, et rang de sa cible.
const RANG_BNE: u32 = 3;
const RANG_CIBLE: u32 = 6;

/// Fragment Thumb, encodé à la main (demi-mots) :
/// `cmp r2,#0` (r2 = 1 → Z=false), `mov r12,r5`, `mov r2,r12` (r5 = 0),
/// `bne +2` vers le rang 6, voie de chute écrivant zéro, cible chargeant
/// `TETE` dans `r0` puis l'écrivant, et un marqueur de fin jamais atteint.
const FRAGMENT: [u16; 9] = [
    0x2A00, // cmp r2, #0
    0x46AC, // mov r12, r5  — registre haut, ne doit pas toucher Z
    0x4662, // mov r2, r12  — registre haut, ne doit pas toucher Z
    0xD101, // bne cible (cond NE dans les bits 11..8, fetch + 4 + 2)
    0x6008, // str r0, [r1] — voie de chute : écrit zéro (r0 = 0)
    0x46C0, // nop (mov r8, r8)
    0x4630, // mov r0, r6   — cible : charge la tête (r6 = TETE)
    0x6008, // str r0, [r1] — cible du bne : écrit la tête
    0x4770, // bx lr — marqueur de fin, non exécuté
];

#[test]
#[ignore = "WIP"]
fn free_list_head_store_is_emitted_and_read_back() {
    let mut cpu = Cpu::new(MemoryMap::new());

    let mut adresse = PROGRAMME;
    for demi_mot in FRAGMENT.iter() {
        cpu.bus_mut().write16(adresse, *demi_mot);
        adresse += 2;
    }

    cpu.registers_mut().set_flag(FLAG_T, true);
    cpu.registers_mut().set_flag(FLAG_Z, false);
    let _ = cpu.registers_mut().set(15, PROGRAMME);
    let _ = cpu.registers_mut().set(0, 0);
    let _ = cpu.registers_mut().set(1, TETE_LIBRE);
    let _ = cpu.registers_mut().set(2, 1);
    let _ = cpu.registers_mut().set(5, 0);
    let _ = cpu.registers_mut().set(6, TETE);

    let mut cycles_seq = 0_u64;
    for _ in 0..RANG_BNE {
        cycles_seq = cpu.step_instruction();
    }
    cpu.step_instruction();
    let observation = cpu.last_observation();
    let pc_apres_bne = cpu.registers().pc();
    let cible = PROGRAMME + RANG_CIBLE * 2;

    // Un branchement pris recharge le pipeline : ses cycles dépassent ceux
    // de l'instruction séquentielle précédente, et le PC atteint la cible.
    let bne_pris = pc_apres_bne == cible && observation.cycles > cycles_seq;

    // Deux pas : la voie de chute fait `str` + `nop`, la cible fait
    // `mov r0,r6` puis le `str` de la tête.
    for _ in 0..2 {
        cpu.step_instruction();
    }
    let bas = u32::from(cpu.bus().raw_read16(TETE_LIBRE));
    let haut = u32::from(cpu.bus().raw_read16(TETE_LIBRE + 2));
    let relu = bas | (haut << 16);

    eprintln!(
        "ADR-015 diagnostic : {:?} ; PC après bne = 0x{pc_apres_bne:08X} (cible 0x{cible:08X}), \
         cycles bne = {}, cycles séquentiels = {}, tête relue = 0x{relu:08X}, tête émise = 0x{TETE:08X}",
        observation, observation.cycles, cycles_seq
    );

    assert!(
        bne_pris && relu == TETE,
        "ADR-015 / GBATEK THUMB.5 : le MOV Thumb à registres hauts ne doit pas écraser Z ; \
         gba-cpu/src/exec.rs:1201 (HiOp::Mov -> set_flags_result) l'écrase ici, le bne n'est \
         pas pris et le store final vers la tête libre n'est jamais émis. \
         bne pris = {bne_pris}, PC après bne = 0x{pc_apres_bne:08X}, cycles = {} vs {} \
         (séquentiel), tête relue = 0x{relu:08X} (attendu 0x{TETE:08X})",
        observation.cycles,
        cycles_seq
    );
}
