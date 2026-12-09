//! Verrou global anti-calage — W16-05, périmètre `@qa-reviewer`.
//!
//! Fichier nouveau et disjoint de tous les autres tests : aucune source de
//! `crates/*`, aucun autre test, aucun `docs/`, script, manifeste ni LEDGER
//! n'est modifié. Aucune ROM n'est ouverte à l'exécution (ADR-003) : les quatre
//! contrats lisent uniquement des sources texte, en lecture seule, et ne
//! lancent aucune commande.
//!
//! # Portée du balayage
//!
//! Contrairement aux verrous précédents, bornés à `gba-cpu` ou à quelques
//! fonctions, la détection porte sur **toutes** les sources `crates/**/*.rs`.
//! Les commentaires sont retirés au préalable : une prose qui décrit une
//! interdiction n'est pas une implémentation et ne doit pas déclencher le
//! verrou (modèle des contrats de non-dérivabilité précédents).
//!
//! Quatre familles de dérive sont traquées :
//!
//! 1. un ajout arithmétique de cycles et un décalage plat glissés dans le
//!    modèle matériel, ainsi qu'un helper de calibrage nommé ;
//! 2. une ancre de score (valeurs du verdict) ou une référence à la colonne
//!    d'oracle du fichier de la suite ;
//! 3. un traitement à part d'une ROM de test, du compteur de programme ou
//!    d'une touche, dès qu'il côtoie une grandeur temporelle ;
//! 4. la disparition des marqueurs immuables : table d'étapes `1S + nI` de
//!    `tests/cpu_halt_irq.rs`, section LEDGER et marqueur de provenance unique
//!    dans `tests/README.md`.
//!
//! # Auto-vérification
//!
//! Chaque motif interdit est assemblé à l'exécution à partir de fragments
//! disjoints ([`assembler`]) : aucun n'apparaît littéralement dans ce fichier.
//! Le quatrième contrat relit précisément ce fichier et y applique le même
//! balayage : recopier un motif ici ferait échouer le verrou sur sa propre
//! source. Aucune assertion existante n'est modifiée, aucun `#[ignore]` n'est
//! ajouté, aucun contrat d'ajustement ni gain de score n'est écrit ici.
//!
//! # État constaté sur la base
//!
//! Aucune des dérives ci-dessus n'est présente : il n'existe pas de lacune
//! réelle à faire échouer en rouge. Les quatre contrats sont donc des **gardes
//! vertes** de non-régression ; aucun échec n'est fabriqué. Le verdict 14
//! suites reste mesuré et consigné par l'orchestrateur seul — aucune valeur n'est
//! recopiée dans une assertion.
//!
//! Exécution : `cargo test --test w16_no_calage`.

use std::fs;
use std::path::{Path, PathBuf};

/// Racine du dépôt : la crate racine ne contient aucune logique d'émulation
/// (ADR-002) mais bien les cibles transverses que ce verrou inspecte.
fn racine() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Lecture sans panique : un fichier absent rend une chaîne vide, ce qui fait
/// échouer l'assertion concernée avec un diagnostic explicite.
fn lire(relatif: &str) -> String {
    fs::read_to_string(racine().join(relatif)).unwrap_or_default()
}

/// Retire les commentaires Rust en préservant les chaînes et les sauts de
/// ligne. Les `//` et `/* */` à l'intérieur d'un texte ne sont pas des
/// commentaires ; les faire disparaître donnerait un faux positif.
fn sans_commentaires(source: &str) -> String {
    let mut sortie = String::with_capacity(source.len());
    let mut caracteres = source.chars().peekable();
    let mut en_bloc = false;
    let mut en_ligne = false;
    let mut en_chaine = false;
    let mut echappement = false;

    while let Some(caractere) = caracteres.next() {
        let suivant = caracteres.peek().copied();
        if en_ligne {
            if caractere == '\n' {
                en_ligne = false;
                sortie.push('\n');
            }
            continue;
        }
        if en_bloc {
            if caractere == '*' && suivant == Some('/') {
                caracteres.next();
                en_bloc = false;
            } else if caractere == '\n' {
                sortie.push('\n');
            }
            continue;
        }
        if en_chaine {
            sortie.push(caractere);
            if echappement {
                echappement = false;
            } else if caractere == '\\' {
                echappement = true;
            } else if caractere == '"' {
                en_chaine = false;
            }
            continue;
        }
        if caractere == '/' && suivant == Some('/') {
            en_ligne = true;
            caracteres.next();
            continue;
        }
        if caractere == '/' && suivant == Some('*') {
            en_bloc = true;
            caracteres.next();
            continue;
        }
        if caractere == '"' {
            en_chaine = true;
        }
        sortie.push(caractere);
    }
    sortie
}

/// Assemble un motif interdit à partir de deux fragments : le motif complet
/// n'existe jamais dans le texte source, seulement en mémoire à l'exécution.
fn assembler(prefixe: &str, suffixe: &str) -> String {
    let mut motif = String::with_capacity(prefixe.len() + suffixe.len());
    motif.push_str(prefixe);
    motif.push_str(suffixe);
    motif
}

/// Motifs proscrits dans tout le code des crates : ajout de cycles, décalage
/// plat, ancres de verdict, lecture de la colonne d'oracle et helpers de
/// calibrage. Aucun n'est écrit en dur ici.
fn motifs_calage() -> Vec<String> {
    vec![
        assembler("+", "22"),
        assembler("OFFSET", "_PLAT"),
        assembler("sio-timing", ".c"),
        assembler("expect", "ed"),
        assembler("60", "28"),
        assembler("69", "98"),
        assembler("0x0800", "298A"),
        assembler("5", "28"),
        assembler("59", "07"),
        assembler("59", "10"),
        assembler("59", "30"),
        assembler("59", "51"),
        assembler("calibr", "er"),
        assembler("calibr", "age"),
        assembler("empir", "ique"),
    ]
}

/// Marqueurs de special-casing. Ils sont tolérés quand ils désignent la
/// constante matérielle d'une touche (déclaration ou ré-export) mais jamais
/// sur une ligne qui parle de temps, de coût ou de score.
fn marqueurs_specialises() -> Vec<String> {
    vec![
        assembler("suite", ".gba"),
        assembler("gprs", "[15]"),
        assembler("KEY_", "A"),
        assembler("KEY_", "B"),
        assembler("KEY_", "DOWN"),
    ]
}

/// Vocabulaire temporel qui, côtoyant un marqueur de special-casing, trahit un
/// ajustement de cycles conditionné à une ROM, au PC ou à une touche.
fn vocabulaire_temporel() -> Vec<String> {
    [
        "cycle", "wait", "stall", "penalty", "timing", "score", "verdict",
    ]
    .iter()
    .map(|mot| (*mot).to_owned())
    .collect()
}

/// Parcours récursif des sources Rust, sans panique ni dépendance externe.
fn fichiers_rs(dossier: &Path, sortie: &mut Vec<PathBuf>) {
    let entrees = match fs::read_dir(dossier) {
        Ok(entrees) => entrees,
        Err(_) => return,
    };
    for entree in entrees.flatten() {
        let chemin = entree.path();
        if chemin.is_dir() {
            fichiers_rs(&chemin, sortie);
        } else if chemin
            .extension()
            .is_some_and(|extension| extension == "rs")
        {
            sortie.push(chemin);
        }
    }
}

/// `(chemin relatif, code sans commentaires)` pour chaque source de `crates/`.
fn sources_crates() -> Vec<(String, String)> {
    let base = racine();
    let mut chemins = Vec::new();
    fichiers_rs(&base.join("crates"), &mut chemins);
    chemins.sort();
    let mut sources = Vec::new();
    for chemin in chemins {
        if let Ok(code) = fs::read_to_string(&chemin) {
            let relatif = chemin
                .strip_prefix(&base)
                .unwrap_or(&chemin)
                .to_string_lossy()
                .into_owned();
            sources.push((relatif, sans_commentaires(&code)));
        }
    }
    sources
}

/// Premières occurrences `fichier:ligne`, pour un diagnostic sans valeur
/// recopiée : le motif est assemblé à l'exécution et jamais saisi en dur.
fn occurrences(sources: &[(String, String)], motifs: &[String]) -> Vec<String> {
    let mut rapport = Vec::new();
    for (nom, code) in sources {
        for (index, ligne) in code.lines().enumerate() {
            for motif in motifs {
                if ligne.contains(motif.as_str()) {
                    rapport.push(format!("{nom}:{}", index + 1));
                    break;
                }
            }
        }
    }
    rapport
}

/// Garde 1 — aucun ajustement empirique, décalage plat, ancre de score,
/// référence à l'oracle ou helper de calibrage dans le code des crates.
#[test]
fn crates_sans_calage_ni_ancre_de_score() {
    let sources = sources_crates();
    assert!(
        sources.len() >= 8,
        "balayage incomplet : seulement {} source(s) de crates/ lue(s)",
        sources.len()
    );
    let rapport = occurrences(&sources, &motifs_calage());
    assert!(
        rapport.is_empty(),
        "motifs de calage interdits dans crates/ (code, hors commentaires) : {rapport:?}"
    );
}

/// Garde 2 — les marqueurs de special-casing ne doivent jamais apparaître sur
/// une ligne qui traite de cycles, d'attente, de pénalité, de score ou de
/// verdict. La définition matérielle d'une touche reste autorisée : elle ne
/// côtoie aucune grandeur temporelle.
#[test]
fn modele_materiel_sans_special_casing_de_rom_pc_ou_touche() {
    let sources = sources_crates();
    assert!(
        !sources.is_empty(),
        "balayage incomplet : aucune source de crates/ lue"
    );
    let marqueurs = marqueurs_specialises();
    let temporel = vocabulaire_temporel();
    let mut rapport = Vec::new();
    for (nom, code) in &sources {
        for (index, ligne) in code.lines().enumerate() {
            let special = marqueurs.iter().any(|motif| ligne.contains(motif.as_str()));
            let temps = temporel.iter().any(|motif| ligne.contains(motif.as_str()));
            if special && temps {
                rapport.push(format!("{nom}:{}", index + 1));
            }
        }
    }
    assert!(
        rapport.is_empty(),
        "special-casing couplé au temps dans crates/ : {rapport:?}"
    );
}

/// Extrait l'empreinte de provenance qui suit le marqueur, sans panique.
fn empreinte_apres(section: &str, marqueur: &str) -> (String, String) {
    let Some(position) = section.find(marqueur) else {
        return (String::new(), String::new());
    };
    let reste = section.get(position + marqueur.len()..).unwrap_or("");
    let hex: String = reste
        .chars()
        .take_while(|caractere| caractere.is_ascii_hexdigit())
        .collect();
    let suite = reste.get(hex.len()..).unwrap_or("").to_owned();
    (hex, suite)
}

/// Garde 3 — les deux marqueurs immuables sont présents : la table d'étapes
/// dérivées `1S + nI` et la section LEDGER dont le marqueur de provenance est
/// l'unique source du verdict. Aucun compteur de score n'est lu ici.
#[test]
fn table_derivee_et_ledger_sont_intacts() {
    let table = sans_commentaires(&lire("tests/cpu_halt_irq.rs"));
    // La notation `1S + nI` est dans la prose de la table ; ses marqueurs
    // exécutables sont les étapes sourcées (`Etape`), leurs sommes et les
    // colonnes dérivées — tous dans le code, pas dans un commentaire.
    for marqueur in [
        "struct Etape",
        "const ENTREE: [Etape; 2]",
        "const IRQBASE: [Etape; 6]",
        "somme(&ENTREE)",
        "const C_FENETRE_SANS_HANDLER",
        "ARMWritePC(0x18)",
    ] {
        assert!(
            table.contains(marqueur),
            "la table 1S + nI de tests/cpu_halt_irq.rs n'est plus intacte : « {marqueur} » absent"
        );
    }

    let lireme = lire("tests/README.md");
    let debut = "<!-- LEDGER:BEGIN -->";
    let fin = "<!-- LEDGER:END -->";
    assert!(
        lireme.contains(debut) && lireme.contains(fin),
        "marqueurs BEGIN/END de la section générée absents de tests/README.md"
    );
    let debut_position = match lireme.find(debut) {
        Some(position) => position + debut.len(),
        None => return,
    };
    let fin_position = match lireme[debut_position..].find(fin) {
        Some(position) => debut_position + position,
        None => return,
    };
    let section = &lireme[debut_position..fin_position];
    assert!(
        section.contains("### Verdict 14 suites"),
        "la section LEDGER ne contient plus le tableau « Verdict 14 suites »"
    );
    assert!(
        section.contains("**TOTAL**") && section.contains("**PC final**"),
        "la section LEDGER ne contient plus TOTAL ou PC final"
    );

    let marqueur = "<!-- VERDICT:SHA256 ";
    assert_eq!(
        lireme.match_indices(marqueur).count(),
        1,
        "le marqueur de provenance doit exister une seule fois dans tests/README.md"
    );
    let (hex, apres) = empreinte_apres(section, marqueur);
    assert_eq!(
        hex.len(),
        64,
        "le marqueur de provenance doit porter une empreinte complète"
    );
    assert!(
        apres.starts_with(" -->"),
        "le marqueur de provenance doit être refermé"
    );
    let outil = lire("tests/tools/update_ledger.py");
    assert!(
        outil.contains("VERDICT:SHA256"),
        "l'outil de génération ne connaît plus le marqueur de provenance"
    );
}

/// Garde 4 — le verrou s'applique à sa propre source : aucun motif interdit,
/// aucune ancre de score, aucune lecture de ROM à l'exécution. C'est cette
/// autovérification qui garantit que les motifs assemblés ne sont jamais
/// recopiés littéralement dans le fichier qui les recherche.
#[test]
fn verrou_sautoverifie_sans_motif_recopie() {
    let code = sans_commentaires(&lire("tests/w16_no_calage.rs"));
    assert!(
        !code.is_empty(),
        "verrou illisible : autovérification impossible"
    );

    let mut motifs = motifs_calage();
    motifs.extend(marqueurs_specialises());
    motifs.push(assembler("rom", "s/"));
    for motif in motifs {
        assert!(
            !code.contains(motif.as_str()),
            "motif interdit recopié dans le verrou lui-même"
        );
    }

    let sources = sources_crates();
    assert!(
        sources.len() >= 8,
        "le verrou ne couvre plus l'ensemble des crates"
    );
}
