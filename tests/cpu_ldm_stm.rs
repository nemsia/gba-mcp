//! Contrats de **chronométrage LDM/STM ARM** (ticket S2-17, lot 1).
//!
//! Périmètre `@qa-reviewer` — spec exécutable rédigée **avant** toute
//! implémentation (étape 2 du pipeline, branche `test/cpu-ldm-stm`). Fichier
//! **nouveau** : `cpu_exec_arm.rs` verrouille la sémantique *valeurs* en 33
//! tests verts, aucun n'est touché ici (règle 3 de `tests/README.md`).
//!
//! # Cadrage matériel (sources autorisées)
//!
//! - **GBATEK** (source de vérité, § ARM7TDMI « LDM/STM ») :
//!   `1S + nI + 1I` (n = registres transférés), **+ refill** si PC dans la
//!   liste (LDM). La variante « masque vide » compte **16 registres**.
//! - **Oracle mGBA** :
//!   - `src/gba/memory.c` `LDM_LOOP` (L1450) / `STM_LOOP` (L1568) :
//!     `wait = S32−N32 (région données) + n + 1`, puis `++wait` et
//!     `GBAMemoryStall` si données < `GBA_BASE_ROM0` (compensation du
//!     buffer de prefetch) ; masque vide = 16 registres + 16 cycles ;
//!   - `src/arm/isa-arm.c` L597-613 : LDM ajoute `N32−S32` (pénalité
//!     *post-body* de la région **d'exécution**) et appelle `ARMWritePC`
//!     si bit 15 ; STM ajoute `ARM_STORE_POST_BODY` (= `N−S`) ;
//!   - `ARMWritePC` (`include/mgba/internal/arm/isa-inlines.h` L73-81) :
//!     `2 + N32 + S32` de la **cible**, soit `0/0` en BIOS/IWRAM → **2**.
//!
//! # Ancres de la suite `roms/mgba-suite/src/timing.c` (L349-396)
//!
//! Colonnes : `0000 / 4000 / 0004 / 4004 / 0010 / 4010 / 0014 / 4014 /
//! EWRAM / IWRAM`. Le code est en ROM (`text`) sauf deux colonnes, les
//! données pointent sur la pile IWRAM. Le harnais `TEST_ARM` retranche
//! l'étalonnage `START`/`END` (`include/macros.s` L187-198) : les valeurs
//! sont le **coût net des seules instructions mesurées**.
//!
//! | Instruction        | 0000 | 4000 | 0004 | 4004 | 0010 | 4010 | 0014 | 4014 | EWRAM | IWRAM |
//! | :----------------- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ----: | ----: |
//! | `ldmia sp,{r2}`    |   10 |    6 |    9 |    6 |    9 |    4 |    8 |    4 |     8 |     3 |
//! | `ldmia sp,{r2,r3}` |   11 |    6 |   10 |    6 |   10 |    4 |    9 |    4 |     9 |     4 |
//! | `ldmia sp,{r2-r7}` |   15 |    8 |   14 |    8 |   14 |    8 |   13 |    8 |    13 |     8 |
//! | `ldmia … x2`       |   20 |   12 |   18 |   12 |   18 |    8 |   16 |    8 |    16 |     6 |
//! | `stmia sp,{r2}`    |    9 |    6 |    8 |    6 |    8 |    4 |    7 |    4 |     7 |     2 |
//! | `stmia sp,{r2,r3}` |   10 |    6 |    9 |    6 |    9 |    4 |    8 |    4 |     8 |     3 |
//! | `stmia sp,{r2-r7}` |   14 |    7 |   13 |    7 |   13 |    7 |   12 |    7 |    12 |     7 |
//! | `stmia … x2`       |   18 |   12 |   16 |   12 |   16 |    8 |   14 |    8 |    14 |     4 |
//!
//! **Rectification d'ancre** : le cadrage annonçait « 16 en x2 préfetch
//! `4000` ». La source autorisée (`timing.c` L361) donne **12** pour
//! `4000` ; **16** est la colonne `0014`. Les contrats ci-dessous suivent
//! la table (12), seule valeur reproductible par le harnais.
//!
//! **Origine des 138 colonnes rouges** relevées sur le thème S2-17 :
//! familles linéaires et `x2` (12 lignes × 10 colonnes) + variantes de
//! débordement OAM→ROM (`timing.c` L397-420, 5 lignes × 20 colonnes). Le
//! montage OAM→ROM est **écarté** ici : son oracle dépend du contenu
//! cartouche lu au-delà de `0x08000000` (`oob_rom_byte`) et d'un
//! chevauchement de régions dont le prix exact n'est pas fourni par la
//! table ci-dessus — un tel contrat serait rouge pour une raison de
//! montage, pas pour le coût LDM/STM.
//!
//! # Modèle de coût attendu (dérivation)
//!
//! `coût = 1 (corps) + S32 (fetch) + [n+1 (LDM) | n (STM)] + (N−S)
//! (post-body exécution) + [2 + N32 + S32 (cible) si PC écrit]`.
//!
//! En IWRAM tout vaut 0 : `LDM = n+2` (3/4/8), `STM = n+1` (2/3/7). En
//! ROM `0000` : `S32=5`, `N32−S32=2` → `LDM = n+9`, `STM = n+8`. Le bit 14
//! de WAITCNT (prefetch) absorbe les accès de données **et** la pénalité
//! `N−S` : `LDM/STM 1 reg` tombent à 6 en ROM `4000`.
//!
//! # Masque vide (A6) — dérivation du coût
//!
//! Une liste vide (`list = 0`) compte **16 registres** pour GBATEK ; mGBA
//! `LDM_LOOP`/`STM_LOOP` (`src/gba/memory.c` L1450/L1568) exécute **16 accès**
//! et ajoute le `+1` final de boucle. En IWRAM (`S32 = N32 = 0`, prefetch
//! inactif) :
//!
//! - `LDM = 1 (corps) + 16 (accès) + 1 (fin de boucle) + 2 (ARMWritePC) = 20` ;
//! - `STM = 1 + 16 + 1 = 18` (le `+1` final reste dû même sans PC écrit).
//!
//! `exec_block_transfer` transmet aujourd'hui `count = list.count_ones() = 0`
//! à `block_transfer_cycles`, alors que le helper
//! `block_loop_wait(true, true, 16, …)` exige bien 16 mots : **RED mesuré sur
//! `e482f28` : `left: [3, 1, 1]`, `right: [20, 18, 18]`** (les 2 cycles de
//! refill du PC sont déjà inclus dans le `3` du LDM). Les valeurs, elles, sont
//! correctes en RED : PC ← `[sp]`, `[base] = fetch + 12`, write-back `0x40`.
//!
//! # Contrats (6 tests RED + 1 garde verte, tous nouveaux)
//!
//! | Test | Ancre | Ce que ça tue |
//! | :--- | :--- | :--- |
//! | **A1** `ldm_iwram_est_lineaire_en_n` | 3/4/8 | constante plate ; `2n+1` au lieu de `n+2` |
//! | **A2** `stm_iwram_est_lineaire_en_n_et_le_prefetch_rom_absorbe_le_bloc` | 2/3/7 puis 6/6/7 | confusion LDM/STM + prefetch non compensé |
//! | **A3** `ldm_en_rom_paye_n_moins_s_et_le_prefetch_la_compense` | 10/9/9/6 + 11/10/10 | largeur 2 : `n+1` non respecté en ROM |
//! | **A4** `deux_ldm_consecutifs_en_rom_accumulent_sans_perte_ni_double` | 20/12 + 22/16 | pénalité perdue/dupliquée entre deux pas |
//! | **A5** `ldm_avec_pc_dans_la_liste_ajoute_arm_write_pc` | 6 | refill de PC absent ou facturé deux fois |
//! | **A6** `masque_vide_facture_seize_acces_et_le_writeback` | 20/18/18 | masque vide facturé `count = 0` au lieu de 16 accès |
//!
//! Exécution : `cargo test --test cpu_ldm_stm -- --nocapture` (aucun
//! `#[ignore]` sur `feat/cpu-ldm-stm`, le contrat doit être dans la même PR).
//! Statut à la rédaction : **RED 5/5** sur `efe3642` (valeurs `left`/`right`
//! ci-dessous dans chaque contrat et dans le compte rendu d'étape 2) ; après
//! le correctif S2-17 ces cinq contrats sont **verts** sur `e482f28`, et
//! **A6 ajouté à l'audit est RED 1/1** (`[3, 1, 1]` au lieu de `[20, 18, 18]`).

mod common;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::Cpu;

/// `WAITCNT` (GBATEK `04000204h`). Bits 0-1 SRAM, 2-3/5-6/8-9 fenêtres
/// ROM, bits 4/7/10 leur S court, bit 14 = buffer de prefetch Game Pak.
const WAITCNT: u32 = 0x0400_0204;

/// Code ARM placé directement en IWRAM (aucun fetch Game Pak).
const CODE_IWRAM: u32 = 0x0300_0000;
/// Bloc de données (hors code, hors piles du BIOS à `03007F00h`).
const DONNEES: u32 = 0x0300_5000;

/// `LDMIA sp, {list}` — `P=0 U=1 S=0 W=0 L=1`, Rn = 13 (pas de `!`,
/// exactement comme `ldmia sp, {...}` dans `tests/ldmia.s`).
fn ldmia(list: u16) -> u32 {
    0xE89D_0000 | u32::from(list)
}

/// `STMIA sp, {list}` — même encodage avec `L=0` (`tests/stmia.s`).
fn stmia(list: u16) -> u32 {
    0xE88D_0000 | u32::from(list)
}

/// Masques `r2`, `r2,r3`, `r2-r7` de la suite Timing.
const LISTE_1: u16 = 0x0004;
const LISTE_2: u16 = 0x000C;
const LISTE_6: u16 = 0x00FC;

/// Valeurs de sonde écrites en `DONNEES` avant un LDM (ou attendues après
/// un STM). Leur différence prouve que seul le **chronométrage** est en
/// cause : les registres/mémoire sont déjà corrects.
fn valeur(index: usize) -> u32 {
    0x1100_0000_u32.wrapping_add(u32::try_from(index).unwrap_or(0))
}

/// Machine exécutant `code` depuis l'IWRAM, données et `WAITCNT` posés.
fn machine_iwram(code: &[u32], waitcnt: u16) -> Cpu<FlatBus> {
    let mut cpu = Cpu::new(FlatBus::new());
    for (index, word) in code.iter().enumerate() {
        let offset = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
        cpu.bus_mut()
            .write32(CODE_IWRAM.wrapping_add(offset), *word);
    }
    cpu.registers_mut().set(15, CODE_IWRAM);
    cpu.registers_mut().set(13, DONNEES);
    cpu.bus_mut().write16(WAITCNT, waitcnt);
    cpu
}

/// Machine exécutant `code` depuis la ROM (image GBATEK valide), données
/// en IWRAM et `WAITCNT` posé.
fn machine_rom(code: &[u32], waitcnt: u16) -> Cpu<FlatBus> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + code.len() * 4];
    for (index, word) in code.iter().enumerate() {
        let octets = word.to_le_bytes();
        let debut = index * 4;
        rom[debut..debut + 4].copy_from_slice(&octets);
    }
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.registers_mut().set(13, DONNEES);
    cpu.bus_mut().write16(WAITCNT, waitcnt);
    cpu
}

/// Prépare `n` mots de sonde en `DONNEES` pour un LDM.
fn prepare_donnees(cpu: &mut Cpu<FlatBus>, n: usize) {
    for index in 0..n {
        let offset = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
        cpu.bus_mut()
            .write32(DONNEES.wrapping_add(offset), valeur(index));
    }
}

/// Coût cumulé de `pas` instructions consécutives (`step_instruction`).
fn cout_sur(cpu: &mut Cpu<FlatBus>, pas: usize) -> u64 {
    (0..pas).fold(0_u64, |total, _| {
        total.saturating_add(cpu.step_instruction())
    })
}

// ============================================================================
// A1 — LDM en IWRAM : pente n+2
// ============================================================================

/// **A1** : en IWRAM, `fetch = 0`, `N−S = 0`, chaque chargement coûte
/// `n+1` → `1 + (n+1) = n+2`. Les trois largeurs ensemble tuent une
/// constante (3 partout) **et** un modèle `2n+1` (3/5/13 au lieu de
/// 3/4/8 — c'est exactement le comptage actuel : chaque `read32` est
/// facturé `N32+2`, soit 2 cycles, au lieu des `n+1` de `LDM_LOOP`).
///
/// Contrôle de valeurs : après le LDM 6 registres, `r2..r7` contiennent
/// les six mots de sonde — la divergence est bien uniquement temporelle.
///
/// **RED mesuré sur `efe3642`** : `left: [3, 5, 13]`, `right: [3, 4, 8]`.
#[test]
fn ldm_iwram_est_lineaire_en_n() {
    let largeurs: [(u16, usize); 3] = [(LISTE_1, 1), (LISTE_2, 2), (LISTE_6, 6)];
    let mut mesures = Vec::new();

    for (liste, n) in largeurs {
        let mut cpu = machine_iwram(&[ldmia(liste)], 0x0000);
        prepare_donnees(&mut cpu, n);
        mesures.push(cpu.step_instruction());

        if n == 6 {
            for registre in 2..8_usize {
                assert_eq!(
                    cpu.registers().get(registre),
                    Some(valeur(registre - 2)),
                    "LDM 6 registres : le transfert doit être correct — \
                     seul le coût est en cause"
                );
            }
        }
    }

    assert_eq!(
        mesures,
        vec![3_u64, 4, 8],
        "GBATEK/mGBA : LDMIA en IWRAM = n+2 (1 + données n+1) — \
         {mesures:?} mesurés"
    );
}

// ============================================================================
// A2 — STM : pente n+1, puis compensation prefetch en ROM
// ============================================================================

/// **A2** : deux volets complémentaires.
///
/// 1. **Contrôle IWRAM** : `STM = n+1` (2/3/7). Un STM facturé comme un
///    LDM (`n+2`) casserait cette garde ; elle est **déjà verte** sur la
///    base et sert de témoin (la divergence attendue est ailleurs).
/// 2. **ROM `4000`** : le buffer de prefetch doit absorber les `n`
///    écritures **et** la pénalité `N−S=2` → coût plancher `1+5=6` pour 1
///    et 2 registres, `7` pour 6 (la table `timing.c` L385/L389 montre
///    exactement ce palier). Le modèle actuel laisse la pénalité (+2) :
///    **8/8/8** au lieu de **6/6/7**.
///
/// Contrôle de valeurs : les mots écrits par le `STMIA` 6 registres
/// IWRAM sont relus et comparés — encore une preuve que les données sont
/// bonnes.
///
/// **RED mesuré sur `efe3642`** : `left: [6, 6, 6]`, `right: [6, 6, 7]` —
/// le buffer absorbe trop (6 au lieu de 7 à 6 registres) : la pénalité
/// `N−S` est annulée même quand le buffer sature.
#[test]
fn stm_iwram_est_lineaire_en_n_et_le_prefetch_rom_absorbe_le_bloc() {
    let largeurs: [(u16, usize); 3] = [(LISTE_1, 1), (LISTE_2, 2), (LISTE_6, 6)];

    // Volet 1 : IWRAM — témoin vert (`n+1`).
    for (liste, n) in largeurs {
        let mut cpu = machine_iwram(&[stmia(liste)], 0x0000);
        for registre in 2..(2 + n) {
            cpu.registers_mut().set(registre, valeur(registre - 2));
        }
        assert_eq!(
            cpu.step_instruction(),
            n as u64 + 1,
            "STMIA en IWRAM = n+1 (1 + écritures n)"
        );
        for index in 0..n {
            let offset = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
            assert_eq!(
                cpu.bus_mut().read32(DONNEES.wrapping_add(offset)),
                valeur(index),
                "STM : la valeur stockée doit être exacte"
            );
        }
    }

    // Volet 2 : ROM avec prefetch (bit 14) — ancre `timing.c` L385/L389.
    let mut mesures = Vec::new();
    for (liste, n) in largeurs {
        let mut cpu = machine_rom(&[stmia(liste)], 0x4000);
        for registre in 2..(2 + n) {
            cpu.registers_mut().set(registre, valeur(registre - 2));
        }
        mesures.push(cpu.step_instruction());
    }
    assert_eq!(
        mesures,
        vec![6_u64, 6, 7],
        "ROM 4000 : prefetch + STM = 6/6/7 (1 + S32 5 + 0/0/1 données)"
    );
}

// ============================================================================
// A3 — LDM depuis la ROM : matrice WAITCNT (N−S et prefetch)
// ============================================================================

/// **A3** : un seul `ldmia sp,{r2}` en ROM, données IWRAM, quatre
/// réglages de `WAITCNT` :
///
/// - `0000` (N=4, S=2) → `1 + S32 5 + données 2 + (N32−S32) 2 = 10` ;
/// - `0004` (N=3) → `1 + 5 + 2 + 1 = 9` (la pente N est bien d'1) ;
/// - `0010` (S=1) → `1 + 3 + 2 + 3 = 9` : la pénalité post-body vaut
///   **3**, pas `N32−S32 = 4` tel que calculé aujourd'hui — c'est la
///   colonne qui isole la convention de table mGBA ;
/// - `4000` → le prefetch absorbe tout → `1 + 5 = 6`.
///
/// Un **second** passage avec `{r2,r3}` isole la largeur : en ROM `0000`,
/// `0004`, `0010`, l'oracle donne `11/10/10` (`n+9`, `n+8`, `n+7`) là où
/// le modèle facture deux accès de 2 cycles au lieu de `n+1` → `12/11/11`.
/// C'est ce passage qui rend le contrat rouge : le premier (1 registre)
/// sert de **témoin vert**, preuve que le montage ROM/WAITCNT est sain.
///
/// **RED mesuré sur `efe3642`** : témoin `left: [10, 9, 9, 6]` =
/// `right` ; largeur 2 `left: [12, 11, 11]`, `right: [11, 10, 10]`.
#[test]
fn ldm_en_rom_paye_n_moins_s_et_le_prefetch_la_compense() {
    let configurations: [u16; 4] = [0x0000, 0x0004, 0x0010, 0x4000];
    let mut mesures = Vec::new();

    for waitcnt in configurations {
        let mut cpu = machine_rom(&[ldmia(LISTE_1)], waitcnt);
        prepare_donnees(&mut cpu, 1);
        mesures.push(cpu.step_instruction());
        assert_eq!(
            cpu.registers().get(2),
            Some(valeur(0)),
            "la valeur chargée doit rester correcte quel que soit WAITCNT"
        );
    }

    // Témoin vert : la matrice 1 registre est déjà exacte sur la base.
    assert_eq!(
        mesures,
        vec![10_u64, 9, 9, 6],
        "LDM 1 reg en ROM (timing.c L349) : 0000/0004/0010/4000 = 10/9/9/6"
    );

    // Largeur 2 (timing.c L353) : la pente en n doit être d'1, pas de 2.
    let mut mesures_deux = Vec::new();
    for waitcnt in [0x0000_u16, 0x0004, 0x0010] {
        let mut cpu = machine_rom(&[ldmia(LISTE_2)], waitcnt);
        prepare_donnees(&mut cpu, 2);
        mesures_deux.push(cpu.step_instruction());
        assert_eq!(cpu.registers().get(3), Some(valeur(1)), "r3 chargé");
    }
    assert_eq!(
        mesures_deux,
        vec![11_u64, 10, 10],
        "LDM 2 registres en ROM (timing.c L353) : 0000/0004/0010 = 11/10/10"
    );
}

// ============================================================================
// A4 — Deux LDM consécutifs (variante `x2` de la suite)
// ============================================================================

/// **A4** : `tests/ldmia.s` L7 enchaîne deux `ldmia sp,{r2}` et la suite
/// additionne leurs coûts dans le même chunk (`timing.c` L361). Aucune
/// pénalité ne doit être perdue à la frontière (pas de refill entre deux
/// PC séquentiels) ni dupliquée (pas de double `N−S`).
///
/// - `{r2}` en ROM `0000`/`4000` : `20`/`12` — **témoins verts** sur la
///   base (et `12`, non 16, pour `4000` : voir rectification d'ancre) ;
/// - `{r2,r3}` en ROM `0000` : `2 × 11 = 22` — le modèle facture
///   `2 × 12 = 24` (un cycle de trop par instruction, donc bien une
///   pénalité dupliquée à l'intérieur du corps) ;
/// - `{r2-r7}` en ROM `4000` : `2 × 8 = 16` — le modèle absorbe le bloc
///   entier et ne rend que `13` sur les deux pas (pénalité perdue quand le
///   buffer sature).
///
/// **RED mesuré sur `efe3642`** : témoins `left: [20, 12]` = `right` ;
/// largeurs 2/6 `left: [24, 13]`, `right: [22, 16]`.
#[test]
fn deux_ldm_consecutifs_en_rom_accumulent_sans_perte_ni_double() {
    let configurations: [u16; 2] = [0x0000, 0x4000];
    let mut mesures = Vec::new();

    for waitcnt in configurations {
        let mut cpu = machine_rom(&[ldmia(LISTE_1), ldmia(LISTE_1)], waitcnt);
        prepare_donnees(&mut cpu, 1);
        mesures.push(cout_sur(&mut cpu, 2));
        assert_eq!(
            cpu.registers().get(2),
            Some(valeur(0)),
            "les deux LDM chargent la même sonde"
        );
    }

    // Largeur 2 / ROM 0000 (timing.c L365) : 22, pas 24.
    let mut cpu_deux = machine_rom(&[ldmia(LISTE_2), ldmia(LISTE_2)], 0x0000);
    prepare_donnees(&mut cpu_deux, 2);
    let cout_deux = cout_sur(&mut cpu_deux, 2);
    assert_eq!(cpu_deux.registers().get(3), Some(valeur(1)), "r3 chargé");

    // Largeur 6 / ROM 4000 (timing.c L369) : 16, pas 12.
    let mut cpu_six = machine_rom(&[ldmia(LISTE_6), ldmia(LISTE_6)], 0x4000);
    prepare_donnees(&mut cpu_six, 6);
    let cout_six = cout_sur(&mut cpu_six, 2);
    assert_eq!(
        cpu_six.registers().get(7),
        Some(valeur(5)),
        "r7 chargé par le second LDM"
    );

    // Témoins verts : le comptage entre deux pas séquentiels est sain.
    assert_eq!(
        mesures,
        vec![20_u64, 12],
        "x2 1 reg (timing.c L361) : 20 en ROM 0000, 12 en ROM 4000"
    );
    assert_eq!(
        vec![cout_deux, cout_six],
        vec![22_u64, 16],
        "x2 (timing.c L365/L369) : 2 reg ROM 0000 = 22, 6 reg ROM 4000 = 16"
    );
}

// ============================================================================
// A5 — Réveil PC (LDM avec bit 15)
// ============================================================================

/// **A5** : `ldmia sp,{r2,r15}` en IWRAM, cible PC en IWRAM.
///
/// Dérivation nette : LDM 2 registres = `n+2 = 4` (ancre IWRAM `timing.c`
/// L353) + `ARMWritePC` = `2 + N32 + S32` de la cible = `2 + 0 + 0 = 2`
/// (`isa-inlines.h` L73-81, tables BIOS/IWRAM `0/0`) → **6** cycles.
/// Le modèle actuel retombe sur son `2n+1` (`1 + 2×2 données`) et ajoute
/// le refill : **7** cycles — la valeur chargée et le PC sont, eux,
/// exacts.
///
/// **RED mesuré sur `efe3642`** : `left: 7`, `right: 6`.
#[test]
fn ldm_avec_pc_dans_la_liste_ajoute_arm_write_pc() {
    const CIBLE_PC: u32 = 0x0300_0200;
    let mut cpu = machine_iwram(&[ldmia(0x8004)], 0x0000); // {r2, r15}
    prepare_donnees(&mut cpu, 2);
    cpu.bus_mut().write32(DONNEES.wrapping_add(4), CIBLE_PC); // écrase la sonde r15

    let cycles = cpu.step_instruction();

    assert_eq!(cpu.registers().get(2), Some(valeur(0)), "r2 chargé");
    assert_eq!(cpu.registers().pc(), CIBLE_PC, "PC <- [base+4]");
    assert_eq!(
        cycles, 6,
        "LDM 2 registres IWRAM (4) + ARMWritePC IWRAM (2) = 6 cycles"
    );
}

// ============================================================================
// A6 — Masque vide : 16 accès facturés (GBATEK), pas `count_ones() = 0`
// ============================================================================

/// **A6** : `ldmia sp, {}` / `stmia sp, {}` / `stmia sp!, {}` avec
/// `list = 0`. GBATEK : une liste vide compte 16 registres ; mGBA
/// `LDM_LOOP`/`STM_LOOP` (`src/gba/memory.c` L1450/L1568) effectue 16 accès
/// puis le `+1` final. En IWRAM : `LDM = 1 + 16 + 1 + ARMWritePC 2 = 20`,
/// `STM = 1 + 16 + 1 = 18`. Le défaut mesuré (`e482f28`) vient de
/// `count = list.count_ones() = 0` transmis à `block_transfer_cycles` :
/// **`left: [3, 1, 1]`, `right: [20, 18, 18]`**.
///
/// Toutes les assertions de **valeur** (PC ← `[sp]`, `[base] = fetch + 12`
/// comme dans `cpu_exec_arm.rs`, write-back de `0x40` avec `W=1`) précèdent
/// l'unique assertion de cycles : elles passent en RED, seul le temps diffère.
/// Ici `fetch = CODE_IWRAM`, donc `fetch + 12 = CODE_IWRAM + 12`.
#[test]
fn masque_vide_facture_seize_acces_et_le_writeback() {
    const CIBLE_PC: u32 = 0x0300_0200;

    let mut mesures = Vec::new();

    // LDMIA sp, {} : le quirk ARM7 charge PC depuis la PREMIÈRE adresse du
    // bloc (`first = base`) — cf. `cpu_exec_arm.rs` (refs n°227/229).
    let mut cpu_ldm = machine_iwram(&[ldmia(0)], 0x0000);
    cpu_ldm.bus_mut().write32(DONNEES, CIBLE_PC);
    mesures.push(cpu_ldm.step_instruction());
    assert_eq!(
        cpu_ldm.registers().pc(),
        CIBLE_PC,
        "LDM masque vide : PC <- [sp], la valeur doit rester correcte en RED"
    );

    // STMIA sp, {} : `W = 0`, pas de write-back, mais 16 accès + `+1`.
    let mut cpu_stm = machine_iwram(&[stmia(0)], 0x0000);
    mesures.push(cpu_stm.step_instruction());
    assert_eq!(
        cpu_stm.bus_mut().read32(DONNEES),
        CODE_IWRAM.wrapping_add(12),
        "STM masque vide : [base] = fetch + 12 (comme cpu_exec_arm.rs)"
    );
    assert_eq!(
        cpu_stm.registers().get(13),
        Some(DONNEES),
        "STMIA sans ! : aucun write-back attendu"
    );

    // STMIA sp!, {} : même coût, avec le write-back de 0x40 du quirk ARM7.
    let mut cpu_stm_wb = machine_iwram(&[0xE8AD_0000], 0x0000); // STMIA sp!, {}
    mesures.push(cpu_stm_wb.step_instruction());
    assert_eq!(
        cpu_stm_wb.bus_mut().read32(DONNEES),
        CODE_IWRAM.wrapping_add(12),
        "STMIA sp!, {{}} : [base] = fetch + 12"
    );
    assert_eq!(
        cpu_stm_wb.registers().get(13),
        Some(DONNEES.wrapping_add(0x40)),
        "STMIA sp!, {{}} : write-back de 64 octets"
    );

    assert_eq!(
        mesures,
        vec![20_u64, 18, 18],
        "GBATEK/mGBA : LDM 1+16+1+ARMWritePC 2 = 20, STM 1+16+1 = 18 \
         (mesuré {mesures:?})"
    );
}

/// Garde documentaire : la branche ROM doit rester amorcée à `0x08000000`.
#[test]
fn rom_est_amorcee_a_la_base_gamepak() {
    let cpu = machine_rom(&[ldmia(LISTE_1)], 0x0000);
    assert_eq!(cpu.registers().pc(), gba_cpu::ROM_BASE);
}
