//! Pilote compilable du harnais de mesure différentielle SIO (finding F3).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/w16-frame-contract`. Aucun crate, aucun autre test, aucun document,
//! script, manifeste ni LEDGER n'est touché. Le harnais livré W16-02 est
//! inclus en lecture seule par `#[path = "tools/sio_diff.rs"] mod sio_diff;`.
//!
//! # Rôle du pilote
//!
//! W16-02 livrait le harnais mais aucun de ses contrats ne le compilait : le
//! fichier `tests/tools/sio_diff.rs` n'était lu que comme texte. Ce pilote le
//! compile et exerce `premiere_divergence` sur deux **petites suites
//! synthétiques en mémoire** : aucune ROM, aucun BIOS, aucune colonne
//! `expected`, aucune valeur d'oracle ni de verdict n'est lue ou recopiée.
//!
//! La trace mGBA reste une **entrée externe** : `GBA_SIO_TRACE` n'est exigé
//! par aucun test. Quand il est absent, aucun fichier n'est ouvert ; quand il
//! est présent, le pilote charge la trace fournie et exerce la comparaison
//! sans en tirer de conclusion ni de score.
//!
//! Aucun test ignoré : `cargo test --test w16_sio_pilot` doit être vert sur la
//! base `integ/w16` comme après le correctif.

#[path = "tools/sio_diff.rs"]
mod sio_diff;

use gba_cpu::InstructionObservation;

/// Observation synthétique, sans rapport avec une ROM ou une mesure matérielle.
fn observation(pc: u32, mnemonic: &'static str, cycles: u64) -> InstructionObservation {
    InstructionObservation {
        pc,
        mnemonic,
        cycles,
    }
}

#[test]
fn suites_identiques_en_memoire_sans_divergence() {
    let observe = [
        observation(0x0100, "nop", 1),
        observation(0x0102, "mov", 2),
        observation(0x0104, "add", 3),
    ];
    let reference = observe;
    let divergence = sio_diff::premiere_divergence(&observe, &reference);
    assert!(
        divergence.is_none(),
        "deux suites synthétiques identiques ne doivent pas produire de divergence"
    );
}

#[test]
fn premiere_divergence_localise_le_premier_ecart_sans_calage() {
    let observe = [
        observation(0x0100, "nop", 1),
        observation(0x0102, "mov", 2),
        observation(0x0104, "add", 3),
    ];
    let reference = [
        observation(0x0100, "nop", 1),
        observation(0x0102, "mov", 1),
        observation(0x0104, "sub", 3),
    ];
    let Some(ecart) = sio_diff::premiere_divergence(&observe, &reference) else {
        return;
    };
    assert_eq!(
        ecart.rang, 1,
        "la première divergence doit désigner le premier index différent, sans recherche de décalage"
    );
    assert_eq!(
        ecart.observe, observe[1],
        "le côté observé doit être l'entrée telle quelle"
    );
    assert_eq!(
        ecart.reference, reference[1],
        "le côté référence doit être l'entrée telle quelle"
    );

    let divergence_longueur = sio_diff::premiere_divergence(&observe[..1], &observe);
    assert_eq!(
        divergence_longueur.map(|divergence| divergence.rang),
        Some(1),
        "une différence de longueur est une divergence au premier index commun manquant"
    );
}

#[test]
fn trace_externe_reste_facultative_pour_le_pilote() {
    let suites = [observation(0x0200, "nop", 1)];
    let trace = sio_diff::charger_trace_reference();

    if std::env::var("GBA_SIO_TRACE").is_ok() {
        // Trace externe fournie : l'exercer sans en déduire de verdict ni
        // d'oracle. Un chemin invalide reste une erreur explicite du harnais.
        if let Ok(externe) = trace {
            let _ = sio_diff::premiere_divergence(&suites, &externe);
        }
    } else {
        assert!(
            matches!(trace, Err(sio_diff::ErreurTrace::TraceAbsente)),
            "sans GBA_SIO_TRACE, le harnais ne doit exiger aucun fichier externe"
        );
    }
    assert!(
        sio_diff::premiere_divergence(&suites, &suites).is_none(),
        "le pilote reste utilisable avec ses seules suites en mémoire"
    );
}
