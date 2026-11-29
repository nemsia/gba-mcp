//! Tests d'acceptation de la **CLI headless** (ticket S1-08, ADR-002).
//!
//! Périmètre `@qa-reviewer`. La bibliothèque [`gba_cli::run`] est testée sans
//! processus (sorties capturées) : les codes 0/1/2 du contrat sont verrouillés
//! ici, et le binaire `main.rs` n'est qu'une enveloppe.

use gba_cli::run;

/// Exécute la CLI avec `args` et capture (code, sortie, erreur).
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

#[test]
fn aide_renvoie_zero_et_lexplication() {
    let (code, out, err) = lance(&["--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("gba-cli"), "aide sur la sortie standard");
    assert!(err.is_empty());
}

#[test]
fn rom_requise_retourne_deux() {
    let (code, _out, err) = lance(&[]);
    assert_eq!(code, 2, "--rom manquant = erreur d'arguments");
    assert!(err.contains("--rom"), "message explicite : {err}");
}

#[test]
fn argument_inconnu_retourne_deux() {
    let (code, _out, err) = lance(&["--inconnu"]);
    assert_eq!(code, 2);
    assert!(err.contains("argument inconnu"), "{err}");
}

#[test]
fn nombre_de_frames_invalide_retourne_deux() {
    let (code, _out, err) = lance(&["--rom", "n'importe.gba", "--frames", "beaucoup"]);
    assert_eq!(code, 2, "validation avant lecture du fichier : {err}");
    assert!(err.contains("--frames"), "{err}");
}

#[test]
fn rom_inexistante_retourne_un() {
    let (code, _out, err) = lance(&["--rom", "/tmp/gba_cli_absente.gba"]);
    assert_eq!(code, 1);
    assert!(err.contains("introuvable"), "{err}");
}

#[test]
fn execution_reelle_retourne_zero_et_un_rapport() {
    // ROM synthétique (header de 192 octets + MOV r0, #0x42 + boucle
    // infinie) : aucune dépendance à une ROM externe — la CI passe hors
    // ligne. La boucle explicite est indispensable depuis S2-10 : une ROM
    // qui déborde de son image lit le **bus cartouche** (formule hors
    // bornes), plus un nop-slide de zéros.
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    rom[0..4].copy_from_slice(&0xE3A0_0042u32.to_le_bytes()); // MOV r0, #0x42
    rom[4..8].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes()); // b .
    let path = std::env::temp_dir().join("gba_cli_test_synthetique.gba");
    std::fs::write(&path, &rom).expect("écriture de la ROM de test");

    let path_arg = path.to_string_lossy().into_owned();
    let (code, out, err) = lance(&["--rom", &path_arg, "--frames", "2", "--trace"]);
    let _ = std::fs::remove_file(&path);

    assert_eq!(code, 0, "exécution nominale : {err}");
    assert!(out.contains("frames=2"), "rapport : {out}");
    assert!(out.contains("cycles="), "cycles comptabilisés : {out}");
    assert!(out.contains("pc=0x"), "PC rapporté : {out}");
    assert!(out.contains("r0=0x00000042"), "trace des registres : {out}");
}
