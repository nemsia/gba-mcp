//! Contrats TDD — frontière de trame de la consignation audio hôte (F2 HIGH).
//!
//! Périmètre strict `@qa-reviewer` : ce seul fichier, sur la branche
//! `test/w16-frame-contract`, coupée de `integ/w16` (356a35a). Aucun crate,
//! aucun autre test, aucun document, script, manifeste ni LEDGER n'est touché.
//! Aucune assertion existante n'est modifiée ; les deux contrats ont été ajoutés
//! `#[ignore = "WIP"]` avant l'implémentation, puis armés par retrait de l'attribut
//! une fois le correctif livré.
//!
//! # Finding F2 : allocation dans la boucle chaude
//!
//! État avant le correctif de frontière de trame : W16-04 avait livré le chemin
//! typé `consigner_audio_hote` : la boucle ROM de `crates/gba-app/src/gui.rs`
//! drainait les miroirs ADR-007, puis consignait l'état du récepteur et les
//! écritures observées. Le point de consignation était appelé **dans le corps
//! de `while self.budget > 0`**, donc une fois par instruction : `gba-mcp` y
//! sérialisait le récepteur et copiait les écritures, ce qui allouait à chaque
//! pas tandis que le budget de trame tournait. Le correctif est livré et les
//! contrats sont armés et verts.
//!
//! # Interface attendue (contrat, à implémenter hors de ce commit)
//!
//! 1. accumuler les `AudioRegisterWrite` dans le tampon pré-alloué existant
//!    pendant les pas d'instruction, en conservant le drain ADR-007 à chaque
//!    instruction ; ne remettre le compteur à zéro qu'à la frontière de trame ;
//! 2. appeler `consigner_audio_hote(&recepteur_apu, &ecritures)` **une seule
//!    fois par trame**, après la boucle `while self.budget > 0` et avant le
//!    rendu `egui`, sans JSON ni `params` fabriqués par l'hôte ;
//! 3. conserver l'ordre matériel → drain → consignation → `Apu::step`.
//!
//! Le contrat est **structurel** : il inspecte le code source, sans appeler
//! une méthode inexistante ni toucher à une ROM. La compilation reste verte
//! et l'échec est une assertion sur une cause matérielle explicite.
//!
//! # Preuve RED historique (avant correctif)
//!
//! `cargo test --test w16_audio_frame -- --ignored --nocapture` → code 101 sur
//! la base `integ/w16` : l'appel était dans la boucle d'instructions et le
//! compteur d'écritures était remis à zéro à chaque pas. Les contrats sont
//! désormais armés : `cargo test --test w16_audio_frame` passe sans ignoré.
//!
//! Aucune valeur d'oracle, ancre de score, valeur de verdict, cycle propre,
//! allocation par échantillon, horloge système ni lecture de `roms/` ici.

const CHEMIN_GUI: &str = "crates/gba-app/src/gui.rs";
const CHEMIN_APP: &str = "crates/gba-app/src/lib.rs";
const POINT_CONSIGNATION: &str = "consigner_audio_hote";
const BOUCLE_INSTRUCTION: &str = "while self.budget > 0";
const DRAIN_AUDIO: &str = "drain_audio_writes";
const REMISE_COMPTEUR: &str = "compte_ecritures = 0";
const APU_STEP: &str = ".step(";
const RENDU: &str = "egui::CentralPanel::default().show";

/// Intervalle semi-ouvert `[début, fin)` dans une source. Une recherche
/// infructueuse donne un intervalle vide : aucune indexation non bornée dans
/// un contrat.
#[derive(Debug, Clone, Copy)]
struct Plage {
    debut: usize,
    fin: usize,
}

impl Plage {
    fn vide() -> Self {
        Self { debut: 0, fin: 0 }
    }

    fn est_vide(&self) -> bool {
        self.fin <= self.debut
    }
}

/// Lecture sans panique d'un fichier du dépôt. ADR-003 : aucune lecture de
/// `roms/` à l'exécution.
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : seuls les
/// usages réels du code sont vérifiés (modèle `tests/w16_audio_trace.rs`).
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

/// Corps délimité par accolades à partir de `ouverture`, borné par la fin de la
/// source si la déclaration est incomplète ; profondeur saturante, sans panique.
fn corps_depuis(source: &str, ouverture: usize) -> Plage {
    let mut profondeur = 0_usize;
    for (decalage, caractere) in source[ouverture..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return Plage {
                        debut: ouverture,
                        fin: ouverture + decalage + 1,
                    };
                }
            }
            _ => {}
        }
    }
    Plage {
        debut: ouverture,
        fin: source.len(),
    }
}

/// Première fonction dont le nom commence par `marqueur`, ou plage vide.
fn fonction(source: &str, marqueur: &str) -> Plage {
    let Some(debut) = source.find(marqueur) else {
        return Plage::vide();
    };
    let Some(relative) = source[debut..].find('{') else {
        return Plage::vide();
    };
    corps_depuis(source, debut + relative)
}

/// Tranche d'une source correspondant à une plage, bornée sans panique.
fn tranche<'a>(source: &'a str, plage: &Plage) -> &'a str {
    if plage.est_vide() {
        return "";
    }
    &source[plage.debut..plage.fin.min(source.len())]
}

/// Toutes les positions d'un marqueur dans la source.
fn occurrences(source: &str, marqueur: &str) -> Vec<usize> {
    let mut positions = Vec::new();
    let mut reste = source;
    let mut decalage = 0_usize;
    while let Some(position) = reste.find(marqueur) {
        positions.push(decalage + position);
        decalage += position + marqueur.len();
        reste = &source[decalage.min(source.len())..];
    }
    positions
}

/// Corps de `while self.budget > 0` dans `update`, en positions absolues.
fn boucle_instruction(source: &str, update: &Plage) -> Plage {
    let corps = tranche(source, update);
    let Some(relative) = corps.find(BOUCLE_INSTRUCTION) else {
        return Plage::vide();
    };
    let Some(ouvrante) = corps[relative..].find('{') else {
        return Plage::vide();
    };
    let locale = corps_depuis(corps, relative + ouvrante);
    Plage {
        debut: update.debut + locale.debut,
        fin: update.debut + locale.fin,
    }
}

/// Vrai si une position est dans l'intervalle ouvert `(début, fin)`.
fn dans(position: usize, plage: &Plage) -> bool {
    position > plage.debut && position < plage.fin
}

/// Première ligne contenant un marqueur, ou chaîne vide.
fn ligne_contenant<'a>(source: &'a str, marqueur: &str) -> &'a str {
    source
        .lines()
        .find(|ligne| ligne.contains(marqueur))
        .unwrap_or_default()
}

/// C1 (RED) — l'appel de consignation doit sortir de la boucle d'instruction :
/// c'est la frontière de trame qui borne les sérialisations et les copies.
#[test]
fn consignation_audio_a_la_frontiere_de_trame_hors_boucle_instruction() {
    let gui = sans_commentaires(&lire(CHEMIN_GUI));
    let update = fonction(&gui, "fn update(");
    let boucle = boucle_instruction(&gui, &update);
    assert!(
        !update.est_vide(),
        "F2 HIGH : la boucle `update` de gba-app doit être présente"
    );
    assert!(
        !boucle.est_vide(),
        "F2 HIGH : `{BOUCLE_INSTRUCTION}` doit être présent dans `update`"
    );

    let appels = occurrences(&gui, POINT_CONSIGNATION);
    assert_eq!(
        appels.len(),
        1,
        "F2 HIGH : `{POINT_CONSIGNATION}` doit être appelé une seule fois par trame \
         (appels trouvés : {})",
        appels.len()
    );
    let Some(&appel) = appels.first() else {
        return;
    };
    assert!(
        !dans(appel, &boucle),
        "F2 HIGH : `{POINT_CONSIGNATION}` est appelé dans le corps de \
         `{BOUCLE_INSTRUCTION}` — la sérialisation du récepteur et la copie des \
         écritures allouent à chaque instruction, dans la boucle chaude"
    );
    assert!(
        appel > boucle.fin,
        "F2 HIGH : la consignation doit intervenir APRÈS la dernière instruction \
         de la trame, une seule fois à la frontière de trame"
    );
    let rendu = gui.find(RENDU);
    assert!(
        rendu.is_some_and(|position| appel < position),
        "F2 HIGH : la consignation de trame doit précéder le rendu `egui` \
         ({RENDU} absent ou situé avant l'appel)"
    );
}

/// C2 (RED) — les écritures doivent être accumulées sur toute la trame.
/// Remettre `compte_ecritures` à zéro à chaque instruction ne consigne que le
/// dernier pas : la remise à zéro est une frontière de trame, pas un pas.
#[test]
fn ecritures_de_la_trame_accumulees_avant_la_consignation_unique() {
    let gui = sans_commentaires(&lire(CHEMIN_GUI));
    let update = fonction(&gui, "fn update(");
    let boucle = boucle_instruction(&gui, &update);
    let corps_boucle = tranche(&gui, &boucle);
    assert!(
        !boucle.est_vide(),
        "F2 HIGH : `{BOUCLE_INSTRUCTION}` doit être présent dans `update`"
    );
    assert!(
        corps_boucle.contains(DRAIN_AUDIO),
        "F2 HIGH : le drain ADR-007 doit rester à chaque pas d'instruction \
         ({DRAIN_AUDIO} absent du corps de la boucle)"
    );

    let remises = occurrences(&gui, REMISE_COMPTEUR);
    assert!(
        !remises.is_empty(),
        "F2 HIGH : le compteur d'écritures doit être remis à zéro à la frontière de trame"
    );
    assert!(
        remises
            .iter()
            .any(|position| *position < boucle.debut || *position > boucle.fin),
        "F2 HIGH : `{REMISE_COMPTEUR}` doit être à une frontière de trame \
         (avant ou après la boucle d'instructions), pour accumuler toutes les écritures \
         de la trame et non les écraser à chaque pas"
    );
    assert!(
        remises.iter().all(|position| !dans(*position, &boucle)),
        "F2 HIGH : `{REMISE_COMPTEUR}` est encore dans la boucle par instruction \
         : seules les écritures du dernier pas seraient consignées"
    );

    let ligne_appel = ligne_contenant(&gui, POINT_CONSIGNATION);
    assert!(
        ligne_appel.contains("ecritures"),
        "F2 HIGH : la consignation de trame doit porter le tampon accumulé — appel : {ligne_appel}"
    );
}

/// Garde verte — ordre matériel → drain → consignation → `Apu::step` et
/// chemin hôte typé : aucun JSON ni `params` fabriqués par `gba-app`.
#[test]
fn ordre_drain_consignation_apu_step_sans_json_cote_hote() {
    let gui = sans_commentaires(&lire(CHEMIN_GUI));
    let app = sans_commentaires(&lire(CHEMIN_APP));

    let drain = gui.find(DRAIN_AUDIO);
    let consignation = gui.find(POINT_CONSIGNATION);
    let apu_step = gui.find(APU_STEP);
    assert!(
        drain.is_some() && consignation.is_some() && apu_step.is_some(),
        "la boucle hôte doit conserver drain ADR-007, consignation typée et avance APU"
    );
    if let (Some(drain), Some(consignation), Some(apu_step)) = (drain, consignation, apu_step) {
        assert!(
            drain < consignation && consignation < apu_step,
            "ordre matériel → drain → consignation → Apu::step rompu \
             (drain {drain}, consignation {consignation}, step {apu_step})"
        );
    }

    for interdit in [
        "serde_json",
        "json!",
        "\"params\"",
        "from_value",
        "to_value",
    ] {
        assert_eq!(
            u8::from(gui.contains(interdit) || app.contains(interdit)),
            0,
            "le chemin hôte reste typé, sans injection JSON ni params ({interdit})"
        );
    }
}
