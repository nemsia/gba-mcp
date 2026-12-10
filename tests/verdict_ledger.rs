//! Spec exécutable de la **génération contrôlée du verdict 14 suites** (S2-20).
//!
//! Périmètre `@qa-reviewer`, étape 2 du pipeline (TDD piloté par specs) : cinq
//! contrats `#[ignore = "WIP"]` rédigés **avant** tout outillage. Aucune
//! assertion ne sera reformulée lors de la livraison ; seuls les `#[ignore]`
//! ciblés ont été retirés par la branche `arch/verdict-ledger`. Les cinq
//! contrats sont armés et verts depuis cette livraison.
//!
//! # Source unique et dérivation
//!
//! Le tableau avant/après, le `TOTAL` et le `PC final` n'existent que dans les
//! **deux sorties réelles** de `ref_mgba_suite` (`GBA_REF_ROMS=1`, ROMs
//! épinglées) :
//!
//! ```text
//! GBA_REF_ROMS=1 GBA_REF_MAX_STEPS=2000000000 \
//!   cargo test --release --test ref_mgba_suite ref_mgba_suite_demarre -- --ignored --nocapture
//! ```
//!
//! L'artefact canonique est la section `<!-- LEDGER:BEGIN/END -->` de
//! `tests/README.md` ; une PR y **renvoie par lien** sans recopier le tableau.
//! Les journaux utilisés ici sont **synthétiques** (suites `Alpha`/`Beta`,
//! valeurs distinctives) : aucun compteur matériel n'est écrit en dur dans ce
//! fichier, aucun score réel n'est inventé. Le format imite la sortie réelle :
//! lignes `| 2 | Timing tests | 1562/2020 |`, `TOTAL : …`,
//! `bilan : … PC final = 0x… (…)`.
//!
//! # Interface minimale proposée à `@architect` (à implémenter)
//!
//! ```text
//! python3 tests/tools/update_ledger.py --check \
//!     --verdict-avant <journal_avant> --verdict <journal_apres> \
//!     [--tests-log <journal_cargo>] --readme <artefact>
//! ```
//!
//! - sans `--check` : génération (déjà présente sur la base) ;
//! - avec `--check` : régénération depuis les deux journaux puis comparaison
//!   avec la section déjà commitée. Sortie `0` si conforme, `1` si divergence,
//!   `2` si usage invalide. Tout diagnostic est préfixé
//!   `<fichier>:<ligne> : <raison>` (nom de suite, `TOTAL`, `PC final` ou
//!   marqueur), jamais un `FAIL` muet. Le bloc des statuts de tests n'est
//!   comparé que si `--tests-log` est fourni.
//!
//! Marqueur de provenance, inséré dans la section générée :
//!
//! ```text
//! <!-- VERDICT:SHA256 <64 hex> -->
//! ```
//!
//! L'empreinte porte sur les **octets bruts** des deux journaux, dans l'ordre
//! avant puis après, avec longueur préfixée (pas de concaténation ambiguë) :
//!
//! ```text
//! sha256(b"verdict-ledger-v1\0" + len(avant).to_bytes(8,"big") + avant
//!        + len(apres).to_bytes(8,"big") + apres)
//! ```
//!
//! Aucune horloge, aucun chemin absolu, aucune valeur de score codée en dur :
//! deux exécutions avec les mêmes journaux produisent une sortie **octet pour
//! octet identique**. Un seul octet modifié dans un journal (même sans changer
//! une valeur parsée) change le marqueur.
//!
//! ```text
//! scripts/release_check.sh --verdict <journal_apres> \
//!     --verdict-avant <journal_avant> [--ledger <artefact>]
//! ```
//!
//! `--verdict` garde son sens actuel (journal après) ; `--verdict-avant` est
//! obligatoire dès que `--verdict` est fourni (sinon `chk_verdict` échoue :
//! l'authenticité ne peut pas être attestée). `--ledger` défaut :
//! `tests/README.md`. `chk_verdict` délègue à `update_ledger.py --check` et
//! imprime `verdict 14 suites consigné : FAIL (<fichier>:<ligne> : <raison>)`.
//!
//! # Contrats
//!
//! - **V1** — génération depuis deux journaux : chaque suite, le `TOTAL` et le
//!   `PC final` viennent du journal ; un journal sans `TOTAL` rend `UNKNOWN`.
//!   Ce comportement existait déjà dans `update_ledger.py` sur la base : V1
//!   pouvait donc être **vert en RED** à la rédaction et sert depuis la
//!   livraison de garde de non-régression.
//! - **V2** — mode contrôle : une valeur de suite, le `TOTAL` ou le `PC final`
//!   modifiés dans la section commitée sont refusés avec `fichier:ligne`.
//! - **V3** — provenance déterministe et sensible à un octet ; deux exécutions
//!   dans des répertoires différents sont identiques octet pour octet.
//! - **V4** — `release_check.sh --verdict` refuse un journal fabriqué (présence
//!   de `TOTAL`/`PC final`/lignes numérotées mais contradiction avec l'artefact)
//!   et un artefact dont le marqueur est absent ; le fichier valide passe.
//! - **V5** — anti-dérive : aucun ratio `X/X` dans la prose de la section
//!   générée, décompte `OK`/`FAIL`/`N/A (raison)` calculé, `gate.sh` et ses
//!   cinq commandes inchangés. La vérification des compteurs recopiés dans
//!   `docs/` reste à `check-doc-drift.sh` (PR #83) : ce test ne duplique **pas**
//!   son contrôle. V5 pouvait être **vert en RED** sur la base à la rédaction ;
//!   il sert depuis la livraison de garde de non-régression.
//!
//! Journal RED historique (non rejoué) :
//! `cargo test --test verdict_ledger -- --ignored --nocapture`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const BEGIN: &str = "<!-- LEDGER:BEGIN -->";
const END: &str = "<!-- LEDGER:END -->";
const MARQUEUR: &str = "<!-- VERDICT:SHA256 ";
const VERDICT_CHECK: &str = "verdict 14 suites consigné";

static SEQ: AtomicUsize = AtomicUsize::new(0);

/// Journaux synthétiques : valeurs distinctives, absentes du dépôt, pour que
/// toute valeur recopiée ou fabriquée soit immédiatement visible.
const JOURNAL_AVANT: &str = concat!(
    "| 1 | Suite Alpha tests | 41/50 |\n",
    "| 2 | Suite Beta tests | 7/9 |\n",
    "TOTAL : 48/59\n",
    "bilan : PC final = 0x0800ABCD (avant)\n",
);
const JOURNAL_APRES: &str = concat!(
    "| 1 | Suite Alpha tests | 43/50 |\n",
    "| 2 | Suite Beta tests | 8/9 |\n",
    "TOTAL : 51/59\n",
    "bilan : PC final = 0x0800EF01 (apres)\n",
);
const JOURNAL_SANS_TOTAL: &str = concat!(
    "| 1 | Suite Alpha tests | 43/50 |\n",
    "| 2 | Suite Beta tests | 8/9 |\n",
    "bilan : PC final = 0x0800EF01 (apres)\n",
);

/// Répertoire temporaire isolé par test (parallelisme de `cargo test`).
struct BacASable {
    racine: PathBuf,
}

impl BacASable {
    fn nouveau() -> Self {
        let racine = std::env::temp_dir().join(format!(
            "qa-verdict-ledger-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&racine).expect("création du bac à sable QA");
        Self { racine }
    }

    fn racine(&self) -> &Path {
        &self.racine
    }

    fn chemin(&self, nom: &str) -> PathBuf {
        self.racine.join(nom)
    }

    fn ecrire(&self, nom: &str, contenu: &str) -> PathBuf {
        let chemin = self.chemin(nom);
        fs::write(&chemin, contenu).expect("écriture du fixture QA");
        chemin
    }

    fn lire(&self, nom: &str) -> String {
        fs::read_to_string(self.chemin(nom)).expect("lecture du fixture QA")
    }
}

impl Drop for BacASable {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.racine);
    }
}

fn racine_depot() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn readme_vide(bac: &BacASable, nom: &str) -> PathBuf {
    bac.ecrire(nom, &format!("# ledger QA\n\n{BEGIN}\n\n{END}\n"))
}

fn journaux(bac: &BacASable) -> (PathBuf, PathBuf, PathBuf) {
    let avant = bac.ecrire("verdict-avant.log", JOURNAL_AVANT);
    let apres = bac.ecrire("verdict-apres.log", JOURNAL_APRES);
    let sans_total = bac.ecrire("verdict-sans-total.log", JOURNAL_SANS_TOTAL);
    (avant, apres, sans_total)
}

/// `--tests-log` vide : le générateur ne lance **pas** `cargo test` en sous-
/// processus et le test reste rapide, déterministe et indépendant des ROMs.
fn journal_cargo(bac: &BacASable) -> PathBuf {
    bac.ecrire("cargo.log", "")
}

fn generer(
    cwd: &Path,
    outil: &Path,
    avant: &Path,
    apres: &Path,
    readme: &Path,
    tests_log: &Path,
) -> Output {
    Command::new("python3")
        .arg(outil)
        .arg("--tests-log")
        .arg(tests_log)
        .arg("--verdict-avant")
        .arg(avant)
        .arg("--verdict")
        .arg(apres)
        .arg("--readme")
        .arg(readme)
        .current_dir(cwd)
        .output()
        .expect("lancement de update_ledger.py")
}

fn controler(
    cwd: &Path,
    outil: &Path,
    avant: &Path,
    apres: &Path,
    readme: &Path,
    tests_log: &Path,
) -> Output {
    Command::new("python3")
        .arg(outil)
        .arg("--check")
        .arg("--tests-log")
        .arg(tests_log)
        .arg("--verdict-avant")
        .arg(avant)
        .arg("--verdict")
        .arg(apres)
        .arg("--readme")
        .arg(readme)
        .current_dir(cwd)
        .output()
        .expect("lancement de update_ledger.py --check")
}

fn succes(sortie: Output, contexte: &str) {
    assert!(
        sortie.status.success(),
        "{contexte} : code {:?}, stdout={}, stderr={}",
        sortie.status.code(),
        String::from_utf8_lossy(&sortie.stdout),
        String::from_utf8_lossy(&sortie.stderr)
    );
}

fn texte_sortie(sortie: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&sortie.stdout),
        String::from_utf8_lossy(&sortie.stderr)
    )
}

fn compte(texte: &str, motif: &str) -> usize {
    texte.match_indices(motif).count()
}

fn numero_ligne(contenu: &str, motif: &str) -> usize {
    contenu
        .lines()
        .position(|ligne| ligne.contains(motif))
        .map(|indice| indice + 1)
        .unwrap_or(0)
}

/// Première référence `<motif>:<ligne>` trouvée dans la sortie d'un outil.
fn reference_dans(texte: &str, motif: &str) -> Option<String> {
    let aiguille = format!("{motif}:");
    let mut debut = 0;
    while let Some(position) = texte[debut..].find(&aiguille) {
        let apres = &texte[debut + position + aiguille.len()..];
        let chiffres: String = apres.chars().take_while(char::is_ascii_digit).collect();
        if !chiffres.is_empty() {
            return Some(format!("{motif}:{chiffres}"));
        }
        debut += position + aiguille.len();
    }
    None
}

fn reference_fichier_ligne(sortie: &Output, fichier: &Path) -> String {
    let texte = texte_sortie(sortie);
    let nom = fichier
        .file_name()
        .and_then(|partie| partie.to_str())
        .unwrap_or("fichier");
    let motifs = [fichier.to_string_lossy().into_owned(), nom.to_owned()];
    for motif in motifs {
        if let Some(reference) = reference_dans(&texte, &motif) {
            return reference;
        }
    }
    String::new()
}

fn empreinte(section: &str) -> Option<String> {
    for ligne in section.lines() {
        if let Some(reste) = ligne.strip_prefix(MARQUEUR) {
            if let Some(hex) = reste.strip_suffix(" -->") {
                return Some(hex.trim().to_owned());
            }
        }
    }
    None
}

fn lignes_verdict(section: &str) -> Vec<String> {
    section
        .lines()
        .skip_while(|ligne| !ligne.starts_with("### Verdict 14 suites"))
        .take_while(|ligne| ligne.trim() != END)
        .map(str::to_owned)
        .collect()
}

/// Nombre de ratios `X/X` (détection octet par octet, sans regex externe).
fn ratios(texte: &str) -> usize {
    let octets = texte.as_bytes();
    let mut compteur = 0;
    for indice in 0..octets.len() {
        if !octets[indice].is_ascii_digit() {
            continue;
        }
        if indice > 0 && octets[indice - 1].is_ascii_digit() {
            continue;
        }
        let mut fin = indice;
        while fin < octets.len() && octets[fin].is_ascii_digit() {
            fin += 1;
        }
        if fin + 1 < octets.len() && octets[fin] == b'/' && octets[fin + 1].is_ascii_digit() {
            compteur += 1;
        }
    }
    compteur
}

fn etat_check(sortie: &Output, nom: &str) -> String {
    for ligne in String::from_utf8_lossy(&sortie.stdout).lines() {
        if let Some((trouve, etat)) = ligne.split_once(" : ") {
            if trouve == nom {
                return etat
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_end_matches(',')
                    .to_owned();
            }
        }
    }
    String::new()
}

fn etats_check(sortie: &Output) -> Vec<String> {
    let mut etats = Vec::new();
    for ligne in String::from_utf8_lossy(&sortie.stdout).lines() {
        if ligne.starts_with("exécution read-only") || ligne.starts_with("Décompte calculé") {
            continue;
        }
        if let Some((_, etat)) = ligne.split_once(" : ") {
            let mot = etat.split_whitespace().next().unwrap_or("");
            if mot == "OK" || mot == "FAIL" || mot == "N/A" {
                etats.push(mot.to_owned());
            }
        }
    }
    etats
}

fn decompte(sortie: &Output) -> (usize, usize, usize) {
    for ligne in String::from_utf8_lossy(&sortie.stdout).lines() {
        let mots: Vec<&str> = ligne.split_whitespace().collect();
        if mots.first() == Some(&"Décompte") && mots.get(2) == Some(&":") && mots.len() >= 8 {
            return (
                mots[3].parse().unwrap_or(usize::MAX),
                mots[5].parse().unwrap_or(usize::MAX),
                mots[7].parse().unwrap_or(usize::MAX),
            );
        }
    }
    (usize::MAX, usize::MAX, usize::MAX)
}

fn release_check(cwd: &Path, args: &[&Path]) -> Output {
    Command::new(racine_depot().join("scripts/release_check.sh"))
        .args(args.iter().map(|arg| arg.as_os_str()))
        .current_dir(cwd)
        .output()
        .expect("lancement de scripts/release_check.sh")
}

/// Prépare un bac à sable où `gate.sh` est absent (les autres contrôles de
/// `release_check.sh` échouent vite) mais où l'outil de génération est
/// disponible : le test n'invoque jamais `cargo test` imbriqué.
fn bac_sable_release(bac: &BacASable) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    fs::create_dir_all(bac.chemin("scripts")).expect("création de scripts/");
    fs::create_dir_all(bac.chemin("tests/tools")).expect("création de tests/tools/");
    let outil = bac.chemin("tests/tools/update_ledger.py");
    fs::copy(racine_depot().join("tests/tools/update_ledger.py"), &outil)
        .expect("copie de update_ledger.py");
    let tests_log = bac.ecrire(
        "cargo-fixture.log",
        "Running tests/fixture.rs\ntest result: ok. 1 passed; 0 failed; 0 ignored\n",
    );
    bac.ecrire("tests/fixture.rs", "// fixture QA\n");
    let readme = readme_vide(bac, "tests/README.md");
    let (avant, apres, _) = journaux(bac);
    succes(
        generer(bac.racine(), &outil, &avant, &apres, &readme, &tests_log),
        "V4 : génération de l'artefact de référence",
    );
    (outil, avant, apres, readme)
}

// ============================================================================
// V1 — génération depuis deux journaux réels (sans valeur inventée)
// ============================================================================

#[test]
fn v1_generation_depuis_deux_journaux_sans_valeur_inventee() {
    let bac = BacASable::nouveau();
    let (avant, apres, sans_total) = journaux(&bac);
    let readme = readme_vide(&bac, "ledger.md");
    let tests_log = journal_cargo(&bac);
    let outil = racine_depot().join("tests/tools/update_ledger.py");

    // Gardes de valeur : outil lisible, journaux lisibles, marqueurs présents.
    assert!(outil.is_file(), "V1 : update_ledger.py doit être présent");
    assert!(
        avant.is_file() && apres.is_file(),
        "V1 : journaux illisibles"
    );
    let sortie = generer(&racine_depot(), &outil, &avant, &apres, &readme, &tests_log);
    succes(sortie, "V1 : génération");
    let section = bac.lire("ledger.md");
    assert!(
        section.contains(BEGIN) && section.contains(END),
        "V1 : marqueurs BEGIN/END absents de l'artefact généré"
    );
    let lignes = lignes_verdict(&section);
    assert!(!lignes.is_empty(), "V1 : bloc « Verdict 14 suites » absent");

    // Chaque valeur observable provient du journal correspondant.
    for attendu in [
        "| Suite Alpha tests | 41/50 | 43/50 |",
        "| Suite Beta tests | 7/9 | 8/9 |",
        "| **TOTAL** | 48/59 | 51/59 |",
        "| **PC final** | 0x0800ABCD | `0x0800EF01` |",
    ] {
        assert_eq!(
            lignes
                .iter()
                .filter(|ligne| ligne.as_str() == attendu)
                .count(),
            1,
            "V1 : ligne issue des journaux introuvable ou dupliquée : {attendu}"
        );
    }
    // Aucun score du dépôt ne peut être réinjecté « au hasard ».
    assert_eq!(
        compte(&section, "5910/7002"),
        0,
        "V1 : aucune valeur de score matériel ne doit être codée en dur"
    );

    // Un journal sans TOTAL donne UNKNOWN, jamais une valeur inventée.
    let readme_incomplet = readme_vide(&bac, "ledger-sans-total.md");
    succes(
        generer(
            &racine_depot(),
            &outil,
            &avant,
            &sans_total,
            &readme_incomplet,
            &tests_log,
        ),
        "V1 : génération avec journal sans TOTAL",
    );
    let incomplet = bac.lire("ledger-sans-total.md");
    assert_eq!(
        lignes_verdict(&incomplet)
            .iter()
            .filter(|ligne| ligne.as_str() == "| **TOTAL** | 48/59 | UNKNOWN |")
            .count(),
        1,
        "V1 : un journal sans TOTAL doit rendre UNKNOWN"
    );
}

// ============================================================================
// V2 — mode contrôle : divergence = fichier:ligne
// ============================================================================

#[test]
fn v2_controle_detecte_toute_divergence_avec_fichier_et_ligne() {
    let bac = BacASable::nouveau();
    let (avant, apres, _) = journaux(&bac);
    let readme = readme_vide(&bac, "ledger.md");
    let tests_log = journal_cargo(&bac);
    let outil = racine_depot().join("tests/tools/update_ledger.py");

    succes(
        generer(&racine_depot(), &outil, &avant, &apres, &readme, &tests_log),
        "V2 : génération de référence",
    );
    let conforme = bac.lire("ledger.md");
    assert!(
        conforme.contains("| Suite Alpha tests | 41/50 | 43/50 |"),
        "V2 : la section de référence doit être valide avant falsification"
    );

    // Falsification d'une valeur de suite : seul le texte change, le reste de
    // la section (TOTAL, PC final, marqueur le cas échéant) est intact.
    let faux = conforme.replace(
        "| Suite Alpha tests | 41/50 | 43/50 |",
        "| Suite Alpha tests | 41/50 | 99/50 |",
    );
    assert_ne!(
        faux, conforme,
        "V2 : la falsification doit modifier la section"
    );
    bac.ecrire("ledger.md", &faux);
    let ligne_suite = numero_ligne(&faux, "| Suite Alpha tests | 41/50 | 99/50 |");
    assert!(ligne_suite > 0, "V2 : ligne falsifiée introuvable");

    let sortie = controler(&racine_depot(), &outil, &avant, &apres, &readme, &tests_log);
    assert_eq!(
        reference_fichier_ligne(&sortie, &readme),
        format!("ledger.md:{ligne_suite}"),
        "V2 : le diagnostic doit nommer le fichier et la ligne fautive ; {}",
        texte_sortie(&sortie)
    );
    assert!(
        !sortie.status.success(),
        "V2 : --check doit refuser une valeur de suite falsifiée ; {}",
        texte_sortie(&sortie)
    );
    assert!(
        texte_sortie(&sortie).contains("Suite Alpha tests"),
        "V2 : le diagnostic doit nommer la divergence"
    );

    // TOTAL falsifié.
    let faux_total = conforme.replace(
        "| **TOTAL** | 48/59 | 51/59 |",
        "| **TOTAL** | 48/59 | 88/59 |",
    );
    assert_ne!(faux_total, conforme, "V2 : le TOTAL doit être modifié");
    bac.ecrire("ledger.md", &faux_total);
    let ligne_total = numero_ligne(&faux_total, "| **TOTAL** | 48/59 | 88/59 |");
    let sortie = controler(&racine_depot(), &outil, &avant, &apres, &readme, &tests_log);
    assert_eq!(
        reference_fichier_ligne(&sortie, &readme),
        format!("ledger.md:{ligne_total}"),
        "V2 : diagnostic fichier:ligne attendu pour le TOTAL ; {}",
        texte_sortie(&sortie)
    );
    assert!(
        !sortie.status.success(),
        "V2 : --check doit refuser un TOTAL falsifié ; {}",
        texte_sortie(&sortie)
    );

    // PC final falsifié.
    let faux_pc = conforme.replace(
        "| **PC final** | 0x0800ABCD | `0x0800EF01` |",
        "| **PC final** | 0x0800ABCD | `0x08000000` |",
    );
    assert_ne!(faux_pc, conforme, "V2 : le PC final doit être modifié");
    bac.ecrire("ledger.md", &faux_pc);
    let ligne_pc = numero_ligne(&faux_pc, "| **PC final** | 0x0800ABCD | `0x08000000` |");
    let sortie = controler(&racine_depot(), &outil, &avant, &apres, &readme, &tests_log);
    assert_eq!(
        reference_fichier_ligne(&sortie, &readme),
        format!("ledger.md:{ligne_pc}"),
        "V2 : diagnostic fichier:ligne attendu pour le PC final ; {}",
        texte_sortie(&sortie)
    );
    assert!(
        !sortie.status.success(),
        "V2 : --check doit refuser un PC final falsifié ; {}",
        texte_sortie(&sortie)
    );

    // Contrôle positif : la section d'origine doit passer --check.
    bac.ecrire("ledger.md", &conforme);
    succes(
        controler(&racine_depot(), &outil, &avant, &apres, &readme, &tests_log),
        "V2 : une section conforme doit passer --check",
    );
}

// ============================================================================
// V3 — provenance déterministe et sensible à un octet
// ============================================================================

#[test]
fn v3_provenance_deterministe_et_sensible_a_un_octet() {
    let bac = BacASable::nouveau();
    let (avant, apres, _) = journaux(&bac);
    let tests_log = journal_cargo(&bac);
    let outil = racine_depot().join("tests/tools/update_ledger.py");
    let premiere = readme_vide(&bac, "ledger-a.md");
    succes(
        generer(
            &racine_depot(),
            &outil,
            &avant,
            &apres,
            &premiere,
            &tests_log,
        ),
        "V3 : première génération",
    );
    let section_a = bac.lire("ledger-a.md");

    // Le marqueur doit exister et porter une empreinte SHA-256 complète.
    assert_eq!(
        empreinte(&section_a).map(|valeur| valeur.len()),
        Some(64),
        "V3 : marqueur `<!-- VERDICT:SHA256 <64 hex> -->` absent de la section générée"
    );

    // Deux exécutions, deux répertoires, mêmes journaux : octets identiques.
    let autre = BacASable::nouveau();
    let (avant_b, apres_b, _) = journaux(&autre);
    let deuxieme = readme_vide(&autre, "ledger-b.md");
    succes(
        generer(
            autre.racine(),
            &outil,
            &avant_b,
            &apres_b,
            &deuxieme,
            &journal_cargo(&autre),
        ),
        "V3 : seconde génération dans un autre répertoire",
    );
    let section_b = autre.lire("ledger-b.md");
    assert_eq!(
        section_a.as_bytes(),
        section_b.as_bytes(),
        "V3 : aucune horloge ni chemin absolu ne doit dépendre du répertoire"
    );
    assert_eq!(
        compte(&section_a, bac.racine().to_string_lossy().as_ref()),
        0,
        "V3 : aucun chemin absolu ne doit apparaître dans l'artefact"
    );

    // Un seul octet modifié dans un commentaire du journal après : les valeurs
    // parsées sont identiques, l'empreinte doit quand même changer, et le mode
    // contrôle doit refuser l'artefact.
    let modifie = bac.ecrire(
        "verdict-apres-un-octet.log",
        &JOURNAL_APRES.replace("(apres)", "(apres!)"),
    );
    assert_ne!(
        fs::read(&apres).expect("lecture du journal d'origine"),
        fs::read(&modifie).expect("lecture du journal modifié"),
        "V3 : le fixture doit différer d'exactement un octet"
    );
    let sortie_modifiee = generer(
        &racine_depot(),
        &outil,
        &avant,
        &modifie,
        &bac.chemin("ledger-modifie.md"),
        &tests_log,
    );
    succes(sortie_modifiee, "V3 : génération avec journal modifié");
    let empreinte_a = empreinte(&section_a);
    let empreinte_b = empreinte(&bac.lire("ledger-modifie.md"));
    assert_ne!(
        empreinte_a, empreinte_b,
        "V3 : l'empreinte doit couvrir les octets bruts des deux journaux"
    );

    let controle = controler(
        &racine_depot(),
        &outil,
        &avant,
        &modifie,
        &premiere,
        &tests_log,
    );
    assert!(
        !controle.status.success(),
        "V3 : --check doit refuser un artefact dont la provenance ne correspond pas ; {}",
        texte_sortie(&controle)
    );
}

// ============================================================================
// V4 — release_check.sh refuse un verdict fabriqué
// ============================================================================

#[test]
fn v4_release_check_refuse_un_verdict_fabrique() {
    let bac = BacASable::nouveau();
    let (_, avant, apres, artefact) = bac_sable_release(&bac);
    let fabrique = bac.ecrire(
        "verdict-fabrique.log",
        &JOURNAL_APRES.replace(
            "| 1 | Suite Alpha tests | 43/50 |",
            "| 1 | Suite Alpha tests | 99/50 |",
        ),
    );

    // Gardes de valeur : la composition du fichier falsifié imite exactement
    // ce que le contrôle superficiel de la base accepte (TOTAL, PC final,
    // deux lignes numérotées). Seules les valeurs sont contradictoires.
    let contenu_faux = bac.lire("verdict-fabrique.log");
    assert!(contenu_faux.contains("TOTAL"), "V4 : TOTAL absent");
    assert!(contenu_faux.contains("PC final"), "V4 : PC final absent");
    let lignes_numérotées = contenu_faux
        .lines()
        .filter(|ligne| {
            ligne
                .trim_start()
                .strip_prefix('|')
                .and_then(|reste| reste.trim_start().chars().next())
                .is_some_and(|c| c.is_ascii_digit())
        })
        .count();
    assert!(
        lignes_numérotées >= 2,
        "V4 : le fichier fabriqué doit satisfaire le contrôle de présence"
    );
    // Appel compatible avec la base : un verdict fabriqué ne doit jamais être
    // validé, même sans les journaux source (authenticité non prouvée = FAIL).
    let sortie_seule = release_check(bac.racine(), &[Path::new("--verdict"), &fabrique]);
    assert_eq!(
        etat_check(&sortie_seule, VERDICT_CHECK),
        "FAIL",
        "V4 : le contrôle « verdict 14 suites consigné » valide un tableau fabriqué ; {}",
        texte_sortie(&sortie_seule)
    );
    assert!(
        empreinte(&bac.lire("tests/README.md")).is_some(),
        "V4 : l'artefact de référence doit porter un marqueur de provenance"
    );

    // Interface complète : le diagnostic doit nommer le check, le fichier et
    // la ligne de l'artefact contradictoire.
    let avant_arg = Path::new("--verdict-avant");
    let verdict_arg = Path::new("--verdict");
    let complet = release_check(bac.racine(), &[verdict_arg, &fabrique, avant_arg, &avant]);
    assert_eq!(
        etat_check(&complet, VERDICT_CHECK),
        "FAIL",
        "V4 : le contrôle doit échouer sur des valeurs contradictoires ; {}",
        texte_sortie(&complet)
    );
    let ligne_artefact = numero_ligne(
        &bac.lire("tests/README.md"),
        "| Suite Alpha tests | 41/50 | 43/50 |",
    );
    assert!(ligne_artefact > 0, "V4 : ligne de l'artefact introuvable");
    assert_eq!(
        reference_fichier_ligne(&complet, &artefact),
        format!("README.md:{ligne_artefact}"),
        "V4 : le diagnostic doit nommer fichier:ligne ; {}",
        texte_sortie(&complet)
    );

    // Le fichier généré, lui, passe le contrôle.
    let valide = release_check(bac.racine(), &[verdict_arg, &apres, avant_arg, &avant]);
    assert_eq!(
        etat_check(&valide, VERDICT_CHECK),
        "OK",
        "V4 : le verdict issu des journaux doit être accepté ; {}",
        texte_sortie(&valide)
    );

    // Marqueur absent de l'artefact : le contrôle doit échouer aussi.
    let artefact_sans_marqueur = bac.lire("tests/README.md");
    let sans_marqueur = artefact_sans_marqueur
        .lines()
        .filter(|ligne| !ligne.starts_with(MARQUEUR))
        .collect::<Vec<_>>()
        .join("\n");
    assert_ne!(
        sans_marqueur, artefact_sans_marqueur,
        "V4 : le marqueur doit être retiré pour le scénario négatif"
    );
    bac.ecrire("tests/README.md", &format!("{sans_marqueur}\n"));
    let sans = release_check(bac.racine(), &[verdict_arg, &apres, avant_arg, &avant]);
    assert_eq!(
        etat_check(&sans, VERDICT_CHECK),
        "FAIL",
        "V4 : un artefact sans marqueur de provenance doit être refusé ; {}",
        texte_sortie(&sans)
    );
}

// ============================================================================
// V5 — non-régression anti-dérive
// ============================================================================

#[test]
fn v5_anti_derive_compteurs_et_decompte_calcule() {
    let bac = BacASable::nouveau();
    let (avant, apres, _) = journaux(&bac);
    let tests_log = journal_cargo(&bac);
    let readme = readme_vide(&bac, "ledger.md");
    let outil = racine_depot().join("tests/tools/update_ledger.py");
    succes(
        generer(&racine_depot(), &outil, &avant, &apres, &readme, &tests_log),
        "V5 : génération",
    );
    let section = bac.lire("ledger.md");

    // La prose de procédure ne contient aucun compteur : les seuls ratios sont
    // ceux du tableau, issus des journaux (contrôle 1 de check-doc-drift.sh non
    // dupliqué ici : il porte sur docs/ et .opencode/commands/).
    let prose: String = section
        .lines()
        .take_while(|ligne| !ligne.starts_with("| Test | Statut |"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        ratios(&prose),
        0,
        "V5 : aucun compteur X/X codé en dur dans la prose générée"
    );

    // Affichage nominal + décompte calculé, sans attendre de nombre précis.
    let sortie = release_check(bac.racine(), &[Path::new("--verdict"), &apres]);
    let etats = etats_check(&sortie);
    assert!(
        !etats.is_empty(),
        "V5 : chaque contrôle doit être affiché avec son état ; {}",
        texte_sortie(&sortie)
    );
    let (ok, fail, na) = decompte(&sortie);
    assert_eq!(
        (
            etats.iter().filter(|etat| etat.as_str() == "OK").count(),
            etats.iter().filter(|etat| etat.as_str() == "FAIL").count(),
            etats.iter().filter(|etat| etat.as_str() == "N/A").count()
        ),
        (ok, fail, na),
        "V5 : le décompte doit être calculé, jamais codé en dur ; {}",
        texte_sortie(&sortie)
    );
    assert_eq!(
        etats.len(),
        ok + fail + na,
        "V5 : tous les contrôles doivent être comptabilisés ; {}",
        texte_sortie(&sortie)
    );

    // gate.sh reste la source unique des cinq commandes de code.
    let gate = fs::read_to_string(racine_depot().join("scripts/gate.sh"))
        .expect("lecture de scripts/gate.sh");
    assert_eq!(
        compte(&gate, "check \""),
        5,
        "V5 : gate.sh et ses cinq commandes doivent rester inchangés"
    );
}
