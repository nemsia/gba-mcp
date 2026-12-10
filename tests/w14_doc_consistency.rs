//! Contrats de cohérence documentaire de la vague W14 — périmètre `@qa-reviewer`.
//!
//! Quatre contrats sont restés `#[ignore = "WIP"]` (RED sur la base à la
//! rédaction) et verrouillaient que la documentation normative et le contrat
//! `gba-core` ne décrivent plus comme « à livrer » des mécanismes déjà intégrés
//! : fenêtre d'IRQ (ADR-009), échantillonnage des compteurs I/O (ADR-010) et
//! lecture mémoire pure PPU/APU (ADR-011).
//!
//! Depuis la livraison, ces contrats sont armés et verts : l'ancien attribut a
//! été retiré, sans modifier la moindre vérification.
//!
//! # Source et périmètre
//!
//! Les quatre sources sont lues à la compilation par `include_str!` : les
//! trois ADR et `crates/gba-core/src/bus.rs`. Aucun fichier n'est écrit, aucun
//! `docs/` ni `crates/*` n'est modifié, aucune commande n'est lancée. Aucun
//! compteur de gate, aucune valeur de verdict, aucune ancre de score n'est
//! recopié ici : les libellés restent la propriété de `scripts/gate.sh` et la
//! vérification des compteurs dans la documentation celle de
//! `scripts/check-doc-drift.sh`, qu'il ne s'agit pas de dupliquer.
//!
//! # Ce que les contrats interdisent
//!
//! - la prose de livraison future (« sera livré en `feat/*` », « pas encore
//!   livré », « câblage futur », « surchargera ») dans les ADR 009/010/011 ;
//! - les numéros de ticket cités comme travail en attente (`S9-06`, `S2-27`)
//!   alors que ces tickets sont livrés ;
//! - les commentaires des accesseurs correspondants de `gba_core::Bus`
//!   (`irq_window`, `timer_read_elapsed_cycles`, `raw_read16`) qui décrivent
//!   encore une surcharge future — y compris l'attribution erronée du ticket
//!   `S5-04` au câblage `gba-mem` (le contrat `S5-04` est livré ; le câblage
//!   est le ticket `S2-27`).
//!
//! Un motif interdit est signalé avec son numéro de ligne, calculé à partir de
//! la source lue — jamais sous forme de valeur codée en dur. Journal RED
//! historique (non rejoué) :
//! `cargo test --test w14_doc_consistency -- --ignored --nocapture`.

const ADR_009: &str = include_str!("../docs/architecture/adr/009-fenetre-irq-halt.md");
const ADR_010: &str = include_str!("../docs/architecture/adr/010-attribution-cycle-lecture-io.md");
const ADR_011: &str = include_str!("../docs/architecture/adr/011-acces-memoire-ppu-apu.md");
const BUS: &str = include_str!("../crates/gba-core/src/bus.rs");

/// Numéros de ligne (base 1) des lignes contenant un motif, pour un diagnostic
/// sans valeur recopiée et sans effet de bord.
fn lignes_avec(source: &str, motif: &str) -> Vec<usize> {
    source
        .lines()
        .enumerate()
        .filter_map(|(index, ligne)| ligne.contains(motif).then_some(index + 1))
        .collect()
}

/// Échoue avec la liste des motifs encore présents et leurs lignes exactes.
fn assert_sans_drive(source: &str, nom: &str, motifs: &[&str]) {
    let presents: Vec<(&str, Vec<usize>)> = motifs
        .iter()
        .filter_map(|motif| {
            let lignes = lignes_avec(source, motif);
            (!lignes.is_empty()).then_some((*motif, lignes))
        })
        .collect();
    assert!(
        presents.is_empty(),
        "{nom} décrit encore une livraison future ou un ticket en attente : {presents:?}"
    );
}

/// ADR-009 : la fenêtre d'IRQ est livrée ; le backlog W10 existe et la
/// re-dérivation S9-06 est close. Aucune de ces étapes ne doit être écrite au
/// futur dans le document normatif.
#[test]
fn adr009_sans_prose_de_livraison_ni_ticket_en_attente() {
    assert_sans_drive(
        ADR_009,
        "ADR-009",
        &[
            "`backlog-vague-w10.md` n'est pas encore présent sur `origin/main`",
            "contrat TDD de la vague W10",
            "(S9-06) avant",
        ],
    );
}

/// ADR-010 : le contrat `S5-04` et son câblage `S2-27` sont livrés ; la prose
/// « câblage futur » et « seront livrés en `feat/*` par le ticket … » est une
/// dérive d'état, pas une décision GBATEK.
#[test]
fn adr010_sans_prose_de_livraison_ni_ticket_en_attente() {
    assert_sans_drive(
        ADR_010,
        "ADR-010",
        &[
            "câblage futur S2-27",
            "seront livrés en `feat/*` par le ticket S2-27",
            "ticket S2-27)** possède le câblage futur",
        ],
    );
}

/// ADR-011 : `raw_read16` est intégré et le rendu bus-backed est couvert ;
/// aucune phrase ne doit encore annoncer une surcharge ou un câblage à venir.
#[test]
fn adr011_sans_prose_de_livraison_future() {
    assert_sans_drive(
        ADR_011,
        "ADR-011",
        &[
            "tant que la surcharge n'est pas livrée en `feat/*`",
            "`@dev-core` surchargera `raw_read16`",
            "`@dev-media` rendra le",
            "câblage `feat/*` n'est pas",
        ],
    );
}

/// `gba-core` : les commentaires des trois accesseurs ajoutés par les ADR
/// 009/010/011 ne doivent plus décrire une surcharge à livrer. Le motif
/// `(ticket S5-04)` est en outre une attribution erronée : `S5-04` est le
/// contrat, `S2-27` le câblage `gba-mem`.
#[test]
fn commentaires_bus_sans_surcharge_future_sur_les_trois_accesseurs() {
    assert_sans_drive(
        BUS,
        "crates/gba-core/src/bus.rs",
        &[
            "Un bus chargeant une image BIOS différente peut surcharger la méthode",
            "La surcharge de `gba-mem` sera",
            "(ticket S5-04)",
            "`gba-mem` surchargera en `feat/*`",
        ],
    );
}
