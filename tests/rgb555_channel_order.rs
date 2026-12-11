//! Contrat TDD — ordre des canaux et factorisation de la conversion RGB555
//! côté hôte (`gba-app`). Limitation vérifiée sur `/tmp/opencode/shot_start.png` :
//! le demi-mot GBATEK `0x7F0E` était décodé en `(255,197,115)` (orange) alors
//! que `0b0bbbbbgggggrrrrr` impose `(115,197,255)` (bleu).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/rgb555-canal-ordre` basée sur `main` (`fcde194`). Aucune assertion
//! existante, aucun `#[ignore]` existant, aucun crate, manifeste, script,
//! document ni ROM n'est touché. Aucune sonde temporaire n'est ajoutée.
//!
//! # Contrat par inspection du texte source
//!
//! L'API de factorisation n'existe pas encore sur `main` : le contrat est
//! rédigé **avant** l'implémentation, dans le style de
//! `tests/mcp_capture_hote.rs`. Aucun appel à une fonction absente n'est écrit
//! dans le code compilé : la compilation doit rester intacte et le test doit
//! échouer par assertion tant que la surface n'est pas livrée. Les commentaires
//! sont retirés avant recherche : une documentation qui mentionne une fonction
//! ne satisfait pas le contrat à sa place.
//!
//! Surface attendue, verrouillée mot pour mot :
//!
//! 1. `crates/gba-app/src/` définit et réexporte depuis la racine (`lib.rs`)
//!    `pub fn rgb555_vers_rgb8(demi_mot: u16) -> (u8, u8, u8)` ; elle peut
//!    vivre dans un module `rgb555.rs` ou directement dans `lib.rs`.
//! 2. Son corps applique, dans cet ordre de retour `(r, g, b)` :
//!    `demi_mot & 0x1F`, `(demi_mot >> 5) & 0x1F`,
//!    `(demi_mot >> 10) & 0x1F`, avec l'extension 5→8 bits
//!    `(valeur * 255) / 31` conservée telle quelle — aucune calibration,
//!    aucun autre facteur.
//! 3. `crates/gba-app/src/gui.rs` et `crates/gba-app/src/hote_video.rs`
//!    appellent tous deux `rgb555_vers_rgb8(` et ne contiennent plus leur
//!    propre extraction des bits hauts (`let rouge = ... >> 10`,
//!    `canal(*mot >> 10)`).
//! 4. `gba-ppu` n'est pas modifié : le framebuffer reste des demi-mots RGB555
//!    bruts (`&[u16]`) et `gba-app/src/lib.rs` expose toujours
//!    `framebuffer_rgb555(`.
//!
//! Valeurs de référence GBATEK (doc only, **pas** un oracle de verdict) :
//! `0x7F0E → (115,197,255)` et `0x001F → (255,0,0)` après extension
//! `(v * 255) / 31`. Le test unitaire comportemental correspondant sera ajouté
//! par `@dev-media` dans `crates/gba-app/` : ce contrat reste purement statique.
//!
//! Le test est `#[ignore = "WIP"]` jusqu'à la livraison ; seul cet attribut
//! sera retiré, sans modification des assertions.

use std::fs;
use std::path::Path;

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide : le contrat
/// échoue par assertion, jamais par une erreur de compilation.
fn lire(relatif: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif)).unwrap_or_default()
}

/// Tous les fichiers Rust d'un dossier, récursivement.
fn sources_sous(relatif: &str) -> Vec<String> {
    fn visiter(chemin: &Path, sortie: &mut Vec<String>) {
        let Ok(entrees) = fs::read_dir(chemin) else {
            return;
        };
        for entree in entrees.flatten() {
            let chemin_enfant = entree.path();
            if chemin_enfant.is_dir() {
                visiter(&chemin_enfant, sortie);
            } else if chemin_enfant.extension().and_then(|e| e.to_str()) == Some("rs") {
                sortie.push(fs::read_to_string(&chemin_enfant).unwrap_or_default());
            }
        }
    }
    let mut sortie = Vec::new();
    visiter(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif),
        &mut sortie,
    );
    sortie
}

/// Retire les commentaires Rust en conservant les sauts de ligne : une
/// documentation qui mentionne un marqueur ne doit pas satisfaire le contrat.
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

/// Compare les marqueurs indépendamment de la mise en forme : la ponctuation
/// des paramètres n'est pas une spécification, les types et les noms le sont.
fn compacte(texte: &str) -> String {
    texte
        .to_lowercase()
        .chars()
        .filter(|caractere| !caractere.is_whitespace() && *caractere != ',')
        .collect()
}

fn contient(texte: &str, motif: &str) -> bool {
    compacte(texte).contains(&compacte(motif))
}

/// Position d'un marqueur dans le texte compacté : `usize::MAX` si absent,
/// sans indexage non borné ni panique.
fn position(texte: &str, motif: &str) -> usize {
    compacte(texte).find(&compacte(motif)).unwrap_or(usize::MAX)
}

/// Corps délimité par accolades qui suit un marqueur ; `None` si absent.
fn corps_apres(source: &str, marqueur: &str) -> Option<String> {
    let debut = source.find(marqueur)?;
    let relatif = source[debut..].find('{')?;
    let ouverture = debut + relatif;
    let mut profondeur = 0_usize;
    for (decalage, caractere) in source[ouverture..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return Some(source[ouverture..ouverture + decalage + 1].to_string());
                }
            }
            _ => {}
        }
    }
    Some(source[ouverture..].to_string())
}

/// La racine de `gba-app` définit ou réexporte la fonction de conversion :
/// les deux sites hôtes peuvent l'appeler sans dépendre d'un module privé.
fn verifie_surface_publique(app: &str, lib: &str) -> String {
    let signature = "pub fn rgb555_vers_rgb8(demi_mot: u16) -> (u8, u8, u8)";
    assert!(
        contient(app, signature),
        "gba-app doit définir {signature} (dans lib.rs ou rgb555.rs)"
    );
    assert!(
        contient(lib, "pub fn rgb555_vers_rgb8(")
            || (contient(lib, "pub use") && contient(lib, "rgb555_vers_rgb8")),
        "la racine de gba-app (lib.rs) doit exposer publiquement rgb555_vers_rgb8"
    );
    let corps = corps_apres(app, "pub fn rgb555_vers_rgb8(").unwrap_or_default();
    assert!(
        !corps.is_empty(),
        "le corps de rgb555_vers_rgb8 doit être identifiable"
    );
    corps
}

/// GBATEK `0b0bbbbbgggggrrrrr` : rouge = bits 0-4, vert = bits 5-9,
/// bleu = bits 10-14, extension 5→8 bits par `(v * 255) / 31`. L'ordre des
/// expressions dans le corps verrouille l'ordre du triplet retourné.
fn verifie_decomposition(corps: &str) {
    let rouge = "demi_mot & 0x1F";
    let vert = "(demi_mot >> 5) & 0x1F";
    let bleu = "(demi_mot >> 10) & 0x1F";
    let extension = "(valeur * 255) / 31";
    for motif in [rouge, vert, bleu, extension] {
        assert!(
            contient(corps, motif),
            "rgb555_vers_rgb8 doit employer exactement `{motif}` (obtenu : {corps})"
        );
    }
    let (p_rouge, p_vert, p_bleu) = (
        position(corps, rouge),
        position(corps, vert),
        position(corps, bleu),
    );
    assert!(
        p_rouge < p_vert && p_vert < p_bleu,
        "l'extraction doit respecter l'ordre (r, g, b) : rouge {p_rouge} < vert {p_vert} < bleu {p_bleu}"
    );
    assert!(
        !contient(corps, "calibr") && !contient(corps, "ajust"),
        "aucune calibration ni ajustement empirique ne doit remplacer l'extension GBATEK"
    );
}

/// Les deux sites hôtes délèguent à la fonction unique : plus aucune lecture
/// locale des bits hauts, afin d'éviter une nouvelle divergence R/B.
fn verifie_sites_hotes() {
    for relatif in [
        "crates/gba-app/src/gui.rs",
        "crates/gba-app/src/hote_video.rs",
    ] {
        let code = sans_commentaires(&lire(relatif));
        assert!(
            contient(&code, "rgb555_vers_rgb8("),
            "{relatif} doit appeler rgb555_vers_rgb8( au lieu de convertir le demi-mot localement"
        );
        assert!(
            !contient(&code, "let rouge = (demi_mot >> 10)"),
            "{relatif} ne doit plus contenir `let rouge = ... >> 10`"
        );
        assert!(
            !contient(&code, "canal(*mot >> 10)"),
            "{relatif} ne doit plus contenir `canal(*mot >> 10)`"
        );
        assert!(
            !contient(&code, ">> 10"),
            "{relatif} ne doit plus extraire localement les bits hauts du demi-mot"
        );
    }
}

/// Le PPU reste inchangé : le framebuffer est une tranche de demi-mots bruts,
/// et l'hôte continue à l'exposer sans conversion sous `framebuffer_rgb555(`.
fn verifie_framebuffer_brut(lib: &str) {
    assert!(
        contient(lib, "pub fn framebuffer_rgb555("),
        "gba-app/src/lib.rs doit toujours exposer pub fn framebuffer_rgb555("
    );
    let ppu: String = sources_sous("crates/gba-ppu/src/").into_iter().collect();
    let ppu = sans_commentaires(&ppu);
    assert!(
        contient(&ppu, "pub fn framebuffer(&self) -> &[u16]"),
        "gba-ppu doit conserver son framebuffer de demi-mots RGB555 bruts (&[u16])"
    );
}

/// Contrat d'implémentation : rouge tant que la surface de factorisation
/// n'existe pas. Seul l'attribut `#[ignore = "WIP"]` sera retiré à la livraison.
#[test]
#[ignore = "WIP"]
fn contrat_ordre_canaux_rgb555() {
    let app: String = sources_sous("crates/gba-app/src/").into_iter().collect();
    let app = sans_commentaires(&app);
    let lib = sans_commentaires(&lire("crates/gba-app/src/lib.rs"));

    let corps = verifie_surface_publique(&app, &lib);
    verifie_decomposition(&corps);
    verifie_sites_hotes();
    verifie_framebuffer_brut(&lib);
}
