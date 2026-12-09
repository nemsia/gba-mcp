//! Contrats de traçabilité release/LEDGER — W17-04, périmètre `@qa-reviewer`.
//!
//! Quatre contrats en lecture seule figent l'unicité des sources de vérité de
//! la livraison : `scripts/gate.sh` pour les décomptes de portes,
//! `scripts/release_check.sh` pour le verdict release,
//! `tests/tools/update_ledger.py` pour le marqueur de provenance, l'unicité de
//! ce marqueur dans `tests/README.md`, et l'absence de compteur recopié ou de
//! mode de fusion écarté dans les documents normatifs (`docs/` hors
//! historique ADR/roadmap, `.opencode/commands/`).
//!
//! # Source et périmètre
//!
//! Aucun fichier n'est écrit, aucune commande n'est lancée, aucune ROM n'est
//! ouverte (ADR-003). Aucun `crates/*`, script, document, manifeste ni LEDGER
//! n'est modifié : le fichier ajouté est le seul de ce contrat. Ce verrou ne
//! remplace ni `gate.sh`, ni `release_check.sh`, ni `check-doc-drift.sh` — il
//! en relit les sources et en fige l'état attendu, sans dupliquer leurs
//! contrôles dans l'outillage.
//!
//! # Auto-vérification
//!
//! Les motifs proscrits sont assemblés à l'exécution à partir de fragments
//! disjoints ([`assembler`]) : le marqueur de provenance, le mode de fusion
//! écarté, les sondes WIP, le chemin des ROM et les ancres de score n'apparaissent
//! jamais littéralement dans ce fichier. Le quatrième contrat relit précisément
//! sa propre source et y applique les mêmes motifs : les recopier ferait échouer
//! le verrou sur lui-même.
//!
//! # État constaté sur la base
//!
//! Aucune des dérives visées n'est présente : il n'existe pas de lacune réelle
//! à faire échouer en rouge. Les quatre contrats sont donc des **gardes vertes**
//! de non-régression ; aucun échec n'est fabriqué. Le verdict 14 suites reste
//! mesuré et consigné par l'orchestrateur seul — aucune valeur n'est recopiée
//! dans une assertion.
//!
//! Exécution : `cargo test --test w17_release_contract`.

use std::fs;
use std::path::{Path, PathBuf};

/// Racine du dépôt : la crate racine porte les cibles transverses inspectées
/// (ADR-002) mais aucune logique d'émulation.
fn racine() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Lecture sans panique : un fichier absent rend une chaîne vide, ce qui fait
/// échouer l'assertion concernée avec un diagnostic explicite.
fn lire(relatif: &str) -> String {
    fs::read_to_string(racine().join(relatif)).unwrap_or_default()
}

/// Assemble un motif à partir de deux fragments : le motif complet n'existe
/// jamais dans le texte source, seulement en mémoire à l'exécution.
fn assembler(prefixe: &str, suffixe: &str) -> String {
    let mut motif = String::with_capacity(prefixe.len() + suffixe.len());
    motif.push_str(prefixe);
    motif.push_str(suffixe);
    motif
}

/// Motifs proscrits dans la source du verrou lui-même : le marqueur de
/// provenance et le mode de fusion écarté par la décision humaine.
fn motifs_proscrits() -> Vec<String> {
    vec![assembler("VERDICT", ":SHA256 "), assembler("squ", "ash")]
}

/// Garde 1 — `scripts/gate.sh` reste l'unique source des décomptes de portes :
/// cinq contrôles, un décompte calculé sans compteur littéral, et aucun
/// libellé recopié dans le gate de release qui le consomme.
#[test]
fn decomptes_calcules_et_gate_source_unique() {
    let gate = lire("scripts/gate.sh");
    let release = lire("scripts/release_check.sh");
    let drift = lire("scripts/check-doc-drift.sh");

    assert_eq!(
        gate.matches("check \"").count(),
        5,
        "gate.sh doit conserver ses cinq contrôles, source unique des étapes"
    );

    let etiquette = assembler("Décompte", " calculé");
    for (nom, source) in [
        ("scripts/gate.sh", gate.as_str()),
        ("scripts/release_check.sh", release.as_str()),
        ("scripts/check-doc-drift.sh", drift.as_str()),
    ] {
        let lignes_decompte: Vec<&str> = source
            .lines()
            .filter(|ligne| ligne.contains(etiquette.as_str()))
            .collect();
        assert!(
            !lignes_decompte.is_empty(),
            "{nom} doit afficher un décompte calculé"
        );
        for ligne in lignes_decompte {
            assert!(
                !ligne.chars().any(|caractere| caractere.is_ascii_digit()),
                "{nom} : le décompte ne doit jamais porter de compteur littéral : {ligne}"
            );
        }
    }

    assert!(
        release.contains("./scripts/gate.sh"),
        "le gate de release doit consommer gate.sh sans dupliquer ses contrôles"
    );
    for libelle in ["Formatage", "Analyse statique Clippy", "Tests du workspace"] {
        assert!(
            !release.contains(libelle),
            "release_check.sh ne doit pas recopier un libellé de gate.sh : {libelle}"
        );
    }
}

/// Garde 2 — le verdict release a une source unique : `release_check.sh`
/// délègue au générateur, aucun autre script ne duplique le contrôle, le
/// générateur calcule l'empreinte et le marqueur n'est émis que par lui, une
/// seule fois dans l'artefact canonique.
#[test]
fn verdict_et_marqueur_ont_une_source_unique() {
    let release = lire("scripts/release_check.sh");
    let gate = lire("scripts/gate.sh");
    let drift = lire("scripts/check-doc-drift.sh");
    let generateur = lire("tests/tools/update_ledger.py");
    let marqueur = assembler("VERDICT", ":SHA256 ");
    let delegation = assembler("update_ledger.py", " --check");

    assert!(
        release.contains(delegation.as_str()),
        "release_check.sh doit déléguer le contrôle de verdict au générateur"
    );
    for (nom, source) in [
        ("scripts/gate.sh", gate.as_str()),
        ("scripts/check-doc-drift.sh", drift.as_str()),
    ] {
        assert!(
            !source.contains(delegation.as_str()),
            "{nom} ne doit pas dupliquer le contrôle de verdict"
        );
    }
    for motif in ["| Suite | Avant | Après |", "**TOTAL**", "PC final"] {
        assert!(
            !release.contains(motif),
            "release_check.sh ne doit pas recopier le tableau de verdict : {motif}"
        );
    }
    assert!(
        generateur.contains(assembler("hashlib", ".sha256").as_str()),
        "le générateur doit calculer l'empreinte, jamais la recopier"
    );

    // Un seul émetteur parmi les scripts et outils versionnés.
    for relatif in [
        "scripts/gate.sh",
        "scripts/release_check.sh",
        "scripts/check-doc-drift.sh",
        "scripts/check-branch-integrity.sh",
        "scripts/check-perimeter.sh",
        "scripts/fetch-roms.sh",
        "tests/tools/sio_diff.rs",
        "tests/tools/update_ledger.py",
    ] {
        let occurrences = lire(relatif).matches(marqueur.as_str()).count();
        let attendu = usize::from(relatif == "tests/tools/update_ledger.py");
        assert_eq!(
            occurrences, attendu,
            "{relatif} : le marqueur de provenance appartient au seul générateur"
        );
    }

    // Une seule occurrence dans l'artefact canonique, bien formée, à l'intérieur
    // de la section générée — sans recopier la valeur de l'empreinte.
    let readme = lire("tests/README.md");
    assert_eq!(
        readme.matches(marqueur.as_str()).count(),
        1,
        "le marqueur de provenance doit exister une seule fois dans tests/README.md"
    );
    let position = match readme.find(marqueur.as_str()) {
        Some(position) => position,
        None => return,
    };
    let reste = readme.get(position + marqueur.len()..).unwrap_or("");
    let hex: String = reste
        .chars()
        .take_while(|caractere| caractere.is_ascii_hexdigit())
        .collect();
    assert_eq!(hex.len(), 64, "empreinte de provenance incomplète");
    let apres = reste.get(hex.len()..).unwrap_or("");
    assert!(
        apres.starts_with(" -->"),
        "marqueur de provenance non refermé"
    );

    let debut_bloc = "<!-- LEDGER:BEGIN -->";
    let fin_bloc = "<!-- LEDGER:END -->";
    assert!(
        readme.contains(debut_bloc) && readme.contains(fin_bloc),
        "marqueurs délimitant la section générée absents de tests/README.md"
    );
    let debut_position = readme.find(debut_bloc).unwrap_or(0);
    let fin_position = readme.find(fin_bloc).unwrap_or(0);
    assert!(
        debut_position < position && position < fin_position,
        "le marqueur de provenance doit rester dans la section générée"
    );
}

/// Collection récursive des documents Markdown.
fn collecter_md(dossier: &Path, sortie: &mut Vec<PathBuf>) {
    let entrees = match fs::read_dir(dossier) {
        Ok(entrees) => entrees,
        Err(_) => return,
    };
    for entree in entrees.flatten() {
        let chemin = entree.path();
        if chemin.is_dir() {
            // L'historique consigne des mesures datées : exclu du balayage,
            // exactement comme dans scripts/check-doc-drift.sh.
            let nom = chemin
                .file_name()
                .and_then(|nom| nom.to_str())
                .unwrap_or("");
            if nom == "adr" || nom == "roadmap" {
                continue;
            }
            collecter_md(&chemin, sortie);
        } else if chemin
            .extension()
            .is_some_and(|extension| extension == "md")
        {
            sortie.push(chemin);
        }
    }
}

/// `(chemin relatif, contenu)` des documents normatifs : `docs/` hors
/// `architecture/adr/` et `roadmap/`, plus `.opencode/commands/`.
fn documents_normatifs() -> Vec<(String, String)> {
    let base = racine();
    let mut chemins = Vec::new();
    collecter_md(&base.join("docs"), &mut chemins);
    collecter_md(&base.join(".opencode/commands"), &mut chemins);
    chemins.sort();
    let mut documents = Vec::new();
    for chemin in chemins {
        let relatif = chemin
            .strip_prefix(&base)
            .unwrap_or(&chemin)
            .to_string_lossy()
            .into_owned();
        if let Ok(contenu) = fs::read_to_string(&chemin) {
            documents.push((relatif, contenu));
        }
    }
    documents
}

/// Détecte un ratio `N / M` (espaces tolérés), sans expression régulière ni
/// dépendance externe.
fn a_un_ratio(ligne: &str) -> bool {
    let octets = ligne.as_bytes();
    let mut index = 0;
    while index < octets.len() {
        if !octets[index].is_ascii_digit() {
            index += 1;
            continue;
        }
        while index < octets.len() && octets[index].is_ascii_digit() {
            index += 1;
        }
        let mut curseur = index;
        while curseur < octets.len() && matches!(octets[curseur], b' ' | b'\t') {
            curseur += 1;
        }
        if curseur < octets.len() && octets[curseur] == b'/' {
            curseur += 1;
            while curseur < octets.len() && matches!(octets[curseur], b' ' | b'\t') {
                curseur += 1;
            }
            if curseur < octets.len() && octets[curseur].is_ascii_digit() {
                return true;
            }
        }
    }
    false
}

/// Garde 3 — aucun compteur recopié près d'un libellé de contrôle dans les
/// documents normatifs, et aucune mention du mode de fusion écarté. La source
/// normative reste `scripts/check-doc-drift.sh` : ce contrat en relit les
/// entrées en lecture seule, il ne remplace pas le script.
#[test]
fn docs_normatifs_sans_compteur_ni_mode_de_fusion_ecarte() {
    let mode_ecarte = assembler("squ", "ash");
    let libelles = [
        assembler("ga", "te"),
        assembler("ch", "eck"),
        assembler("v", "érif"),
    ];
    let documents = documents_normatifs();
    assert!(
        documents.len() >= 8,
        "balayage normatif incomplet : seulement {} document(s) lu(s)",
        documents.len()
    );

    let mut rapport: Vec<String> = Vec::new();
    for (nom, contenu) in &documents {
        let lignes: Vec<&str> = contenu.lines().collect();
        for (indice, ligne) in lignes.iter().enumerate() {
            if ligne.to_lowercase().contains(mode_ecarte.as_str()) {
                rapport.push(format!("{nom}:{}", indice + 1));
                continue;
            }
            if !a_un_ratio(ligne) {
                continue;
            }
            let debut = indice.saturating_sub(1);
            let fin = (indice + 2).min(lignes.len());
            let voisinage = lignes[debut..fin].join("\n").to_lowercase();
            if libelles
                .iter()
                .any(|libelle| voisinage.contains(libelle.as_str()))
            {
                rapport.push(format!("{nom}:{}", indice + 1));
            }
        }
    }
    assert!(
        rapport.is_empty(),
        "dérive doc ↔ code (compteur près d'un libellé de contrôle ou mode de fusion écarté) : {rapport:?}"
    );
}

/// Garde 4 — le verrou s'applique à sa propre source : aucun motif proscrit
/// n'est recopié littéralement, aucune sonde WIP n'est ajoutée, aucune ROM
/// n'est lue et aucune valeur de verdict n'est figée dans une assertion.
#[test]
fn verrou_sautoverifie_sans_motif_recopie() {
    let source = lire("tests/w17_release_contract.rs");
    assert!(
        !source.is_empty(),
        "verrou illisible : autovérification impossible"
    );
    for motif in motifs_proscrits() {
        assert!(
            !source.contains(motif.as_str()),
            "motif proscrit recopié dans le verrou lui-même"
        );
    }
    for motif in [
        assembler("#[ign", "ore"),
        assembler("rom", "s/"),
        assembler("60", "28"),
        assembler("69", "98"),
    ] {
        assert!(
            !source.contains(motif.as_str()),
            "motif proscrit recopié dans le verrou lui-même"
        );
    }
}
