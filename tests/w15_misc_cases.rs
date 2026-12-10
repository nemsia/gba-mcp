//! Contrats TDD W15-03 — **inventaire nommé des scénarios « Misc. edge case »**.
//!
//! Périmètre `@qa-reviewer`, branche `test/w15-misc-cases-contracts`. Fichier
//! ajouté **avant** toute implémentation : ses quatre contrats ont porté
//! `#[ignore = "WIP"]` et étaient Rouges sur la base pour une cause
//! **matérielle** (l'inventaire n'existait pas), jamais pour une erreur de
//! compilation ni une fixture externe absente (les ROMs et les sources mGBA ne
//! sont pas versionnées, ADR-003 : aucun `include_str!` ni lecture de `roms/`
//! ici) — état à la rédaction.
//!
//! Depuis la livraison de l'inventaire, les contrats sont armés et verts :
//! l'attribut a déjà été retiré, sans modifier la moindre vérification.
//!
//! Journal RED historique (non rejoué) :
//! `cargo test --test w15_misc_cases -- --ignored --nocapture`.
//!
//! # Objet strictement observationnel
//!
//! La suite « Misc. edge case tests » reste à un décompte non concluant dans
//! le verdict 14 suites. Ce ticket **ne poursuit aucun gain de score** : il ne
//! modifie ni le harnais `tests/ref_mgba_suite.rs`, ni les modèles de cycles,
//! ni le verdict, ni son LEDGER. Il exige seulement qu'un inventaire **nomme**
//! les scénarios et porte leur provenance, afin qu'une sous-famille ne puisse
//! plus être invoquée sans dérive documentée.
//!
//! # Dérivation (aucune valeur d'oracle, aucune ancre de score)
//!
//! Les trois noms et les trois symboles ci-dessous sont les **identifiants** de
//! la table `miscEdgeTests[]` de `roms/mgba-suite/src/misc-edge.c` (sources
//! mGBA épinglées par ADR-003 ; seul `roms/checksums.txt` est versionné). Ce ne
//! sont pas des valeurs attendues : aucune colonne `expected`, aucun compteur
//! de réussite, aucune adresse de PC, aucune touche de menu et aucune valeur
//! du verdict n'est recopiée dans ce fichier ni dans l'interface exigée.
//!
//! | Scénario (table épinglée) | Symbole | Rubrique GBATEK attendue |
//! |---|---|---|
//! | `DMA Prefetch` | `dmaPrefetch` | DMA |
//! | `H-blank bit start` | `hblankBit` | H-Blank / DISPSTAT |
//! | `DMA count latching` | `dmaCountLatch` | DMA |
//!
//! GBATEK, sections « DMA Transfer » et « DISPSTAT / Vertical Blank » : le
//! préfetch DMA, le bit H-blank de `DISPSTAT` et le verrouillage du compteur
//! DMA sont des mécanismes distincts. Leur **nommage** est la seule chose
//! vérifiée ici : aucune assertion de cycles, de registre ou de lecture
//! mémoire n'est formulée (le retour d'expérience W13-04 avait retiré de telles
//! assertions comme infirmées).
//!
//! # Interface exigée (à créer par la livraison, hors de ce commit)
//!
//! `tests/w15_misc_cases/inventory.txt`, encodé en UTF-8, **une ligne par
//! scénario**, dans l'ordre de la table épinglée, avec trois champs séparés
//! par `|` :
//!
//! ```text
//! <nom exact de la table> | GBATEK <section> | roms/mgba-suite/src/misc-edge.c <symbole>
//! ```
//!
//! Les lignes vides et les lignes commençant par `#` sont ignorées. Le champ
//! GBATEK doit commencer par `GBATEK` et contenir la rubrique du scénario
//! (`dma` ou `hblank`, indépendamment de la casse et des tirets). Le champ
//! source doit nommer le fichier épinglé **et** le symbole correspondant.
//!
//! Aucun ratio `N/M`, aucune valeur hexadécimale d'oracle, aucun nom de
//! compteur du harnais (`passes`, `totalResults`), aucun `suite.gba`, aucun
//! PC, aucune touche (`KEY_*`) et aucune variable du verdict ne doit apparaître
//! dans l'inventaire : la provenance est documentaire, pas un score.

use std::path::{Path, PathBuf};

/// Chemin de l'inventaire, relatif à la racine du workspace.
const INVENTAIRE: &str = "tests/w15_misc_cases/inventory.txt";
/// Fichier source mGBA épinglé, cité comme provenance de chaque scénario.
const SOURCE_EPINGLEE: &str = "roms/mgba-suite/src/misc-edge.c";

/// Spécification d'un scénario : identifiants de la table épinglée et
/// rubrique GBATEK que sa provenance doit mentionner. Aucune valeur d'oracle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Spec {
    nom: &'static str,
    symbole: &'static str,
    rubrique: &'static str,
}

/// Ordre de la table `miscEdgeTests[]` de la source épinglée.
const SPECS: [Spec; 3] = [
    Spec {
        nom: "DMA Prefetch",
        symbole: "dmaPrefetch",
        rubrique: "dma",
    },
    Spec {
        nom: "H-blank bit start",
        symbole: "hblankBit",
        rubrique: "hblank",
    },
    Spec {
        nom: "DMA count latching",
        symbole: "dmaCountLatch",
        rubrique: "dma",
    },
];

/// Ligne d'inventaire analysée ; les tranches empruntent la chaîne lue.
#[derive(Debug, PartialEq, Eq)]
struct Entree<'a> {
    nom: &'a str,
    gbatek: &'a str,
    source: &'a str,
}

/// Marqueurs interdits dans l'inventaire : aucun ne doit servir à reconstituer
/// un score, special-caser la ROM ou piloter le menu de la suite de référence.
const INTERDITS: [&str; 8] = [
    "suite.gba",
    "GBA_REF_ROMS",
    "KEY_A",
    "KEY_B",
    "KEY_DOWN",
    "activeTestInfo",
    "PC final",
    "TOTAL",
];

fn chemin_inventaire() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(INVENTAIRE)
}

/// Lit l'inventaire ; absent, l'assertion porte la cause et le format exigé.
/// Aucun `panic!` direct, aucune lecture de `roms/`.
fn lire_inventaire(contrat: &str) -> String {
    let chemin = chemin_inventaire();
    assert!(
        chemin.is_file(),
        "[{contrat}] inventaire absent : {} — créer `tests/w15_misc_cases/inventory.txt`, \
         une ligne par scénario : `nom | GBATEK <section> | {SOURCE_EPINGLEE} <symbole>`",
        chemin.display()
    );
    std::fs::read_to_string(&chemin).unwrap_or_default()
}

/// Analyse les lignes utiles. Une ligne mal formée est **ignorée** : le
/// contrat qui la concerne échouera sur une liste explicite, pas sur une
/// erreur de compilation ni une indexation non bornée.
fn entrees(inventaire: &str) -> Vec<Entree<'_>> {
    inventaire
        .lines()
        .filter(|ligne| {
            let ligne = ligne.trim();
            !ligne.is_empty() && !ligne.starts_with('#')
        })
        .filter_map(|ligne| {
            let mut champs = ligne.split('|');
            let nom = champs.next()?.trim();
            let gbatek = champs.next()?.trim();
            let source = champs.next()?.trim();
            if nom.is_empty() || gbatek.is_empty() || source.is_empty() || champs.next().is_some() {
                return None;
            }
            Some(Entree {
                nom,
                gbatek,
                source,
            })
        })
        .collect()
}

/// Compare sans tenir compte de la casse, des tirets ni des séparateurs de
/// chemin : `H-Blank` et `hblankBit` désignent la même rubrique.
fn normalise(texte: &str) -> String {
    texte
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect()
}

fn provenance_conforme(gbatek: &str, rubrique: &str) -> bool {
    gbatek
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("gbatek")
        && normalise(gbatek).contains(&normalise(rubrique))
}

fn source_conforme(source: &str, symbole: &str) -> bool {
    let source = normalise(source);
    source.contains(&normalise(SOURCE_EPINGLEE)) && source.contains(&normalise(symbole))
}

/// Ratio `N/M` (compteur de réussite) ou valeur hexadécimale (oracle), sans
/// expression régulière ni dépendance : le diagnostic est imprimé par le
/// contrat, jamais recopié dans le code sous forme de valeur de score.
fn motif_interdit(ligne: &str) -> Option<&'static str> {
    let carecteres: Vec<char> = ligne.chars().collect();
    for (index, caractere) in carecteres.iter().enumerate() {
        if *caractere == '/' {
            let gauche = carecteres[..index]
                .iter()
                .rev()
                .find(|c| !c.is_whitespace())
                .copied();
            let droite = carecteres[index + 1..]
                .iter()
                .find(|c| !c.is_whitespace())
                .copied();
            if gauche.is_some_and(|c| c.is_ascii_digit())
                && droite.is_some_and(|c| c.is_ascii_digit())
            {
                return Some("ratio de réussite `N/M`");
            }
        }
        if *caractere == 'x'
            && index > 0
            && carecteres[index - 1] == '0'
            && carecteres
                .get(index + 1)
                .is_some_and(|c| c.is_ascii_hexdigit())
        {
            return Some("valeur hexadécimale d'oracle");
        }
    }
    for marqueur in ["passes", "totalResults"] {
        if ligne.contains(marqueur) {
            return Some("compteur du harnais");
        }
    }
    None
}

/// C1 — l'inventaire doit exister et nommer exactement, dans l'ordre de la
/// table épinglée, les trois scénarios Misc. Aucun nom inventé, aucun doublon.
#[test]
fn inventaire_nomme_les_trois_scenarios_de_la_source_epinglee() {
    let inventaire = lire_inventaire("C1");
    let entrees = entrees(&inventaire);
    const NOMS: [&str; SPECS.len()] = [SPECS[0].nom, SPECS[1].nom, SPECS[2].nom];
    let noms: Vec<&str> = entrees.iter().map(|entree| entree.nom).collect();
    assert_eq!(
        noms, NOMS,
        "C1 : l'inventaire doit reproduire les identifiants de `miscEdgeTests[]` \
         dans l'ordre de la source épinglée — lignes analysées : {noms:?}"
    );
}

/// C2 — chaque scénario porte sa provenance : une section GBATEK avec la
/// rubrique matérielle du scénario, et le fichier source épinglé avec son
/// symbole. Une provenance générique ne suffit pas.
#[test]
fn provenance_gbatek_et_fichier_source_pour_chaque_scenario() {
    let inventaire = lire_inventaire("C2");
    let entrees = entrees(&inventaire);
    let mut manques: Vec<String> = Vec::new();
    for spec in &SPECS {
        let Some(entree) = entrees.iter().find(|entree| entree.nom == spec.nom) else {
            manques.push(format!("{} : scénario absent de l'inventaire", spec.nom));
            continue;
        };
        if !provenance_conforme(entree.gbatek, spec.rubrique) {
            manques.push(format!(
                "{} : provenance GBATEK « {} » sans la rubrique « {} »",
                spec.nom, entree.gbatek, spec.rubrique
            ));
        }
        if !source_conforme(entree.source, spec.symbole) {
            manques.push(format!(
                "{} : source « {} » ne cite pas `{}` et `{}`",
                spec.nom, entree.source, SOURCE_EPINGLEE, spec.symbole
            ));
        }
    }
    assert!(
        manques.is_empty(),
        "C2 : provenance incomplète dans `{INVENTAIRE}` : {manques:?}"
    );
}

/// C3 — l'inventaire est documentaire : ni ratio de réussite, ni valeur
/// d'oracle, ni nom de compteur du harnais. Le contrôle du verdict et de ses
/// compteurs reste à `tests/verdict_ledger.rs` et à `check-doc-drift.sh` :
/// il n'est pas dupliqué ici.
#[test]
fn inventaire_sans_compteur_de_reussite_ni_valeur_oracle() {
    let inventaire = lire_inventaire("C3");
    let mut fautes: Vec<String> = Vec::new();
    for (index, ligne) in inventaire.lines().enumerate() {
        if let Some(motif) = motif_interdit(ligne) {
            fautes.push(format!(
                "{INVENTAIRE}:{} : {motif} dans « {} »",
                index + 1,
                ligne.trim()
            ));
        }
    }
    assert!(
        fautes.is_empty(),
        "C3 : aucun score ni oracle ne doit être recopié dans l'inventaire : {fautes:?}"
    );
}

/// C4 — l'inventaire ne special-case ni la ROM épinglée, ni le PC final, ni
/// les touches du menu ; il ne porte pas non plus de doublon de scénario.
#[test]
fn inventaire_sans_special_casing_de_rom_de_pc_ou_de_touche() {
    let inventaire = lire_inventaire("C4");
    let mut fautes: Vec<String> = Vec::new();
    for (index, ligne) in inventaire.lines().enumerate() {
        for interdit in INTERDITS {
            if ligne.contains(interdit) {
                fautes.push(format!(
                    "{INVENTAIRE}:{} : marqueur « {interdit} »",
                    index + 1
                ));
            }
        }
    }
    let mut vus: Vec<&str> = Vec::new();
    for entree in &entrees(&inventaire) {
        if vus.contains(&entree.nom) {
            fautes.push(format!("doublon de scénario : « {} »", entree.nom));
        } else {
            vus.push(entree.nom);
        }
    }
    assert!(
        fautes.is_empty(),
        "C4 : l'inventaire reste purement documentaire et sans doublon : {fautes:?}"
    );
}
