//! Contrat W18-05 — fuite préexistante du harnais de mesure SIO.
//!
//! Périmètre strict `@qa-reviewer` : ce fichier nouveau et la correction
//! ciblée de `tests/tools/sio_diff.rs`. Aucun `crates/*`, aucun autre test,
//! aucun document, script, manifeste ni LEDGER n'est touché.
//!
//! Le réaudit W17 a relevé une allocation conservée sans borne lors du
//! chargement d'une grande trace externe. Le correctif remplace cette
//! conservation par un internant borné : chaque mnémonique distinct est
//! possédé une seule fois par un emplacement statique, réutilisé ensuite,
//! et un dépassement de capacité est une erreur explicite. L'interface
//! publique exercée par `tests/w16_sio_pilot.rs` reste la même.
//!
//! Contrat **armé** : aucun test ignoré. Il vérifie l'absence d'appel à
//! `leak` dans les outils de test, la présence de l'internant borné, la
//! compatibilité de compilation avec le pilote W16 et le comportement
//! borné à l'exécution. Aucune ROM ni BIOS n'est lu (ADR-003) : seules des
//! sources de `tests/` et des chaînes synthétiques sont consultées. Aucune
//! valeur d'oracle, aucun score, aucun verdict et aucun special-casing de
//! suite ou de PC ne sont introduits ici.

#[path = "tools/sio_diff.rs"]
mod sio_diff;

use std::path::{Path, PathBuf};

use gba_cpu::InstructionObservation;

fn chemin(relatif: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif)
}

/// Lecture sans panique : un fichier absent devient une chaîne vide, ce qui
/// fait échouer l'assertion concernée avec un diagnostic explicite.
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(chemin(relatif)).unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : seuls les
/// usages réels du code sont vérifiés (modèle `tests/w16_sio_diff.rs`).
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

/// Identifiant entier dans une portion de code (découpage sur les
/// non-alphanumériques), sans expression régulière.
fn a_identifiant(code: &str, identifiant: &str) -> bool {
    code.split(|caractere: char| !caractere.is_ascii_alphanumeric() && caractere != '_')
        .any(|mot| mot == identifiant)
}

#[test]
fn aucun_leak_dans_les_outils_de_test() {
    let fichiers: Vec<PathBuf> = std::fs::read_dir(chemin("tests/tools"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entree| entree.path())
        .filter(|fichier| fichier.extension().and_then(|ext| ext.to_str()) == Some("rs"))
        .collect();

    assert!(
        fichiers
            .iter()
            .any(|fichier| fichier.ends_with("sio_diff.rs")),
        "le harnais SIO doit être présent dans tests/tools/"
    );

    for fichier in &fichiers {
        let code = sans_commentaires(&std::fs::read_to_string(fichier).unwrap_or_default());
        assert!(
            !a_identifiant(&code, "leak"),
            "aucun appel à leak() ne doit subsister dans {} : la trace externe doit rester bornée",
            fichier.display()
        );
    }

    let harnais = sans_commentaires(&lire("tests/tools/sio_diff.rs"));
    assert!(
        a_identifiant(&harnais, "OnceLock") && a_identifiant(&harnais, "CAPACITE_INTERNANT"),
        "le chargement de trace doit passer par un internant borné, sans allocation non bornée"
    );
}

/// Type-check générique de la signature utilisée par le pilote W16, sans
/// construire de bus : le corps est vérifié même si cette fonction n'est pas
/// appelée. Aucune dépendance ni aucun cycle ajouté.
#[allow(dead_code)]
fn compile_collecte_w16<B: gba_core::Bus>(
    cpu: &mut gba_cpu::Cpu<B>,
    nombre_pas: usize,
) -> Vec<InstructionObservation> {
    sio_diff::collecter_observations(cpu, nombre_pas)
}

fn est_trace_absente(erreur: &sio_diff::ErreurTrace) -> bool {
    matches!(erreur, sio_diff::ErreurTrace::TraceAbsente)
}

#[test]
fn interface_du_pilote_w16_reste_compilable() {
    let charger: fn() -> Result<Vec<InstructionObservation>, sio_diff::ErreurTrace> =
        sio_diff::charger_trace_reference;
    let comparer: fn(
        &[InstructionObservation],
        &[InstructionObservation],
    ) -> Option<sio_diff::DivergenceSio> = sio_diff::premiere_divergence;
    let _ = (charger, comparer);

    let observe = InstructionObservation {
        pc: 0x0100,
        mnemonic: "nop",
        cycles: 1,
    };
    let ecart = sio_diff::DivergenceSio {
        rang: 1,
        observe,
        reference: observe,
    };
    assert_eq!(ecart.rang, 1);
    assert_eq!(ecart.observe, observe);
    assert_eq!(ecart.reference, observe);
    assert!(est_trace_absente(&sio_diff::ErreurTrace::TraceAbsente));

    let pilote = sans_commentaires(&lire("tests/w16_sio_pilot.rs"));
    for api in [
        "tools/sio_diff.rs",
        "premiere_divergence",
        "charger_trace_reference",
        "TraceAbsente",
    ] {
        assert!(
            pilote.contains(api),
            "le pilote W16 doit continuer à exercer « {api} » : son interface ne doit pas changer"
        );
    }
}

#[test]
fn internant_borne_reutilise_sans_croissance_sans_limite() {
    let premier = sio_diff::interner_mnemonic("w18_contrat_reuse");
    let second = sio_diff::interner_mnemonic("w18_contrat_reuse");
    assert_eq!(premier, Some("w18_contrat_reuse"));
    assert_eq!(second, premier);
    if let (Some(premier), Some(second)) = (premier, second) {
        assert!(
            std::ptr::eq(premier.as_ptr(), second.as_ptr()),
            "un même mnémonique doit être interné une seule fois"
        );
    }

    // Une possession déjà prise, puis une par emplacement restant : la
    // capacité est atteinte sans dépassement.
    for rang in 1..sio_diff::CAPACITE_INTERNANT {
        let texte = format!("w18_contrat_{rang}");
        assert!(
            sio_diff::interner_mnemonic(&texte).is_some(),
            "l'internant doit accepter chaque mnémonique jusqu'à sa borne"
        );
    }
    assert!(
        sio_diff::interner_mnemonic("w18_contrat_debordement").is_none(),
        "au-delà de la borne, l'internant doit refuser explicitement plutôt que d'allouer sans limite"
    );
}
