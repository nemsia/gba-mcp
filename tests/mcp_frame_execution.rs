//! Contrats TDD — exécution de frames pilotée par clavier pour l'agent de jeu.
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/mcp-jeu-tdd`. Aucun contrat existant n'est modifié, aucun crate,
//! manifeste, script, document ou ROM n'est touché. Ce fichier est disjoint
//! des quatre contrats de la PR #168 (transport, pas-à-pas, mémoire/ROM,
//! breakpoints).
//!
//! # Dette cadrée
//!
//! La note d'usage de l'agent `gba-jeu` désigne `step_frames(frames, keys)`
//! comme le manque n°1. Le serveur n'expose aujourd'hui que `step_instruction`
//! et `step_frame` (tous deux côté `Session`, sans cycles matériels) et
//! `set_keypad_state` (masque retenu par la session, jamais appliqué au bus
//! attaché). L'outil attendu doit :
//!
//! 1. lire `frames` et `keys` depuis les paramètres, répondre au moins
//!    `cycles`, `pc` et `cpsr` ;
//! 2. appeler `MemoryMap::set_keys(keys)` **une fois par frame** dans le corps
//!    de l'outil, jamais seulement à l'initialisation (masque actif à haut) ;
//! 3. borner explicitement le nombre de frames : aucune boucle sans limite
//!    côté agent ;
//! 4. exécuter exactement `CYCLES_PER_FRAME` cycles par frame, drainer les
//!    écritures audio **avant** `apu.step(cycles)`, comme le fait `gba-cli`
//!    (`crates/gba-cli/src/lib.rs`) ;
//! 5. conserver `step_instruction` comme repli.
//!
//! `step_frames` et les champs de réponse n'existent pas encore : ils sont
//! vérifiés par **inspection du texte source**, jamais par un appel direct à
//! une API absente (la compilation doit rester intacte). Aucune position de
//! sprite, valeur de scroll ni coordonnée de la note n'est figée ici : ce sont
//! des attentes fonctionnelles du jeu, pas des contrats d'émulation. Aucune
//! valeur de verdict, de score, de PC, d'ancre ni de compteur n'est recopiée.
//!
//! Journal rouge attendu : `cargo test --test mcp_frame_execution -- --ignored`
//! → 1 échec sur l'absence de l'outil dans `McpServer::outil`.

use gba_mem::{KEY_A, KEY_RIGHT, MemoryMap};
use std::fs;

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

/// Tranche délimitée par accolades commençant à `ouverture`, ou absence si les
/// accolades sont déséquilibrées. Aucune indexation non bornée.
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

/// Toutes les boucles d'une tranche de code, texte complet inclus pour pouvoir
/// contrôler leur borne. Les commentaires ont déjà été retirés par l'appelant.
fn boucles(source: &str) -> Vec<String> {
    let mut sortie = Vec::new();
    let mut curseur = 0_usize;
    while curseur < source.len() {
        let suite = &source[curseur..];
        let debut_relatif = ["for ", "while ", "loop {"]
            .iter()
            .filter_map(|mot| suite.find(mot))
            .min();
        let Some(decalage) = debut_relatif else {
            break;
        };
        let debut = curseur + decalage;
        let Some(ouverture_rel) = source[debut..].find('{') else {
            break;
        };
        let ouverture = debut + ouverture_rel;
        let Some(corps) = corps_entre_accolades(source, ouverture) else {
            break;
        };
        sortie.push(source[debut..ouverture + corps.len()].to_string());
        curseur = ouverture + corps.len();
    }
    sortie
}

fn contient_un(source: &str, marqueurs: &[&str]) -> bool {
    marqueurs.iter().any(|marqueur| source.contains(marqueur))
}

/// L'outil doit être exposé avec ses deux paramètres et un rapport matériel
/// minimal. Le corps est lu dans `McpServer::outil`, hors documentation.
fn verifie_surface_de_step_frames() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let outil = corps_apres(&source, "fn outil(");
    assert!(
        outil.contains("\"step_frames\" =>"),
        "step_frames doit être exposé par McpServer::outil"
    );
    let bras = corps_apres(&outil, "\"step_frames\" =>");
    assert!(
        !bras.is_empty(),
        "le corps de step_frames doit être identifiable"
    );
    assert!(
        bras.contains("\"frames\""),
        "step_frames doit lire le paramètre frames"
    );
    assert!(
        bras.contains("\"keys\""),
        "step_frames doit lire le paramètre keys"
    );
    for champ in ["\"cycles\"", "\"pc\"", "\"cpsr\""] {
        assert!(
            bras.contains(champ),
            "le rapport de step_frames doit contenir au moins {champ}"
        );
    }
}

/// `set_keys` doit être appelé une seule fois dans la boucle de frames, pas à
/// l'initialisation : c'est le masque actif à haut de `gba-mem` qui pilote le jeu.
fn verifie_set_keys_une_fois_par_frame() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let outil = corps_apres(&source, "fn outil(");
    let bras = corps_apres(&outil, "\"step_frames\" =>");
    let boucle = boucles(&bras)
        .into_iter()
        .find(|texte| texte.contains("set_keys("));
    assert!(
        boucle.is_some(),
        "set_keys doit être appelé dans une boucle de frames, pas seulement à l'initialisation"
    );
    let boucle = boucle.unwrap_or_default();
    assert_eq!(
        boucle.matches("set_keys(").count(),
        1,
        "set_keys doit être appelé exactement une fois par frame"
    );
}

/// Une commande d'agent ne peut pas demander une exécution infinie : borne
/// explicite du compteur de frames et absence de boucle sans condition.
fn verifie_borne_du_nombre_de_frames() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let outil = corps_apres(&source, "fn outil(");
    let bras = corps_apres(&outil, "\"step_frames\" =>");
    assert!(
        contient_un(
            &bras,
            &[
                "min(",
                "clamp(",
                "MAX_FRAMES",
                "max_frames",
                "limite",
                "borne"
            ]
        ),
        "le nombre de frames doit être borné explicitement"
    );
    assert!(
        !bras.contains("loop {") && !bras.contains("loop{"),
        "aucune boucle sans limite ne doit dépendre des paramètres d'un outil"
    );
}

/// Le budget d'une frame est celui de `gba-cli` : `CYCLES_PER_FRAME`, une
/// boucle de cycles, drain audio avant `apu.step(cycles)`.
fn verifie_budget_cycles_et_ordre_audio() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let outil = corps_apres(&source, "fn outil(");
    let bras = corps_apres(&outil, "\"step_frames\" =>");
    assert!(
        bras.contains("CYCLES_PER_FRAME"),
        "chaque frame doit consommer exactement CYCLES_PER_FRAME"
    );
    let boucle_cycles = boucles(&bras)
        .into_iter()
        .find(|texte| texte.contains("CYCLES_PER_FRAME"));
    assert!(
        boucle_cycles.is_some(),
        "la constante CYCLES_PER_FRAME doit borner une boucle de cycles"
    );
    let boucle = boucle_cycles.unwrap_or_default();
    assert!(
        boucle.contains("step_instruction("),
        "la boucle de frame doit exécuter la vraie Cpu, pas incrémenter un compteur"
    );
    let drain = boucle.find("drain_audio_writes(").unwrap_or(usize::MAX);
    let avancement = boucle.find("apu.step(").unwrap_or(usize::MAX);
    assert!(
        drain != usize::MAX && avancement != usize::MAX && drain < avancement,
        "les écritures audio doivent être drainées avant apu.step(cycles)"
    );
}

/// Le repli historique reste disponible pour les appels sans machine attachée.
fn verifie_repli_step_instruction_conserve() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let outil = corps_apres(&source, "fn outil(");
    assert!(
        outil.contains("\"step_instruction\" =>"),
        "step_frames ne remplace pas step_instruction : le repli est conservé"
    );
}

/// API existante : le masque injecté est actif à haut côté `set_keys`, tandis
/// que `KEYINPUT` est actif à bas. Aucune touche ni valeur de cadre n'est figée.
fn verifie_masque_clavier_actif_a_haut() {
    let mut carte = MemoryMap::new();
    let avant = carte.keyinput();
    carte.set_keys(KEY_A | KEY_RIGHT);
    assert_ne!(
        avant,
        carte.keyinput(),
        "set_keys doit modifier KEYINPUT observable sur le bus"
    );
    carte.set_keys(0);
    assert_eq!(
        carte.keyinput(),
        avant,
        "un masque nul doit restituer l'état initial actif à bas"
    );
}

/// Point d'entrée unique : il reste `#[ignore = "WIP"]` jusqu'à la livraison,
/// puis seul cet attribut est retiré — aucune assertion n'est reformulée.
#[test]
#[ignore = "WIP"]
fn contrats_step_frames_cycles_et_clavier() {
    verifie_surface_de_step_frames();
    verifie_set_keys_une_fois_par_frame();
    verifie_borne_du_nombre_de_frames();
    verifie_budget_cycles_et_ordre_audio();
    verifie_repli_step_instruction_conserve();
    verifie_masque_clavier_actif_a_haut();
}
