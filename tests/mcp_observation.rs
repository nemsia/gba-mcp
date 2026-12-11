//! Contrats TDD — observation mémoire, capture d'écran et état vidéo pour l'agent de jeu.
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/mcp-jeu-tdd`. Aucun contrat existant n'est modifié (PR #168 incluse),
//! aucun crate, manifeste, script, document ni ROM n'est touché.
//!
//! # Dette cadrée
//!
//! La note d'usage de l'agent `gba-jeu` signale quatre angles morts :
//!
//! - `read_memory` ne lit que le miroir de session (64 Ko) ; `raw_read16()` est
//!   volontairement limité à IO/palette/VRAM/OAM et donne 0 en EWRAM/IWRAM.
//!   L'observation doit atteindre le **bus** de la machine attachée, avec un
//!   accès générique (`read_u16`/`read_u32` ou paramètre `width`), tout en
//!   conservant le repli session ;
//! - `screenshot()` doit partir du framebuffer RGB555 **de l'hôte** (`App`),
//!   en 240×160 demi-mots, sans ajouter de dépendance `png` ni de `gba-ppu`
//!   dans `gba-mcp` ;
//! - `get_video_state()` doit exposer `DISPCNT`, les défilements `BGxHOFS`/
//!   `BGxVOFS`, la palette et un **OAM décodé** (x, y, tuile, priorité,
//!   masqué), pas un dump d'octets ;
//! - l'écran de crash `agb` est détecté ailleurs (voir `mcp_panic_detection`).
//!
//! Les API absentes sont vérifiées par **inspection du texte source** (commentaires
//! retirés), jamais appelées directement : la compilation reste intacte. Deux
//! vérifications portent sur l'API existante et restent vraies après livraison.
//! Aucune position de sprite, valeur de scroll, coordonnée, valeur de verdict,
//! score, ancre ni compteur n'est recopiée.

use gba_core::Bus;
use gba_mem::MemoryMap;
use std::fs;

/// Adresses GBATEK des RAM : la limite de `raw_read16` est documentée par le
/// test comportemental, sans figer de contenu mémoire.
const EWRAM: u32 = 0x0200_0000;
const IWRAM: u32 = 0x0300_0000;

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

/// `read_memory` doit atteindre le bus matériel (lectures 8/16/32 bits) pour
/// EWRAM et IWRAM, et garder le repli sur le miroir de session.
fn verifie_read_memory_couvre_toutes_les_regions() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let outil = corps_apres(&source, "fn outil(");
    assert!(
        outil.contains("\"read_memory\" =>"),
        "read_memory doit rester exposé par McpServer::outil"
    );
    let bras = corps_apres(&outil, "\"read_memory\" =>");
    assert!(
        !bras.is_empty(),
        "le corps de read_memory doit être identifiable"
    );
    assert!(
        contient_un(&bras, &["read8(", "read16(", "read32("]),
        "read_memory doit effectuer une lecture bus bornée, pas seulement lire le miroir"
    );
    assert!(
        bras.contains("machine") || bras.contains("bus"),
        "la lecture doit viser la machine attachée, pas seulement la session"
    );
    assert!(
        bras.contains("session") || bras.contains("octets"),
        "le repli sur le miroir de session doit être conservé"
    );
    assert!(
        contient_un(
            &source,
            &["EWRAM", "ewram", "0x0200_0000", "0x02000000", "0x0200"]
        ),
        "la couverture EWRAM doit être explicite dans la source"
    );
    assert!(
        contient_un(
            &source,
            &["IWRAM", "iwram", "0x0300_0000", "0x03000000", "0x0300"]
        ),
        "la couverture IWRAM doit être explicite dans la source"
    );
}

/// Un accès générique est nécessaire pour lire la pile de panic en RAM.
fn verifie_acces_generique_en_largeur() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    assert!(
        contient_un(
            &source,
            &["read_u16", "read_u32", "\"width\"", "width", "largeur"]
        ),
        "un accès générique read_u16/read_u32 ou un paramètre width documenté est requis"
    );
}

/// La capture doit venir du framebuffer RGB555 pré-alloué côté hôte `gba-app`,
/// aux dimensions natives, sans dépendance `png` ni `gba-ppu` dans `gba-mcp`.
fn verifie_capture_depuis_le_framebuffer_hote() {
    let mcp = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let app = sans_commentaires(&lire("crates/gba-app/src/lib.rs"));
    let outil = corps_apres(&mcp, "fn outil(");
    assert!(
        contient_un(&outil, &["\"screenshot\" =>", "\"dump_framebuffer\" =>"]),
        "une capture d'écran doit être exposée comme outil MCP"
    );
    assert!(
        app.contains("pub fn framebuffer"),
        "la capture doit passer par App::framebuffer() de l'hôte gba-app"
    );
    let hotes = format!("{mcp}\n{app}");
    assert!(
        hotes.contains("framebuffer()") && (hotes.contains("&[u16]") || hotes.contains("Vec<u16>")),
        "le framebuffer doit être exporté en demi-mots RGB555 bruts"
    );

    let constantes = sans_commentaires(&lire("crates/gba-core/src/constants.rs"));
    assert!(
        constantes.contains("pub const SCREEN_WIDTH: u16 = 240;")
            && constantes.contains("pub const SCREEN_HEIGHT: u16 = 160;"),
        "les dimensions natives GBATEK doivent rester la source de vérité"
    );
    assert!(
        contient_un(&hotes, &["SCREEN_WIDTH", "240"])
            && contient_un(&hotes, &["SCREEN_HEIGHT", "160"]),
        "la capture doit être dimensionnée sur la résolution native 240x160"
    );

    let manifeste_mcp = lire("crates/gba-mcp/Cargo.toml");
    let manifeste_app = lire("crates/gba-app/Cargo.toml");
    assert!(
        !manifeste_mcp.contains("gba-ppu"),
        "gba-mcp ne doit pas dépendre de gba-ppu : l'observation reste côté hôte"
    );
    assert!(
        !manifeste_mcp.contains("png"),
        "gba-mcp ne dépend pas de png : l'encodage reste chez l'hôte (png dans gba-app : {})",
        manifeste_app.contains("png")
    );
    // `gba-app` peut déclarer `png` pour la capture hébergée (Option B) ;
    // sa présence n'est pas exigée ici (la branche TDD doit rester verte sur `main`).
}

/// `get_video_state` doit décoder l'OAM (attributs puis champs) au lieu de
/// renvoyer un dump d'octets, et exposer registres, palette et défilements.
fn verifie_etat_video_avec_oam_decode() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let outil = corps_apres(&source, "fn outil(");
    assert!(
        outil.contains("\"get_video_state\" =>"),
        "get_video_state doit être exposé par McpServer::outil"
    );
    let bras = corps_apres(&outil, "\"get_video_state\" =>");
    assert!(
        !bras.is_empty(),
        "le corps de get_video_state doit être identifiable"
    );
    assert!(
        contient_un(&bras, &["DISPCNT", "0x0400_0000"]),
        "le registre DISPCNT doit être observé"
    );
    assert!(
        contient_un(&bras, &["HOFS", "0x0400_0010"]),
        "les défilements horizontaux BGxHOFS doivent être observés"
    );
    assert!(
        bras.contains("VOFS"),
        "les défilements verticaux BGxVOFS doivent être observés"
    );
    assert!(
        bras.contains("palette") || bras.contains("0x0500_0000"),
        "la palette doit être observée"
    );
    assert!(
        bras.contains("oam") || bras.contains("OAM") || bras.contains("0x0700_0000"),
        "l'OAM doit être observée"
    );

    assert!(
        contient_un(&source, &["attr0", "attr1", "attr2"]),
        "le décodage OAM doit lire les attributs GBATEK ATTR0/ATTR1/ATTR2"
    );
    assert!(
        contient_un(&source, &["\"x\"", "\"position_x\""])
            && contient_un(&source, &["\"y\"", "\"position_y\""])
            && contient_un(&source, &["\"tuile\"", "\"tile\""])
            && contient_un(&source, &["\"priorite\"", "\"priority\""])
            && contient_un(&source, &["\"masque\"", "\"hidden\""]),
        "chaque entrée OAM doit être décodée : x, y, tuile, priorité et masquage"
    );
    assert!(
        contient_un(&source, &["\"sprites\"", "\"objets\"", "\"oam_decoded\""]),
        "le rapport doit porter une liste d'objets décodés, pas un dump brut"
    );
}

/// API existante : sur une carte neuve, l'observation pure `raw_read16` donne
/// 0 en EWRAM et IWRAM. Cela documente la limite signalée par l'agent jeu et
/// reste vrai même après l'ajout d'un accès générique.
fn verifie_limite_raw_read16_sur_les_ram() {
    let carte = MemoryMap::new();
    assert_eq!(
        carte.raw_read16(EWRAM),
        0,
        "EWRAM hors régions partagées : raw_read16 ne lit pas la RAM"
    );
    assert_eq!(
        carte.raw_read16(IWRAM),
        0,
        "IWRAM hors régions partagées : raw_read16 ne lit pas la RAM"
    );
}

/// Point d'entrée unique : il reste `#[ignore = "WIP"]` jusqu'à la livraison,
/// puis seul cet attribut est retiré — aucune assertion n'est reformulée.
#[test]
fn contrats_observation_memoire_video_et_capture() {
    verifie_read_memory_couvre_toutes_les_regions();
    verifie_acces_generique_en_largeur();
    verifie_capture_depuis_le_framebuffer_hote();
    verifie_etat_video_avec_oam_decode();
    verifie_limite_raw_read16_sur_les_ram();
}
