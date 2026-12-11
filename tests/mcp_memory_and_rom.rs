//! Contrats TDD — écriture mémoire et frontière hôte/bibliothèque pour la ROM (lot T2).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/mcp-poste-dev-tdd`. Aucun test existant, aucun crate, aucun manifeste,
//! aucun document, aucune ROM et aucune zone LEDGER ne sont touchés.
//!
//! # Dette cadrée
//!
//! Le serveur MCP n'expose aujourd'hui aucune écriture mémoire : `Session`
//! possède bien `write_memory`, mais elle écrit dans le miroir 64 Ko de la
//! session, pas sur le bus matériel attaché. Aucun outil `write_memory` n'existe
//! dans `McpServer::outil`. Le chargement d'une ROM doit rester une affaire
//! d'hôte : `McpServer::handle` est pur, sans accès fichier piloté par `params`.
//!
//! Les API absentes sont vérifiées par inspection du texte source. Le seul
//! test comportemental utilise `gba_core::Machine::load_rom` sur une machine
//! locale avec un octet : erreur explicite, sans panique et sans_SYSTEM FS.
//!
//! Aucune adresse n'est une valeur d'oracle : les bornes ROM sont celles de la
//! spec GBATEK, pas un score ni une ancre de verdict.

use gba_core::{Machine, RomError};
use gba_cpu::Cpu;
use gba_mem::MemoryMap;

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide : le contrat
/// échoue par assertion, jamais par `unwrap`. ADR-003 : aucune ROM ouverte.
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Tous les fichiers Rust d'un dossier, récursivement.
fn sources_sous(relatif: &str) -> Vec<String> {
    fn visiter(chemin: &std::path::Path, sortie: &mut Vec<String>) {
        let Ok(entrees) = std::fs::read_dir(chemin) else {
            return;
        };
        for entree in entrees.flatten() {
            let chemin_enfant = entree.path();
            if chemin_enfant.is_dir() {
                visiter(&chemin_enfant, sortie);
            } else if chemin_enfant.extension().and_then(|e| e.to_str()) == Some("rs") {
                sortie.push(std::fs::read_to_string(&chemin_enfant).unwrap_or_default());
            }
        }
    }
    let mut sortie = Vec::new();
    visiter(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif),
        &mut sortie,
    );
    sortie
}

/// Corps délimité par accolades qui suit un marqueur, sans indexation non
/// bornée ni panique.
fn corps_apres(source: &str, marqueur: &str) -> String {
    let Some(debut) = source.find(marqueur) else {
        return String::new();
    };
    let Some(relatif) = source[debut..].find('{') else {
        return String::new();
    };
    let ouverture = debut + relatif;
    let mut profondeur = 0_usize;
    for (decalage, caractere) in source[ouverture..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return source[ouverture..ouverture + decalage + 1].to_string();
                }
            }
            _ => {}
        }
    }
    source[ouverture..].to_string()
}

fn contient_un(source: &str, marqueurs: &[&str]) -> bool {
    marqueurs.iter().any(|marqueur| source.contains(marqueur))
}

/// L'outil `write_memory` doit écrire sur le bus de la machine attachée :
/// `Bus::write8`/`write16`/`write32`, avec repli sur `Session::write_memory`
/// lorsqu'aucune machine n'est attachée.
fn verifie_write_memory_ecrit_sur_le_bus_avec_repli_session() {
    let source = lire("crates/gba-mcp/src/lib.rs");
    let outil = corps_apres(&source, "fn outil(");
    assert!(
        !outil.is_empty(),
        "le dispatch des outils du serveur doit être identifiable"
    );
    assert!(
        outil.contains("\"write_memory\" =>"),
        "l'outil write_memory doit être exposé par McpServer::outil"
    );

    let bras = corps_apres(&outil, "\"write_memory\" =>");
    assert!(
        !bras.is_empty(),
        "le corps de l'outil write_memory doit être identifiable"
    );
    assert!(
        contient_un(&bras, &["write8", "write16", "write32"]),
        "write_memory doit appeler une écriture bus bornée (write8/write16/write32)"
    );
    assert!(
        bras.contains("machine"),
        "l'écriture doit viser la machine réelle attachée, pas seulement le miroir de session"
    );
    assert!(
        contient_un(
            &bras,
            &[
                "session.write_memory",
                "Session::write_memory",
                "self.session.write_memory"
            ]
        ),
        "sans machine attachée, write_memory doit replier sur Session::write_memory"
    );
}

/// La fenêtre ROM GBATEK `08000000h..0E000000h` ne peut pas être modifiée de
/// façon persistante : refus explicite ou marquage « non persistant ».
fn verifie_plage_rom_protegee_ou_marquee_non_persistante() {
    let source = lire("crates/gba-mcp/src/lib.rs");
    let outil = corps_apres(&source, "fn outil(");
    assert!(
        outil.contains("\"write_memory\" =>"),
        "la protection ROM doit être portée par l'outil write_memory"
    );
    let bras = corps_apres(&outil, "\"write_memory\" =>");

    assert!(
        contient_un(&source, &["0x0800_0000", "0x08000000", "ROM0", "ROM_START"]),
        "la borne basse de la plage ROM GBATEK doit être explicite dans la source"
    );
    assert!(
        contient_un(
            &source,
            &["0x0E00_0000", "0x0E000000", "ROM_END", "0x0e00_0000"]
        ),
        "la borne haute de la plage ROM GBATEK doit être explicite dans la source"
    );
    assert!(
        contient_un(
            &bras,
            &[
                "Err(",
                "-32602",
                "non_persistant",
                "non persistant",
                "refus"
            ]
        ),
        "une écriture dans la ROM doit être refusée ou marquée non persistante"
    );
}

/// `load_rom` est piloté par l'hôte (`--rom`) ; la bibliothèque reste pure :
/// aucun accès fichier, aucun `load_rom` déclenché par les `params` de l'outil.
fn verifie_load_rom_appartient_a_l_hote_et_pas_aux_params() {
    let hote: String = sources_sous("crates/gba-app/src/").into_iter().collect();
    assert!(
        hote.contains("--rom"),
        "le binaire hôte doit accepter le chemin ROM via --rom"
    );

    let bibliotheque = lire("crates/gba-mcp/src/lib.rs");
    for acces in [
        "std::fs",
        "fs::read",
        "fs::write",
        "File::open",
        "read_to_string",
    ] {
        assert!(
            !bibliotheque.contains(acces),
            "la bibliothèque MCP doit rester sans accès fichier : {acces}"
        );
    }
    let outil = corps_apres(&bibliotheque, "fn outil(");
    // Contrat T2 antérieur à la capacité hôte : `load_rom` y était interdit
    // absolument dans `outil`. Design A (#194, arbitrage humain du 2026-12-12) :
    // le bras est admis seulement s'il demande les octets au `ChargeurRom`
    // injecté par l'hôte (`lire_rom(`) ; aucune E/S ni résolution de chemin
    // pilotée par `params` n'est permise (contrôlée plus haut), et l'ordre
    // `charger_rom` puis `reinitialiser` reste garanti par le contrat W33.
    if outil.contains("load_rom") {
        assert!(
            outil.contains("lire_rom("),
            "le bras load_rom de McpServer::outil doit obtenir les octets du ChargeurRom injecté par l'hôte (lire_rom), jamais depuis params"
        );
    }
}

/// API existante : une image d'un seul octet est rejetée proprement, sans
/// panique et sans effet sur le compteur de cycles. Aucun fichier n'est lu.
fn verifie_load_rom_avec_un_octet_est_une_erreur_sans_panique() {
    let mut machine = Cpu::new(MemoryMap::new());
    let cycle_avant = machine.cycle();
    let image = [0_u8];

    let resultat = machine.load_rom(&image);
    assert!(
        resultat.is_err(),
        "une image plus courte que le header GBATEK doit être refusée"
    );
    assert_eq!(
        resultat,
        Err(RomError::TooSmall { len: image.len() }),
        "l'erreur doit être explicite et typée"
    );
    assert_eq!(
        machine.cycle(),
        cycle_avant,
        "un chargement refusé ne doit pas faire avancer la machine"
    );
}

/// Point d’entrée unique des contrats TDD de ce fichier : il reste
/// `#[ignore = "WIP"]` jusqu’à la livraison des API attendues, puis le retrait
/// de cet attribut active l’ensemble des vérifications sans rien modifier.
#[test]
fn contrats_memoire_et_frontiere_rom() {
    verifie_write_memory_ecrit_sur_le_bus_avec_repli_session();
    verifie_plage_rom_protegee_ou_marquee_non_persistante();
    verifie_load_rom_appartient_a_l_hote_et_pas_aux_params();
    verifie_load_rom_avec_un_octet_est_une_erreur_sans_panique();
}
