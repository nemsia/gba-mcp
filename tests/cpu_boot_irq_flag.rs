//! Contrat TDD (RED) — état CPSR à l'entrée du cartouche (ticket W26).
//!
//! Périmètre `@qa-reviewer` : **ce seul fichier**. Aucune assertion existante
//! n'est modifiée, aucun `#[ignore]` existant n'est retiré. Une sonde WIP est
//! ajoutée (`#[ignore = "WIP"]`) : le décompte des sondes passe de six à sept.
//!
//! # Cause matérielle
//!
//! GBATEK (« BIOS Halt Functions ») : `IntrWait` force `IME=1` et l'ISR
//! utilisateur doit poser le drapeau à l'adresse dédiée. Le BIOS rend la main
//! au cartouche avec **IRQ activé** (référence BIOS `10_irq_boot_and_iwram`,
//! `reset_modes` → CPSR `0x5F` au boot froid : System, `I=0`, `F=1`).
//!
//! Le code actuel amorce avec `CpuMode::System.bits() | FLAG_I | FLAG_F`
//! (`crates/gba-cpu/src/cpu.rs`) : `CPSR.I` reste posé, la garde `!CPSR.I` de
//! `hle_intr_wait` interdit toute fenêtre IRQ et `VBlankIntrWait` rend la main
//! sans handler. Ce contrat verrouille la correction : retirer `FLAG_I` de
//! l'amorçage de `load_rom` et documenter la référence BIOS en commentaire.
//!
//! # Journal RED attendu
//!
//! `cargo test --test cpu_boot_irq_flag -- --ignored` : échec sur le bit I
//! (IRQ activé attendu à l'entrée du cartouche), compilation intacte.
//! `cargo test --test cpu_boot_irq_flag` : 0 passé / 1 ignoré.

use gba_core::Machine;
use gba_cpu::{Cpu, CpuMode, FLAG_F, FLAG_I};
use gba_mem::MemoryMap;

/// Image minimale (header + motif `0xC3` — aucun octet nul). Pattern repris de
/// `tests/mem_rom.rs::une_rom`, sans aucune de ses assertions.
fn une_rom() -> Vec<u8> {
    vec![0xC3; gba_core::GBA_HEADER_SIZE + 16]
}

/// Lecture sans panique : un fichier absent donne une chaîne vide, ce qui fait
/// échouer l'assertion concernée avec un diagnostic explicite (cause matérielle,
/// jamais une erreur de compilation).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : l'inspection
/// du code ne teste que les instructions réelles, pas leur documentation.
fn sans_commentaires(source: &str) -> String {
    let mut sortie = String::new();
    let mut en_bloc = false;
    for ligne in source.lines() {
        let mut code = String::new();
        let mut caracteres = ligne.chars().peekable();
        while let Some(caractere) = caracteres.next() {
            if en_bloc {
                if caractere == '*' && caracteres.peek() == Some(&'/') {
                    caracteres.next();
                    en_bloc = false;
                }
                continue;
            }
            if caractere == '/' && caracteres.peek() == Some(&'/') {
                break;
            }
            if caractere == '/' && caracteres.peek() == Some(&'*') {
                caracteres.next();
                en_bloc = true;
                continue;
            }
            code.push(caractere);
        }
        sortie.push_str(&code);
        sortie.push('\n');
    }
    sortie
}

/// Extrait une région entre deux marqueurs ; chaîne vide si un marqueur manque.
fn entre(source: &str, debut: &str, fin: &str) -> String {
    if let Some(index) = source.find(debut) {
        let reste = &source[index + debut.len()..];
        if let Some(fin_index) = reste.find(fin) {
            return reste[..fin_index].to_string();
        }
    }
    String::new()
}

/// Volet 1 (runtime, API existante) + volet 2 (inspection source) réunis dans
/// une unique sonde WIP : `cargo test --test cpu_boot_irq_flag` donne
/// 0 passé / 1 ignoré tant que la correction n'est pas livrée.
#[ignore = "WIP"]
#[test]
fn cpsr_entree_cartouche_irq_activee_amorcage_bios() {
    // ---- Volet 1 : runtime — l'API compile aujourd'hui, le bit I est ROUGE. ----
    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&une_rom()), Ok(()));
    assert_eq!(cpu.registers().mode(), CpuMode::System);
    // GBATEK : le BIOS rend la main au cartouche avec IRQ activé (CPSR 0x5F).
    assert!(
        !cpu.registers().flag(FLAG_I),
        "IRQ activé à l'entrée du cartouche : CPSR.I doit être 0 (0x5F)"
    );
    // Le drapeau FIQ reste masqué au boot froid (0x5F : F=1).
    assert!(
        cpu.registers().flag(FLAG_F),
        "FIQ masqué conservé au boot froid"
    );

    // ---- Volet 2 : inspection source — commentaires retirés pour le code. ----
    let brut = lire("crates/gba-cpu/src/cpu.rs");
    let code = sans_commentaires(&brut);

    // L'amorçage de `load_rom` pose System | FLAG_F, sans FLAG_I.
    let corps = entre(&code, "fn load_rom", "\n    fn step_instruction");
    let cpsr = entre(&corps, ".set_cpsr(", ");");
    let cpsr_compact: String = cpsr.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        cpsr_compact.contains("CpuMode::System.bits()|FLAG_F"),
        "amorçage CPSR = System | FLAG_F attendu, obtenu : {cpsr:?}"
    );
    assert!(
        !cpsr.contains("FLAG_I"),
        "IRQ activé : FLAG_I doit être absent de set_cpsr de load_rom : {cpsr:?}"
    );

    // Un commentaire documente la référence BIOS (CPSR 0x5F, IRQ activé).
    assert!(
        brut.lines()
            .any(|ligne| ligne.contains("0x5F") && ligne.contains("IRQ")),
        "commentaire documentant le CPSR BIOS 0x5F (IRQ activé) requis"
    );
}
