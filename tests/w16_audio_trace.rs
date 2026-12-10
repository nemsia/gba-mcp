//! Contrats TDD — consignation automatique de l'état audio hôte (W16-04).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/w16-audio-trace-contracts`. Aucun crate, aucun autre test, aucun
//! document, script, manifeste ni LEDGER n'est touché. Aucune assertion
//! existante n'est modifiée ; les quatre contrats ci-dessous sont ajoutés
//! `#[ignore = "WIP"]` avant toute implémentation.
//!
//! # Dette cadrée
//!
//! W14 a rendu `pending_audio_writes` **consignable** dans `Session`/`Snapshot`
//! (transport par sérialisation, `#[serde(default)]`, copie et restauration).
//! W15-01 a ajouté un relais par `params`, où un hôte peut remonter une
//! observation déjà produite ; W15-05 a livré `RecepteurApuSilencieux`, qui
//! reçoit les miroirs d'écriture de l'ADR-007 et possède un APU sérialisable.
//! Dette cadrée, depuis soldée : aucun de ces livrables ne reliait les deux :
//! l'état du récepteur APU de l'hôte et les écritures audio en attente n'étaient
//! pas **automatiquement** consignés dans la session MCP pendant l'exécution.
//! Un rembobinage ne restaurait alors qu'une valeur par défaut pour ce canal
//! (ADR-012 §1 et §4). Le chemin typé est livré et les contrats sont armés et
//! verts.
//!
//! # Interface attendue (contrat, à implémenter hors de ce commit)
//!
//! 1. `gba-mcp` expose un point de consignation **typé**, nommé
//!    `consigner_audio_hote`, prenant l'état du récepteur de l'hôte et une
//!    tranche de `gba_core::audio::AudioRegisterWrite`. Ce point remplit deux
//!    champs de `Session`, `etat_recepteur_apu` et `pending_audio_writes`,
//!    tous deux `#[serde(default)]`, présents aussi dans `Snapshot`, copiés
//!    par `Snapshot::capturer` et réaffectés par `Snapshot::appliquer`.
//! 2. La boucle ROM de `crates/gba-app/src/gui.rs` appelle ce point **après**
//!    `Bus::drain_audio_writes` et avant la frontière suivante, avec son
//!    `recepteur_apu` et les écritures observées ; aucun JSON n'est fabriqué
//!    par l'hôte, aucun `params` n'est injecté, aucun cycle n'est ajouté.
//! 3. Les sessions et savestates antérieurs, qui n'ont pas ces clés, restent
//!    désérialisables ; la boucle `gba-cli` reste le chemin de référence
//!    inchangé du drain ADR-007.
//!
//! Ce fichier n'injecte **jamais** d'état audio par JSON : les deux contrats
//! RED constataient à la rédaction l'absence du chemin par inspection de code (échec par
//! assertion sur une cause matérielle, compilation verte), et la garde de
//! compatibilité ne fait que **retirer** des clés d'une session sérialisée.
//! Les contrats sont armés et verts depuis la livraison.
//!
//! Journal RED historique (non rejoué) :
//! `cargo test --test w16_audio_trace -- --ignored --nocapture`
//! → code 101, causes : absence de `consigner_audio_hote` dans l'hôte et
//! absence de `etat_recepteur_apu` dans `Session`/`Snapshot`.
//!
//! Aucune valeur d'oracle, aucun compteur de verdict, aucun PC, aucune touche,
//! aucune ancre de score, aucun `cpal`, aucune horloge système, aucun cycle
//! propre et aucune allocation par échantillon ne sont introduits ici.

use gba_mcp::{McpServer, Session};
use serde_json::{Value, json};

/// Nom du point de consignation typé attendu, côté hôte et côté `gba-mcp`.
const POINT_CONSIGNATION: &str = "consigner_audio_hote";
/// Champ de `Session`/`Snapshot` portant l'état du récepteur APU de l'hôte.
const CLE_RECEPTEUR: &str = "etat_recepteur_apu";
/// Champ déjà consignable de l'ADR-007, gardé comme prérequis matériel.
const CLE_ECRITURES: &str = "pending_audio_writes";

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat). ADR-003 : aucune lecture de `roms/`.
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

/// Corps délimité par accolades qui suit une ouverture connue. Une définition
/// absente donne une chaîne vide : le contrat échoue par assertion, jamais par
/// indexation non bornée.
fn corps_depuis(source: &str, ouverture: usize) -> &str {
    let mut profondeur = 0_usize;
    for (decalage, caractere) in source[ouverture..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return &source[ouverture..ouverture + decalage + 1];
                }
            }
            _ => {}
        }
    }
    &source[ouverture..]
}

/// Position et corps de `struct {nom}`, ou chaînes vides si absent.
fn definition_struct<'a>(source: &'a str, nom: &str) -> (usize, &'a str) {
    let entete = format!("struct {nom}");
    let Some(debut) = source.find(&entete) else {
        return (0, "");
    };
    let Some(relative) = source[debut..].find('{') else {
        return (debut, "");
    };
    let ouverture = debut + relative;
    (debut, corps_depuis(source, ouverture))
}

/// Dernier attribut `#[derive(...)]` avant une définition, y compris sur
/// plusieurs lignes : aucune structure d'état ne doit échapper à serde.
fn derive_avant(source: &str, position: usize) -> &str {
    let avant = &source[..position];
    let Some(debut) = avant.rfind("#[derive(") else {
        return "";
    };
    let attribute = &avant[debut..];
    let Some(fin) = attribute.find(")]") else {
        return "";
    };
    &attribute[..fin + 2]
}

/// Corps de la première fonction dont le nom contient `marqueur`.
fn corps_fonction<'a>(source: &'a str, marqueur: &str) -> &'a str {
    let Some(debut) = source.find(marqueur) else {
        return "";
    };
    let Some(relative) = source[debut..].find('{') else {
        return "";
    };
    corps_depuis(source, debut + relative)
}

/// Signature d'une fonction, jusqu'au premier `{` ou `;` (chaîne vide si
/// la fonction n'existe pas). Sert à vérifier l'absence de paramètre JSON.
fn signature_fonction<'a>(source: &'a str, marqueur: &str) -> &'a str {
    let Some(debut) = source.find(marqueur) else {
        return "";
    };
    let reste = &source[debut..];
    let fin = reste
        .find('{')
        .or_else(|| reste.find(';'))
        .unwrap_or(reste.len());
    &reste[..fin]
}

/// Première ligne contenant `marqueur`, ou chaîne vide.
fn ligne_contenant<'a>(source: &'a str, marqueur: &str) -> &'a str {
    source
        .lines()
        .find(|ligne| ligne.contains(marqueur))
        .unwrap_or_default()
}

/// Vrai si l'appel mentionne des écritures audio, sous quelque nom que ce soit.
fn contient_ecritures(ligne: &str) -> bool {
    let bas = ligne.to_ascii_lowercase();
    ["ecriture", "writes", "pending", "attente"]
        .iter()
        .any(|mot| bas.contains(mot))
}

/// Retire récursivement toutes les clés audio d'une session sérialisée pour
/// fabriquer un savestate antérieur aux champs ajoutés. Renvoie le nombre de
/// clés retirées (prérequis matériel de la garde de compatibilité).
fn retirer_champs_audio(valeur: &mut Value) -> usize {
    match valeur {
        Value::Object(objet) => {
            let clefs: Vec<String> = objet
                .keys()
                .filter(|cle| {
                    let bas = cle.to_ascii_lowercase();
                    bas.contains("audio") || bas.contains("recepteur")
                })
                .cloned()
                .collect();
            let compte = clefs.len();
            for cle in clefs {
                let _ = objet.remove(&cle);
            }
            compte + objet.values_mut().map(retirer_champs_audio).sum::<usize>()
        }
        Value::Array(tableau) => tableau.iter_mut().map(retirer_champs_audio).sum(),
        _ => 0,
    }
}

/// Champs audio d'une structure qui ne portent pas `#[serde(default)]` : la
/// liste est vide aujourd'hui et doit le rester quand le nouvel état est ajouté.
fn champs_audio_sans_defaut(corps: &str) -> Vec<String> {
    let lignes: Vec<&str> = corps.lines().collect();
    let mut fautes = Vec::new();
    for (index, ligne) in lignes.iter().enumerate() {
        let bas = ligne.trim().to_ascii_lowercase();
        if !bas.contains(':')
            || bas.starts_with('#')
            || (!bas.contains("audio") && !bas.contains("recepteur"))
        {
            continue;
        }
        let precedent = lignes[..index]
            .iter()
            .rev()
            .find(|ligne| !ligne.trim().is_empty())
            .copied()
            .unwrap_or_default();
        if !precedent.contains("#[serde(default") {
            fautes.push(ligne.trim().to_owned());
        }
    }
    fautes
}

/// C1 (RED) — la boucle ROM de `gba-app` doit consigner automatiquement
/// l'état du récepteur APU et les écritures audio en attente. Le drain ADR-007
/// est un prérequis déjà livré ; le point de consignation typé, lui, n'existe
/// pas aujourd'hui. L'échec est une assertion sur cette absence, pas une
/// erreur de compilation : aucun appel à une méthode inexistante n'est écrit.
#[test]
fn hote_consigne_automatiquement_recepteur_apu_et_ecritures_sans_json() {
    let noyau = sans_commentaires(&lire("crates/gba-app/src/lib.rs"));
    let graphique = sans_commentaires(&lire("crates/gba-app/src/gui.rs"));
    let hote = format!("{noyau}\n{graphique}");

    let drain = hote.find("drain_audio_writes");
    assert!(
        drain.is_some(),
        "W16-04 : prérequis ADR-007 — la boucle hôte doit drainer les miroirs du bus"
    );
    let reception = hote.find("recepteur_apu");
    assert!(
        reception.is_some(),
        "W16-04 : prérequis W15-05 — la boucle hôte doit posséder son récepteur APU silencieux"
    );

    let point = hote.find(POINT_CONSIGNATION);
    assert!(
        point.is_some(),
        "W16-04 : AUCUN CHEMIN DE CONSIGNATION — la boucle hôte doit appeler `{POINT_CONSIGNATION}` \
         avec son récepteur APU et les écritures audio observées, sans injection JSON"
    );
    assert!(
        drain.is_some_and(|position| position < point.unwrap_or_default()),
        "W16-04 : la consignation doit intervenir après le drain ADR-007, \
         jamais avant que l'observation existe"
    );

    let appel = ligne_contenant(&hote, POINT_CONSIGNATION);
    assert!(
        appel.contains("recepteur"),
        "W16-04 : l'appel doit porter l'état du récepteur APU de l'hôte — appel : {appel}"
    );
    assert!(
        contient_ecritures(appel),
        "W16-04 : l'appel doit porter les écritures audio en attente — appel : {appel}"
    );

    for interdit in [
        "serde_json",
        "json!",
        "\"pending_audio_writes\"",
        "\"etat_recepteur_apu\"",
        "\"params\"",
        "from_value",
        "to_value",
    ] {
        assert_eq!(
            u8::from(hote.contains(interdit)),
            0,
            "W16-04 : le chemin hôte est typé, sans injection JSON ({interdit})"
        );
    }

    let mcp = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let signature = signature_fonction(&mcp, &format!("fn {POINT_CONSIGNATION}"));
    assert!(
        !signature.is_empty(),
        "W16-04 : `gba-mcp` doit définir le point typé `fn {POINT_CONSIGNATION}`"
    );
    assert!(
        signature.contains("AudioRegisterWrite"),
        "W16-04 : le point de consignation accepte des écritures audio typées — signature : {signature}"
    );
    assert!(
        signature.to_ascii_lowercase().contains("recepteur"),
        "W16-04 : le point de consignation accepte l'état du récepteur — signature : {signature}"
    );
    for interdit in ["serde_json", "Value", "&str"] {
        assert_eq!(
            u8::from(signature.contains(interdit)),
            0,
            "W16-04 : aucune valeur JSON ni chaîne à parser dans l'interface ({interdit})"
        );
    }
}

/// C2 (RED) — `Session` et `Snapshot` doivent porter l'état du récepteur APU
/// en plus des écritures en attente, avec `#[serde(default)]`, dérive serde,
/// copie à la consignation et restauration au rembobinage (ADR-001/ADR-012).
#[test]
fn session_et_snapshot_consignent_le_recepteur_apu_et_les_ecritures() {
    let mcp = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    let (position_session, session) = definition_struct(&mcp, "Session");
    let (position_snapshot, snapshot) = definition_struct(&mcp, "Snapshot");

    for (nom, position, corps) in [
        ("Session", position_session, session),
        ("Snapshot", position_snapshot, snapshot),
    ] {
        assert!(
            !corps.is_empty(),
            "W16-04 : la structure `{nom}` doit être déclarée dans gba-mcp"
        );
        let derive = derive_avant(&mcp, position);
        assert!(
            derive.contains("Serialize") && derive.contains("Deserialize"),
            "W16-04 : `{nom}` est un état matériel : Serialize + Deserialize obligatoires — {derive}"
        );
        assert!(
            corps.contains(CLE_RECEPTEUR),
            "W16-04 : AUCUN ÉTAT DU RÉCEPTEUR — `{nom}` doit consigner le champ `{CLE_RECEPTEUR}` \
             produit par la boucle hôte"
        );
        assert!(
            corps.contains(CLE_ECRITURES),
            "W16-04 : `{nom}` doit consigner les écritures audio en attente (ADR-007)"
        );
        let sans_defaut = champs_audio_sans_defaut(corps);
        assert!(
            sans_defaut.is_empty(),
            "W16-04 : chaque champ audio de `{nom}` doit être `#[serde(default)]` \
             pour les sessions antérieures — champs fautifs : {sans_defaut:?}"
        );
    }

    for (nom, corps) in [
        ("Snapshot::capturer", corps_fonction(&mcp, "fn capturer(")),
        ("Snapshot::appliquer", corps_fonction(&mcp, "fn appliquer(")),
    ] {
        assert!(
            !corps.is_empty(),
            "W16-04 : `{nom}` doit exister pour le transport de l'état matériel"
        );
        assert!(
            corps.contains(CLE_RECEPTEUR),
            "W16-04 : `{nom}` doit inclure `{CLE_RECEPTEUR}`"
        );
        assert!(
            corps.contains(CLE_ECRITURES),
            "W16-04 : `{nom}` doit inclure `{CLE_ECRITURES}`"
        );
    }
}

/// Garde verte — les savestates antérieurs, sans clés audio, restent
/// désérialisables. Aucune valeur audio n'est injectée : les clés sont
/// uniquement retirées d'une session réellement sérialisée.
#[test]
fn savestates_anterieurs_sans_champs_audio_restent_deserialisables() {
    let valeur_serveur = serde_json::to_value(McpServer::new()).unwrap_or_default();
    assert!(
        valeur_serveur.get("session").is_some(),
        "prérequis : le serveur sérialisé doit exposer sa session"
    );
    let avant = valeur_serveur.clone();
    let mut ancien = valeur_serveur;
    let retires = retirer_champs_audio(&mut ancien);
    assert!(
        retires > 0,
        "prérequis : la session courante doit porter au moins un champ audio \
         pour que la compatibilité ascendante soit testée"
    );
    assert_ne!(
        avant, ancien,
        "la session fabriquée doit différer de la session d'origine par les seules clés audio"
    );

    let session_ancienne = ancien.get("session").cloned().unwrap_or_default();
    let session_restauree = serde_json::from_value::<Session>(session_ancienne.clone()).ok();
    assert!(
        session_restauree.is_some(),
        "une Session antérieure sans clés audio doit rester désérialisable"
    );
    let serveur_restaure = serde_json::from_value::<McpServer>(ancien.clone()).ok();
    assert!(
        serveur_restaure.is_some(),
        "un McpServer antérieur sans clés audio doit rester désérialisable"
    );

    let Some(serveur) = serveur_restaure else {
        return;
    };
    let session = serde_json::to_value(serveur)
        .unwrap_or_default()
        .get("session")
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        session.get(CLE_ECRITURES).cloned().unwrap_or_default(),
        json!([]),
        "les écritures audio absentes d'un savestate antérieur prennent leur valeur par défaut"
    );

    // Garde structurelle : le futur champ du récepteur devra lui aussi porter
    // `#[serde(default)]` dans les deux structures d'état.
    let mcp = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    for (nom, corps) in [
        ("Session", definition_struct(&mcp, "Session").1),
        ("Snapshot", definition_struct(&mcp, "Snapshot").1),
    ] {
        let sans_defaut = champs_audio_sans_defaut(corps);
        assert!(
            sans_defaut.is_empty(),
            "tout champ audio de `{nom}` doit rester `#[serde(default)]` : {sans_defaut:?}"
        );
    }
}

/// Garde verte — la boucle headless `gba-cli` reste le chemin de référence
/// inchangé : drain ADR-007 avant `Apu::step`, sans consignation JSON ajoutée.
#[test]
fn boucle_cli_reste_le_chemin_de_drain_inchange_sans_consignation_json() {
    let cli = sans_commentaires(&lire("crates/gba-cli/src/lib.rs"));
    let drain = cli.find("drain_audio_writes");
    let step = cli.find(".step(");
    assert!(
        drain.is_some() && step.is_some(),
        "la boucle CLI doit garder son drain audio et son `Apu::step` (tests/cli_audio_loop.rs)"
    );
    if let (Some(drain), Some(step)) = (drain, step) {
        assert!(
            drain < step,
            "la boucle CLI inchangée draine les miroirs avant `Apu::step` (ADR-007 §3)"
        );
    }
    for interdit in [
        "serde_json",
        "json!",
        POINT_CONSIGNATION,
        CLE_RECEPTEUR,
        CLE_ECRITURES,
        "cpal",
        "rodio",
        "Instant",
        "SystemTime",
        "rand::",
    ] {
        assert_eq!(
            u8::from(cli.contains(interdit)),
            0,
            "la boucle CLI reste headless et sans consignation JSON ({interdit})"
        );
    }
}
