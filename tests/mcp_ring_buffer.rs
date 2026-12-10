//! Contrats TDD — `RingBuffer` de snapshots *Time-Travel* (S4-01, vague W1).
//!
//! Périmètre `@qa-reviewer`. Ces contrats ont été rédigés **avant** toute
//! implémentation et sont restés `#[ignore = "WIP"]` jusqu'à la PR
//! `feat/mcp-ring-buffer` : seul le retrait de l'attribut était alors autorisé,
//! aucune assertion n'est à modifier.
//!
//! Depuis la livraison, les contrats sont armés et verts : l'attribut a déjà
//! été retiré, sans modifier la moindre vérification.
//!
//! `Frame` est un état local de test : il porte les dérives imposées à toute
//! structure d'état matériel (`Serialize` + `Deserialize`, plus `Debug` et
//! `PartialEq` pour les assertions).

use gba_mcp::RingBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Frame {
    tick: u32,
}

/// Capacité supérieure au nombre de frames poussées : aucun débordement ne
/// perturbe les trois contrats (le remplacement circulaire n'est pas en jeu).
const CAPACITE: usize = 8;

/// Historique de référence : `Frame { tick: 1 }` ... `Frame { tick: 4 }`.
fn historique_quatre_frames() -> RingBuffer<Frame> {
    let mut buffer = RingBuffer::<Frame>::new(CAPACITE);
    for tick in 1..=4 {
        buffer.push(Frame { tick });
    }
    buffer
}

#[test]
fn m1_rewind_retourne_etat_precedent() {
    let mut buffer = historique_quatre_frames();

    assert_eq!(buffer.len(), 4, "prealable : quatre frames empilees");
    assert_eq!(
        buffer.rewind(2),
        Some(&Frame { tick: 2 }),
        "rewind(2) depuis la frame 4 doit rendre l'etat de la frame 2"
    );
}

#[test]
fn m2_rewind_au_dela_de_l_historique_reste_sans_effet() {
    let mut buffer = historique_quatre_frames();

    assert_eq!(buffer.len(), 4, "prealable : quatre frames empilees");
    assert!(!buffer.is_empty(), "prealable : historique non vide");

    assert!(
        buffer.rewind(99).is_none(),
        "un rewind plus long que l'historique doit rendre None"
    );
    assert_eq!(
        buffer.len(),
        4,
        "un rewind infructueux ne doit pas alterer l'historique"
    );
    assert!(
        !buffer.is_empty(),
        "un rewind infructueux ne doit pas vider l'historique"
    );
    assert_eq!(
        buffer.rewind(2),
        Some(&Frame { tick: 2 }),
        "apres echec, l'etat courant reste celui de la frame 4"
    );
}

#[test]
fn m3_serde_aller_retour_preserve_historique() {
    let mut buffer = historique_quatre_frames();
    assert_eq!(buffer.len(), 4, "prealable : quatre frames empilees");

    let serialisation = serde_json::to_string(&buffer);
    assert!(
        serialisation.is_ok(),
        "RingBuffer<Frame> doit etre serialisable en JSON"
    );
    let Ok(json) = serialisation else {
        return;
    };

    let deserialisation = serde_json::from_str::<RingBuffer<Frame>>(&json);
    assert!(
        deserialisation.is_ok(),
        "RingBuffer<Frame> doit etre deserialisable depuis JSON"
    );
    let Ok(mut restaure) = deserialisation else {
        return;
    };

    assert_eq!(
        restaure.len(),
        buffer.len(),
        "l'aller-retour serde doit conserver la taille de l'historique"
    );
    assert_eq!(
        restaure.is_empty(),
        buffer.is_empty(),
        "l'aller-retour serde doit conserver le caractere non vide"
    );

    // Le rembobinage doit produire le meme etat avant et apres aller-retour.
    let avant = buffer.rewind(1);
    let apres = restaure.rewind(1);
    assert_eq!(
        avant,
        Some(&Frame { tick: 3 }),
        "rewind(1) depuis la frame 4 doit rendre la frame 3"
    );
    assert_eq!(
        apres, avant,
        "l'etat rendu par rewind doit survivre a l'aller-retour serde"
    );
}
