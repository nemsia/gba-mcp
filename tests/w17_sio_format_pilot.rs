//! Pilote compilable du validateur de trace SIO externe (W17-03).
//!
//! Le module `tests/tools/sio_trace_format.rs` est inclus en lecture seule :
//! sans ce pilote, Cargo ne compilerait jamais le validateur livré et les
//! contrats textuels seuls ne garantiraient pas son interface (finding F3).
//!
//! Toutes les lignes sont **synthétiques et en mémoire** : aucune ROM, aucun
//! BIOS, aucune valeur d'oracle ni aucun verdict n'est lu. La provenance est
//! construite localement : aucune variable d'environnement n'est exigée.
//! Le chemin absent de `GBA_SIO_TRACE` est exercé sans muter l'environnement :
//! le mapping d'erreur est testé directement, et l'appel réel reste facultatif.
//! Aucune assertion existante n'est modifiée, aucun `#[ignore]` n'est ajouté.

#[path = "tools/sio_trace_format.rs"]
mod sio_trace_format;

use sio_trace_format::{ErreurFormatTrace, ProvenanceTrace, valider_ligne, valider_trace};

/// Provenance externe synthétique : un chemin en mémoire, jamais un fichier.
fn provenance() -> ProvenanceTrace {
    ProvenanceTrace::Externe {
        chemin: "trace-en-memoire.jsonl".to_string(),
    }
}

#[test]
fn ligne_valide_porte_les_champs_materiels_et_la_provenance() {
    let resultat = valider_ligne(
        r#"{"pc":"0x0800","mnemonic":"ADDS","cycles":1}"#,
        1,
        &provenance(),
    );
    assert!(
        matches!(
            resultat,
            Ok(entree)
                if entree.pc == 0x0800
                    && entree.mnemonic == "adds"
                    && entree.cycles == 1
                    && entree.provenance == provenance()
        ),
        "une ligne complète doit être acceptée avec le mnémonique en minuscules"
    );
}

#[test]
fn champ_absent_est_refuse_en_le_nommant() {
    assert!(matches!(
        valider_ligne(r#"{"mnemonic":"nop","cycles":1}"#, 7, &provenance()),
        Err(ErreurFormatTrace::ChampManquant(7, "pc"))
    ));
    assert!(matches!(
        valider_ligne(r#"{"pc":1,"cycles":1}"#, 8, &provenance()),
        Err(ErreurFormatTrace::ChampManquant(8, "mnemonic"))
    ));
    assert!(matches!(
        valider_ligne(r#"{"pc":1,"mnemonic":"nop"}"#, 9, &provenance()),
        Err(ErreurFormatTrace::ChampManquant(9, "cycles"))
    ));
}

#[test]
fn ligne_mal_formee_est_refuse_sans_paniquer() {
    assert!(matches!(
        valider_ligne("pas du json", 4, &provenance()),
        Err(ErreurFormatTrace::LigneInvalide(4))
    ));
    assert!(matches!(
        valider_ligne("   ", 5, &provenance()),
        Err(ErreurFormatTrace::LigneInvalide(5))
    ));
}

#[test]
fn valeur_hors_domaine_est_refusee_en_nommant_le_champ() {
    assert!(matches!(
        valider_ligne(r#"{"pc":-1,"mnemonic":"nop","cycles":1}"#, 8, &provenance()),
        Err(ErreurFormatTrace::ValeurInvalide(8, "pc"))
    ));
    assert!(matches!(
        valider_ligne(r#"{"pc":1,"mnemonic":"","cycles":1}"#, 9, &provenance()),
        Err(ErreurFormatTrace::ValeurInvalide(9, "mnemonic"))
    ));
}

/// Une trace complète est parcourue sans comparaison : les lignes blanches
/// sont ignorées, la casse du mnémonique est basse et chaque entrée garde sa
/// provenance possédée.
#[test]
fn trace_valide_ignore_les_lignes_vides_et_conserve_la_provenance() {
    let contenu = concat!(
        "\n",
        r#"{"pc":"0x0800","mnemonic":"ADDS","cycles":1}"#,
        "\n   \t\n",
        r#"{"pc":2052,"mnemonic":"NOP","cycles":1}"#,
        "\n\n"
    );
    assert!(
        matches!(
            valider_trace(contenu, &provenance()),
            Ok(ref entrees)
                if entrees.len() == 2
                    && entrees.first().is_some_and(|entree| {
                        entree.pc == 0x0800
                            && entree.mnemonic == "adds"
                            && entree.cycles == 1
                            && entree.provenance == provenance()
                    })
                    && entrees.get(1).is_some_and(|entree| {
                        entree.pc == 2052
                            && entree.mnemonic == "nop"
                            && entree.cycles == 1
                            && entree.provenance == provenance()
                    })
        ),
        "une trace valide ne doit retenir que ses lignes matérielles complètes"
    );
}

/// Une trace uniquement blanche ne produit aucune entrée, sans exiger de ROM
/// ni de variable d'environnement.
#[test]
fn trace_uniquement_vide_est_sans_entree_sans_paniquer() {
    assert!(
        matches!(valider_trace("\n  \n\t\n", &provenance()), Ok(entrees) if entrees.is_empty()),
        "les lignes vides sont ignorées, sans aucune entrée fabriquée"
    );
}

/// La numérotation du fichier externe est conservée dans le diagnostic, y
/// compris pour une ligne incomplète ou invalide.
#[test]
fn trace_incomplete_est_refusee_en_nommant_la_ligne() {
    assert!(matches!(
        valider_trace(
            concat!(
                r#"{"pc":1,"mnemonic":"nop","cycles":1}"#,
                "\n   \n",
                r#"{"pc":2,"cycles":1}"#,
                "\n"
            ),
            &provenance()
        ),
        Err(ErreurFormatTrace::ChampManquant(3, "mnemonic"))
    ));
    assert!(matches!(
        valider_trace(
            concat!(
                r#"{"pc":1,"mnemonic":"nop","cycles":1}"#,
                "\n",
                "pas du json\n"
            ),
            &provenance()
        ),
        Err(ErreurFormatTrace::LigneInvalide(2))
    ));
}

/// Le chemin absent de `GBA_SIO_TRACE` est testé sans mutation de
/// l'environnement : le mapping de `VarError::NotPresent` reste déterministe.
#[test]
fn provenance_trace_absente_est_refusee_sans_paniquer() {
    assert!(matches!(
        ProvenanceTrace::depuis_valeur(Err(std::env::VarError::NotPresent)),
        Err(ErreurFormatTrace::TraceAbsente)
    ));
}

/// L'appel réel reste exercé sans imposer la présence ni l'absence de la
/// variable : les deux issues sont vérifiées selon l'environnement courant,
/// exactement comme dans le pilote W16-02.
#[test]
fn provenance_depuis_environnement_reste_facultative() {
    let provenance = ProvenanceTrace::depuis_environnement();
    if std::env::var_os("GBA_SIO_TRACE").is_some() {
        assert!(
            matches!(&provenance, Ok(ProvenanceTrace::Externe { chemin }) if !chemin.is_empty()),
            "un chemin externe déclaré doit être accepté tel quel"
        );
    } else {
        assert!(
            matches!(provenance, Err(ErreurFormatTrace::TraceAbsente)),
            "sans GBA_SIO_TRACE, le validateur ne doit exiger aucun fichier externe"
        );
    }
}
