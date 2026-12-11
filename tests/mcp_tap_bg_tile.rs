//! Contrat TDD — outils MCP `tap_keys` et `read_bg_tile` demandés par `gba-jeu`
//! (issue #193, points 4 et 5, P2).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/mcp-tap-bg-tile` (base `main = 7630fa1`). Aucun contrat existant,
//! aucun `#[ignore]` existant, aucun crate, aucun manifeste, aucun script,
//! aucune documentation, aucun LEDGER et aucune ROM ne sont touchés.
//!
//! # Dette cadrée
//!
//! `set_keypad_state` maintient le masque et `step_frames` le réapplique à
//! chaque frame : tester un saut impose aujourd'hui d'alterner à la main les
//! pressions et les relâchements. `tap_keys` doit presser, avancer les frames,
//! puis relâcher avec un front observable, sans jamais fabriquer d'état de
//! touche.
//!
//! Les scénarios calculent aujourd'hui à la main les adresses VRAM des cartes
//! de fond. `read_bg_tile` doit les dériver des registres `BGxCNT` lus sur le
//! bus de la machine attachée ; aucune adresse de carte figée, aucune ROM lue
//! à l'exécution.
//!
//! # Hypothèses documentées (aucune API inventée)
//!
//! - les deux outils sont des bras de `fn outil(` exposés par
//!   `catalogue_outils()` et atteignables par `McpServer::handle` ;
//! - `buttons` et `frames` sont lus depuis `params` avec `entier(parametres, …)` ;
//!   le masque est actif à haut (`KEYINPUT` est actif à 0), relâcher vaut `0`,
//!   et `frames` est borné par `MAX_FRAMES` ;
//! - la séquence d'injection passe par `set_keypad_state` / `set_keys` du bus
//!   attaché. `is_just_pressed` n'existe pas encore dans `crates/` : le contrat
//!   n'appelle pas cette API, il exige la transition matérielle relâché →
//!   pressé → relâché qui la rend observable ;
//! - `BGxCNT` est lu sur le bus à `04000008h + 2 × bg_index`. L'encodage est
//!   celui déjà verrouillé par `crates/gba-ppu/src/lib.rs` : base de tuiles sur
//!   les bits 2-3 (blocs de 16 Ko), base de carte sur les bits 8-12 (blocs de
//!   2 Ko), 256 couleurs sur le bit 7, taille sur les bits 14-15. Une entrée
//!   de carte occupe deux octets, un bloc 32×32 entrées, et l'identifiant de
//!   tuile porte sur dix bits ;
//! - la garde anti-calage vérifie l'outil **et** sa propre source : aucun
//!   verdict, score, ancre, special-case de ROM/suite/touche, et aucune adresse
//!   de carte VRAM figée. Les motifs interdits sont assemblés à l'exécution
//!   pour que l'auto-vérification ne se satisfasse pas elle-même.
//!
//! Le décompte de l'orchestrateur passe de six à huit sondes WIP (les deux
//! contrats ci-dessous) ; le contrat d'alias fusionné après la dernière
//! régénération du LEDGER n'entre pas dans ce décompte de référence.

use std::fs;
use std::path::Path;

/// Fichier du serveur MCP inspecté : les commentaires ne satisfont pas un
/// contrat, seule l'instruction réelle le peut.
const SERVEUR: &str = "crates/gba-mcp/src/lib.rs";
/// Le contrat s'applique aussi à sa propre source (garde anti-calage).
const CONTRAT: &str = "tests/mcp_tap_bg_tile.rs";

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide : le contrat
/// échoue par assertion, jamais par une erreur de compilation.
fn lire(relatif: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif)).unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne.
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

/// Compare les marqueurs indépendamment de la mise en forme et des séparateurs
/// numériques : la ponctuation des paramètres n'est pas une spécification.
fn compacte(texte: &str) -> String {
    texte
        .to_lowercase()
        .chars()
        .filter(|caractere| !caractere.is_whitespace() && *caractere != ',' && *caractere != '_')
        .collect()
}

fn contient(texte: &str, motif: &str) -> bool {
    compacte(texte).contains(&compacte(motif))
}

fn contient_un(texte: &str, motifs: &[&str]) -> bool {
    motifs.iter().any(|motif| contient(texte, motif))
}

/// Corps délimité par accolades qui suit un marqueur ; chaîne vide si absent.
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

/// Corps d'un bras de `match` commençant à la position exacte d'un motif.
/// Les chaînes sont ignorées dans le comptage des délimiteurs ; aucun indexage
/// non borné ni panique.
fn corps_bras(source: &str, position: usize) -> String {
    let apres = &source[position..];
    let Some(fleche) = apres.find("=>") else {
        return String::new();
    };
    let avant = &apres[..fleche];
    if avant.len() > 256
        || avant
            .chars()
            .any(|caractere| matches!(caractere, ',' | ';' | '{' | '}'))
    {
        return String::new();
    }
    let depart = position + fleche + 2;
    let octets = source.as_bytes();
    let (mut accolades, mut parentheses, mut crochets) = (0_i32, 0_i32, 0_i32);
    let (mut chaine, mut echappement) = (false, false);
    let mut index = depart;
    while index < octets.len() {
        let octet = octets[index];
        if chaine {
            if echappement {
                echappement = false;
            } else if octet == b'\\' {
                echappement = true;
            } else if octet == b'"' {
                chaine = false;
            }
            index += 1;
            continue;
        }
        match octet {
            b'"' => chaine = true,
            b'{' => accolades += 1,
            b'}' => {
                if accolades == 0 && parentheses == 0 && crochets == 0 {
                    return source[depart..index].to_string();
                }
                accolades -= 1;
            }
            b'(' => parentheses += 1,
            b')' => parentheses -= 1,
            b'[' => crochets += 1,
            b']' => crochets -= 1,
            b',' if accolades == 0 && parentheses == 0 && crochets == 0 => {
                return source[depart..index].to_string();
            }
            _ => {}
        }
        index += 1;
    }
    source[depart..].to_string()
}

/// Première occurrence de `motif` qui ouvre réellement un bras de `match`.
fn bras_apres(source: &str, motif: &str) -> String {
    let mut debut = 0_usize;
    while let Some(relatif) = source[debut..].find(motif) {
        let position = debut + relatif;
        let corps = corps_bras(source, position);
        if !corps.is_empty() {
            return corps;
        }
        debut = position + motif.len();
    }
    String::new()
}

/// Fin de la première boucle `for`/`while` d'un bras ; les accolades sont
/// comptées sur le texte compacté, sans panique si la boucle est incomplète.
fn fin_boucle(bras: &str) -> Option<usize> {
    let compact = compacte(bras);
    let debut = compact.find("for").or_else(|| compact.find("while"))?;
    let ouverture = debut + compact[debut..].find('{')?;
    let mut profondeur = 0_i32;
    for (decalage, caractere) in compact[ouverture..].char_indices() {
        match caractere {
            '{' => profondeur += 1,
            '}' => {
                profondeur -= 1;
                if profondeur == 0 {
                    return Some(ouverture + decalage + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Tous les littéraux hexadécimaux d'un extrait, séparateurs retirés (les
/// valeurs trop grandes pour `u32` sont ignorées, jamais tronquées).
fn littéraux_hexadécimaux(texte: &str) -> Vec<u32> {
    let compact = compacte(texte);
    let octets = compact.as_bytes();
    let mut sortie = Vec::new();
    let mut index = 0_usize;
    while index + 2 <= octets.len() {
        if octets[index] == b'0' && matches!(octets[index + 1], b'x' | b'X') {
            let debut = index + 2;
            let mut fin = debut;
            while fin < octets.len() && octets[fin].is_ascii_hexdigit() {
                fin += 1;
            }
            if let Ok(valeur) = u32::from_str_radix(&compact[debut..fin], 16) {
                sortie.push(valeur);
            }
            index = fin;
        } else {
            index += 1;
        }
    }
    sortie
}

/// Adresses de cartes interdites, assemblées : le contrat ne les recopie pas.
fn cartes_interdites() -> Vec<String> {
    let base = String::from("0x0600");
    ["8000", "8800", "a000"]
        .iter()
        .map(|bloc| format!("{base}{bloc}"))
        .collect()
}

fn exige(messages: &mut Vec<String>, condition: bool, diagnostic: &str) {
    if !condition {
        messages.push(String::from(diagnostic));
    }
}

/// `McpServer::handle` doit atteindre `fn outil(` : un bras ailleurs dans le
/// fichier ne serait pas un outil MCP.
fn verifie_chemin_handle(code: &str, messages: &mut Vec<String>) {
    let handle = corps_apres(code, "pub fn handle(");
    exige(
        messages,
        contient(&handle, "handle_avec_video("),
        "McpServer::handle doit déléguer à handle_avec_video",
    );
    let video = corps_apres(code, "pub fn handle_avec_video(");
    exige(
        messages,
        contient(&video, "self.appel_outil_avec_video("),
        "tools/call doit passer par appel_outil_avec_video",
    );
    exige(
        messages,
        contient(&video, "self.outil("),
        "handle_avec_video doit pouvoir atteindre fn outil(",
    );
    let appel = corps_apres(code, "fn appel_outil_avec_video(");
    exige(
        messages,
        contient(&appel, "self.handle_avec_video("),
        "appel_outil_avec_video doit revenir par handle_avec_video, sans court-circuiter fn outil(",
    );
}

/// Garde anti-calage, appliquée au bras de l'outil puis à la source du contrat.
fn verifie_garde(bras: &str, messages: &mut Vec<String>, prefixe: &str) {
    let interdits: Vec<String> = [
        "load_rom(",
        "roms/",
        "fs::",
        "read_to_string",
        "File::open",
        "include_bytes!",
        "empirique",
        "mgba",
        "suite",
        "checksum",
        "KEY_A",
        "KEY_B",
        "KEY_DOWN",
        "sky",
        "boss",
        "hud",
    ]
    .iter()
    .map(|motif| String::from(*motif))
    .chain([
        format!("ver{}", "dict"),
        format!("sc{}", "ore"),
        format!("cali{}", "brer"),
    ])
    .collect();
    for motif in &interdits {
        exige(
            messages,
            !contient(bras, motif),
            &format!(
                "{prefixe} : aucun special-case de ROM, de suite, de touche ni de valeur recopiée ({motif})"
            ),
        );
    }
    for adresse in littéraux_hexadécimaux(bras) {
        exige(
            messages,
            !(adresse > 0x0600_0000 && adresse < 0x0602_0000),
            &format!(
                "{prefixe} : aucune adresse de carte VRAM figée ; elle doit être dérivée des bits du registre (obtenu : {adresse:#010x})"
            ),
        );
    }
}

/// Le contrat ne doit pas porter les littéraux qu'il interdit à l'outil.
fn verifie_propre_source(messages: &mut Vec<String>) {
    let source = compacte(&sans_commentaires(&lire(CONTRAT)));
    for motif in cartes_interdites() {
        exige(
            messages,
            !source.contains(&motif),
            "la source du contrat ne doit contenir aucune adresse de carte VRAM figée",
        );
    }
    for motif in [
        format!("ver{}", "dict"),
        format!("sc{}", "ore"),
        format!("anc{}", "re"),
    ] {
        exige(
            messages,
            !source.contains(&motif),
            "la source du contrat ne doit contenir aucun marqueur de résultat recopié",
        );
    }
}

/// Sonde RED 1 — `tap_keys` presse, avance, puis relâche sur le bus attaché.
#[test]
#[ignore = "WIP"]
fn tap_keys_presse_puis_relache_sans_fabriquer_de_touche() {
    let code = sans_commentaires(&lire(SERVEUR));
    let mut messages = Vec::new();
    verifie_chemin_handle(&code, &mut messages);
    verifie_propre_source(&mut messages);

    let catalogue = corps_apres(&code, "fn catalogue_outils()");
    exige(
        &mut messages,
        contient(&catalogue, "\"tap_keys\""),
        "catalogue_outils() doit exposer tap_keys",
    );

    let dispatch = corps_apres(&code, "fn outil(");
    exige(
        &mut messages,
        !dispatch.is_empty(),
        "le dispatch des outils de McpServer doit être identifiable",
    );
    let bras = bras_apres(&dispatch, "\"tap_keys\"");
    exige(
        &mut messages,
        !bras.is_empty(),
        "fn outil( doit contenir un bras \"tap_keys\" (aucun alias de documentation)",
    );

    exige(
        &mut messages,
        contient(&bras, "entier(parametres, \"buttons\")"),
        "tap_keys doit lire le masque buttons dans les paramètres, sans touche fabriquée",
    );
    exige(
        &mut messages,
        contient(&bras, "entier(parametres, \"frames\")"),
        "tap_keys doit lire la durée frames dans les paramètres",
    );
    exige(
        &mut messages,
        contient_un(&bras, &["set_keypad_state", "set_keys("]),
        "tap_keys doit injecter via set_keypad_state / set_keys sur la machine attachée",
    );
    exige(
        &mut messages,
        contient(&bras, "step_frames"),
        "tap_keys doit faire avancer les frames par le chemin officiel step_frames",
    );
    exige(
        &mut messages,
        contient(&bras, "MAX_FRAMES") && contient(&bras, ".min("),
        "tap_keys doit borner frames explicitement (aucune boucle sans limite)",
    );
    exige(
        &mut messages,
        !contient(&bras, "0x04000130") && !contient(&bras, "write16("),
        "tap_keys ne doit pas écrire KEYINPUT directement : le masque passe par le bus officiel",
    );

    let compact = compacte(&bras);
    let fin = fin_boucle(&bras);
    exige(
        &mut messages,
        fin.is_some(),
        "tap_keys doit comporter une boucle sur les frames pressées",
    );
    let relache = compact
        .rfind(&compacte("set_keys("))
        .or_else(|| compact.rfind(&compacte("set_keypad_state(")));
    exige(
        &mut messages,
        relache.is_some(),
        "tap_keys doit relâcher explicitement le masque après la pressée",
    );
    if let (Some(fin), Some(relache)) = (fin, relache) {
        exige(
            &mut messages,
            relache > fin,
            "le relâchement doit suivre la boucle de frames, pas se trouver dans son corps",
        );
    }
    exige(
        &mut messages,
        contient_un(&bras, &["set_keys(0)", "\"buttons\":0", "buttons:0"]),
        "le relâchement doit appliquer le masque zéro (aucune touche pressée)",
    );

    verifie_garde(&bras, &mut messages, "tap_keys");
    assert!(
        messages.is_empty(),
        "contrat tap_keys non livré :\n- {}",
        messages.join("\n- ")
    );
}

/// Sonde RED 2 — `read_bg_tile` dérive la carte de fond du bus matériel.
#[test]
#[ignore = "WIP"]
fn read_bg_tile_derive_la_carte_depuis_les_registres_du_bus() {
    let code = sans_commentaires(&lire(SERVEUR));
    let mut messages = Vec::new();
    verifie_chemin_handle(&code, &mut messages);
    verifie_propre_source(&mut messages);

    let catalogue = corps_apres(&code, "fn catalogue_outils()");
    exige(
        &mut messages,
        contient(&catalogue, "\"read_bg_tile\""),
        "catalogue_outils() doit exposer read_bg_tile",
    );

    let dispatch = corps_apres(&code, "fn outil(");
    exige(
        &mut messages,
        !dispatch.is_empty(),
        "le dispatch des outils de McpServer doit être identifiable",
    );
    let bras = bras_apres(&dispatch, "\"read_bg_tile\"");
    exige(
        &mut messages,
        !bras.is_empty(),
        "fn outil( doit contenir un bras \"read_bg_tile\" (aucun alias de documentation)",
    );

    for argument in ["bg_index", "tx", "ty"] {
        let motif = format!("entier(parametres, \"{argument}\")");
        exige(
            &mut messages,
            contient(&bras, &motif),
            &format!("read_bg_tile doit lire l'argument {argument} dans les paramètres"),
        );
    }
    exige(
        &mut messages,
        contient_un(&bras, &["bus_mut(", "machine_mut(", "self.machine"]),
        "read_bg_tile doit lire la machine attachée, jamais un état simulé",
    );
    exige(
        &mut messages,
        bras.matches("read16(").count() >= 2,
        "read_bg_tile doit lire BGxCNT puis l'entrée de carte avec Bus::read16",
    );
    exige(
        &mut messages,
        contient_un(
            &bras,
            &[
                "0x0400_0008",
                "0x04000008",
                "0x0400_0000",
                "0x04000000",
                "BG0CNT",
            ],
        ),
        "read_bg_tile doit adresser les registres BGxCNT (04000008h + 2 × bg_index) sur le bus",
    );
    exige(
        &mut messages,
        contient_un(&bras, &["bg_index", "fond", "bg"]),
        "l'adresse du registre doit dépendre de l'index de fond demandé",
    );
    exige(
        &mut messages,
        contient_un(&bras, &["> 3", ">= 4", "min(3)", "0..=3", "0..4", "-32602"]),
        "read_bg_tile doit borner bg_index (refus explicite ou borne) avant tout accès mémoire",
    );

    let compact = compacte(&bras);
    let attendus = [
        (">>2", "base de tuiles : bits 2-3 du BGxCNT"),
        ("0x4000", "base de tuiles : blocs de 16 Ko"),
        (">>8", "base de carte : bits 8-12 du BGxCNT"),
        ("0x1f", "base de carte : 32 blocs de 2 Ko"),
        ("0x800", "base de carte : pas de 2 Ko"),
        (">>14", "taille : bits 14-15 du BGxCNT"),
        ("32", "carte textuelle : blocs de 32×32 entrées"),
        ("2*", "entrée de carte : deux octets"),
    ];
    for (marqueur, role) in attendus {
        exige(
            &mut messages,
            compact.contains(marqueur),
            &format!("read_bg_tile doit décoder la {role} (marqueur {marqueur} absent)"),
        );
    }
    exige(
        &mut messages,
        contient_un(&bras, &["0x0080", "0x80", ">>7"]),
        "read_bg_tile doit décoder le bit 16/256 couleurs du BGxCNT",
    );
    exige(
        &mut messages,
        contient_un(&bras, &["0x03ff", "0x3ff"]),
        "read_bg_tile doit extraire l'identifiant de tuile sur dix bits de l'entrée de carte",
    );
    exige(
        &mut messages,
        contient_un(
            &bras,
            &["0x0600_0000", "0x06000000", "VRAM_BASE", "vram_base"],
        ),
        "l'adresse calculée doit partir de la base VRAM GBATEK, pas d'une carte figée",
    );
    exige(
        &mut messages,
        contient_un(&bras, &["\"tile\"", "\"tile_id\""]),
        "read_bg_tile doit renvoyer l'identifiant de tuile dans un champ tile / tile_id",
    );

    verifie_garde(&bras, &mut messages, "read_bg_tile");
    assert!(
        messages.is_empty(),
        "contrat read_bg_tile non livré :\n- {}",
        messages.join("\n- ")
    );
}
