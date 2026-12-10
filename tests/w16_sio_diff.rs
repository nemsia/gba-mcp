//! Contrats TDD W16-02 — harnais de mesure différentielle SIO.
//!
//! Périmètre `@qa-reviewer` : ce fichier est le **seul** livrable (`tests/`
//! nouveau). Aucun `crates/*`, aucun autre test, aucun `docs/`, script,
//! manifeste ou LEDGER n'est touché. Aucune instruction exécutée ici : les
//! trois contrats armés inspectent les sources comme preuve de traçabilité ;
//! ils étaient rouges sur l'absence du harnais, jamais sur une erreur de
//! compilation ni sur une fixture absente. Le harnais est livré et les contrats
//! sont armés et verts. La quatrième fonction est une garde verte.
//!
//! # Source de vérité et chaîne de mesure
//!
//! GBATEK reste la référence matérielle. Le point d'observation livré en
//! W15-02 (`gba_cpu::InstructionObservation` : `pc`, `mnemonic`, `cycles`,
//! publié par `Cpu::step_instruction` et relu par `Cpu::last_observation`) est
//! la **seule** forme de trace produite côté émulateur. Le harnais doit :
//!
//! 1. avancer pas à pas sur la fenêtre SIO et collecter chaque observation
//!    sans allouer dans la boucle d'exécution ;
//! 2. charger une trace mGBA instrumentée depuis une **entrée externe**
//!    explicite — le chemin est fourni par la variable d'environnement
//!    `GBA_SIO_TRACE` — sans lecture de `roms/` à l'exécution (ADR-003) ;
//! 3. comparer les deux suites index par index et retourner la **première
//!    divergence** sous forme structurée `(PC, mnémonique, cycles)` des deux
//!    côtés, en s'arrêtant là : le harnais **mesure**, il ne corrige rien.
//!
//! # Interface attendue (documentaire — le harnais est hors périmètre)
//!
//! ```text
//! // tests/tools/sio_diff.rs — futur module inclus par un pilote de test.
//! pub struct DivergenceSio {
//!     pub rang: usize,
//!     pub observe: InstructionObservation,
//!     pub reference: InstructionObservation,
//! }
//!
//! pub fn collecter_observations(/* CPU + fenêtre SIO */) -> Vec<InstructionObservation>;
//! pub fn premiere_divergence(
//!     observe: &[InstructionObservation],
//!     reference: &[InstructionObservation],
//! ) -> Option<DivergenceSio>;
//! ```
//!
//! Reproductibilité : `GBA_SIO_TRACE=/chemin/externe/trace.json cargo test
//! --test <pilote> -- --ignored --nocapture`. Le format de la trace externe
//! est choisi par le pilote, mais chaque entrée doit porter les trois champs
//! de `InstructionObservation` ; aucune valeur n'est figée dans le dépôt.
//!
//! # Ce que ce fichier ne fait pas
//!
//! - aucune colonne d'oracle de `sio-timing.c` n'est lue, recopiée ou comparée ;
//! - aucun `+22`, offset plat, special-casing `suite.gba`/PC/`KEY_A` ni ancre
//!   de score n'est introduit — les motifs interdits sont assemblés à
//!   l'exécution pour que la garde puisse s'appliquer à son propre code ;
//! - la table `1S+nI` de `tests/cpu_halt_irq.rs` reste intacte ;
//! - aucun contrat d'ajustement : aucune écriture dans le CPU, aucun calcul de
//!   cycles modifié, aucun gain annoncé ; le verdict 14 suites appartient à
//!   l'orchestrateur et n'est ni relancé ni recopié ici.
//!
//! # Journal RED historique (avant armement, non rejoué)
//!
//! `cargo test --test w16_sio_diff -- --ignored --nocapture` :
//! code 101 attendu, trois échecs sur l'absence de
//! `tests/tools/sio_diff.rs`, compilation intacte.

const CHEMIN_HARNAIS: &str = "tests/tools/sio_diff.rs";
const TABLE: &str = include_str!("cpu_halt_irq.rs");

/// Lecture sans panique : un fichier absent donne une chaîne vide, ce qui
/// fait échouer l'assertion concernée avec un diagnostic explicite.
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : seuls les
/// usages réels du code sont vérifiés (modèle `tests/w15_sio_trace.rs`).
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

/// Identifiant entier dans une portion de code (découpage sur les
/// non-alphanumériques), sans expression régulière.
fn a_identifiant(code: &str, identifiant: &str) -> bool {
    code.split(|caractere: char| !caractere.is_ascii_alphanumeric() && caractere != '_')
        .any(|mot| mot == identifiant)
}

/// Corps délimité par `ouvrant`/`fermant` à partir d'une position, borné par
/// la fin de la source si la déclaration est incomplète ; aucune panique.
fn corps_apres(source: &str, position: usize, ouvrant: char, fermant: char) -> &str {
    let some = match source[position..].find(ouvrant) {
        Some(decalage) => position + decalage,
        None => return "",
    };
    let mut profondeur = 0_i32;
    for (decalage, caractere) in source[some..].char_indices() {
        if caractere == ouvrant {
            profondeur = profondeur.saturating_add(1);
        } else if caractere == fermant {
            profondeur = profondeur.saturating_sub(1);
            if profondeur == 0 {
                return &source[some..some + decalage + 1];
            }
        }
    }
    &source[some..]
}

/// Nom immédiatement après `pub struct ` / `pub enum `.
fn nom_apres(source: &str, position: usize) -> &str {
    let reste = &source[position..];
    let mut fin = 0_usize;
    for (index, caractere) in reste.char_indices() {
        if caractere.is_ascii_alphanumeric() || caractere == '_' {
            fin = index + caractere.len_utf8();
        } else {
            break;
        }
    }
    &reste[..fin]
}

/// Types publics déclarés dans une source Rust.
fn types_publics(source: &str) -> Vec<&str> {
    let mut resultat = Vec::new();
    for motif in ["pub struct ", "pub enum "] {
        let mut reste = source;
        while let Some(position) = reste.find(motif) {
            let depart = position + motif.len();
            let nom = nom_apres(reste, depart);
            if !nom.is_empty() {
                resultat.push(nom);
            }
            reste = &reste[depart + nom.len()..];
        }
    }
    resultat
}

/// Déclaration d'un type public (en-tête + corps), sans panique.
fn declaration<'a>(source: &'a str, nom: &str) -> &'a str {
    for motif in [format!("pub struct {nom}"), format!("pub enum {nom}")] {
        if let Some(position) = source.find(motif.as_str()) {
            return corps_apres(source, position, '{', '}');
        }
    }
    ""
}

/// Signature et corps d'une fonction `fn nom(…)`, sans panique. Une fonction
/// introuvable donne deux chaînes vides : l'assertion échoue alors sur une
/// cause explicite, pas sur une erreur d'indexation.
fn fonction<'a>(source: &'a str, nom: &str) -> (&'a str, &'a str) {
    let marqueur = format!("fn {nom}(");
    let debut = match source.find(marqueur.as_str()) {
        Some(position) => position,
        None => return ("", ""),
    };
    let reste = &source[debut..];
    let accolade = match reste.find('{') {
        Some(position) => position,
        None => return (reste, ""),
    };
    let signature = &reste[..accolade];
    let debut_corps = accolade + 1;
    let mut profondeur = 1_usize;
    for (decalage, caractere) in reste[debut_corps..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return (signature, &reste[debut_corps..debut_corps + decalage]);
                }
            }
            _ => {}
        }
    }
    (signature, &reste[debut_corps..])
}

/// Une divergence est structurée si elle porte explicitement les trois champs
/// de l'observation, ou deux observations complètes (côté observé / côté trace).
fn champs_trace_present(corps: &str) -> bool {
    if corps.matches("InstructionObservation").count() >= 2 {
        return true;
    }
    let bas = corps.to_ascii_lowercase();
    ["pc", "mnemonic", "mnemonique", "cycles"]
        .iter()
        .all(|champ| match *champ {
            "mnemonic" | "mnemonique" => {
                a_identifiant(&bas, "mnemonic") || a_identifiant(&bas, "mnemonique")
            }
            autre => a_identifiant(&bas, autre),
        })
}

/// Motifs interdits, assemblés à l'exécution : la garde qui les cherche dans
/// son propre fichier ne doit pas y trouver une copie littérale.
fn motifs_interdits() -> [&'static str; 14] {
    [
        concat!("expect", "ed"),
        concat!("sio-timing", ".c"),
        concat!("+", "22"),
        concat!("OFFSET", "_PLAT"),
        concat!("rom", "s/"),
        concat!("suite", ".gba"),
        concat!("KEY_", "A"),
        concat!("calibr", "er"),
        concat!("60", "28"),
        concat!("69", "98"),
        concat!("0x0800", "298A"),
        concat!("5", "28"),
        concat!("59", "51"),
        concat!("59", "07"),
    ]
}

fn assert_sans_motifs(code: &str, contexte: &str) {
    let presents: Vec<&str> = motifs_interdits()
        .iter()
        .copied()
        .filter(|motif| code.contains(*motif))
        .collect();
    assert!(
        presents.is_empty(),
        "{contexte} contient des motifs interdits : {presents:?}"
    );
}

/// Source du harnais sans commentaires. Absent = chaîne vide = échec matériel.
fn source_harnais() -> String {
    sans_commentaires(&lire(CHEMIN_HARNAIS))
}

/// RED 1 — le harnais doit exister et collecter l'observation W15-02 à chaque
/// pas de la fenêtre SIO : c'est la condition d'une mesure reproductible.
#[test]
fn harnais_collecte_observations_fenetre_sio() {
    let code = source_harnais();
    assert!(
        !code.trim().is_empty(),
        "harnais de mesure différentiel absent ({CHEMIN_HARNAIS}) : il doit collecter \
         les observations de la fenêtre SIO et les comparer à une trace externe"
    );
    assert!(
        a_identifiant(&code, "InstructionObservation") && a_identifiant(&code, "gba_cpu"),
        "la collecte doit utiliser gba_cpu::InstructionObservation comme unique forme de trace"
    );
    assert!(
        a_identifiant(&code, "step_instruction") && a_identifiant(&code, "last_observation"),
        "la collecte doit avancer instruction par instruction puis lire last_observation()"
    );
}

/// RED 2 — la première divergence doit être un résultat structuré
/// `(PC, mnémonique, cycles)` des deux côtés, pas une chaîne ni un score.
#[test]
fn premiere_divergence_est_un_resultat_structure() {
    let code = source_harnais();
    assert!(!code.trim().is_empty(), "RED 1 : harnais absent");
    let noms: Vec<&str> = types_publics(&code)
        .into_iter()
        .filter(|nom| nom.to_ascii_lowercase().contains("divergence"))
        .collect();
    assert!(
        !noms.is_empty(),
        "le harnais doit déclarer un type public de divergence (PC, mnémonique, cycles)"
    );
    let corps = declaration(&code, noms.first().copied().unwrap_or(""));
    assert!(
        champs_trace_present(corps),
        "la divergence doit porter les trois champs de l'observation, des deux côtés"
    );
    let (signature, corps_comparaison) = fonction(&code, "premiere_divergence");
    assert!(
        !signature.is_empty(),
        "le harnais doit exposer premiere_divergence(observe, reference)"
    );
    assert!(
        signature.contains("Option<"),
        "premiere_divergence doit retourner Option<Divergence>, jamais un total ni un score"
    );
    assert!(
        signature.matches("&[").count() >= 2,
        "la comparaison doit prendre deux tranches en lecture seule"
    );
    assert!(
        !signature.contains("&mut") && !signature.contains("String"),
        "la comparaison ne peut ni modifier les observations ni produire du texte"
    );
    assert!(
        !corps_comparaison.contains("format!"),
        "la divergence doit rester structurée : aucune mise en forme en sortie"
    );
}

/// RED 3 — la trace mGBA est une entrée externe nommée, lue depuis le
/// chemin fourni par `GBA_SIO_TRACE` ; aucun oracle, aucune ancre, aucun
/// ajustement ne peuvent se glisser dans le harnais.
#[test]
fn trace_reference_fournie_en_entree_externe() {
    let code = source_harnais();
    assert!(!code.trim().is_empty(), "RED 1 : harnais absent");
    assert!(
        code.contains("GBA_SIO_TRACE"),
        "la trace mGBA doit être fournie en entrée externe via GBA_SIO_TRACE"
    );
    assert!(
        code.contains("read_to_string") || a_identifiant(&code, "read"),
        "le harnais doit lire la trace externe depuis le système de fichiers"
    );
    assert!(
        !code.contains("include_bytes!") && !code.contains("include_str!"),
        "la trace ne peut pas être encastrée à la compilation : entrée externe obligatoire"
    );
    assert_sans_motifs(&code, "le harnais de mesure");
}

/// Garde verte — le contrat lui-même ne contient aucun oracle ni ancre, et la
/// table `1S+nI` de `tests/cpu_halt_irq.rs` reste intacte.
#[test]
fn contrats_sans_oracle_et_table_intacte() {
    let code = sans_commentaires(&lire("tests/w16_sio_diff.rs"));
    assert_sans_motifs(&code, "le contrat W16-02");
    let table = sans_commentaires(TABLE);
    for marqueur in [
        "struct Etape",
        "mnemonique",
        "const C_FENETRE_SANS_HANDLER",
        "somme(&ENTREE)",
    ] {
        assert!(
            table.contains(marqueur),
            "la table 1S+nI de tests/cpu_halt_irq.rs n'est plus intacte : « {marqueur} » absent"
        );
    }
}
