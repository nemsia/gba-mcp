//! Contrats TDD — breakpoints de session et `continue` borné (lot T2).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/mcp-poste-dev-tdd`. Aucun autre fichier n'est modifié ; aucune
//! assertion existante n'est touchée ; aucun PC, cycle ou verdict n'est recopié.
//!
//! # Dette cadrée
//!
//! Le serveur MCP ne connaît aucun breakpoint : `Session` n'a pas de champ
//! correspondant et `McpServer::outil` ne dispatcher ni `set_breakpoint`, ni
//! `clear_breakpoint`, ni `list_breakpoints`, ni `continue`. Les outils absents
//! sont vérifiés par inspection source (comme `tests/w16_audio_trace.rs`).
//!
//! Un breakpoint appartient à l'état de la session : il doit donc être
//! sérialisé, avec `#[serde(default)]` pour que les sessions antérieures
//! restent désérialisables, et **sans** `#[serde(skip)]` (le mode Time-Travel
//! doit le restaurer). Le test comportemental utilise une API existante,
//! `Session`, pour prouver que le mécanisme `#[serde(default)]` fonctionne déjà
//! lorsqu'une clé manque : aucun breakpoint n'est requis pour ce test.
//!
//! `continue` doit être borné par `max_instructions` : aucune boucle infinie
//! ne peut être introduite dans le serveur.
//!
//! Tous les contrats en attente sont `#[ignore = "WIP"]`.

use gba_mcp::Session;
use serde_json::Value;

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide : échec par
/// assertion, jamais par panique. ADR-003 : aucune ROM ouverte.
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust : les interdits sont cités en documentation,
/// seuls les usages réels du code sont vérifiés.
fn sans_commentaires(source: &str) -> String {
    let mut sortie = String::new();
    let mut en_bloc = false;
    for ligne in source.lines() {
        let mut code = String::new();
        let mut caracteres = ligne.chars().peekable();
        while let Some(caractere) = caracteres.next() {
            if en_bloc {
                if caractere == '*' && caracteres.peek() == Some(&'/') {
                    let _ = caracteres.next();
                    en_bloc = false;
                }
                continue;
            }
            if caractere == '/' && caracteres.peek() == Some(&'/') {
                break;
            }
            if caractere == '/' && caracteres.peek() == Some(&'*') {
                let _ = caracteres.next();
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

/// Attributs qui précèdent immédiatement un champ de struct : la ligne de
/// champ est reconnue par son nom et son deux-points, jamais par indexation.
fn attributs_du_champ<'a>(corps: &'a str, nom: &str) -> Option<&'a str> {
    let mut debut: Option<usize> = None;
    let mut position = 0_usize;
    for ligne in corps.split_inclusive('\n') {
        let nettoye = ligne.trim();
        if nettoye.starts_with("#[") {
            if debut.is_none() {
                debut = Some(position);
            }
        } else if !nettoye.is_empty() {
            if nettoye.contains(nom) && nettoye.contains(':') {
                return Some(debut.map_or("", |indice| &corps[indice..position]));
            }
            debut = None;
        }
        position = position.saturating_add(ligne.len());
    }
    None
}

fn contient_tous(source: &str, marqueurs: &[&str]) -> bool {
    marqueurs.iter().all(|marqueur| source.contains(marqueur))
}

/// Les quatre outils de breakpoint doivent être dispatchés par le serveur.
fn verifie_outils_de_breakpoint_sont_exposes() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let outil = corps_apres(&source, "fn outil(");
    assert!(
        !outil.is_empty(),
        "le dispatch des outils du serveur doit être identifiable"
    );
    for outil_cible in [
        "set_breakpoint",
        "clear_breakpoint",
        "list_breakpoints",
        "continue",
    ] {
        let marqueur = format!("\"{outil_cible}\" =>");
        assert!(
            outil.contains(&marqueur),
            "McpServer::outil doit exposer l'outil {outil_cible}"
        );
        assert!(
            !corps_apres(&outil, &marqueur).is_empty(),
            "l'outil {outil_cible} doit avoir un corps exécutable"
        );
    }
}

/// Le champ de breakpoints appartient à `Session` : sérialisé avec défaut,
/// jamais exclu par `#[serde(skip)]`, afin que le Time-Travel le restaure.
fn verifie_breakpoints_de_la_session_sont_serialises_avec_defaut() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let corps = corps_apres(&source, "pub struct Session");
    assert!(
        !corps.is_empty(),
        "la définition de Session doit être identifiable"
    );
    let position_session = source.find("pub struct Session").unwrap_or(0);
    let avant_session = &source[..position_session];
    let derive = avant_session
        .rfind("#[derive(")
        .and_then(|debut| {
            avant_session[debut..]
                .find(")]")
                .map(|fin| avant_session[debut..debut + fin + 2].to_string())
        })
        .unwrap_or_default();
    assert!(
        contient_tous(&derive, &["Serialize", "Deserialize"]),
        "Session doit dériver Serialize et Deserialize pour le Time-Travel"
    );

    let attributs = attributs_du_champ(&corps, "breakpoints");
    assert!(
        attributs.is_some(),
        "Session doit porter un champ de breakpoints"
    );
    let Some(attributs) = attributs else {
        return;
    };
    assert!(
        attributs.contains("serde(default)"),
        "le champ breakpoints doit être #[serde(default)] pour les sessions antérieures"
    );
    assert!(
        !attributs.contains("serde(skip"),
        "le champ breakpoints ne doit jamais être exclu de la sérialisation"
    );
}

/// `continue` est borné explicitement par `max_instructions` : pas de boucle
/// sans limite dans le serveur.
fn verifie_continue_est_borne_par_max_instructions() {
    let source = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let outil = corps_apres(&source, "fn outil(");
    let bras = corps_apres(&outil, "\"continue\" =>");
    assert!(
        !bras.is_empty(),
        "l'outil continue doit avoir un corps identifiable"
    );
    assert!(
        bras.contains("max_instructions"),
        "continue doit lire une limite max_instructions explicite"
    );
    assert!(
        (bras.contains("for ") || bras.contains("while ") || bras.contains(".take("))
            && (bras.contains("..") || bras.contains('<') || bras.contains("take")),
        "continue doit utiliser une boucle bornée par cette limite"
    );
    assert!(
        !bras.contains("loop {"),
        "aucune boucle infinie ne doit être introduite dans continue"
    );
}

/// API existante : une session sérialisée dont on retire une clé
/// `#[serde(default)]` reste désérialisable. Aucun breakpoint n'est nécessaire
/// pour prouver la compatibilité ascendante du mécanisme.
fn verifie_session_sans_cle_defaut_reste_deserialisable() {
    let cle = "derniere_observation";
    let mut valeur: Value = serde_json::to_value(Session::new()).unwrap_or_default();
    let retiree = valeur.as_object_mut().and_then(|objet| objet.remove(cle));
    assert!(
        retiree.is_some(),
        "la session de référence doit porter la clé de test {cle}"
    );

    let resultat = serde_json::from_value::<Session>(valeur);
    assert!(
        resultat.is_ok(),
        "une clé absente doit être acceptée grâce à #[serde(default)]"
    );
    let Ok(session) = resultat else {
        return;
    };
    let reconstruite: Value = serde_json::to_value(session).unwrap_or_default();
    assert!(
        reconstruite.get(cle).is_some(),
        "la clé absente doit retrouver sa valeur par défaut après désérialisation"
    );
}

/// Point d’entrée unique des contrats TDD de ce fichier : il reste
/// `#[ignore = "WIP"]` jusqu’à la livraison des API attendues, puis le retrait
/// de cet attribut active l’ensemble des vérifications sans rien modifier.
#[test]
#[ignore = "WIP"]
fn contrats_breakpoints_et_continue_borne() {
    verifie_outils_de_breakpoint_sont_exposes();
    verifie_breakpoints_de_la_session_sont_serialises_avec_defaut();
    verifie_continue_est_borne_par_max_instructions();
    verifie_session_sans_cle_defaut_reste_deserialisable();
}
