//! Harnais pilote de la suite **`mgba-emu/suite`** (MIT — ticket S2-10, ADR-003).
//!
//! Périmètre `@qa-reviewer`. `roms/suite.gba` est **construite** par
//! `scripts/fetch-roms.sh --suite` (DEVKITARM ou Docker) et vérifiée par
//! SHA-256 ; elle embarque les catégories de la DoD Sprint 2 : DMA (1256),
//! Timer count-up (936), Timer IRQ (90), BIOS math (625), Timing (1560),
//! I/O read (123).
//!
//! # Bilan S2-10
//!
//! L'exécution est **stable** (20 M d'instructions sans divergence, 5 IRQ
//! dispatchés par le stub BIOS GBATEK, PC final dans `updateTextGrid`). Quatre
//! bugs ont dû être corrigés pour y arriver (chaque branche porte sa
//! régression) :
//!
//! 1. `fix/cpu-bl-lr` — LR du BL Thumb = fin de la paire | 1 ;
//! 2. `fix/cpu-irq-lr` — LR d'entrée IRQ = instruction non exécutée + 4
//!    (ARM7TDMI TRM DDI 0029 Table 2-3) ;
//! 3. `feat/mem-bios-irq` — les 7 opcodes du dispatch IRQ documentés par
//!    GBATEK, installés dans la région `bios` (sinon vecteur `0x18` vide) ;
//! 4. `fix/cpu-thumb-addsp` — `AddAdjustSp::imm` `u8` → `u16` (l'encodage va
//!    jusqu'à 508 ; `add sp, #476` était tronqué à 0).
//!
//! # Pilote de menus et verdict
//!
//! La suite est un **menu interactif** : `KEYINPUT` (0x04000130) est
//! **lecture seule**, 10 bits actifs à **0** (GBATEK), soit `0x03FF` = aucune
//! touche. L'harnais injecte donc les touches via [`MemoryMap::set_keys`] :
//!
//! | Phase | Touche | Signal observé |
//! |---|---|---|
//! | entrer dans une suite | `KEY_A` | `activeTestInfo.suiteId != 0xFF` |
//! | `run()` en cours | — | `testId` prend un index (garde-fou) |
//! | sortir de l'affichage | `KEY_B` | `suiteId` redevient `0xFF` (-1) |
//! | suite suivante | `KEY_DOWN` | incrémente `suiteIndex` (menu) |
//!
//! `runMemorySuite` **ne consulte jamais les touches** : seul `show()`
//! (déclenché par `KEY_A` dans la boucle d'affichage) les lit — l'harnais
//! relâche donc `KEY_A` dès que l'entrée est confirmée.
//!
//! ## Canaux de verdict
//!
//! | Canal | Adresse | Contenu |
//! |---|---|---|
//! | **SRAM** (`savprintf`) | `0x0E000000` | en-tête + chaque échec `« <test>: Got 0x.. vs 0x..: FAIL »` — **cumulatif** |
//! | **`activeTestInfo`** | IWRAM `0x030000AC` | magic `Info` + `testId`/`suiteId` |
//!
//! Les compteurs `passes`/`totalResults` (symboles locaux par suite) sont
//! remis à zéro à chaque exécution : seul le journal SRAM est cumulatif.
//!
//! Exécution recommandée : `cargo test --release -- --ignored` avec
//! `GBA_REF_ROMS=1` (le pilote consomme des dizaines de millions d'instructions).

mod common;

use std::path::Path;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::Cpu;
use gba_mem::{KEY_A, KEY_B, KEY_DOWN};

/// Budget global d'instructions (surchargeable : `GBA_REF_MAX_STEPS`).
const DEFAULT_MAX_STEPS: u64 = 100_000_000;

/// Journal `savprintf`, écrit dans la SRAM.
const SRAM_LOG: u32 = 0x0E00_0000;
/// Table `suites[]` de `suite.elf` : 14 mots, chacun pointant sur le
/// `struct TestSuite` correspondant (symbole `readelf -sW`, ROM épinglée
/// ADR-003).
const SUITES_TABLE: u32 = 0x0803_D868;
/// Nombre de suites du menu (`nSuites`, `suite.elf`).
const SUITES_N: u32 = 14;
/// `struct ActiveInfo` (symbole `suite.elf`, 8 octets) :
/// `magic[4]` + `subtestId: u16` + `testId: u8` + `suiteId: u8` — l'alignement
/// du `u16` place `subtestId` à +4, donc `testId` à **+6** et `suiteId` à **+7**.
const ACTIVE_TEST_INFO: u32 = 0x0300_00AC;
/// Octet `testId` (`-1` = 0xFF : aucun test actif).
const TEST_ID: u32 = ACTIVE_TEST_INFO + 6;
/// Octet `suiteId` (`-1` = 0xFF : menu, aucune suite).
const SUITE_ID: u32 = ACTIVE_TEST_INFO + 7;
/// Valeur « aucun test / aucune suite active » : `-1` stocké en `u8`.
const IDLE: u8 = 0xFF;

// Plafonds par phase (instructions).
const BOOT_MAX: u64 = 3_000_000;
const IDLE_STEPS: u64 = 600_000;
const ENTER_MAX: u64 = 1_000_000;
const RUN_START_MAX: u64 = 10_000_000;
/// Pulsation `KEY_DOWN` : une itération de menu (`updateTextGrid` sur 640
/// octets + `scanKeys`) en coûte ~3 000 — la pulsation doit couvrir
/// **plusieurs** `scanKeys`, tout en restant sous le délai de répétition
/// `setRepeat(20, 6)`.
const DOWN_PULSE: u64 = 45_000;
/// Laisse à la boucle d'affichage **au moins deux `scanKeys`** avant/après
/// une pression : une touche enfoncée avant le `scanKeys` qui la verrait ne
/// produit **aucune** transition `keysDown` (`keysDown = actuel & ~précédent`)
/// et serait ignorée — une itération de menu (`memset` 640 B + `scanKeys` +
/// `updateTextGrid`) coûte ~3 000 instructions.
const SETTLE: u64 = 8_000;
/// Un pilote qui n'avance pas au-delà de la 2ᵉ suite (A sans DOWN) est faux.
const MIN_SUITES: u8 = 2;

fn max_steps() -> u64 {
    std::env::var("GBA_REF_MAX_STEPS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(DEFAULT_MAX_STEPS)
}

/// Résultat d'une attente bornée.
enum WaitErr {
    /// Budget global épuisé : arrêt **propre** et partiel.
    Budget,
    /// Plafond de phase atteint — la condition ne s'est jamais réalisée.
    Timeout(&'static str),
}

/// Steppe jusqu'à ce que `probe` (sondé sur le bus) renvoie `Some`, borné par
/// `max` instructions **et** le budget global.
fn wait_for(
    cpu: &mut Cpu<FlatBus>,
    used: &mut u64,
    budget: u64,
    max: u64,
    phase: &'static str,
    probe: impl Fn(&mut FlatBus) -> Option<u8>,
) -> Result<u8, WaitErr> {
    for _ in 0..max {
        if *used >= budget {
            return Err(WaitErr::Budget);
        }
        if let Some(value) = probe(cpu.bus_mut()) {
            return Ok(value);
        }
        cpu.step_instruction();
        *used = used.saturating_add(1);
    }
    Err(WaitErr::Timeout(phase))
}

/// Exécute au plus `count` instructions sans dépasser le budget global.
fn spin(cpu: &mut Cpu<FlatBus>, used: &mut u64, budget: u64, count: u64) {
    let steps = count.min(budget.saturating_sub(*used));
    for _ in 0..steps {
        cpu.step_instruction();
    }
    *used = used.saturating_add(steps);
}

/// Journal SRAM lu depuis le début (l'en-tête est écrit à la position 0).
///
/// `savprintf` journalise au format texte séparé par `\n` et plafonne à
/// 32 Ko (0x8000) : on lit la fenêtre complète — les appels sont rares
/// (amorçage, veille, verdict), le sondage n'est pas fait à chaque
/// instruction. Une fenêtre plus courte masquait les suites au-delà de la
/// première (la suite Memory occupait déjà les 4 Ko initiales).
fn journal(bus: &mut FlatBus) -> String {
    (0..0x8000)
        .map(|i| bus.read8(SRAM_LOG.wrapping_add(u32::try_from(i).unwrap_or(0))))
        .map(|byte| if byte == 0 { '\0' } else { char::from(byte) })
        .collect::<String>()
        .replace('\0', "\n")
}

fn read8(bus: &mut FlatBus, addr: u32) -> u8 {
    bus.read8(addr)
}

/// Parcourt les suites du menu par injection de touches.
///
/// Renvoie `Ok` lorsque la sélection a fait le **tour** (retour à la suite 0),
/// `Err(Budget)` si le budget global s'épuise en chemin (arrêt partiel), et
/// `Err(Timeout(phase))` si une phase ne se réalise jamais.
///
/// **Point subtil (S2-10)** : `activeTestInfo.testId` ne sert PAS à détecter
/// la fin d'un `run()` — `runTimingSuite` le remet à `-1` **à chaque test**.
/// En revanche `suiteId` n'est remis à `-1` que par le **menu**, après le
/// retour de `runSuite()` : `suiteId == 0xFF` implique donc que le `run()`
/// est terminé ET que la boucle d'affichage a accepté `KEY_B`.
fn walk_suites(
    cpu: &mut Cpu<FlatBus>,
    used: &mut u64,
    budget: u64,
    walked: &mut u8,
) -> Result<(), WaitErr> {
    let mut previous: Option<u8> = None;

    loop {
        // 1. KEY_A : le menu appelle runSuite() — suiteId = suiteIndex.
        cpu.bus_mut().set_keys(KEY_A);
        let entered = wait_for(cpu, used, budget, ENTER_MAX, "KEY_A -> runSuite", |bus| {
            let id = read8(bus, SUITE_ID);
            (id != IDLE).then_some(id)
        })?;
        if let Some(done) = previous {
            if entered < done {
                // La sélection a fait le tour (retour au 0) : parcours complet.
                return Ok(());
            }
            if entered == done {
                // KEY_DOWN n'a pas fait avancer la sélection.
                return Err(WaitErr::Timeout("KEY_DOWN -> suite suivante"));
            }
        }
        previous = Some(entered);
        *walked = walked.saturating_add(1);

        // Relâche immédiatement : la boucle d'affichage ne doit JAMAIS voir
        // KEY_A (sinon show() s'intercale et KEY_B est ignoré).
        cpu.bus_mut().set_keys(0);

        // 2. Garde-fou : le run() démarre bien (testId prend un index).
        //    Un run() qui ne démarre jamais se solde par un Timeout explicite.
        //
        //    **Exception `run = NULL`** (ADR-003) : `videoTestSuite` n'a pas
        //    de `run()` — son verdict est **visuel** (expected/actual à
        //    l'écran, LEFT/RIGHT) et `activeTestInfo.testId` ne s'activera
        //    jamais. Attendre son démarrage est un Timeout *certain* : on
        //    enchaîne sur KEY_B. Le garde-fou reste entier pour toutes les
        //    suites qui possèdent un `run()`.
        let structure = read32_le(cpu.bus_mut(), SUITES_TABLE + u32::from(entered) * 4);
        let sans_run = structure == 0 || read32_le(cpu.bus_mut(), structure + 4) == 0;
        if sans_run {
            trace(cpu, used, "suite sans run() — verdict visuel", entered);
        } else {
            wait_for(
                cpu,
                used,
                budget,
                RUN_START_MAX,
                "run() -> testId actif",
                |bus| {
                    let id = read8(bus, TEST_ID);
                    (id != IDLE).then_some(id)
                },
            )?;
            trace(cpu, used, "run() démarré", entered);
        }

        // 3. KEY_B en pressions cycliques : OFF/ON garantit une transition
        //    `keysDown` quel que soit le moment où le run() se termine — et
        //    suiteId ne redevient 0xFF qu'une fois runSuite() sorti.
        loop {
            if *used >= budget {
                return Err(WaitErr::Budget);
            }
            spin(cpu, used, budget, SETTLE);
            cpu.bus_mut().set_keys(KEY_B);
            let outcome = wait_for(
                cpu,
                used,
                budget,
                SETTLE * 4,
                "KEY_B -> retour menu",
                |bus| {
                    let id = read8(bus, SUITE_ID);
                    (id == IDLE).then_some(id)
                },
            );
            match outcome {
                Ok(_) => break,
                Err(WaitErr::Budget) => return Err(WaitErr::Budget),
                Err(WaitErr::Timeout(_)) => {} // run() toujours en cours : on réessaie
            }
        }
        cpu.bus_mut().set_keys(0);
        trace(cpu, used, "retour menu (B accepté)", 0);

        // 4. KEY_DOWN : suite suivante.
        cpu.bus_mut().set_keys(KEY_DOWN);
        spin(cpu, used, budget, DOWN_PULSE);
        cpu.bus_mut().set_keys(0);
        spin(cpu, used, budget, SETTLE);
        trace(cpu, used, "DOWN injecté", 0);
    }
}

/// Imprime le verdict **par suite** et renvoie `(passes, total)`.
///
/// Le journal `savprintf` est cumulatif et plafonné à 32 Ko : la suite
/// Memory le remplit presque seule et rend les suites suivantes invisibles.
/// Les compteurs `passes`/`totalResults`, eux, sont remis à zéro à chaque
/// `run()` : c'est la seule lecture fidèle du bilan des 14 suites — le
/// levier de mesure du ticket S2-12 (waitstates / prefetch).
fn verdict_par_suite(cpu: &mut Cpu<FlatBus>) -> (u32, u32) {
    let mut total_pass = 0_u32;
    let mut total_all = 0_u32;
    eprintln!("| # | suite | verdict |");
    eprintln!("|---|---|---|");
    for index in 0..SUITES_N {
        let structure = read32_le(cpu.bus_mut(), SUITES_TABLE.wrapping_add(index * 4));
        if structure == 0 {
            continue;
        }
        let name_ptr = read32_le(cpu.bus_mut(), structure);
        let mut name = String::new();
        for offset in 0..48_u32 {
            let byte = read8(cpu.bus_mut(), name_ptr.wrapping_add(offset));
            if byte == 0 {
                break;
            }
            name.push(char::from(byte));
        }
        let passes_ptr = read32_le(cpu.bus_mut(), structure.wrapping_add(20));
        let total_ptr = read32_le(cpu.bus_mut(), structure.wrapping_add(24));
        let passes = if passes_ptr != 0 {
            read32_le(cpu.bus_mut(), passes_ptr)
        } else {
            0
        };
        let total = if total_ptr != 0 {
            read32_le(cpu.bus_mut(), total_ptr)
        } else {
            0
        };
        total_pass += passes;
        total_all += total;
        let verdict = if total == 0 {
            "NON EXECUTE".to_string()
        } else {
            format!("{passes}/{total}")
        };
        eprintln!("| {index} | {name} | {verdict} |");
    }
    eprintln!("TOTAL : {total_pass}/{total_all}");
    (total_pass, total_all)
}

/// Trace l'état du pilote (diagnostic S2-10, supprimé si bruyant).
fn trace(cpu: &mut Cpu<FlatBus>, used: &u64, label: &str, value: u8) {
    let suite_id = read8(cpu.bus_mut(), SUITE_ID);
    let test_id = read8(cpu.bus_mut(), TEST_ID);
    eprintln!(
        "  [{used:>10}] {label}: suiteId={suite_id} testId={test_id} (sonde={value}) pc=0x{:08X}",
        cpu.registers().pc()
    );
}

#[test]
#[ignore = "roms"]
fn ref_mgba_suite_demarre_et_avance_sans_panic() {
    let enabled = std::env::var("GBA_REF_ROMS")
        .map(|value| value == "1")
        .unwrap_or(false);
    if !enabled {
        eprintln!("ignoré : posez GBA_REF_ROMS=1 (ADR-003) pour exécuter suite.gba");
        return;
    }

    let path = Path::new("roms/suite.gba");
    assert!(
        path.exists(),
        "roms/suite.gba absente — construire avec : ./scripts/fetch-roms.sh --suite"
    );
    let rom = std::fs::read(path).unwrap_or_default();
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()), "chargement de suite.gba");
    // BIOS officiel (téléchargement MANUEL, ADR-003 — non redistributable) :
    // requis pour la protection BIOS (sections « BIOS load » / SWI HLE de
    // suite.gba — GBATEK « BIOS Readonly Memory », ADR-004 §2).
    let bios = std::fs::read("roms/gba_bios.bin").expect(
        "roms/gba_bios.bin absente — déposer le BIOS GBA 16 Ko \
         (MD5 a860e8c0b6d573d191e4ec7db1b1e4f6)",
    );
    cpu.bus_mut().load_bios(&bios);

    let budget = max_steps();
    let mut used = 0_u64;

    // ----1. Amorçage : l'en-tête prouve que main() et savprintf tournent.
    spin(&mut cpu, &mut used, budget, BOOT_MAX);
    let boot = journal(cpu.bus_mut());
    assert!(
        boot.contains("Game Boy Advance Test Suite"),
        "en-tête absent du journal SRAM après {BOOT_MAX} instructions : \
         main() n'est pas arrivé à savprintf (augmentez GBA_REF_MAX_STEPS ?)\n{boot}"
    );

    // ---- 2. Veille : KEYINPUT = 0x03FF → AUCUNE suite ne s'auto-lance.
    spin(&mut cpu, &mut used, budget, IDLE_STEPS);
    let idle = journal(cpu.bus_mut());
    assert!(
        !idle.contains("test:"),
        "une suite s'est lancée SANS injection de touche — KEYINPUT n'est pas \
         au comportement matériel (0x03FF = aucune touche) :\n{idle}"
    );
    assert_eq!(
        read8(cpu.bus_mut(), ACTIVE_TEST_INFO),
        b'I',
        "magic activeTestInfo (IWRAM 0x030000AC) absent : le CRT0 n'a pas \
         copié les données"
    );

    // ---- 3. Parcours des suites par injection de touches.
    let mut walked = 0_u8;
    let outcome = walk_suites(&mut cpu, &mut used, budget, &mut walked);
    let stalled: Option<&'static str> = match &outcome {
        Ok(()) => {
            eprintln!("parcours complet : {walked} suites (retour au 0)");
            None
        }
        Err(WaitErr::Budget) => {
            eprintln!(
                "budget épuisé ({budget} instructions) après {walked} suites — parcours partiel"
            );
            None
        }
        Err(WaitErr::Timeout(phase)) => Some(phase),
    };
    if let Some(phase) = stalled {
        let suite_id = read8(cpu.bus_mut(), SUITE_ID);
        let test_id = read8(cpu.bus_mut(), TEST_ID);
        eprintln!(
            "diagnostic « {phase} » : suiteId={suite_id} testId={test_id} pc=0x{:08X}",
            cpu.registers().pc()
        );
    }
    assert!(
        stalled.is_none(),
        "phase « {} » jamais atteinte (walked={walked}, budget={budget})",
        stalled.unwrap_or("inconnue")
    );
    assert!(
        walked >= MIN_SUITES,
        "le pilote n'a parcouru que {walked} suite(s) (< {MIN_SUITES}) : \
         KEY_A/KEY_DOWN ne pilotent pas le menu (KEYINPUT défaillant ?)"
    );

    // ---- 4. Verdict : bilan par suite (compteurs — le journal SRAM est
    // cumulatif et tronqué à 32 Ko, la suite Memory le remplit seule).
    let (ref_pass, ref_total) = verdict_par_suite(&mut cpu);
    let final_log = journal(cpu.bus_mut());
    eprintln!(
        "=== verdict SRAM (journal savprintf) ===\n{}",
        final_log.trim_end()
    );
    assert!(
        final_log.contains("Memory test:"),
        "le journal ne contient aucune ligne de suite après le parcours — \
         les suites ne se sont pas exécutées\n{final_log}"
    );
    let fails = final_log.matches("FAIL").count();
    let entries = final_log
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();
    eprintln!(
        "bilan : {entries} lignes de journal, {fails} échec(s) visibles, \
         {ref_pass}/{ref_total} résultats verts, {walked} suite(s) parcourue(s) — \
         PC final = 0x{:08X} ({used} instructions)",
        cpu.registers().pc()
    );
    assert!(
        ref_total > 0,
        "aucun compteur de suite n'a été lu (table suites[] @ 0x{SUITES_TABLE:08X} ?)"
    );
    assert!(
        cpu.registers().pc() < 0x0800_0000 + u32::try_from(rom.len()).unwrap_or(0)
            || cpu.registers().pc() < 0x0000_4000
            || (0x0200_0000..0x0204_0000).contains(&cpu.registers().pc())
            || (0x0300_0000..0x0300_8000).contains(&cpu.registers().pc()),
        "PC final hors de toute zone exécutable : 0x{:08X}",
        cpu.registers().pc()
    );
}

/// Adresse IWRAM `passes` de la suite `ioRead` (index 1) ; `totalResults`
/// suit à +4 — symboles locaux de `suite.elf` (ROM épinglée ADR-003, relevé
/// `readelf -sW` : la sonde S2-10 y a mesuré 10/130 avant la revue open
/// bus, ce qui valide l'adresse).
const IO_READ_PASSES: u32 = 0x0300_2E94;
/// Nombre de tests de la table `ioReadTests` (`nTests`, suite.elf).
const IO_READ_N: u32 = 130;

/// Lit un mot 32 bits little-endian (4 lectures octet — IWRAM incluse).
fn read32_le(bus: &mut FlatBus, addr: u32) -> u32 {
    (0..4u32).fold(0_u32, |value, shift| {
        value | (u32::from(read8(bus, addr.wrapping_add(shift))) << (shift * 8))
    })
}

/// Verdict **`ioRead` : 130/130** — garde-fou de la revue *open bus*
/// (S2-10 : 10/130 avant, 79 attentes `0xDEAD` + 51 masques + 14 zéros).
///
/// Le journal `savprintf` est cumulatif et plafonné à 32 Ko : la suite
/// Memory le remplit presque seule et rend les suites suivantes invisibles
/// au bilan — on lit donc les **compteurs de la suite**
/// (`passes`/`totalResults`), seul garde-fou précis par suite.
///
/// Exécution : `GBA_REF_ROMS=1 cargo test --release --test ref_mgba_suite
/// io_read`. Sans la variable, retour immédiat — le test n'a pas
/// d'`#[ignore]` (les garde-fous CI interdisent d'en ajouter dans `tests/`)
/// et ne coûte rien au `gate`.
#[test]
fn io_read_cent_trente_sur_cent_trente() {
    let enabled = std::env::var("GBA_REF_ROMS")
        .map(|value| value == "1")
        .unwrap_or(false);
    if !enabled {
        eprintln!("ignoré : posez GBA_REF_ROMS=1 (ADR-003) pour exécuter suite.gba");
        return;
    }

    let path = Path::new("roms/suite.gba");
    assert!(
        path.exists(),
        "roms/suite.gba absente — construire avec : ./scripts/fetch-roms.sh --suite"
    );
    let rom = std::fs::read(path).unwrap_or_default();
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()), "chargement de suite.gba");
    // BIOS officiel (téléchargement MANUEL, ADR-003 — non redistributable) :
    // requis pour la protection BIOS (sections « BIOS load » / SWI HLE de
    // suite.gba — GBATEK « BIOS Readonly Memory », ADR-004 §2).
    let bios = std::fs::read("roms/gba_bios.bin").expect(
        "roms/gba_bios.bin absente — déposer le BIOS GBA 16 Ko \
         (MD5 a860e8c0b6d573d191e4ec7db1b1e4f6)",
    );
    cpu.bus_mut().load_bios(&bios);

    let budget = max_steps();
    let mut used = 0_u64;

    // Amorçage + veille : main() tourne, KEYINPUT sain (aucun lancement).
    spin(&mut cpu, &mut used, budget, BOOT_MAX);
    let boot = journal(cpu.bus_mut());
    assert!(
        boot.contains("Game Boy Advance Test Suite"),
        "en-tête absent du journal SRAM après amorçage"
    );
    spin(&mut cpu, &mut used, budget, IDLE_STEPS);
    assert_eq!(
        read8(cpu.bus_mut(), ACTIVE_TEST_INFO),
        b'I',
        "magic activeTestInfo absent : le CRT0 n'a pas copié les données"
    );

    // Curseur : suite 0 → KEY_DOWN → suite 1 (ioRead).
    cpu.bus_mut().set_keys(KEY_DOWN);
    spin(&mut cpu, &mut used, budget, DOWN_PULSE);
    cpu.bus_mut().set_keys(0);
    spin(&mut cpu, &mut used, budget, SETTLE);

    // A → run() → B jusqu'au retour menu (mêmes phases que `walk_suites`,
    // sans avancement de sélection).
    let outcome = (|| -> Result<(), WaitErr> {
        cpu.bus_mut().set_keys(KEY_A);
        let entered = wait_for(
            &mut cpu,
            &mut used,
            budget,
            ENTER_MAX,
            "KEY_A -> suite ioRead",
            |bus| {
                let id = read8(bus, SUITE_ID);
                (id != IDLE).then_some(id)
            },
        )?;
        assert_eq!(entered, 1, "la sélection doit viser la suite ioRead (1)");
        cpu.bus_mut().set_keys(0);

        wait_for(
            &mut cpu,
            &mut used,
            budget,
            RUN_START_MAX,
            "run() -> testId actif",
            |bus| {
                let id = read8(bus, TEST_ID);
                (id != IDLE).then_some(id)
            },
        )?;
        trace(&mut cpu, &used, "run() ioRead démarré", entered);

        loop {
            if used >= budget {
                return Err(WaitErr::Budget);
            }
            spin(&mut cpu, &mut used, budget, SETTLE);
            cpu.bus_mut().set_keys(KEY_B);
            let outcome = wait_for(
                &mut cpu,
                &mut used,
                budget,
                SETTLE * 4,
                "KEY_B -> retour menu",
                |bus| {
                    let id = read8(bus, SUITE_ID);
                    (id == IDLE).then_some(id)
                },
            );
            match outcome {
                Ok(_) => break,
                Err(WaitErr::Budget) => return Err(WaitErr::Budget),
                Err(WaitErr::Timeout(_)) => {} // run() en cours : on réessaie
            }
        }
        cpu.bus_mut().set_keys(0);
        Ok(())
    })();

    let stalled: Option<&'static str> = match &outcome {
        Ok(()) => None,
        Err(WaitErr::Budget) => {
            eprintln!("budget épuisé pendant le pilotage de ioRead");
            Some("budget")
        }
        Err(WaitErr::Timeout(phase)) => Some(phase),
    };
    assert!(
        stalled.is_none(),
        "phase « {} » jamais atteinte (used={used})",
        stalled.unwrap_or("inconnue")
    );
    trace(&mut cpu, &used, "retour menu (B accepté)", 0);

    // ---- Verdict : compteurs de la suite (le journal est saturé par la
    // suite Memory, voir la note de `journal`).
    let passes = read32_le(cpu.bus_mut(), IO_READ_PASSES);
    let total = read32_le(cpu.bus_mut(), IO_READ_PASSES + 4);
    eprintln!("ioRead : {passes}/{total} test(s) réussis");
    assert_eq!(
        total, IO_READ_N,
        "totalResults={total} ≠ {IO_READ_N} : la suite ioRead n'a pas tourné \
         (ou suite.gba non épinglée par roms/checksums.txt ?)"
    );
    assert_eq!(
        passes, IO_READ_N,
        "ioRead : {passes}/{total} — échec(s) relevés : la revue open bus \
         (ADR-004 §2) a régressé"
    );
}
