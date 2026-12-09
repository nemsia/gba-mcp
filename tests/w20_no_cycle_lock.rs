//! Verrou W20 — pas de cycle depuis la divergence HLE sans quatre preuves.
//!
//! Périmètre `@qa-reviewer` : ce fichier est le **seul** livrable (`tests/`
//! nouveau). Aucun `crates/*`, aucun autre test, aucun document, script,
//! manifeste ni LEDGER n'est modifié. Aucune ROM n'est ouverte à l'exécution
//! (ADR-003) : les quatre contrats lisent uniquement des sources texte, en
//! lecture seule, et ne lancent aucune commande, en particulier pas le verdict.
//!
//! # Ce qui est verrouillé
//!
//! 1. le modèle de cycles livré reste intact : les deux crates `gba-cpu` et
//!    `gba-mem` ont exactement leurs sources, leurs marqueurs de dérivation
//!    matérielle (base HLE, surcoût du chemin réel, borne d'attente, fenêtre
//!    IRQ, prefetch, waitstates) sont présents et aucun motif de calage,
//!    d'offset de mesure, de score, d'oracle ni de special-casing n'y a été
//!    ajouté dans le code (commentaires retirés) ;
//! 2. la table `1S + nI` de `tests/cpu_halt_irq.rs` reste immuable ;
//! 3. l'ADR-015 exige toujours les quatre preuves cumulatives puis une porte
//!    humaine dédiée avant tout code, et l'ADR-016 maintient le NO-GO :
//!    la divergence reste `unclassified`, sans cause matérielle sourcée ni
//!    contrat RED, donc sans droit de correctif de cycles.
//!
//! # Backlog W20 — contrôle remis à l'armement
//!
//! Le backlog de la vague W20 n'est pas encore versionné sur cette branche.
//! Exiger sa présence ferait échouer un contrat sur une lacune de cadrage, pas
//! sur une dérive matérielle : ce verrou vérifie donc uniquement les deux ADR
//! existantes et la table, et **n'exige pas** le backlog W20. Le contrôle
//! « zéro ticket de cycles dans W20 » sera ajouté à l'armement, une fois le
//! backlog intégré, par un contrat supplémentaire dans ce même fichier — sans
//! modifier ni supprimer aucune assertion existante.
//!
//! # État constaté sur la base
//!
//! Aucune des dérives visées n'est présente : il n'existe pas de lacune réelle
//! à faire échouer en rouge. Les quatre contrats sont donc des **gardes vertes**
//! de non-régression ; aucun échec n'est fabriqué et aucun marqueur
//! d'ignoration n'est ajouté.
//!
//! Aucune valeur de verdict, de PC final, de score, aucune ancre, aucun
//! décalage plat numérique, aucune colonne d'oracle ni aucun special-casing
//! de suite, de PC ou de touche n'est attendu ni recopié ici. Le verdict
//! 14 suites reste mesuré et consigné par l'orchestrateur seul.
//!
//! Exécution : `cargo test --test w20_no_cycle_lock`.

use std::fs;
use std::path::{Path, PathBuf};

/// Racine du dépôt : la crate racine ne contient aucune logique d'émulation
/// (ADR-002) mais bien les cibles transverses que ce verrou inspecte.
fn racine() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Lecture sans panique : un fichier absent rend une chaîne vide, ce qui fait
/// échouer l'assertion concernée avec un diagnostic explicite (cause
/// matérielle, jamais une erreur de compilation).
fn lire(relatif: &str) -> String {
    fs::read_to_string(racine().join(relatif)).unwrap_or_default()
}

/// Retire les commentaires Rust en préservant les chaînes et les sauts de
/// ligne. Une prose qui décrit une interdiction n'est pas une implémentation
/// et ne doit pas déclencher le verrou (modèle de `tests/w16_no_calage.rs`).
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

/// Sources Rust d'un dossier, relatives à la racine et triées, sans panique.
fn fichiers_rs(dossier: &Path, base: &Path, sortie: &mut Vec<String>) {
    let entrees = match fs::read_dir(dossier) {
        Ok(entrees) => entrees,
        Err(_) => return,
    };
    for entree in entrees.flatten() {
        let chemin = entree.path();
        if chemin.is_dir() {
            fichiers_rs(&chemin, base, sortie);
        } else if chemin
            .extension()
            .is_some_and(|extension| extension == "rs")
        {
            if let Ok(relatif) = chemin.strip_prefix(base) {
                sortie.push(relatif.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

/// `(chemin relatif, code sans commentaires)` pour les deux crates du modèle
/// de cycles. Un fichier supprimé disparaît de l'inventaire ; un fichier ajouté
/// (par exemple un nouveau module de cycles HLE) fait échouer l'inventaire.
fn sources_cycles() -> Vec<(String, String)> {
    let base = racine();
    let mut noms = Vec::new();
    for dossier in ["crates/gba-cpu", "crates/gba-mem"] {
        fichiers_rs(&base.join(dossier), &base, &mut noms);
    }
    noms.sort();
    let mut sources = Vec::new();
    for nom in noms {
        if let Ok(code) = fs::read_to_string(base.join(&nom)) {
            sources.push((nom, sans_commentaires(&code)));
        }
    }
    sources
}

/// Code d'une source nommée, ou chaîne vide si elle manque.
fn code<'a>(sources: &'a [(String, String)], nom: &str) -> &'a str {
    sources
        .iter()
        .find(|(chemin, _)| chemin == nom)
        .map(|(_, source)| source.as_str())
        .unwrap_or("")
}

/// Vocabulaire d'ajustement proscrit dans le code des crates de cycles.
/// Seuls des mots sont vérifiés : aucune valeur numérique, aucune ancre et
/// aucun offset de mesure n'est saisi dans ce verrou. Les offsets légitimes
/// du décodeur ARM7TDMI ne sont pas visés.
fn motifs_interdits() -> [&'static str; 7] {
    [
        "calibr", "empir", "score", "verdict", "expected", "oracle", "ancre",
    ]
}

/// Vocabulaire temporel qui, côtoyant une constante de touche, trahit un
/// ajustement de cycles conditionné à une touche. La définition matérielle
/// d'une touche reste autorisée : elle ne parle ni de temps ni de coût.
fn vocabulaire_temporel() -> [&'static str; 9] {
    [
        "cycle", "wait", "stall", "penalty", "timing", "score", "verdict", "cout", "coût",
    ]
}

/// Corps d'une rubrique Markdown `##`/`### titre`, jusqu'à la rubrique de
/// niveau identique ou supérieur suivant. Retourne une chaîne vide sans
/// panique si la rubrique est absente.
fn section<'a>(document: &'a str, titre: &str) -> &'a str {
    let mut curseur = 0_usize;
    while curseur < document.len() {
        let reste = &document[curseur..];
        let Some(decalage) = reste.find("## ") else {
            return "";
        };
        let position = curseur + decalage;
        let debut_titre = position + 3;
        let fin_ligne = document[debut_titre..]
            .find('\n')
            .map(|delta| debut_titre + delta)
            .unwrap_or(document.len());
        let titre_ligne = document[debut_titre..fin_ligne]
            .trim()
            .trim_matches('#')
            .trim();
        let suivant = document[fin_ligne..]
            .find("\n## ")
            .map(|delta| fin_ligne + delta + 1)
            .unwrap_or(document.len());
        if titre_ligne.eq_ignore_ascii_case(titre) {
            return &document[debut_titre..suivant];
        }
        curseur = fin_ligne;
    }
    ""
}

/// Normalise les espaces d'une portion Markdown : les phrases des ADR sont
/// repliées sur plusieurs lignes, une recherche littérale donnerait un faux
/// négatif sur une consignation pourtant présente.
fn normalise(texte: &str) -> String {
    texte.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Garde 1 — le modèle de cycles est intact dans `gba-cpu` et `gba-mem` :
/// inventaire exact des sources, marqueurs de dérivation présents, aucun
/// calage, oracle ou special-casing dans le code (hors commentaires).
#[test]
fn modele_cycles_reste_intacte_dans_les_deux_crates() {
    let sources = sources_cycles();
    let inventaire: Vec<&str> = sources.iter().map(|(nom, _)| nom.as_str()).collect();
    assert_eq!(
        inventaire,
        [
            "crates/gba-cpu/src/cpu.rs",
            "crates/gba-cpu/src/decode.rs",
            "crates/gba-cpu/src/exec.rs",
            "crates/gba-cpu/src/lib.rs",
            "crates/gba-cpu/src/registers.rs",
            "crates/gba-mem/src/lib.rs",
            "crates/gba-mem/src/map.rs",
        ],
        "le modèle de cycles est altéré : une source des deux crates a été \
         ajoutée, supprimée ou renommée"
    );

    let marqueurs: &[(&str, &[&str])] = &[
        (
            "crates/gba-cpu/src/cpu.rs",
            &[
                "CYCLES_PER_FRAME",
                "pub fn cycle",
                "last_observation",
                "saturating_add",
            ],
        ),
        (
            "crates/gba-cpu/src/exec.rs",
            &[
                "CYCLES_PER_INSTRUCTION",
                "pub fn step_instruction(&mut self)",
                "BASE_HLE_SWI",
                "SURCOUT_CHEMIN_REEL",
                "BORNE_ATTENTE_SWI",
                "fn exec_swi(",
                "fn attente_reveil(",
                "fn fenetre_irq_halt(",
                "fn multiply_wait(",
                "fn multiply_cycles(",
                "fn block_transfer_cycles(",
                "fn region_penalty(",
                "fn nonseq16(",
                "fn refill_retour(",
                "self.bus.take_access_cycles()",
                "self.bus.tick(cycles)",
                "branch_refill_cycles(",
            ],
        ),
        (
            "crates/gba-mem/src/map.rs",
            &[
                "IRQ_DELAY_HARDWARE",
                "fn sio_arme_transfert(",
                "fn sio_acheve_transfert(",
                "fn cycles_lecture_compteur(",
                "fn region_waits(",
                "fn prefetch_enabled(",
                "fn note_access(",
                "fn take_access_cycles(",
                "fn fetch_cycles(",
                "fn branch_refill_cycles(",
                "fn access_penalty_cycles(",
                "fn prefetch_stall(",
                "fn wake_dispatchable(",
                "fn irq_dispatchable(",
                "fn advance_time(",
                "fn reset_access_cycles(",
                "fn note_swi(",
            ],
        ),
    ];
    for (nom, attendus) in marqueurs {
        let source = code(&sources, nom);
        for marqueur in *attendus {
            assert!(
                source.contains(marqueur),
                "le modèle de cycles n'est plus intact : « {marqueur} » absent de {nom}"
            );
        }
    }

    let interdits = motifs_interdits();
    let temporel = vocabulaire_temporel();
    for (nom, source) in &sources {
        for (index, ligne) in source.lines().enumerate() {
            for motif in interdits {
                assert!(
                    !ligne.contains(motif),
                    "motif d'ajustement « {motif} » ajouté au modèle de cycles : {nom}:{}",
                    index + 1
                );
            }
            let touche = ["KEY_A", "KEY_B", "KEY_DOWN"]
                .iter()
                .any(|marqueur| ligne.contains(marqueur));
            let temps = temporel.iter().any(|marqueur| ligne.contains(marqueur));
            assert!(
                !(touche && temps),
                "special-casing de touche couplé au temps dans {nom}:{}",
                index + 1
            );
        }
    }
}

/// Garde 2 — la table immuable `1S + nI` de `tests/cpu_halt_irq.rs` reste
/// intacte : étapes nommées, sommes dérivées et fenêtre sans handler.
#[test]
fn table_1s_ni_reste_intacte() {
    let table = sans_commentaires(&lire("tests/cpu_halt_irq.rs"));
    for marqueur in [
        "struct Etape",
        "const fn somme",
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
}

/// Garde 3 — l'ADR-015 exige toujours quatre preuves cumulatives, toutes
/// requises, puis une porte humaine dédiée avant tout code. Aucun résultat de
/// mesure n'est repris comme valeur.
#[test]
fn adr_015_exige_quatre_preuves_et_porte_humaine() {
    let adr = lire("docs/architecture/adr/015-ticket-cycles-conditionnel.md");
    assert!(
        adr.contains("**Statut :** Accepté"),
        "ADR-015 doit rester acceptée"
    );
    let preuves = section(&adr, "1. Quatre preuves cumulatives, toutes requises");
    assert!(
        !preuves.trim().is_empty(),
        "ADR-015 : section des quatre preuves cumulatives absente"
    );
    for marqueur in [
        "Aucune preuve ne se substitue à une autre",
        "Trace mGBA instrumentée reproductible",
        "Première divergence structurée",
        "Cause matérielle localisée par source",
        "Contrat QA RED",
    ] {
        assert!(
            preuves.contains(marqueur),
            "ADR-015 n'exige plus la preuve « {marqueur} »"
        );
    }
    let compte = ["1. **", "2. **", "3. **", "4. **"]
        .iter()
        .filter(|numero| {
            preuves
                .lines()
                .any(|ligne| ligne.trim().starts_with(*numero))
        })
        .count();
    assert_eq!(
        compte, 4,
        "ADR-015 doit énoncer exactement quatre preuves cumulatives, toutes requises"
    );
    assert!(
        adr.contains("porte humaine dédiée") && adr.contains("avant tout code"),
        "ADR-015 doit subordonner tout code à une porte humaine dédiée"
    );
}

/// Garde 4 — l'ADR-016 maintient le NO-GO : divergence `unclassified`, ni
/// cause matérielle sourcée ni contrat RED, aucun cycle modifié ni calage, et
/// la table `1S+nI` conservée comme contrainte dérivée.
#[test]
fn adr_016_maintient_le_no_go_sans_ticket_de_cycles() {
    let adr = lire("docs/architecture/adr/016-modele-bios-hle.md");
    let texte = normalise(&adr);
    assert!(
        adr.contains("**Statut :** Accepté"),
        "ADR-016 doit rester acceptée"
    );

    let statut = section(&adr, "1. Statut de la divergence");
    assert!(
        statut.contains("unclassified")
            && statut.contains("ni cause matérielle sourcée")
            && statut.contains("ni contrat QA"),
        "ADR-016 doit maintenir la divergence unclassified, sans cause sourcée ni contrat RED"
    );

    assert!(
        texte.contains("maintient le NO-GO pour un ticket de cycles"),
        "ADR-016 doit maintenir le NO-GO pour un ticket de cycles"
    );
    assert!(
        texte.contains("aucun cycle n'est modifié")
            && texte.contains("aucun calage n'est appliqué"),
        "ADR-016 doit interdire tout cycle modifié et tout calage"
    );
    assert!(
        texte.contains("crates/gba-cpu/") && texte.contains("crates/gba-mem/"),
        "ADR-016 doit interdire tout code de cycles dans les deux crates"
    );
    assert!(
        texte.contains("aucune ne se substitue à une autre")
            && texte.contains("porte humaine dédiée"),
        "ADR-016 doit conserver les quatre preuves cumulatives et la porte humaine dédiée"
    );

    let invariants = section(&adr, "4. Invariants conservés");
    assert!(
        invariants.contains("1S+nI")
            && invariants.contains("tests/cpu_halt_irq.rs")
            && invariants.contains("immuables"),
        "ADR-016 doit conserver la table 1S+nI et tests/cpu_halt_irq.rs immuables"
    );
}
