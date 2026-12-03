//! Contrats TDD — prefetch Game Pak avec `S = 1` (ticket S2-15b, vague W2).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : GBATEK + l'oracle matériel
//! `roms/mgba-suite/src/timing.c` (table `timingTests`), **jamais** le verdict
//! ni une ancre de score.
//!
//! Révision de la spec (décision Chef de Projet, après blocage matériel) :
//! le cycle supplémentaire ne s'applique qu'aux **chargements** Thumb à
//! `S = 1` (`ldrh`, `ldr`). Les écritures (`strh`, `str`) et le mode ARM
//! gardent une contribution bus nulle (base mGBA inchangée). L'assertion
//! d'écriture de C4 est corrigée en conséquence et un contrat de
//! non-régression ARM est ajouté ; toutes les autres assertions restent
//! intactes.
//!
//! Dérivation (lignes du fichier d'oracle) :
//! - `timing.c:205-209` — `{ "ldrh r2, [sp]", testLdrh, … }` : les dix
//!   colonnes Thumb sont `7, 3, 6, 3, 7, 3, 6, 3, 5, 3`. La 6ᵉ valeur,
//!   `thumb_text_4010` (WAITCNT `4010` = prefetch actif, `S = 1`), vaut **3**.
//! - `timing.c:187-191` — `{ "Calibration", … }` : les colonnes Thumb sont
//!   `4, 1, 3, 1, 4, 0, 3, 0, 2, 0`. `thumb_text_4010` = **0**.
//! - `timing.c:208` donne aussi `thumb_text_4014` = **3** (`N = 3`, `S = 1`),
//!   calibration `timing.c:190` = **0**. Les variantes `4000`/`4004`
//!   (`S = 2`) valent 3 avec une calibration de 1, soit un cycle de moins.
//! - `timing.c:283-287` — `{ "strh r3, [sp]", testStrh, … }` : les dix
//!   colonnes Thumb sont `6, 3, 5, 3, 6, 2, 5, 2, 4, 2`. La 6ᵉ valeur,
//!   `thumb_text_4010` (écriture 16 bits, `S = 1`), vaut **2**, et la 8ᵉ
//!   (`4014`) vaut **2** ; la calibration `timing.c:190` vaut **0** sur ces
//!   deux colonnes. Avec la base mGBA de **2** (`1` fetch + `1` corps de
//!   `strh`), la contribution bus est **0** : aucune écriture ne reçoit le
//!   cycle ajouté aux chargements.
//! - ARM, `timing.c:205-209` : `arm_text_4010`/`arm_text_4014` valent **4**
//!   (6ᵉ/8ᵉ colonnes ARM) et la calibration `timing.c:188` vaut **2** sur
//!   ces colonnes, soit `4 − 2 − 2 = 0`. La décomposition GBATEK/mGBA
//!   (`S32 = 2·S16 + 1`, deux demi-mots par mot) donne `N32 − S32 =
//!   N16 − S16` : le remplissage du buffer compense déjà exactement la
//!   pénalité en ARM — la règle ne doit jamais ajouter de cycle au mode ARM.
//! - ADR-004 §3 : le modèle mGBA décompose `1` (fetch) + `1` (corps de
//!   `ldrh`) + `0` (contribution bus) = **2**, contre **3** dans la table.
//!   `GBAMemoryStall(2)` = `2 − (4 − 1) − 2 = −3` et
//!   `THUMB_LOAD_POST_BODY = 4 − 1 = 3` s'annulent exactement : il manque
//!   **1 cycle** de contribution bus **pour les chargements Thumb à `S = 1`
//!   uniquement**. C'est une divergence structurelle mGBA/matériel, à
//!   corriger par la règle GBATEK, pas par un calage.
//!
//! Les contrats ont été écrits `#[ignore = "WIP"]` sur `main` (PR #99, révision
//! #100) : RED prouvé avant l'implémentation, puis `#[ignore]` retirés par la
//! PR d'implémentation de la vague W2. Aucune assertion n'a été modifiée.

use gba_core::Bus;
use gba_mem::MemoryMap;

const WAITCNT: u32 = 0x0400_0204;

/// Exécution séquentielle en ROM, en mode Thumb (condition du prefetch GBATEK).
const PC_ROM_THUMB: u32 = 0x0800_1000;
/// Même adresse en mode ARM (contrat de non-régression ARM).
const PC_ROM_ARM: u32 = 0x0800_1000;
/// Exécution hors cartouche : le prefetch GBATEK ne s'applique pas.
const PC_IWRAM_THUMB: u32 = 0x0300_0100;
/// `ldrh r2, [sp]` : la pile est en IWRAM, lecture 16 bits (`timing.c:205`).
const PILE_IWRAM: u32 = 0x0300_0080;

/// Colonnes oracle (`timing.c`) et base mGBA (ADR-004 §3).
const LDRH_THUMB_4010: u64 = 3; // timing.c:208, 6e valeur Thumb
const LDRH_THUMB_4014: u64 = 3; // timing.c:208, 8e valeur Thumb
const CALIBRATION_4010: u64 = 0; // timing.c:190, 6e valeur Thumb
const CALIBRATION_4014: u64 = 0; // timing.c:190, 8e valeur Thumb
const LDRH_THUMB_4000: u64 = 3; // timing.c:208, 2e valeur Thumb
const CALIBRATION_4000: u64 = 1; // timing.c:190, 2e valeur Thumb
const BASE_MGBA_LDRH: u64 = 2; // 1 (fetch) + 1 (corps de charge)

/// `timing.c:283-287` — `{ "strh r3, [sp]", testStrh, … }`, 6ᵉ colonne
/// Thumb : `thumb_text_4010` vaut **2** (écriture 16 bits, `S = 1`).
const STRH_THUMB_4010: u64 = 2; // timing.c:286, 6e valeur Thumb
/// `timing.c:190` — même colonne de la ligne « Calibration » : **0**.
const CALIBRATION_STRH_4010: u64 = 0; // timing.c:190, 6e valeur Thumb
/// Base mGBA d'une écriture 16 bits : `1` (fetch) + `1` (corps de `strh`).
const BASE_MGBA_STRH: u64 = 2;

/// Contribution bus d'une **écriture** Thumb à `S = 1` : table − calibration
/// − base mGBA, soit `2 − 0 − 2 = 0` (`timing.c:283-287`, `timing.c:190`).
/// `timing.c:286` (6ᵉ/8ᵉ colonnes Thumb) montre que `strh`/`str` ne gagnent
/// aucun cycle : le correctif S2-15b ne s'applique qu'aux chargements.
const CONTRIBUTION_ECRITURE_S1: u64 = STRH_THUMB_4010 - CALIBRATION_STRH_4010 - BASE_MGBA_STRH; // 0

/// Contribution bus attendue : table − calibration − base mGBA.
const CONTRIBUTION_S1: u64 = LDRH_THUMB_4010 - CALIBRATION_4010 - BASE_MGBA_LDRH; // 1
const CONTRIBUTION_S2: u64 = LDRH_THUMB_4000 - CALIBRATION_4000 - BASE_MGBA_LDRH; // 0

/// `timing.c:205-209` — colonnes ARM de `ldrh r2, [sp]` : 6ᵉ (`4010`) et
/// 8ᵉ (`4014`) valeurs, toutes deux égales à **4**.
const LDRH_ARM_4010: u64 = 4; // timing.c:206, 6e valeur ARM
const LDRH_ARM_4014: u64 = 4; // timing.c:206, 8e valeur ARM
/// `timing.c:187-191` — calibration ARM, 6ᵉ/8ᵉ colonnes : **2**.
const CALIBRATION_ARM_4010: u64 = 2; // timing.c:188, 6e valeur ARM
const CALIBRATION_ARM_4014: u64 = 2; // timing.c:188, 8e valeur ARM
/// Base mGBA ARM d'une charge 16 bits : `1` (fetch) + `1` (corps de charge).
const BASE_MGBA_ARM_LDRH: u64 = 2;

/// Contribution bus ARM à `S = 1` : `4 − 2 − 2 = 0`. La dérivation exacte
/// de la base ARM est ambiguë dans mGBA ; on s'appuie sur la décomposition
/// GBATEK/mGBA (`S32 = 2·S16 + 1`, deux demi-mots par mot) : `N32 − S32 =
/// N16 − S16`, donc le remplissage du buffer compense déjà la pénalité —
/// aucune règle « ARM +1 » ne doit être ajoutée.
const CONTRIBUTION_ARM_S1: u64 = LDRH_ARM_4010 - CALIBRATION_ARM_4010 - BASE_MGBA_ARM_LDRH; // 0
const CONTRIBUTION_ARM_S1_N3: u64 = LDRH_ARM_4014 - CALIBRATION_ARM_4014 - BASE_MGBA_ARM_LDRH; // 0

/// `4010` : prefetch + `S = 1` ; `4014` : idem avec `N = 3` ; `4000`/`4004` :
/// prefetch + `S = 2` (non visés par le correctif).
const PREFETCH_S1: u16 = 0x4010;
const PREFETCH_S1_N3: u16 = 0x4014;
const PREFETCH_S2: u16 = 0x4000;
const PREFETCH_S2_N3: u16 = 0x4004;

/// Contribution d'une instruction : `prefetch_stall` + pénalité `N − S`,
/// telle que le CPU la consomme via `Bus::take_access_cycles` (S2-15).
fn contribution(waitcnt: u16, pc: u32, thumb: bool, acces: impl FnOnce(&mut MemoryMap)) -> u64 {
    let mut carte = MemoryMap::new();
    carte.write16(WAITCNT, waitcnt);
    carte.set_exec_context(pc, thumb);
    carte.reset_access_cycles();
    acces(&mut carte);
    carte.take_access_cycles()
}

/// Le cycle manquant est une propriété de la table matérielle, pas une
/// valeur recopiée d'un rapport de verdict.
fn lecture_pile(carte: &mut MemoryMap) {
    carte.read16(PILE_IWRAM);
}

fn lecture_ewram_32(carte: &mut MemoryMap) {
    carte.read32(0x0200_0000);
}

fn ecriture_pile(carte: &mut MemoryMap) {
    carte.write16(PILE_IWRAM, 0);
}

/// Extrait le corps d'une méthode (accolades équilibrées) pour l'audit
/// anti-empirisme ; chaîne vide si la méthode est absente.
fn corps_methode<'a>(source: &'a str, signature: &str) -> &'a str {
    let debut = match source.find(signature) {
        Some(position) => position,
        None => return "",
    };
    let ouverture = match source[debut..].find('{') {
        Some(position) => debut + position,
        None => return "",
    };
    let mut profondeur = 0_i32;
    for (decalage, caractere) in source[ouverture..].char_indices() {
        match caractere {
            '{' => profondeur += 1,
            '}' => {
                profondeur -= 1;
                if profondeur == 0 {
                    return &source[ouverture..=ouverture + decalage];
                }
            }
            _ => {}
        }
    }
    &source[ouverture..]
}

/// C1 — dérivation matérielle depuis `timing.c`.
///
/// `ldrh r2,[sp]` en Thumb, `4010` : la table donne 3 (`timing.c:208`) et la
/// calibration 0 (`timing.c:190`) ; avec la base mGBA de 2 cycles
/// (ADR-004 §3), la contribution bus doit valoir `3 − 0 − 2 = 1`. Le modèle
/// actuel donne 0 : `GBAMemoryStall(2) = −3` et `POST_BODY = 3` s'annulent.
#[test]
fn derivation_materielle_s1_depuis_la_table_timing() {
    assert_eq!(CONTRIBUTION_S1, 1, "écart d'un cycle issu de timing.c");
    let obtenu = contribution(PREFETCH_S1, PC_ROM_THUMB, true, lecture_pile);
    assert_eq!(
        obtenu, CONTRIBUTION_S1,
        "4010 : contribution issue de timing.c:208/190 (3 − 0 − 2)"
    );
}

/// C2 — pénalité `S = 1` : le cycle de la table est conservé pour les deux
/// variantes `4010` (`N = 4`) et `4014` (`N = 3`).
#[test]
fn penalite_s1_conserve_le_cycle_attendu_pour_4010_et_4014() {
    for (waitcnt, table, calibration) in [
        (PREFETCH_S1, LDRH_THUMB_4010, CALIBRATION_4010),
        (PREFETCH_S1_N3, LDRH_THUMB_4014, CALIBRATION_4014),
    ] {
        let attendu = table - calibration - BASE_MGBA_LDRH;
        let obtenu = contribution(waitcnt, PC_ROM_THUMB, true, lecture_pile);
        assert_eq!(
            obtenu, attendu,
            "WAITCNT {waitcnt:#06x} : un cycle de plus que le modèle mGBA"
        );
    }
}

/// C3 — non-régression : `S > 1` (`4000`/`4004`), lecture de données ROM
/// (condition mGBA `addr < ROM0` non remplie) et exécution hors cartouche
/// gardent leur coût. Le différentiel `S = 1 − S = 2` doit rester exactement
/// le cycle matériel, sans déplacer les autres colonnes.
#[test]
fn non_regression_s_superieur_a_1_et_des_acces_hors_rom() {
    for waitcnt in [PREFETCH_S2, PREFETCH_S2_N3] {
        let obtenu = contribution(waitcnt, PC_ROM_THUMB, true, lecture_pile);
        assert_eq!(
            obtenu, CONTRIBUTION_S2,
            "WAITCNT {waitcnt:#06x} : S = 2 inchangé"
        );
    }
    let lecture_rom = contribution(PREFETCH_S1, PC_ROM_THUMB, true, |carte| {
        carte.read16(0x0800_0000);
    });
    assert_eq!(lecture_rom, 9, "données ROM : N16 + 2 + pénalité 3");

    let hors_rom = contribution(PREFETCH_S1, PC_IWRAM_THUMB, true, lecture_pile);
    assert_eq!(hors_rom, 2, "exécution IWRAM : prefetch inactif");

    let s1 = contribution(PREFETCH_S1, PC_ROM_THUMB, true, lecture_pile);
    let s2 = contribution(PREFETCH_S2, PC_ROM_THUMB, true, lecture_pile);
    assert_eq!(s1 - s2, 1, "écart matériel S = 1 / S = 2");
}

/// C5 — non-régression ARM : en exécution ARM depuis la ROM, `4010`/`4014`
/// conservent une contribution bus nulle. La décomposition GBATEK/mGBA
/// (`S32 = 2·S16 + 1`, deux demi-mots par mot) rend `N32 − S32 = N16 − S16` :
/// le remplissage du buffer compense déjà la pénalité, sans règle dédiée.
#[test]
fn non_regression_arm_sans_cycle_supplementaire() {
    for (waitcnt, table, calibration) in [
        (PREFETCH_S1, LDRH_ARM_4010, CALIBRATION_ARM_4010),
        (PREFETCH_S1_N3, LDRH_ARM_4014, CALIBRATION_ARM_4014),
    ] {
        let attendu = table - calibration - BASE_MGBA_ARM_LDRH;
        let obtenu = contribution(waitcnt, PC_ROM_ARM, false, lecture_pile);
        assert_eq!(
            obtenu, attendu,
            "ARM WAITCNT {waitcnt:#06x} : la compensation GBATEK/mGBA suffit"
        );
    }
    assert_eq!(CONTRIBUTION_ARM_S1, 0, "4010 ARM : contribution bus nulle");
    assert_eq!(
        CONTRIBUTION_ARM_S1_N3, 0,
        "4014 ARM : contribution bus nulle"
    );
}

/// C4 — garde anti-empirisme : le correctif doit être une règle générale
/// (tout accès de données interne éligible au remplissage du buffer), pas un
/// special-casing de `ldrh r2,[sp]`, du PC final, de `KEY_A`, du DMA ou du
/// chemin SWI. Les deux méthodes du modèle ne doivent contenir aucune ancre
/// de suite, aucun accès à l'horloge système et aucune génération aléatoire.
#[test]
fn correctif_general_sans_special_casing_ni_ancre_de_score() {
    assert_eq!(
        contribution(PREFETCH_S1, PC_ROM_THUMB, true, lecture_pile),
        CONTRIBUTION_S1,
        "lecture 16 bits IWRAM"
    );
    assert_eq!(
        contribution(PREFETCH_S1, PC_ROM_THUMB, true, lecture_ewram_32),
        CONTRIBUTION_S1,
        "lecture 32 bits EWRAM"
    );
    assert_eq!(
        contribution(PREFETCH_S1, PC_ROM_THUMB, true, ecriture_pile),
        CONTRIBUTION_ECRITURE_S1,
        "écriture 16 bits IWRAM"
    );

    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/gba-mem/src/map.rs"),
    )
    .unwrap_or_default();
    for signature in ["fn prefetch_stall", "fn take_access_cycles"] {
        let corps = corps_methode(&source, signature);
        assert_eq!(
            u8::from(corps.is_empty()),
            0,
            "méthode {signature} introuvable dans le modèle"
        );
        for interdit in [
            "suite.gba",
            "KEY_A",
            "dma_cout_mot",
            "BASE_HLE_SWI",
            "Instant",
            "SystemTime",
            "rand::",
        ] {
            assert_eq!(
                u8::from(corps.contains(interdit)),
                0,
                "{signature} ne doit pas dépendre de {interdit}"
            );
        }
    }
}
