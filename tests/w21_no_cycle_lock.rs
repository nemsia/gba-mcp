//! Verrou W21 — gardes vertes anti-cycle après l'arbitrage de release W20.
//!
//! Périmètre `@qa-reviewer` : ce fichier est le **seul** livrable
//! (`tests/w21_no_cycle_lock.rs`, nouveau). Aucun `crates/*`, aucun autre test,
//! aucun document, script, manifeste, CI ni LEDGER n'est modifié. Aucune ROM
//! n'est ouverte à l'exécution (ADR-003) : les contrats lisent uniquement des
//! sources texte, en lecture seule, et ne lancent aucune commande — en
//! particulier ni le verdict 14 suites ni la gate de release.
//!
//! # Ce qui est verrouillé
//!
//! 1. les sources et les marqueurs de dérivation matérielle de `gba-cpu` et
//!    `gba-mem` sont inchangés, sans vocabulaire de calage, de score, d'oracle
//!    ni d'ancre dans le code (commentaires retirés), ni special-casing
//!    touche ↔ temps ;
//! 2. la table `1S + nI` de `tests/cpu_halt_irq.rs` reste immuable ;
//! 3. les ADR-015, ADR-016 et ADR-017 maintiennent les quatre preuves
//!    cumulatives, les critères de qualification et le NO-GO HLE ;
//! 4. les contrats W20 (`tests/w20_no_cycle_lock.rs` et
//!    `tests/w20_cause_sourcee.rs`) restent intacts, le contrat de cause
//!    restant WIP par construction ;
//! 5. l'état de release nominale reste documenté (arbitrage humain du
//!    2026-12-09) sans assouplissement ni modification de
//!    `scripts/release_check.sh`.
//!
//! # Backlog W21 — contrôle remis à l'armement
//!
//! Le backlog de la vague W21 n'est pas intégré sur cette branche. Exiger sa
//! présence ferait échouer un contrat sur une lacune de cadrage, pas sur une
//! dérive matérielle : ce verrou ne l'exige **pas**. Le contrôle « zéro ticket
//! de cycles dans W21 » sera ajouté à l'armement, une fois le backlog intégré,
//! par un contrat supplémentaire dans ce même fichier — sans modifier ni
//! supprimer aucune assertion existante.
//!
//! # État constaté sur la base
//!
//! Aucune des dérives visées n'est présente : il n'existe pas de lacune réelle
//! à faire échouer en rouge. Les cinq gardes sont des **gardes vertes** de
//! non-régression ; aucun échec n'est fabriqué et aucun marqueur d'ignoration
//! n'est ajouté. Le contrat RED W20 reste rouge par construction, sans rapport
//! fabriqué pour le faire passer.
//!
//! Aucune valeur de verdict, de PC, de score, aucune ancre, aucun décalage
//! plat, aucune colonne d'oracle, ni aucun special-casing de suite, de PC ou de
//! touche n'est attendu ni recopié ici. Le verdict 14 suites reste mesuré et
//! consigné par l'orchestrateur seul, en dehors de ce contrat.
//!
//! Exécution : `cargo test --test w21_no_cycle_lock`.

use std::fs;
use std::path::{Path, PathBuf};

const ADR_015: &str = "docs/architecture/adr/015-ticket-cycles-conditionnel.md";
const ADR_016: &str = "docs/architecture/adr/016-modele-bios-hle.md";
const ADR_017: &str = "docs/architecture/adr/017-qualification-cause-materielle.md";
const VERROU_W20: &str = "tests/w20_no_cycle_lock.rs";
const CAUSE_W20: &str = "tests/w20_cause_sourcee.rs";
const QUALITY_GATES: &str = "docs/workflow/quality-gates.md";
const BACKLOG_W20: &str = "docs/roadmap/backlog-vague-w20.md";
const RELEASE: &str = "scripts/release_check.sh";
const ARBITRAGE: &str =
    "4.1 Arbitrage humain du 2026-12-09 — état nominal de la gate de release W20";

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

/// Normalise les espaces d'une portion Markdown : les phrases des ADR et des
/// documents normatifs sont repliées sur plusieurs lignes, une recherche
/// littérale donnerait un faux négatif sur une consignation pourtant présente.
fn normalise(texte: &str) -> String {
    texte.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Assemble un motif à partir de deux fragments : le motif complet n'existe
/// jamais dans le texte source, seulement en mémoire à l'exécution.
fn assembler(prefixe: &str, suffixe: &str) -> String {
    let mut motif = String::with_capacity(prefixe.len() + suffixe.len());
    motif.push_str(prefixe);
    motif.push_str(suffixe);
    motif
}

/// Nombre d'assertions d'un contrat : une assertion supprimée ou reformulée
/// dans un verrou W20 est une dérive, pas une simple évolution de prose.
fn compte_assertions(source: &str) -> usize {
    source.matches("assert!").count() + source.matches("assert_eq!").count()
}

/// Garde 1 — les sources et les marqueurs de dérivation matérielle des deux
/// crates de cycles sont inchangés : inventaire exact, marqueurs présents,
/// aucun vocabulaire d'ajustement ni special-casing touche ↔ temps dans le
/// code (commentaires retirés).
#[test]
fn sources_et_marqueurs_cycles_intacts() {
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
fn table_1s_ni_reste_immuable() {
    let table = sans_commentaires(&lire("tests/cpu_halt_irq.rs"));
    assert!(
        !table.trim().is_empty(),
        "tests/cpu_halt_irq.rs est absent ou illisible : table 1S + nI altérée"
    );
    for marqueur in [
        "struct Etape",
        "const fn somme",
        "const ENTREE: [Etape; 2]",
        "const IRQBASE: [Etape; 6]",
        "somme(&ENTREE)",
        "somme(&IRQBASE)",
        "const C_ENTREE: u64 = somme(&ENTREE);",
        "const C_STUB: u64 = somme(&IRQBASE);",
        "const C_FENETRE_SANS_HANDLER",
        "ARMWritePC(0x18)",
    ] {
        assert!(
            table.contains(marqueur),
            "la table 1S + nI de tests/cpu_halt_irq.rs n'est plus intacte : « {marqueur} » absent"
        );
    }
}

/// Garde 3 — ADR-015, ADR-016 et ADR-017 maintiennent les quatre preuves
/// cumulatives, la qualification d'une cause et le NO-GO HLE. Aucun résultat
/// de mesure n'est repris comme valeur.
#[test]
fn adr_preuves_qualification_et_no_go_maintenus() {
    let adr_015 = lire(ADR_015);
    assert!(
        adr_015.contains("**Statut :** Accepté"),
        "ADR-015 doit rester acceptée"
    );
    let preuves = section(&adr_015, "1. Quatre preuves cumulatives, toutes requises");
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
        adr_015.contains("porte humaine dédiée") && adr_015.contains("avant tout code"),
        "ADR-015 doit subordonner tout code à une porte humaine dédiée"
    );

    let adr_016 = lire(ADR_016);
    let texte_016 = normalise(&adr_016);
    assert!(
        adr_016.contains("**Statut :** Accepté"),
        "ADR-016 doit rester acceptée"
    );
    let statut = section(&adr_016, "1. Statut de la divergence");
    assert!(
        statut.contains("unclassified")
            && statut.contains("ni cause matérielle sourcée")
            && statut.contains("ni contrat QA"),
        "ADR-016 doit maintenir la divergence unclassified, sans cause sourcée ni contrat RED"
    );
    assert!(
        texte_016.contains("maintient le NO-GO pour un ticket de cycles"),
        "ADR-016 doit maintenir le NO-GO pour un ticket de cycles"
    );
    assert!(
        texte_016.contains("aucun cycle n'est modifié")
            && texte_016.contains("aucun calage n'est appliqué"),
        "ADR-016 doit interdire tout cycle modifié et tout calage"
    );
    assert!(
        texte_016.contains("crates/gba-cpu/") && texte_016.contains("crates/gba-mem/"),
        "ADR-016 doit interdire tout code de cycles dans les deux crates"
    );
    assert!(
        texte_016.contains("aucune ne se substitue à une autre")
            && texte_016.contains("porte humaine dédiée"),
        "ADR-016 doit conserver les quatre preuves cumulatives et la porte humaine dédiée"
    );
    let invariants = section(&adr_016, "4. Invariants conservés");
    assert!(
        invariants.contains("1S+nI")
            && invariants.contains("tests/cpu_halt_irq.rs")
            && invariants.contains("immuables"),
        "ADR-016 doit conserver la table 1S+nI et tests/cpu_halt_irq.rs immuables"
    );

    let adr_017 = lire(ADR_017);
    let texte_017 = normalise(&adr_017);
    assert!(
        adr_017.contains("**Statut :** Accepté"),
        "ADR-017 doit rester acceptée"
    );
    for rubrique in [
        "### 1. Critères cumulatifs de qualification d'une cause",
        "### 2. Contrat QA RED portant cette cause",
        "### 3. Porte humaine dédiée, avant tout ticket et tout code",
        "### 4. Défaut : cause non localisée",
        "### 5. Invariants conservés",
    ] {
        assert!(
            adr_017.contains(rubrique),
            "ADR-017 : rubrique normative absente : « {rubrique} »"
        );
    }
    for marqueur in [
        "Une cause matérielle n'est dite **sourcée et qualifiée**",
        "Aucun ne se substitue à un autre",
        "Rubrique GBATEK précise",
        "Fichier source épinglé avec ligne décrivant le chemin exécuté",
        "L'appariement instruction par instruction reproductible",
        "Absence de calage, d'offset et d'ancre",
        "Ces critères ne produisent aucun droit de correctif",
        "reste requise séparément",
        "reste `",
        "Aucune assertion existante n'est modifiée ni supprimée",
        "reste classée `unclassified`",
        "Aucun correctif n'est proposé",
        "aucun ticket n'est ouvert",
        "aucun code n'est écrit dans `crates/gba-cpu/` ou `crates/gba-mem/`",
        "Aucune cause n'est annoncée",
    ] {
        assert!(
            texte_017.contains(marqueur),
            "ADR-017 ne maintient plus la qualification ni le NO-GO : « {marqueur} » absent"
        );
    }
    let wip = assembler("#[ign", "ore = \"WIP\"]");
    assert!(
        texte_017.contains(&wip),
        "ADR-017 doit maintenir le contrat RED WIP jusqu'à la porte humaine dédiée"
    );
}

/// Garde 4 — les contrats W20 restent intacts et le contrat de cause reste WIP :
/// leurs gardes et leurs assertions sont conservées, sans marqueur
/// d'ignoration ajouté au verrou vert ni retrait des trois sondes WIP du contrat RED.
#[test]
fn contrats_w20_intacts_et_cause_toujours_wip() {
    let ignorer = assembler("#[ign", "ore");
    let wip = assembler("#[ign", "ore = \"WIP\"]");

    let verrou = lire(VERROU_W20);
    assert!(
        !verrou.trim().is_empty(),
        "contrat W20 illisible : intégrité non vérifiable"
    );
    for marqueur in [
        "fn modele_cycles_reste_intacte_dans_les_deux_crates()",
        "fn table_1s_ni_reste_intacte()",
        "fn adr_015_exige_quatre_preuves_et_porte_humaine()",
        "fn adr_016_maintient_le_no_go_sans_ticket_de_cycles()",
        "BORNE_ATTENTE_SWI",
        "fn fenetre_irq_halt(",
        "IRQ_DELAY_HARDWARE",
        "const ENTREE: [Etape; 2]",
        "const IRQBASE: [Etape; 6]",
        "docs/architecture/adr/015-ticket-cycles-conditionnel.md",
        "docs/architecture/adr/016-modele-bios-hle.md",
    ] {
        assert!(
            verrou.contains(marqueur),
            "le verrou W20 n'est plus intact : « {marqueur} » absent de {VERROU_W20}"
        );
    }
    assert_eq!(
        compte_assertions(&verrou),
        17,
        "une assertion du verrou W20 a été ajoutée, supprimée ou reformulée"
    );
    assert!(
        !verrou.contains(ignorer.as_str()),
        "aucune sonde WIP ne doit être ajoutée au verrou W20"
    );

    let cause = lire(CAUSE_W20);
    assert!(
        !cause.trim().is_empty(),
        "contrat de cause W20 illisible : intégrité non vérifiable"
    );
    for marqueur in [
        "const RAPPORT: &str = \"tests/w20_cause_sourcee/report.txt\"",
        "const CONTRAT: &str = \"tests/w20_cause_sourcee.rs\"",
        "const NOM_CONTRAT_RED: &str = \"cause_materielle_sourcee_sans_oracle\"",
        "fn cause_materielle_sourcee_sans_oracle()",
        "fn reproductibilite_deux_rejeux_sans_valeur_attendue()",
        "fn contrat_red_porte_la_cause_avant_armement()",
        "fn contrat_sans_oracle_score_offset_ni_lecture_de_rom()",
    ] {
        assert!(
            cause.contains(marqueur),
            "le contrat de cause W20 n'est plus intact : « {marqueur} » absent de {CAUSE_W20}"
        );
    }
    assert_eq!(
        compte_assertions(&cause),
        17,
        "une assertion du contrat de cause W20 a été ajoutée, supprimée ou reformulée"
    );
    assert_eq!(
        cause.matches(wip.as_str()).count(),
        3,
        "les trois contrats RED W20 doivent rester marqués WIP"
    );
    assert_eq!(
        cause.matches(ignorer.as_str()).count(),
        3,
        "aucune autre sonde d'ignoration ne doit être ajoutée au contrat de cause W20"
    );
}

/// Garde 5 — l'état de release nominale reste documenté sans assouplissement :
/// l'arbitrage du 2026-12-09 et la porte rouge attendue sont consignés, et le
/// gate de release conserve ses contrôles sans liste d'exceptions ni
/// modification de script.
#[test]
fn release_nominale_documentee_sans_assouplissement() {
    let garde_fous = lire(QUALITY_GATES);
    let arbitrage = normalise(section(&garde_fous, ARBITRAGE));
    assert!(
        !arbitrage.trim().is_empty(),
        "l'arbitrage humain de l'état nominal W20 est absent de {QUALITY_GATES}"
    );
    for marqueur in [
        "La décision humaine enregistrée le 2026-12-09",
        "aucune liste d'exceptions, aucun assouplissement",
        "Aucun changement n'est apporté au script lui-même",
        "Le contrôle rouge porte sur la sonde WIP résiduelle du contrat RED W20",
        "n'est pas déclarée prête",
        "Il est interdit de présenter cet état comme une validation, une exception acceptée ou une porte franchie",
        "Condition de sortie de cet état nominal",
        "cause matérielle sourcée qualifiée au sens de l'ADR-017",
        "contrat RED W20 armé sur cette cause",
        "porte humaine dédiée",
        "La levée de l'état nominal est une décision du Chef de Projet",
        "aucun correctif, aucun calage et aucun gain n'est annoncé",
    ] {
        assert!(
            arbitrage.contains(marqueur),
            "l'état nominal de release n'est plus documenté : « {marqueur} » absent"
        );
    }

    let backlog = normalise(&lire(BACKLOG_W20));
    for marqueur in [
        "Porte de release attendue rouge",
        "doit rester rouge sur le contrôle des sondes WIP",
        "Arbitrage humain du 2026-12-09",
        "l'état nominal est consigné",
        "aucun assouplissement de la gate de release",
        "aucun changement de script",
        "release non déclarée prête",
        "Immuabilité",
        "aucun changement de",
    ] {
        assert!(
            backlog.contains(marqueur),
            "le backlog W20 ne consigne plus l'état nominal : « {marqueur} » absent"
        );
    }

    let release = lire(RELEASE);
    assert!(
        !release.trim().is_empty(),
        "gate de release illisible : intégrité non vérifiable"
    );
    for marqueur in [
        "chk_arbre_propre()",
        "chk_branche_main()",
        "chk_gate()",
        "chk_sondes_wip()",
        "chk_liens_adr()",
        "chk_verdict()",
        "chk_tag_collision()",
        "chk_version()",
        "NOMS=(",
        "FONCTIONS=(",
        "Décompte calculé",
        "Release prête pour la porte humaine.",
        "./scripts/gate.sh",
        "update_ledger.py",
        " --check",
        &assembler("#\\[ign", "ore = \"WIP\"\\]"),
        "aucun fichier de verdict fourni",
    ] {
        assert!(
            release.contains(marqueur),
            "scripts/release_check.sh est modifié : « {marqueur} » absent"
        );
    }
    for assouplissement in [
        assembler("EXCEP", "TIONS="),
        assembler("allow", "list"),
        assembler("white", "list"),
        assembler("skip_", "check"),
    ] {
        assert!(
            !release.contains(assouplissement.as_str()),
            "aucune liste d'exceptions ni assouplissement ne doit apparaître dans la gate de release"
        );
    }
}

/// Contrôle transversal — le verrou s'applique à sa propre source : aucune
/// valeur de verdict, d'ancre, de score, aucune lecture de ROM à l'exécution,
/// aucune sonde d'ignoration ni encastrement de document à la compilation.
#[test]
fn verrou_sans_valeur_ni_lecture_de_rom() {
    let source = lire("tests/w21_no_cycle_lock.rs");
    assert!(
        !source.trim().is_empty(),
        "verrou illisible : autovérification impossible"
    );
    for motif in [
        assembler("+", "22"),
        assembler("rom", "s/"),
        assembler("#[ign", "ore"),
        assembler("include_", "str!"),
        assembler("include_", "bytes!"),
        assembler("GBA_REF_RO", "MS=1"),
        assembler("ref_mgba_su", "ite"),
        assembler("TOTA", "L"),
        assembler("PC fin", "al"),
    ] {
        assert!(
            !source.contains(motif.as_str()),
            "motif proscrit recopié dans le verrou lui-même"
        );
    }
}
