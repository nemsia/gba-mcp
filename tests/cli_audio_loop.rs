//! Contrats TDD — point d'appel hôte du drain audio (S4-09, vague W8).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : **GBATEK** « Timers »
//! (`TMnCNT_L` = `04000100h + 4n`, `TMnCNT_H` = `04000102h + 4n`, bit 7 =
//! validation) et **ADR-007** : le bus émet des miroirs d'écriture, l'hôte
//! les draine dans l'APU **avant** `Apu::step(cycles)`, sans périphérique
//! audio, sans horloge système et sans modifier le modèle de cycles.
//!
//! Les contrats sont rédigés avant l'implémentation de `feat/cli-audio-loop`
//! et portent donc tous `#[ignore = "WIP"]`. Aucun test n'ouvre de fenêtre,
//! aucun ne lance le verdict de référence, aucune valeur de verdict n'est
//! recopiée. La ROM synthétique est identique à celle de
//! `tests/cli_headless.rs` : les codes 0/1/2, la ligne de synthèse et la
//! trace des registres doivent rester inchangés.

use gba_apu::Apu;
use gba_cli::run;
use gba_core::Bus;
use gba_core::constants::{TIMER_ENABLE_MASK, TMNCNT_H_BASE, TMNCNT_L_BASE};
use gba_mem::MemoryMap;

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust : les interdits sont cités en documentation,
/// seuls les usages réels du code sont vérifiés.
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

/// ROM synthétique minimale (mot d'en-tête + `MOV r0, #0x42` + boucle).
fn rom_synthetique() -> Option<String> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    rom.get_mut(0..4)?
        .copy_from_slice(&0xE3A0_0042u32.to_le_bytes());
    rom.get_mut(4..8)?
        .copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let chemin = std::env::temp_dir().join("gba_cli_audio_test_synthetique.gba");
    std::fs::write(&chemin, &rom).ok()?;
    Some(chemin.to_string_lossy().into_owned())
}

/// Le harnais CLI possède un `Apu`, draine avant de cadencer, et n'ajoute
/// aucun cycle ni horloge système (ADR-004 §1, ADR-007).
#[test]
#[ignore = "WIP"]
fn harnais_cli_porte_un_apu_et_draine_avant_le_step() {
    let code = sans_commentaires(&lire("crates/gba-cli/src/lib.rs"));

    assert!(
        code.contains("gba_apu") && code.contains("Apu"),
        "la boucle CLI doit posséder un Apu (S4-09 / ADR-007)"
    );

    let drain = code.find("drain_audio_writes");
    let step = code.find(".step(");
    assert!(
        drain.is_some(),
        "la boucle CLI doit appeler bus.drain_audio_writes(&mut apu)"
    );
    assert!(
        step.is_some(),
        "la boucle CLI doit cadencer Apu::step(cycles)"
    );
    if let (Some(drain), Some(step)) = (drain, step) {
        assert!(
            drain < step,
            "le drain doit précéder Apu::step (ADR-007 §3) : drain en {drain}, step en {step}"
        );
    }

    for interdit in [
        "std::time",
        "Instant",
        "SystemTime",
        "rand::",
        "cpal",
        "rodio",
    ] {
        assert_eq!(
            u8::from(code.contains(interdit)),
            0,
            "aucune horloge système, aucun aléa, aucun périphérique audio ({interdit})"
        );
    }

    // Aucun cycle ajouté au harnais : la CLI ne pilote pas elle-même le
    // Scheduler ni le temps matériel, et ne cale pas un nombre de cycles
    // dans l'appel à `step` (décision CP S2-17).
    assert_eq!(
        u8::from(code.contains("scheduler.advance(") || code.contains(".tick(")),
        0,
        "la CLI ne modifie pas le modèle de cycles du bus"
    );
    for ligne in code.lines().filter(|ligne| ligne.contains(".step(")) {
        let arguments = ligne
            .split_once(".step(")
            .map(|(_, reste)| reste)
            .unwrap_or_default();
        assert!(
            arguments
                .chars()
                .all(|caractere| !caractere.is_ascii_digit()),
            "aucun nombre de cycles calé dans l'appel à step : {ligne}"
        );
    }
}

/// Codes de retour, ligne de synthèse et trace : non-régression S1-08.
#[test]
#[ignore = "WIP"]
fn codes_et_sortie_de_la_cli_restent_identiques() {
    let (code, out, err) = lance(&["--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("gba-cli"), "aide sur la sortie standard");
    assert!(err.is_empty());

    let (code, _out, err) = lance(&[]);
    assert_eq!(code, 2, "--rom manquant = erreur d'arguments");
    assert!(err.contains("--rom"), "message explicite : {err}");

    let (code, _out, err) = lance(&["--inconnu"]);
    assert_eq!(code, 2);
    assert!(err.contains("argument inconnu"), "{err}");

    let (code, _out, err) = lance(&["--rom", "/tmp/gba_cli_audio_absente.gba"]);
    assert_eq!(code, 1);
    assert!(err.contains("introuvable"), "{err}");

    let Some(chemin) = rom_synthetique() else {
        return;
    };
    let (code, out, err) = lance(&["--rom", &chemin, "--frames", "2", "--trace"]);
    let _ = std::fs::remove_file(&chemin);

    assert_eq!(code, 0, "exécution nominale : {err}");
    assert!(err.is_empty(), "aucun périphérique audio requis : {err}");
    assert!(out.contains("frames=2"), "rapport : {out}");
    assert!(out.contains("cycles="), "cycles comptabilisés : {out}");
    assert!(out.contains("pc=0x"), "PC rapporté : {out}");
    assert!(out.contains("cpsr=0x"), "CPSR rapporté : {out}");
    assert!(out.contains("r0=0x00000042"), "trace des registres : {out}");
}

/// L'échantillon est observable sans périphérique : le niveau maintenu par
/// la FIFO A change selon que le drain a eu lieu avant ou après le step.
#[test]
#[ignore = "WIP"]
fn echantillon_apu_observable_sans_peripherique_audio() {
    // GBATEK : recharge FE00h → débordement après 10000h − FE00h = 512 ticks
    // du Timer 0, soit un échantillon prélevé par `Apu::step`.
    const RECHARGE: u16 = 0xFE00;
    const PERIODE: u64 = 0x1_0000 - 0xFE00;
    const ECHANTILLON: i16 = 0x1234;

    fn montage() -> (MemoryMap, Apu) {
        let mut bus = MemoryMap::new();
        let mut apu = Apu::new();
        apu.set_fifo_timer(0, 0);
        apu.write_fifo(0, ECHANTILLON);
        bus.write16(TMNCNT_L_BASE, RECHARGE);
        bus.write16(TMNCNT_H_BASE, TIMER_ENABLE_MASK);
        (bus, apu)
    }

    let (mut bus_avant, mut apu_avant) = montage();
    bus_avant.drain_audio_writes(&mut apu_avant);
    apu_avant.step(PERIODE);
    assert_eq!(
        apu_avant.sample(),
        ECHANTILLON,
        "drain avant step : l'échantillon de la FIFO est maintenu"
    );

    let (mut bus_apres, mut apu_apres) = montage();
    apu_apres.step(PERIODE);
    bus_apres.drain_audio_writes(&mut apu_apres);
    assert_ne!(
        apu_apres.sample(),
        ECHANTILLON,
        "drain après step : l'échéance sur file vide retombe sur le PSG"
    );
}
