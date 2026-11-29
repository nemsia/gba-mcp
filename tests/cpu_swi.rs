//! Tests d'acceptation du **HLE BIOS minimal** (tickets S2-07 + S2-10).
//!
//! Périmètre `@qa-reviewer`. Appels système implémentés dans l'exécuteur :
//! - `Div` (0x06), `DivArm` (0x07), `Sqrt` (0x08) — sémantique GBATEK
//!   (`r0` = quotient, `r1` = reste, `r3` = valeur absolue du quotient) ;
//! - `CpuSet` (0x0B), `CpuFastSet` (0x0C) — copie/remplissage GBATEK :
//!   32 bits = `LDMIA/STMIA` (alignement forcé vers le bas), 16 bits =
//!   `LDRH/STRH` (lecture impaire ARM7 = `LDRH [pair] ROR 8`), longueur
//!   `CpuFastSet` arrondie au multiple de 8 mots, rejet silencieux de la
//!   source BIOS. Contrat : GBATEK « BIOS Memory Copy » + « Memory
//!   Alignments » ; attentes croisées avec `suite.gba` (174 lignes `swi`).

mod common;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::Cpu;

fn machine(code: &[u32]) -> Cpu<FlatBus> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + code.len() * 4];
    for (index, word) in code.iter().enumerate() {
        let bytes = word.to_le_bytes();
        let start = index * 4;
        rom[start..start + 4].copy_from_slice(&bytes);
    }
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu
}

fn machine_thumb(code: &[u16]) -> Cpu<FlatBus> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + code.len() * 2];
    for (index, halfword) in code.iter().enumerate() {
        let bytes = halfword.to_le_bytes();
        let start = index * 2;
        rom[start..start + 2].copy_from_slice(&bytes);
    }
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.registers_mut().set_flag(gba_cpu::FLAG_T, true);
    cpu
}

#[test]
fn swi_div_renvoie_quotient_reste_et_valeur_absolue() {
    // MVN r0, #6 (r0 = -7) ; MOV r1, #2 ; SWI Div
    let mut cpu = machine(&[0xE3E0_0006, 0xE3A0_1002, 0xEF06_0000]);
    for _ in 0..3 {
        cpu.step_instruction();
    }
    assert_eq!(cpu.registers().get(0), Some(0xFFFF_FFFD), "-7 / 2 = -3");
    assert_eq!(cpu.registers().get(1), Some(0xFFFF_FFFF), "-7 % 2 = -1");
    assert_eq!(cpu.registers().get(3), Some(3), "|quotient| = 3");
}

#[test]
fn swi_div_arm_inverse_les_operandes() {
    // DivArm : dividende = r1 (7), diviseur = r0 (2).
    let mut cpu = machine(&[0xE3A0_0002, 0xE3A0_1007, 0xEF07_0000]);
    for _ in 0..3 {
        cpu.step_instruction();
    }
    assert_eq!(cpu.registers().get(0), Some(3), "7 / 2 = 3");
    assert_eq!(cpu.registers().get(1), Some(1), "7 % 2 = 1");
    assert_eq!(cpu.registers().get(3), Some(3));
}

#[test]
fn swi_div_avec_diviseur_nul() {
    // Division par zéro : quotient = ±1, reste = dividende (GBATEK,
    // à confirmer sur les BIOS math tests — S2-10).
    let mut cpu = machine(&[0xE3A0_0005, 0xE3A0_1000, 0xEF06_0000]);
    for _ in 0..3 {
        cpu.step_instruction();
    }
    assert_eq!(cpu.registers().get(0), Some(0xFFFF_FFFF), "+5 -> -1");
    assert_eq!(cpu.registers().get(1), Some(5), "reste = dividende");
    assert_eq!(cpu.registers().get(3), Some(1));
}

#[test]
fn swi_sqrt_racine_carree_entiere() {
    let mut cpu = machine(&[0xE3A0_0064, 0xEF08_0000]); // MOV r0, #100 ; SWI Sqrt
    cpu.step_instruction();
    cpu.step_instruction();
    assert_eq!(cpu.registers().get(0), Some(10));

    let mut cpu = machine(&[0xE3A0_00C8, 0xEF08_0000]); // 200 -> 14 (14² = 196)
    cpu.step_instruction();
    cpu.step_instruction();
    assert_eq!(cpu.registers().get(0), Some(14));
}

#[test]
fn swi_accepte_les_deux_conventions_de_numero() {
    // Convention directe (commentaire < 0x100) : swi 6 = 0xEF000006.
    let mut cpu = machine(&[0xE3A0_0009, 0xE3A0_1004, 0xEF00_0006]);
    for _ in 0..3 {
        cpu.step_instruction();
    }
    assert_eq!(cpu.registers().get(0), Some(2), "9 / 4 = 2");
    assert_eq!(cpu.registers().get(1), Some(1));
}

#[test]
fn swi_thumb_utilise_le_commentaire_direct() {
    // MOVS r1, #7 ; MOVS r0, #2 ; SWI 7 (DivArm)
    let mut cpu = machine_thumb(&[0x2107, 0x2002, 0xDF07]);
    for _ in 0..3 {
        cpu.step_instruction();
    }
    assert_eq!(cpu.registers().get(0), Some(3), "7 / 2 = 3");
    assert_eq!(cpu.registers().get(1), Some(1));
    assert_eq!(cpu.registers().get(3), Some(3));
}

// ============================================================================
// CpuSet (0x0B) / CpuFastSet (0x0C) — tickets S2-10 (GBATEK BIOS Memory Copy)
// ============================================================================

/// Source EWRAM (zone testable).
const SRC: u32 = 0x0200_0010;
/// Destination EWRAM.
const DST: u32 = 0x0200_0040;

/// `SWI CpuSet` en ARM (commentaire bits 16:23 = 0x0B).
const SWI_CPUSET: u32 = 0xEF0B_0000;
/// `SWI CpuFastSet` en ARM (commentaire = 0x0C).
const SWI_CPUFASTSET: u32 = 0xEF0C_0000;

/// Machine ARM exécutant un seul `SWI`, registres positionnés sur `src`,
/// `dst` et les paramètres `r2` (GBATEK : r0 = source, r1 = destination).
fn cpuset(swi: u32, src: u32, dst: u32, params: u32) -> Cpu<FlatBus> {
    let mut cpu = machine(&[swi]);
    cpu.registers_mut().set(0, src);
    cpu.registers_mut().set(1, dst);
    cpu.registers_mut().set(2, params);
    cpu
}

#[test]
fn swi_cpuset_copie_et_remplit_en_16_bits() {
    // Copie : 4 demi-mots (count = 4, bit 26 à 0).
    let mut cpu = cpuset(SWI_CPUSET, SRC, DST, 4);
    cpu.bus_mut().write32(SRC, 0x1122_3344);
    cpu.bus_mut().write32(SRC + 4, 0x5566_7788);
    cpu.step_instruction();

    assert_eq!(cpu.bus_mut().read32(DST), 0x1122_3344, "demi-mots 0/1");
    assert_eq!(cpu.bus_mut().read32(DST + 4), 0x5566_7788, "demi-mots 2/3");

    // Remplissage (bit 24) : HALFWORD[r0] répété sur les 4 unités.
    let mut cpu = cpuset(SWI_CPUSET, SRC, DST, 4 | 1 << 24);
    cpu.bus_mut().write32(SRC, 0x0000_ABCD);
    cpu.bus_mut().write32(DST, 0xDEAD_BEEF);
    cpu.step_instruction();

    assert_eq!(
        cpu.bus_mut().read32(DST),
        0xABCD_ABCD,
        "remplissage 16 bits"
    );
    assert_eq!(cpu.bus_mut().read32(DST + 4), 0xABCD_ABCD);
}

#[test]
fn swi_cpuset_copie_32_bits_alignements_forces() {
    let params = 2 | 1 << 26; // 2 mots, bit 26 = 32 bits

    // Aligné.
    let mut cpu = cpuset(SWI_CPUSET, SRC, DST, params);
    cpu.bus_mut().write32(SRC, 0x1122_3344);
    cpu.bus_mut().write32(SRC + 4, 0x5566_7788);
    cpu.step_instruction();
    assert_eq!(cpu.bus_mut().read32(DST), 0x1122_3344);

    // Source impaire : LDMIA aligne vers le bas — PAS de rotation (GBATEK
    // « Memory Alignments » : LDM = alignement forcé), d'où suite.gba
    // attend 0xDEADBEEF et non une valeur tournée.
    let mut cpu = cpuset(SWI_CPUSET, SRC + 1, DST, params);
    cpu.bus_mut().write32(SRC, 0xDEAD_BEEF);
    cpu.bus_mut().write32(SRC + 4, 0x3333_3333);
    cpu.step_instruction();
    assert_eq!(
        cpu.bus_mut().read32(DST),
        0xDEAD_BEEF,
        "source impaire : lecture alignée vers le bas"
    );

    // Destination impaire : STMIA aligne vers le bas.
    let mut cpu = cpuset(SWI_CPUSET, SRC, DST + 3, params);
    cpu.bus_mut().write32(SRC, 0xA5A5_A5A5);
    cpu.bus_mut().write32(SRC + 4, 0x5A5A_5A5A);
    cpu.step_instruction();
    assert_eq!(
        cpu.bus_mut().read32(DST),
        0xA5A5_A5A5,
        "destination impaire : écriture alignée vers le bas"
    );
    assert_eq!(cpu.bus_mut().read32(DST + 4), 0x5A5A_5A5A);
}

#[test]
fn swi_cpuset_16_bits_source_impaire_applique_la_rotation_arm7() {
    // GBATEK « ARM CPU Memory Alignments » (ARM7) :
    //   LDRH Rd,[odd] --> LDRH Rd,[odd-1] ROR 8
    // le demi-mot aligné est tourné de8 : l'octet de l'adresse impaire se
    // retrouve en poids faible, le poids fort vaut 0. `suite.gba` exige
    // exactement 0x00DE00BE pour la source 0xDEADBEEF+1.
    let mut cpu = cpuset(SWI_CPUSET, SRC + 1, DST, 2); // 2 demi-mots
    cpu.bus_mut().write32(SRC, 0xDEAD_BEEF); // octets EF BE AD DE
    cpu.step_instruction();

    assert_eq!(
        cpu.bus_mut().read32(DST),
        0x00DE_00BE,
        "demi-mots lus : 0x00BE (à SRC+1), 0x00DE (à SRC+3)"
    );
}

#[test]
fn swi_cpuset_rejette_une_source_dans_le_bios() {
    // GBATEK : « these two functions will silently reject to do anything if
    // the source start or end addresses are reaching into the BIOS area ».
    let mut cpu = cpuset(SWI_CPUSET, 0x0000_0100, DST, 4);
    cpu.bus_mut().write32(DST, 0x1234_5678);
    cpu.step_instruction();

    assert_eq!(
        cpu.bus_mut().read32(DST),
        0x1234_5678,
        "source BIOS : rejet silencieux (aucune écriture)"
    );
}

#[test]
fn swi_cpufastset_arrondit_la_longueur_au_multiple_de_8() {
    // GBATEK : « On the GBA, the length should be a multiple of 8 words
    // (32 bytes) (otherwise the GBA is forcefully rounding-up the length) ».
    let mut cpu = cpuset(SWI_CPUFASTSET, SRC, DST, 1); // count = 1 → 8 mots
    for index in 0..10_u32 {
        cpu.bus_mut().write32(SRC + index * 4, 0x0000_1000 + index);
    }
    cpu.bus_mut().write32(DST, 0xDEAD_BEEF);
    cpu.step_instruction();

    for index in 0..8_u32 {
        assert_eq!(
            cpu.bus_mut().read32(DST + index * 4),
            0x0000_1000 + index,
            "mot {index} copié malgré count = 1 (arrondi à 8)"
        );
    }
}

#[test]
fn swi_cpuset_depuis_thumb() {
    // La suite `suite.gba` appelle CpuSet en THUMB (`swi 0x0B`, commentaire
    // sur 8 bits) — la double convention de numérotation doit rester gérée.
    let mut cpu = machine_thumb(&[0xDF0B]); // SWI 0x0B
    cpu.registers_mut().set(0, SRC);
    cpu.registers_mut().set(1, DST);
    cpu.registers_mut().set(2, 4);
    cpu.bus_mut().write32(SRC, 0xCAFE_BABE);
    cpu.bus_mut().write32(SRC + 4, 0x1234_5678);
    cpu.step_instruction();

    assert_eq!(
        cpu.bus_mut().read32(DST),
        0xCAFE_BABE,
        "CpuSet 16 bits (Thumb)"
    );
    assert_eq!(cpu.bus_mut().read32(DST + 4), 0x1234_5678);
}
