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
    // Division par zéro : GBATEK ne donne aucune valeur de retour (« The
    // function usually gets caught in an endless loop upon division by
    // zero ») — l'oracle mGBA (`bios.c`, `_Div`) rend `+1` pour un
    // dividende ≥ 0 et `-1` sinon, le reste valant le dividende et `r3` la
    // valeur absolue du quotient (suite `bios-math`, tests « Div …/0 »).
    // Confirmation qui était reportée sur cette suite depuis S2-10.
    for (code, dividend, quotient) in [
        (0xE3A0_0005, 5, 1),                     // +5 / 0 -> +1
        (0xE3A0_0000, 0, 1),                     //  0 / 0 -> +1
        (0xE3E0_0000, 0xFFFF_FFFF, 0xFFFF_FFFF), // -1 / 0 -> -1
    ] {
        let mut cpu = machine(&[code, 0xE3A0_1000, 0xEF06_0000]);
        for _ in 0..3 {
            cpu.step_instruction();
        }
        assert_eq!(cpu.registers().get(0), Some(quotient), "quotient signé");
        assert_eq!(cpu.registers().get(1), Some(dividend), "reste = dividende");
        assert_eq!(cpu.registers().get(3), Some(1), "|quotient| = 1");
    }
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

// ============================================================================
// ArcTan (0x09) / ArcTan2 (0x0A) — ticket S2-14
// ============================================================================

/// Vecteurs `(numéro, r0, r1, r0_attendu, r1_attendu, r3_attendu)` extraits de
/// `roms/mgba-suite/src/bios-math.c` (119 cas : 24 `ArcTan` + 95 `ArcTan2`).
///
/// Contrat : le HLE doit reproduire **l'HLE BIOS de mGBA** (`src/gba/bios.c`,
/// `_ArcTan`/`_ArcTan2`), oracle de la suite — y compris les registres
/// « scratch » que `runTest` capture :
/// - `r1` = rapport `t = -(x*x >> 14)` (ArcTan) ou `t` du secteur (ArcTan2,
///   **inchangé** sur les axes) ;
/// - `r3` = accumulateur final du polynôme de Horner, et `0x170` pour
///   ArcTan2 (`cpu->gprs[3] = 0x170`, constante mGBA) ;
/// - `r2` (numéro SWI déposé par l'appelant) et les drapeaux `NZCV` sont
///   **conservés** (`outPsr = 0x1F` sur les 123 tests de la suite).
const ARCTAN_VECTORS: &[(u32, u32, u32, u32, u32, u32)] = &[
    (
        0x00000009, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x0000A2F9,
    ), // 00000000
    (
        0x00000009, 0x00000001, 0x00000000, 0x00000000, 0x00000000, 0x0000A2F9,
    ), // 00000001
    (
        0x00000009, 0x00003FFF, 0x00000000, 0x00001FFF, 0xFFFFC002, 0x00008001,
    ), // 00003FFF
    (
        0x00000009, 0x00004000, 0x00000000, 0x00002000, 0xFFFFC000, 0x00008000,
    ), // 00004000
    (
        0x00000009, 0x00004001, 0x00000000, 0x00001FFF, 0xFFFFBFFE, 0x00007FFE,
    ), // 00004001
    (
        0x00000009, 0x00007FFF, 0x00000000, 0x000016D8, 0xFFFF0004, 0x00022DB6,
    ), // 00007FFF
    (
        0x00000009, 0x00008000, 0x00000000, 0x000016A2, 0xFFFF0000, 0x00022D45,
    ), // 00008000
    (
        0x00000009, 0x00008001, 0x00000000, 0x00001005, 0xFFFEFFFC, 0x00022006,
    ), // 00008001
    (
        0x00000009, 0x0000BFFF, 0x00000000, 0x00001F64, 0x0001C006, 0x00017F33,
    ), // 0000BFFF
    (
        0x00000009, 0x0000C000, 0x00000000, 0xFFFFC360, 0x0001C000, 0x00010480,
    ), // 0000C000
    (
        0x00000009, 0x0000C001, 0x00000000, 0xFFFFD550, 0x0001BFFA, 0x000271BD,
    ), // 0000C001
    (
        0x00000009, 0x0000FFFF, 0x00000000, 0xFFFFA2FE, 0x00000008, 0x0000A2FF,
    ), // 0000FFFF
    (
        0x00000009, 0xFFFF0000, 0x00000000, 0x00005D07, 0x00000000, 0x0000A2F9,
    ), // FFFF0000
    (
        0x00000009, 0xFFFF0001, 0x00000000, 0x00005D01, 0x00000008, 0x0000A2FF,
    ), // FFFF0001
    (
        0x00000009, 0xFFFF3FFF, 0x00000000, 0x00002AAF, 0x0001BFFA, 0x000271BD,
    ), // FFFF3FFF
    (
        0x00000009, 0xFFFF4000, 0x00000000, 0x00003CA0, 0x0001C000, 0x00010480,
    ), // FFFF4000
    (
        0x00000009, 0xFFFF4001, 0x00000000, 0xFFFFE09B, 0x0001C006, 0x00017F33,
    ), // FFFF4001
    (
        0x00000009, 0xFFFF7FFF, 0x00000000, 0xFFFFEFFA, 0xFFFEFFFC, 0x00022006,
    ), // FFFF7FFF
    (
        0x00000009, 0xFFFF8000, 0x00000000, 0xFFFFE95D, 0xFFFF0000, 0x00022D45,
    ), // FFFF8000
    (
        0x00000009, 0xFFFF8001, 0x00000000, 0xFFFFE927, 0xFFFF0004, 0x00022DB6,
    ), // FFFF8001
    (
        0x00000009, 0xFFFFBFFF, 0x00000000, 0xFFFFE000, 0xFFFFBFFE, 0x00007FFE,
    ), // FFFFBFFF
    (
        0x00000009, 0xFFFFC000, 0x00000000, 0xFFFFE000, 0xFFFFC000, 0x00008000,
    ), // FFFFC000
    (
        0x00000009, 0xFFFFC001, 0x00000000, 0xFFFFE000, 0xFFFFC002, 0x00008001,
    ), // FFFFC001
    (
        0x00000009, 0xFFFFFFFF, 0x00000000, 0xFFFFFFFF, 0x00000000, 0x0000A2F9,
    ), // FFFFFFFF
    (
        0x0000000A, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000170,
    ), // 00000000,00000000
    (
        0x0000000A, 0x00000001, 0x00000000, 0x00000000, 0x00000000, 0x00000170,
    ), // 00000001,00000000
    (
        0x0000000A, 0x00003FFF, 0x00000000, 0x00000000, 0x00000000, 0x00000170,
    ), // 00003FFF,00000000
    (
        0x0000000A, 0x00004000, 0x00000000, 0x00000000, 0x00000000, 0x00000170,
    ), // 00004000,00000000
    (
        0x0000000A, 0x00004001, 0x00000000, 0x00000000, 0x00000000, 0x00000170,
    ), // 00004001,00000000
    (
        0x0000000A, 0x00007FFF, 0x00000000, 0x00000000, 0x00000000, 0x00000170,
    ), // 00007FFF,00000000
    (
        0x0000000A, 0x00008000, 0x00000000, 0x00000000, 0x00000000, 0x00000170,
    ), // 00008000,00000000
    (
        0x0000000A, 0x00008001, 0x00000000, 0x00000000, 0x00000000, 0x00000170,
    ), // 00008001,00000000
    (
        0x0000000A, 0x0000BFFF, 0x00000000, 0x00000000, 0x00000000, 0x00000170,
    ), // 0000BFFF,00000000
    (
        0x0000000A, 0x0000C000, 0x00000000, 0x00000000, 0x00000000, 0x00000170,
    ), // 0000C000,00000000
    (
        0x0000000A, 0x0000C001, 0x00000000, 0x00000000, 0x00000000, 0x00000170,
    ), // 0000C001,00000000
    (
        0x0000000A, 0x0000FFFF, 0x00000000, 0x00000000, 0x00000000, 0x00000170,
    ), // 0000FFFF,00000000
    (
        0x0000000A, 0xFFFF0000, 0x00000000, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFF0000,00000000
    (
        0x0000000A, 0xFFFF0001, 0x00000000, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFF0001,00000000
    (
        0x0000000A, 0xFFFF3FFF, 0x00000000, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFF3FFF,00000000
    (
        0x0000000A, 0xFFFF4000, 0x00000000, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFF4000,00000000
    (
        0x0000000A, 0xFFFF4001, 0x00000000, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFF4001,00000000
    (
        0x0000000A, 0xFFFF7FFF, 0x00000000, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFF7FFF,00000000
    (
        0x0000000A, 0xFFFF8000, 0x00000000, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFF8000,00000000
    (
        0x0000000A, 0xFFFF8001, 0x00000000, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFF8001,00000000
    (
        0x0000000A, 0xFFFFBFFF, 0x00000000, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFFBFFF,00000000
    (
        0x0000000A, 0xFFFFC000, 0x00000000, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFFC000,00000000
    (
        0x0000000A, 0xFFFFC001, 0x00000000, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFFC001,00000000
    (
        0x0000000A, 0xFFFFFFFF, 0x00000000, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFFFFFF,00000000
    (
        0x0000000A, 0x00000000, 0x00000001, 0x00004000, 0x00000001, 0x00000170,
    ), // 00000000,00000001
    (
        0x0000000A, 0x00000001, 0x00000001, 0x00002000, 0xFFFFC000, 0x00000170,
    ), // 00000001,00000001
    (
        0x0000000A, 0x00004000, 0x00000001, 0x00000000, 0x00000000, 0x00000170,
    ), // 00004000,00000001
    (
        0x0000000A, 0x00008000, 0x00000001, 0x00000000, 0x00000000, 0x00000170,
    ), // 00008000,00000001
    (
        0x0000000A, 0x0000C000, 0x00000001, 0x00000000, 0x00000000, 0x00000170,
    ), // 0000C000,00000001
    (
        0x0000000A, 0x0000FFFF, 0x00000001, 0x00000000, 0x00000000, 0x00000170,
    ), // 0000FFFF,00000001
    (
        0x0000000A, 0xFFFF0000, 0x00000001, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFF0000,00000001
    (
        0x0000000A, 0xFFFF4000, 0x00000001, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFF4000,00000001
    (
        0x0000000A, 0xFFFF8000, 0x00000001, 0x00008000, 0x00000000, 0x00000170,
    ), // FFFF8000,00000001
    (
        0x0000000A, 0xFFFFC000, 0x00000001, 0x00007FFF, 0x00000000, 0x00000170,
    ), // FFFFC000,00000001
    (
        0x0000000A, 0xFFFFFFFF, 0x00000001, 0x00006000, 0xFFFFC000, 0x00000170,
    ), // FFFFFFFF,00000001
    (
        0x0000000A, 0x00000000, 0x00004000, 0x00004000, 0x00004000, 0x00000170,
    ), // 00000000,00004000
    (
        0x0000000A, 0x00000001, 0x00004000, 0x00004000, 0x00000000, 0x00000170,
    ), // 00000001,00004000
    (
        0x0000000A, 0x00004000, 0x00004000, 0x00002000, 0xFFFFC000, 0x00000170,
    ), // 00004000,00004000
    (
        0x0000000A, 0x00008000, 0x00004000, 0x000012E4, 0xFFFFF000, 0x00000170,
    ), // 00008000,00004000
    (
        0x0000000A, 0x0000C000, 0x00004000, 0x00000D1B, 0xFFFFF8E4, 0x00000170,
    ), // 0000C000,00004000
    (
        0x0000000A, 0x0000FFFF, 0x00004000, 0x000009FB, 0xFFFFFC00, 0x00000170,
    ), // 0000FFFF,00004000
    (
        0x0000000A, 0xFFFF0000, 0x00004000, 0x00007604, 0xFFFFFC00, 0x00000170,
    ), // FFFF0000,00004000
    (
        0x0000000A, 0xFFFF0001, 0x00004000, 0x00007604, 0xFFFFFC00, 0x00000170,
    ), // FFFF0001,00004000
    (
        0x0000000A, 0xFFFF4000, 0x00004000, 0x000072E4, 0xFFFFF8E4, 0x00000170,
    ), // FFFF4000,00004000
    (
        0x0000000A, 0xFFFF8000, 0x00004000, 0x00006D1C, 0xFFFFF000, 0x00000170,
    ), // FFFF8000,00004000
    (
        0x0000000A, 0xFFFFC000, 0x00004000, 0x00006000, 0xFFFFC000, 0x00000170,
    ), // FFFFC000,00004000
    (
        0x0000000A, 0xFFFFFFFF, 0x00004000, 0x00004001, 0x00000000, 0x00000170,
    ), // FFFFFFFF,00004000
    (
        0x0000000A, 0x00000000, 0x00008000, 0x00004000, 0x00008000, 0x00000170,
    ), // 00000000,00008000
    (
        0x0000000A, 0x00000001, 0x00008000, 0x00004000, 0x00000000, 0x00000170,
    ), // 00000001,00008000
    (
        0x0000000A, 0x00004000, 0x00008000, 0x00002D1C, 0xFFFFF000, 0x00000170,
    ), // 00004000,00008000
    (
        0x0000000A, 0x00008000, 0x00008000, 0x00002000, 0xFFFFC000, 0x00000170,
    ), // 00008000,00008000
    (
        0x0000000A, 0x0000C000, 0x00008000, 0x000017F4, 0xFFFFE390, 0x00000170,
    ), // 0000C000,00008000
    (
        0x0000000A, 0x0000FFFF, 0x00008000, 0x000012E4, 0xFFFFF000, 0x00000170,
    ), // 0000FFFF,00008000
    (
        0x0000000A, 0xFFFF0000, 0x00008000, 0x00006D1C, 0xFFFFF000, 0x00000170,
    ), // FFFF0000,00008000
    (
        0x0000000A, 0xFFFF0001, 0x00008000, 0x00006D1C, 0xFFFFF000, 0x00000170,
    ), // FFFF0001,00008000
    (
        0x0000000A, 0xFFFF4000, 0x00008000, 0x0000680B, 0xFFFFE390, 0x00000170,
    ), // FFFF4000,00008000
    (
        0x0000000A, 0xFFFF8000, 0x00008000, 0x00006000, 0xFFFFC000, 0x00000170,
    ), // FFFF8000,00008000
    (
        0x0000000A, 0xFFFFC000, 0x00008000, 0x000052E4, 0xFFFFF000, 0x00000170,
    ), // FFFFC000,00008000
    (
        0x0000000A, 0xFFFFFFFF, 0x00008000, 0x00004000, 0x00000000, 0x00000170,
    ), // FFFFFFFF,00008000
    (
        0x0000000A, 0x00000000, 0x0000C000, 0x00004000, 0x0000C000, 0x00000170,
    ), // 00000000,0000C000
    (
        0x0000000A, 0x00000001, 0x0000C000, 0x00004000, 0x00000000, 0x00000170,
    ), // 00000001,0000C000
    (
        0x0000000A, 0x00004000, 0x0000C000, 0x000032E5, 0xFFFFF8E4, 0x00000170,
    ), // 00004000,0000C000
    (
        0x0000000A, 0x00008000, 0x0000C000, 0x0000280C, 0xFFFFE390, 0x00000170,
    ), // 00008000,0000C000
    (
        0x0000000A, 0x0000C000, 0x0000C000, 0x00002000, 0xFFFFC000, 0x00000170,
    ), // 0000C000,0000C000
    (
        0x0000000A, 0x0000FFFF, 0x0000C000, 0x00001A37, 0xFFFFDC00, 0x00000170,
    ), // 0000FFFF,0000C000
    (
        0x0000000A, 0xFFFF0000, 0x0000C000, 0x000065C8, 0xFFFFDC00, 0x00000170,
    ), // FFFF0000,0000C000
    (
        0x0000000A, 0xFFFF0001, 0x0000C000, 0x000065C8, 0xFFFFDC00, 0x00000170,
    ), // FFFF0001,0000C000
    (
        0x0000000A, 0xFFFF4000, 0x0000C000, 0x00006000, 0xFFFFC000, 0x00000170,
    ), // FFFF4000,0000C000
    (
        0x0000000A, 0xFFFF8000, 0x0000C000, 0x000057F5, 0xFFFFE390, 0x00000170,
    ), // FFFF8000,0000C000
    (
        0x0000000A, 0xFFFFC000, 0x0000C000, 0x00004D1C, 0xFFFFF8E4, 0x00000170,
    ), // FFFFC000,0000C000
    (
        0x0000000A, 0xFFFFFFFF, 0x0000C000, 0x00004000, 0x00000000, 0x00000170,
    ), // FFFFFFFF,0000C000
    (
        0x0000000A, 0x00000000, 0x00010000, 0x00004000, 0x00010000, 0x00000170,
    ), // 00000000,00010000
    (
        0x0000000A, 0x00000001, 0x00010000, 0x00004000, 0x00000000, 0x00000170,
    ), // 00000001,00010000
    (
        0x0000000A, 0x00004000, 0x00010000, 0x00003605, 0xFFFFFC00, 0x00000170,
    ), // 00004000,00010000
    (
        0x0000000A, 0x00008000, 0x00010000, 0x00002D1C, 0xFFFFF000, 0x00000170,
    ), // 00008000,00010000
    (
        0x0000000A, 0x0000C000, 0x00010000, 0x000025C9, 0xFFFFDC00, 0x00000170,
    ), // 0000C000,00010000
    (
        0x0000000A, 0x0000FFFF, 0x00010000, 0x00002001, 0xFFFFC002, 0x00000170,
    ), // 0000FFFF,00010000
    (
        0x0000000A, 0xFFFF0000, 0x00010000, 0x00006000, 0xFFFFC000, 0x00000170,
    ), // FFFF0000,00010000
    (
        0x0000000A, 0xFFFF0001, 0x00010000, 0x00006000, 0xFFFFC002, 0x00000170,
    ), // FFFF0001,00010000
    (
        0x0000000A, 0xFFFF4000, 0x00010000, 0x00005A38, 0xFFFFDC00, 0x00000170,
    ), // FFFF4000,00010000
    (
        0x0000000A, 0xFFFF8000, 0x00010000, 0x000052E4, 0xFFFFF000, 0x00000170,
    ), // FFFF8000,00010000
    (
        0x0000000A, 0xFFFFC000, 0x00010000, 0x000049FC, 0xFFFFFC00, 0x00000170,
    ), // FFFFC000,00010000
    (
        0x0000000A, 0xFFFFFFFF, 0x00010000, 0x00004000, 0x00000000, 0x00000170,
    ), // FFFFFFFF,00010000
    (
        0x0000000A, 0x00000000, 0xFFFF0000, 0x0000C000, 0xFFFF0000, 0x00000170,
    ), // 00000000,FFFF0000
    (
        0x0000000A, 0x00000001, 0xFFFF0000, 0x0000C000, 0x00000000, 0x00000170,
    ), // 00000001,FFFF0000
    (
        0x0000000A, 0x00004000, 0xFFFF0000, 0x0000C9FC, 0xFFFFFC00, 0x00000170,
    ), // 00004000,FFFF0000
    (
        0x0000000A, 0x00008000, 0xFFFF0000, 0x0000D2E4, 0xFFFFF000, 0x00000170,
    ), // 00008000,FFFF0000
    (
        0x0000000A, 0x0000C000, 0xFFFF0000, 0x0000DA38, 0xFFFFDC00, 0x00000170,
    ), // 0000C000,FFFF0000
    (
        0x0000000A, 0x0000FFFF, 0xFFFF0000, 0x0000E000, 0xFFFFC002, 0x00000170,
    ), // 0000FFFF,FFFF0000
    (
        0x0000000A, 0xFFFF0000, 0xFFFF0000, 0x0000A000, 0xFFFFC000, 0x00000170,
    ), // FFFF0000,FFFF0000
    (
        0x0000000A, 0xFFFF0001, 0xFFFF0000, 0x0000A001, 0xFFFFC002, 0x00000170,
    ), // FFFF0001,FFFF0000
    (
        0x0000000A, 0xFFFF4000, 0xFFFF0000, 0x0000A5C9, 0xFFFFDC00, 0x00000170,
    ), // FFFF4000,FFFF0000
    (
        0x0000000A, 0xFFFF8000, 0xFFFF0000, 0x0000AD1C, 0xFFFFF000, 0x00000170,
    ), // FFFF8000,FFFF0000
    (
        0x0000000A, 0xFFFFC000, 0xFFFF0000, 0x0000B605, 0xFFFFFC00, 0x00000170,
    ), // FFFFC000,FFFF0000
    (
        0x0000000A, 0xFFFFFFFF, 0xFFFF0000, 0x0000C000, 0x00000000, 0x00000170,
    ), // FFFFFFFF,FFFF0000
];

/// Appelle un SWI ArcTan/ArcTan2 avec l'état exact du harnais `bios-math.c` :
/// `r0`/`r1` = entrées, `r2` = numéro SWI, `r3` = 0, `NZCV` effacés.
fn arctan(swi: u32, r0: u32, r1: u32) -> Cpu<FlatBus> {
    let mut cpu = machine(&[swi]);
    cpu.registers_mut().set(0, r0);
    cpu.registers_mut().set(1, r1);
    cpu.registers_mut().set(2, swi);
    cpu.registers_mut().set(3, 0);
    for flag in [
        gba_cpu::FLAG_N,
        gba_cpu::FLAG_Z,
        gba_cpu::FLAG_C,
        gba_cpu::FLAG_V,
    ] {
        cpu.registers_mut().set_flag(flag, false);
    }
    cpu.step_instruction();
    cpu
}

#[test]
fn swi_arctan_reproduit_le_polynome_de_horner() {
    let mut checked = 0;
    for &(swi, in0, in1, out0, out1, out3) in ARCTAN_VECTORS {
        if swi != 0x09 {
            continue;
        }
        let cpu = arctan(0xEF00_0000 | (swi << 16), in0, in1);
        let ctx = format!("ArcTan({in0:#010X})");
        assert_eq!(cpu.registers().get(0), Some(out0), "r0 — {ctx}");
        assert_eq!(cpu.registers().get(1), Some(out1), "r1 (t) — {ctx}");
        assert_eq!(cpu.registers().get(3), Some(out3), "r3 (acc) — {ctx}");
        checked += 1;
    }
    assert_eq!(checked, 24, "les 24 vecteurs ArcTan doivent être couverts");
}

#[test]
fn swi_arctan2_reproduit_les_quadrants_et_le_rapport() {
    let mut checked = 0;
    for &(swi, in0, in1, out0, out1, out3) in ARCTAN_VECTORS {
        if swi != 0x0A {
            continue;
        }
        let cpu = arctan(0xEF00_0000 | (swi << 16), in0, in1);
        let ctx = format!("ArcTan2({in0:#010X}, {in1:#010X})");
        assert_eq!(cpu.registers().get(0), Some(out0), "r0 (angle) — {ctx}");
        assert_eq!(cpu.registers().get(1), Some(out1), "r1 (t) — {ctx}");
        assert_eq!(cpu.registers().get(3), Some(out3), "r3 — {ctx}");
        checked += 1;
    }
    assert_eq!(checked, 95, "les 95 vecteurs ArcTan2 doivent être couverts");
}

#[test]
fn swi_arctan_conserve_r2_et_les_drapeaux() {
    // `runTest` capture `r2` (numéro SWI) et `mrs cpsr` après l'appel : la
    // suite attend `outR2 = 0xEF0A0000` et `outPsr = 0x1F` — soit des
    // drapeaux `NZCV` vierges et le mode appelant (SVC/USER) inchangé.
    for swi in [0xEF09_0000, 0xEF0A_0000] {
        let cpu = arctan(swi, 0x0000_4000, 0x0000_4000);
        assert_eq!(cpu.registers().get(2), Some(swi), "r2 (numéro SWI) intact");
        let cpsr = cpu.registers().cpsr();
        for flag in [
            gba_cpu::FLAG_N,
            gba_cpu::FLAG_Z,
            gba_cpu::FLAG_C,
            gba_cpu::FLAG_V,
        ] {
            assert!(
                !cpu.registers().flag(flag),
                "drapeau {flag:#X} effacé : {cpsr:#010X}"
            );
        }
    }
}
