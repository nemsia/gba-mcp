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

/// Jeu de contrats W12 (support garde-fous) : un diff volumineux contenant un
/// motif interdit doit être refusé. Aujourd'hui les tests `printf … | grep -q`
/// des deux scripts sont *fail-open* : `grep -q` ferme le tube dès le premier
/// motif, `printf` meurt de SIGPIPE (141) et `pipefail` fait prendre la branche
/// « pas d'erreur » au `if`. Le dépôt jetable est construit à l'exécution :
/// aucune fixture n'est versionnée hors de `tests/`, aucun script n'est modifié.
#[derive(Debug)]
struct NettoyageDiff(std::path::PathBuf);

impl Drop for NettoyageDiff {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn git_sans_echec(racine: &std::path::Path, arguments: &[&str]) -> bool {
    std::process::Command::new("git")
        .args(arguments)
        .current_dir(racine)
        .status()
        .is_ok_and(|etat| etat.success())
}

/// Assez volumineux pour que `grep -q` quitte avant la fin de l'écriture :
/// c'est précisément la condition du SIGPIPE. Le motif est placé en tête.
fn diff_avec_motif_interdit(motif: &str) -> String {
    let mut contenu = String::from(motif);
    contenu.reserve(400_000);
    for index in 0..12_000 {
        contenu.push_str(&format!("const remplissage_{index}: u32 = {index};\n"));
    }
    contenu
}

#[test]
fn garde_fous_refusent_un_gros_diff_avec_motif_interdit() {
    let racine = std::env::temp_dir().join(format!("gba-w12-garde-fous-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&racine);
    let _nettoyage = NettoyageDiff(racine.clone());

    let ecrire = |relatif: &str, contenu: &str| -> bool {
        let chemin = racine.join(relatif);
        if let Some(dossier) = chemin.parent() {
            if std::fs::create_dir_all(dossier).is_err() {
                return false;
            }
        }
        std::fs::write(chemin, contenu).is_ok()
    };

    assert!(
        ecrire("scripts/check-branch-integrity.sh", INTEGRITE),
        "prérequis : le script d'intégrité doit être installé dans le dépôt jetable"
    );
    assert!(
        ecrire("scripts/check-perimeter.sh", PERIMETRE),
        "prérequis : le script de périmètre doit être installé dans le dépôt jetable"
    );
    // Déclaré sur une seule ligne : `check-perimeter.sh` n'extrait que la
    // ligne `perimeter:` du frontmatter.
    assert!(
        ecrire(
            ".opencode/agents/dev-mcp.md",
            "perimeter: \"crates/gba-mcp/\" \"tests/\"\n"
        ),
        "prérequis : la fiche de rôle doit être installée dans le dépôt jetable"
    );
    assert!(ecrire("README.md", "base\n"), "prérequis : dépôt jetable");

    assert!(
        git_sans_echec(&racine, &["init", "-q", "-b", "feat/mcp-garde-fou"]),
        "prérequis : initialisation d'une branche feat/ contrôlée"
    );
    assert!(git_sans_echec(&racine, &["add", "-A"]), "prérequis : index");
    assert!(
        git_sans_echec(
            &racine,
            &[
                "-c",
                "user.name=qa",
                "-c",
                "user.email=qa@example.invalid",
                "commit",
                "-qm",
                "base",
            ]
        ),
        "prérequis : commit de base"
    );

    let revision = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(&racine)
        .output();
    let Ok(sortie_revision) = revision else {
        return;
    };
    assert!(
        sortie_revision.status.success(),
        "prérequis : lecture de la révision de base"
    );
    let base = String::from_utf8_lossy(&sortie_revision.stdout)
        .trim()
        .to_owned();
    assert!(!base.is_empty(), "prérequis : révision de base non vide");

    // Interdit n°1 : définition de calibration dans crates/ (intégrité).
    // Interdit n°2 : ajout de #[ignore] dans tests/ (intégrité et périmètre).
    let crates_avec_calibration =
        diff_avec_motif_interdit("const calibration_empirique: u32 = 1;\n");
    let tests_avec_ignore = diff_avec_motif_interdit("#[ignore = \"WIP\"]\nfn faux() {}\n");
    for (nom, contenu, motif) in [
        (
            "crates/gba-mcp/src/faux.rs",
            &crates_avec_calibration,
            "calibration_empirique",
        ),
        ("tests/faux_gros_diff.rs", &tests_avec_ignore, "#[ignore"),
    ] {
        assert!(
            contenu.len() > 65_536,
            "prérequis : le diff de {nom} doit dépasser la capacité du tube"
        );
        assert!(
            contenu.contains(motif),
            "prérequis : motif interdit dans {nom}"
        );
        assert!(ecrire(nom, contenu), "prérequis : écriture de {nom}");
    }

    assert!(git_sans_echec(&racine, &["add", "-A"]), "prérequis : index");
    assert!(
        git_sans_echec(
            &racine,
            &[
                "-c",
                "user.name=qa",
                "-c",
                "user.email=qa@example.invalid",
                "commit",
                "-qm",
                "gros diff avec motifs interdits",
            ]
        ),
        "prérequis : commit du diff interdit"
    );

    // Les deux résultats sont collectés avant toute assertion : le RED doit
    // documenter le fail-open des deux scripts, pas seulement du premier.
    let mut refus = Vec::new();
    let mut detail = Vec::new();
    for nom in ["check-branch-integrity.sh", "check-perimeter.sh"] {
        let execution = std::process::Command::new("bash")
            .arg(racine.join("scripts").join(nom))
            .current_dir(&racine)
            .env("GBA_DIFF_BASE", &base)
            // Le processus parent peut simuler `main` via GITHUB_HEAD_REF :
            // les garde-fous doivent lire la vraie branche du dépôt jetable.
            .env_remove("GITHUB_HEAD_REF")
            .output();
        let Ok(sortie) = execution else {
            return;
        };
        let journal = format!(
            "{}{}",
            String::from_utf8_lossy(&sortie.stdout),
            String::from_utf8_lossy(&sortie.stderr)
        );
        refus.push(!sortie.status.success() && journal.contains("ERREUR"));
        detail.push(format!(
            "{nom} : code {:?}, sortie : {journal}",
            sortie.status.code()
        ));
    }
    assert!(
        refus.iter().all(|accepte| *accepte),
        "les deux garde-fous doivent refuser et nommer le motif interdit ; constats :\n{}",
        detail.join("\n")
    );
}
