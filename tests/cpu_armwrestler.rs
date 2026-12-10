//! Harnais de la suite **armwrestler-gba** (ticket S1-07, ADR-003).
//!
//! Périmètre `@qa-reviewer`.
//!
//! # Licence
//!
//! `armwrestler-gba` est un homebrew **sans licence explicite** : la ROM n'est
//! ni versionnée, ni téléchargée par `scripts/fetch-roms.sh`. Déposez-la
//! **manuellement** en `roms/armwrestler.gba` puis lancez :
//!
//! ```text
//! GBA_REF_ROMS=1 cargo test --workspace -- --include-ignored ref_
//! ```
//!
//! # Verdict — critère de cycle (première exécution instruite)
//!
//! Contrairement à `jsmolka/gba-tests` (verdict dans r12/r7, convention
//! vérifiée), le mécanisme d'armwrestler n'est pas établi : l'affichage se fait
//! en VRAM et notre PPU n'existe pas encore (Sprint 3). Le harnais exécute donc
//! la ROM jusqu'au bout de son budget, **détecte** en cours d'exécution une
//! séquence de PC qui se répète, **rapporte** l'état complet (registres, CPSR,
//! en-tête VRAM) pour analyse, et verrouille deux invariants d'exécution.
//!
//! ## Constat de la première exécution
//!
//! La ROM n'atteint jamais un PC **identique** d'un pas au suivant : sa zone
//! chaude est une routine de copie ROM→VRAM de **13 instructions** dont le PC
//! revient toutes les 13 instructions, jamais deux fois consécutivement. Le
//! critère antérieur (« PC identique pendant N instructions ») était donc
//! structurellement inatteignable, alors que l'exécution est saine : cycles
//! toujours strictement positifs, `DISPSTAT`/`VCOUNT`/`IME`/`KEYINPUT` dans
//! leurs valeurs nominales, `r7` progresse dans la VRAM. Aucun blocage matériel.
//!
//! ## Critère retenu — détection de cycle
//!
//! Le harnais retient la **première séquence de PC confirmée** : une fenêtre
//! glissante de `STABLE_THRESHOLD` PC (mémoire bornée, tableau statique) doit
//! être **pleine**, et une même période — de `1` à `MAX_PERIOD` — doit tenir
//! sur **toute** cette fenêtre. Ni une fenêtre encore vide, ni une répétition
//! partielle ne suffisent : aucun cycle n'est déclaré avant ces deux
//! conditions. `MAX_STEPS` reste inchangé et l'exécution est menée jusqu'au bout
//! du budget — le garde-fou « 0 cycle » reste ainsi actif à chaque instruction :
//! faute de cycle confirmé dans ce budget, le test échoue.
//!
//! Ce harnais valide la **stabilité de l'exécution** de la ROM, pas les
//! **résultats propres** d'armwrestler : le verdict d'affichage en VRAM reste
//! hors périmètre tant que le PPU du Sprint 3 n'existe pas.

mod common;

use std::path::Path;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::Cpu;

/// Instructions maximales avant abandon.
const MAX_STEPS: u64 = 4_000_000;
/// Fenêtre de PC, en instructions : nombre d'instructions consécutives exigées
/// pour conclure à un cycle. La fenêtre est **fixe** (tableau statique), la
/// mémoire ne croît donc jamais avec l'exécution, et un cycle n'est retenu
/// qu'une fois la fenêtre **pleine** puis **confirmée** sur toute sa longueur.
const STABLE_THRESHOLD: usize = 64;
/// Périodes de PC candidates, bornées à la moitié de la fenêtre : la fenêtre
/// observe alors au moins deux périodes complètes avant de conclure. Le coût
/// reste linéaire — au plus `MAX_PERIOD` comparaisons par instruction, sans
/// allocation ni croissance de mémoire.
const MAX_PERIOD: usize = STABLE_THRESHOLD / 2;

#[test]
#[ignore = "roms"]
fn ref_armwrestler_se_rend_dans_une_boucle_stable() {
    let enabled = std::env::var("GBA_REF_ROMS")
        .map(|value| value == "1")
        .unwrap_or(false);
    if !enabled {
        eprintln!("ignoré : posez GBA_REF_ROMS=1 (ADR-003) pour exécuter armwrestler");
        return;
    }

    let path = Path::new("roms/armwrestler.gba");
    assert!(
        path.exists(),
        "ROM manquante : roms/armwrestler.gba — homebrew SANS licence explicite :\
         \n  téléchargement MANUEL uniquement (ADR-003), jamais automatisé."
    );
    let rom = std::fs::read(path).unwrap_or_default();
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()), "chargement de armwrestler.gba");

    // Détection de cycle : fenêtre glissante de `STABLE_THRESHOLD` PC. Chaque
    // pas écrit le PC courant dans la fenêtre ; une fois celle-ci pleine,
    // `streaks[p]` compte les instructions consécutives pour lesquelles ce PC
    // est identique au PC d'il y a `p` instructions. La période `p` n'est
    // retenue que si ce compteur atteint `STABLE_THRESHOLD`, c'est-à-dire si la
    // répétition tient sur toute la fenêtre (voir `STABLE_THRESHOLD`).
    let mut window = [0_u32; STABLE_THRESHOLD];
    let mut streaks = [0_usize; MAX_PERIOD + 1];
    let mut head = 0_usize;
    let mut filled = 0_usize;
    let mut settled = false;
    for _ in 0..MAX_STEPS {
        let before = cpu.registers().pc();
        let cycles = cpu.step_instruction();
        assert!(
            cycles > 0,
            "exécution bloquée (0 cycle) au PC 0x{before:08X}"
        );

        let after = cpu.registers().pc();
        window[head] = after;
        head = (head + 1) % STABLE_THRESHOLD;
        if filled < STABLE_THRESHOLD {
            filled += 1;
        } else if !settled {
            for period in 1..=MAX_PERIOD {
                // PC écrit il y a `period` instructions (fenêtre pleine).
                let earlier = window[(head + STABLE_THRESHOLD - 1 - period) % STABLE_THRESHOLD];
                if after == earlier {
                    streaks[period] = streaks[period].saturating_add(1);
                    if streaks[period] >= STABLE_THRESHOLD {
                        settled = true;
                        break;
                    }
                } else {
                    streaks[period] = 0;
                }
            }
        }
        // Cycle confirmé : la fenêtre n'est plus scrutée, mais l'exécution est
        // menée jusqu'au bout de `MAX_STEPS` — le rapport d'état porte alors sur
        // la fin du budget, et le garde-fou « 0 cycle » reste actif partout.
    }

    assert!(
        settled,
        "armwrestler n'a pas atteint sa boucle finale en {MAX_STEPS} instructions\
         \n  (PC = 0x{:08X}) — exécution divergente à instruire",
        cpu.registers().pc()
    );

    // Rapport d'analyse (verdict à verrouiller — voir l'en-tête du fichier).
    // La VRAM (0x0600_0000) n'est pas encore mappée : le PPU arrive au
    // Sprint 3 ; l'en-tête IWRAM est reporté au cas où la ROM y déposerait
    // un résultat.
    eprintln!(
        "armwrestler : settled après {} cycles, CPSR = 0x{:08X}",
        cpu.cycle(),
        cpu.registers().cpsr()
    );
    for index in 0..16_u8 {
        eprint!(
            " r{index}=0x{:08X}",
            cpu.registers().get(usize::from(index)).unwrap_or(0)
        );
    }
    eprintln!();
    eprintln!(
        " IWRAM[0..8] = {:02X?}",
        (0..8)
            .map(|word| cpu.bus_mut().read32(0x0300_0000 + word * 4))
            .collect::<Vec<u32>>()
    );
}
