//! Contrats du mode par vagues (ADR-006), périmètre `@qa-reviewer`.
//!
//! Ces contrats verrouillent les trois propriétés dont dépend l'intégration
//! d'une vague : une base de diff configurable pour les branches de ticket,
//! un contrôle effectif des branches `integ/*` par la CI, et l'unicité de la
//! source des étapes de `gate.sh`. Aucun compteur n'est recopié ici : les
//! libellés appartiennent aux scripts.

const PERIMETRE: &str = include_str!("../scripts/check-perimeter.sh");
const INTEGRITE: &str = include_str!("../scripts/check-branch-integrity.sh");
const GATE: &str = include_str!("../scripts/gate.sh");
const WAVE: &str = include_str!("../.opencode/commands/wave.md");

#[test]
fn base_de_diff_configurable_dans_les_deux_garde_fous() {
    assert!(
        PERIMETRE.contains(r#"DIFF_BASE="${GBA_DIFF_BASE:-origin/main}""#),
        "check-perimeter.sh doit lire GBA_DIFF_BASE avec origin/main par défaut"
    );
    assert!(
        INTEGRITE.contains(r#"DIFF_BASE="${GBA_DIFF_BASE:-origin/main}""#),
        "check-branch-integrity.sh doit lire GBA_DIFF_BASE avec origin/main par défaut"
    );
    assert!(
        PERIMETRE.contains(r#"git diff --name-only "$DIFF_BASE...HEAD""#),
        "check-perimeter.sh doit utiliser la base configurable pour son diff"
    );
    assert!(
        INTEGRITE.contains(r#"git diff "$DIFF_BASE...HEAD" -- tests/"#),
        "check-branch-integrity.sh doit utiliser la base configurable pour le diff des tests"
    );
}

#[test]
fn branches_integ_reellement_controlees() {
    assert!(
        PERIMETRE.contains(r#""$BRANCH_NAME" != integ/*"#),
        "check-perimeter.sh doit contrôler les branches integ/*"
    );
    assert!(
        INTEGRITE.contains(r#""$BRANCH_NAME" != integ/*"#),
        "check-branch-integrity.sh doit contrôler les branches integ/*"
    );
    assert!(
        PERIMETRE.contains("  integ/*)"),
        "la branche d'intégration ne doit pas être soumise à la déduction de rôle"
    );
}

#[test]
fn gate_garde_sa_source_unique_d_etapes() {
    for libelle in [
        "Formatage",
        "Analyse statique Clippy",
        "Compilation sans fonctionnalités par défaut",
        "Tests du workspace",
        "Intégrité des branches",
    ] {
        assert!(
            GATE.contains(libelle),
            "gate.sh doit conserver le contrôle « {libelle} »"
        );
    }
    assert!(
        GATE.contains("./scripts/check-branch-integrity.sh"),
        "le contrôle d'intégrité doit rester joué par gate.sh"
    );
    assert!(
        GATE.contains("Décompte calculé"),
        "le décompte des contrôles doit rester calculé par gate.sh, jamais recopié"
    );
}

#[test]
fn commande_wave_documente_les_deux_portes() {
    assert!(
        WAVE.contains("test/<vague>-contracts"),
        "la commande doit décrire la PR de contrats TDD"
    );
    assert!(
        WAVE.contains("integ/<vague>"),
        "la commande doit décrire la branche d'intégration"
    );
    assert!(
        WAVE.contains("merge-commit"),
        "la fusion finale sur main reste un merge-commit décidé par l'humain"
    );
}
