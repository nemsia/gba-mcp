//! Contrats TDD — robustesse des arguments de la CLI headless (W13, ADR-002).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : l'ADR-002 (binaire enveloppe,
//! code de retour non nul en cas d'échec) et le contrat de sortie documenté
//! par `crates/gba-cli/src/lib.rs` (0 = succès, 1 = échec d'exécution,
//! 2 = erreur d'arguments). Ces contrats sont nouveaux : aucune assertion
//! existante n'a été modifiée, aucune valeur d'oracle ni ROM externe n'est
//! employée. Ils sont restés `#[ignore = "WIP"]` jusqu'à l'implémentation
//! (état à la rédaction).
//!
//! Depuis la livraison, les contrats sont armés et verts : l'ancien attribut a
//! depuis été retiré, sans modifier la moindre vérification.

use std::io::Write;

use gba_cli::run;

/// Exécute la CLI avec des flux mémoire et capture (code, sortie, erreur).
fn lance(args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|value| (*value).to_string()).collect();
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let code = run(&args, &mut out, &mut err);
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

/// Flux de sortie qui refuse toute écriture : un rapport non émis ne doit
/// jamais être confondu avec un succès.
struct SortieDefaillante;

impl Write for SortieDefaillante {
    fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("sortie de test indisponible"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Exécute la CLI avec une sortie en échec et capture (code, erreur).
fn lance_sans_sortie(args: &[&str]) -> (i32, String) {
    let args: Vec<String> = args.iter().map(|value| (*value).to_string()).collect();
    let mut out = SortieDefaillante;
    let mut err: Vec<u8> = Vec::new();
    let code = run(&args, &mut out, &mut err);
    (code, String::from_utf8_lossy(&err).into_owned())
}

/// ROM synthétique autonome : en-tête + `MOV r0, #0x42` + boucle sur soi
/// (même montage que `tests/cli_headless.rs`, sans dépendance extérieure).
fn ecrire_rom_synthetique(chemin: &std::path::Path) {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    rom[0..4].copy_from_slice(&0xE3A0_0042u32.to_le_bytes());
    rom[4..8].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    assert!(
        std::fs::write(chemin, &rom).is_ok(),
        "fixture ROM indisponible"
    );
}

/// `--trace` est un drapeau : `parse` ne doit pas le consommer comme valeur
/// de `--rom`. Le contrat d'erreur d'arguments est le code 2, pas le code 1
/// d'une ROM « introuvable ».
#[test]
fn drapeau_trace_nest_pas_une_valeur_de_rom() {
    let (code, _out, err) = lance(&["--rom", "--trace"]);

    assert_eq!(
        code, 2,
        "--trace est une option, pas un chemin de ROM ; erreur d'arguments (code 2) : {err}"
    );
    assert!(
        err.contains("--rom"),
        "l'erreur doit désigner l'option fautive : {err}"
    );
    assert!(
        !err.contains("introuvable"),
        "le drapeau ne doit pas être traité comme un fichier : {err}"
    );
}

/// Une panne d'écriture sur `out` ne doit jamais laisser un code de retour 0
/// (ADR-002 : échec => code non nul), que ce soit sur l'aide ou sur le
/// rapport d'exécution ; l'échec doit être signalé sur le flux d'erreur.
#[test]
fn echec_ecriture_sortie_ne_doit_pas_retourner_zero() {
    let chemin = std::env::temp_dir().join("gba_cli_w13_args_synthetique.gba");
    ecrire_rom_synthetique(&chemin);
    let chemin_arg = chemin.to_string_lossy().into_owned();
    let (code, err) = lance_sans_sortie(&["--rom", &chemin_arg, "--frames", "1"]);
    let _ = std::fs::remove_file(&chemin);

    assert_ne!(code, 0, "rapport non écrit = échec, jamais code 0 : {err}");
    assert!(
        !err.is_empty(),
        "la panne d'écriture du rapport doit être signalée : {err}"
    );

    let (code_help, err_help) = lance_sans_sortie(&["--help"]);
    assert_ne!(
        code_help, 0,
        "aide non écrite = échec, jamais code 0 : {err_help}"
    );
    assert!(
        !err_help.is_empty(),
        "la panne d'écriture doit être signalée sur le flux d'erreur"
    );
}
