//! Contrats TDD — détection de l'écran de crash `agb` par observation pure.
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/mcp-jeu-tdd`. Aucun contrat existant n'est modifié, aucun crate,
//! manifeste, script, document ni ROM n'est touché.
//!
//! # Dette cadrée
//!
//! La note d'usage de l'agent `gba-jeu` décrit un crash `agb` qui passe le
//! contrôleur en **mode bitmap 3** (`DISPCNT = 0x0403`) et stocke la pile
//! d'appels dans un `Vec<u32>` en EWRAM via `ExternalAllocator`. L'outil
//! attendu `detect_panic` doit :
//!
//! 1. lire `DISPCNT` et reconnaître le mode bitmap 3, sans valeur d'oracle
//!    externe (ni ELF, ni `addr2line`, ni fichier pilote par les paramètres) ;
//! 2. restituer la pile depuis l'EWRAM sous forme de `Vec<u32>` d'adresses,
//!    avec une provenance explicite et **aucun symbole fabriqué** ;
//! 3. rester une observation pure : ni pas CPU, ni écriture sur le bus.
//!
//! L'API absente est vérifiée par **inspection du texte source** (commentaires
//! retirés), jamais appelée directement. Le contrôle comportemental porte sur
//! l'API existante : une écriture dans `DISPCNT` reste lisible par
//! `raw_read16`, preuve que le registre est observable sans ROM. Aucun PC,
//! compteur, verdict ni score n'est recopié ; `0x0403` est la valeur GBATEK du
//! mode bitmap 3, pas une ancre de résultat.

use gba_core::Bus;
use gba_mem::MemoryMap;
use std::fs;

/// GBATEK `04000000h` — `DISPCNT`.
const DISPCNT: u32 = 0x0400_0000;
/// GBATEK — sélection du mode bitmap 3 dans les bits 0..2 de `DISPCNT`.
const MODE_BITMAP_3: u16 = 0x0403;
/// GBATEK `02000000h` — base de l'EWRAM.
const EWRAM: u32 = 0x0200_0000;

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide : l'assertion
/// échoue avec un diagnostic explicite, jamais par une erreur de compilation.
fn lire(relatif: &str) -> String {
    fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : une documentation
/// qui mentionne un outil ne doit pas satisfaire un contrat à sa place.
fn sans_commentaires(source: &str) -> String {
    let mut sortie = String::new();
    let mut en_bloc = false;
    for ligne in source.lines() {
        let mut code = String::new();
        let mut caracteres = ligne.chars().peekable();
        while let Some(caractere) = caracteres.next() {
            if en_bloc {
                if caractere == '*' && caracteres.peek() == Some(&'/') {
                    caracteres.next();
                    en_bloc = false;
                }
                continue;
            }
            if caractere == '/' && caracteres.peek() == Some(&'/') {
                break;
            }
            if caractere == '/' && caracteres.peek() == Some(&'*') {
                caracteres.next();
                en_bloc = true;
                continue;
            }
            code.push(caractere);
        }
        sortie.push_str(&code);
        sortie.push('\n');
    }
    sortie
}

/// Tranche délimitée par accolades commençant à `ouverture`. Aucune indexation
/// non bornée.
fn corps_entre_accolades(source: &str, ouverture: usize) -> Option<&str> {
    if source.as_bytes().get(ouverture) != Some(&b'{') {
        return None;
    }
    let mut profondeur = 0_usize;
    for (decalage, octet) in source.as_bytes()[ouverture..].iter().enumerate() {
        match octet {
            b'{' => profondeur = profondeur.saturating_add(1),
            b'}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return source.get(ouverture..ouverture + decalage + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Corps délimité par accolades qui suit un marqueur ; chaîne vide si absent.
fn corps_apres(source: &str, marqueur: &str) -> String {
    let Some(debut) = source.find(marqueur) else {
        return String::new();
    };
    let Some(relatif) = source[debut..].find('{') else {
        return String::new();
    };
    corps_entre_accolades(source, debut + relatif)
        .unwrap_or("")
        .to_string()
}

fn contient_un(source: &str, marqueurs: &[&str]) -> bool {
    marqueurs.iter().any(|marqueur| source.contains(marqueur))
}

/// L'outil lit `DISPCNT`, repère le mode bitmap 3 et ne consulte aucune source
/// d'oracle externe : ni fichier, ni démonstration de nom de symbole.
fn verifie_detection_mode_bitmap_sans_oracle() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let outil = corps_apres(&source, "fn outil(");
    assert!(
        outil.contains("\"detect_panic\" =>"),
        "detect_panic doit être exposé par McpServer::outil"
    );
    let bras = corps_apres(&outil, "\"detect_panic\" =>");
    assert!(
        !bras.is_empty(),
        "le corps de detect_panic doit être identifiable"
    );
    assert!(
        contient_un(&bras, &["DISPCNT", "0x0400_0000", "0x04000000"]),
        "la détection doit lire le registre DISPCNT"
    );
    assert!(
        bras.contains("0x0403") || bras.contains("0x403"),
        "la détection doit reconnaître le mode bitmap 3 (DISPCNT = 0x0403)"
    );
    for acces in ["File::open", "addr2line", "read_to_string", "std::process"] {
        assert!(
            !source.contains(acces),
            "la détection ne doit consulter aucune source d'oracle externe : {acces}"
        );
    }
}

/// La pile est une lecture d'adresses en EWRAM : `Vec<u32>`, provenance
/// explicite, aucun symbole fabriqué. Aucun CPU ni bus n'est modifié.
fn verifie_pile_ewram_et_observation_pure() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let outil = corps_apres(&source, "fn outil(");
    let bras = corps_apres(&outil, "\"detect_panic\" =>");
    assert!(
        bras.contains("Vec<u32>"),
        "la pile restituée doit être un Vec<u32> d'adresses brutes"
    );
    assert!(
        contient_un(&source, &["EWRAM", "ewram", "0x0200_0000", "0x02000000"]),
        "la pile doit être lue depuis l'EWRAM"
    );
    assert!(
        contient_un(
            &source,
            &["\"provenance\"", "\"adresses\"", "\"addresses\""]
        ),
        "la provenance des valeurs doit être explicite : ce sont des adresses"
    );
    assert!(
        contient_un(&source, &["\"symboles\"", "\"symbols\""]),
        "le rapport doit marquer explicitement le champ des symboles"
    );
    assert!(
        contient_un(&source, &["null", "false", "non_resolus", "bruts"]),
        "aucun symbole ne doit être fabriqué : le marquage doit être explicite"
    );
    for mutation in [
        "step_instruction(",
        "step_frame(",
        "step_frames(",
        "write8(",
        "write16(",
        "write32(",
    ] {
        assert!(
            !bras.contains(mutation),
            "detect_panic est une observation pure : aucun appel à {mutation}"
        );
    }
}

/// API existante : le registre est observable sans charger de ROM. Écrire le
/// mode bitmap 3 puis le relire ne modifie ni la machine ni le compteur de cycles.
fn verifie_dispcnt_observable_sans_rom() {
    let mut carte = MemoryMap::new();
    carte.write16(DISPCNT, MODE_BITMAP_3);
    assert_eq!(
        carte.raw_read16(DISPCNT),
        MODE_BITMAP_3,
        "DISPCNT doit rester lisible par observation pure"
    );
    assert_eq!(
        carte.raw_read16(EWRAM),
        0,
        "la RAM de travail ne doit pas être confondue avec la fenêtre IO"
    );
}

/// Point d'entrée unique : il reste `#[ignore = "WIP"]` jusqu'à la livraison,
/// puis seul cet attribut est retiré — aucune assertion n'est reformulée.
#[test]
#[ignore = "WIP"]
fn contrats_detection_panic_et_pile_appels() {
    verifie_detection_mode_bitmap_sans_oracle();
    verifie_pile_ewram_et_observation_pure();
    verifie_dispcnt_observable_sans_rom();
}
