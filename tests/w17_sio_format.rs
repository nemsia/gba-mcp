//! Contrats TDD W17-03 — validateur du format de la trace SIO externe.
//!
//! Périmètre `@qa-reviewer` : ce fichier est le **seul** livrable (`tests/`
//! nouveau). Aucun `crates/*`, aucun autre test, aucun document, script,
//! manifeste ni LEDGER n'est touché. Les deux contrats armés inspectent les
//! sources comme preuve de traçabilité : ils étaient rouges sur l'absence du
//! validateur, jamais sur une erreur de compilation ni sur une fixture absente.
//! Le validateur est livré et les contrats sont armés et verts. La troisième
//! fonction est une garde verte.
//!
//! # Pourquoi un validateur
//!
//! `tests/tools/sio_diff.rs` (W16-02) charge une trace JSONL fournie depuis
//! l'extérieur du dépôt par `GBA_SIO_TRACE` et compare les deux suites index
//! par index. Son format n'est pas validé : une entrée incomplète pourrait être
//! comparée silencieusement, et une divergence serait alors attribuée à tort à
//! l'émulateur. Le validateur doit **refuser** toute entrée incomplète et
//! renvoyer une erreur explicite, sans paniquer.
//!
//! # Source de vérité et provenance
//!
//! GBATEK reste la référence matérielle. La trace produite côté émulateur est
//! `gba_cpu::InstructionObservation` (`pc`, `mnemonic`, `cycles`) : chaque
//! entrée de la trace externe doit porter ces trois champs matériels **et** sa
//! provenance, c'est-à-dire l'origine externe déclarée de la ligne (chemin
//! fourni par `GBA_SIO_TRACE`). Aucune ligne n'est acceptée sans provenance.
//!
//! Aucune ROM ni aucun BIOS n'est lu à l'exécution (ADR-003) : la trace est une
//! entrée externe explicite, jamais un fichier encastré à la compilation.
//! Aucune valeur d'oracle, aucune colonne d'attendu, aucun `+22`, aucun offset
//! plat, aucun special-casing et aucune ancre de score ne sont tolérés.
//!
//! # Interface attendue (documentaire — le validateur est hors périmètre)
//!
//! ```text
//! // tests/tools/sio_trace_format.rs — futur module inclus par un pilote au
//! // moyen de `#[path = "tools/sio_trace_format.rs"] mod sio_trace_format;`.
//! pub enum ErreurFormatTrace {
//!     TraceAbsente,
//!     LigneInvalide(usize),
//!     ChampManquant(usize, &'static str), // pc | mnemonic | cycles | provenance
//!     ValeurInvalide(usize, &'static str),
//! }
//!
//! pub enum ProvenanceTrace {
//!     Externe { chemin: String }, // GBA_SIO_TRACE, jamais roms/
//! }
//!
//! pub struct EntreeTrace {
//!     pub pc: u32,
//!     pub mnemonic: String, // déjà ramené à la base lowercase
//!     pub cycles: u64,            // coût de l'instruction, jamais un absolu
//!     pub provenance: ProvenanceTrace,
//! }
//!
//! pub fn valider_ligne(
//!     ligne: &str,
//!     numero_ligne: usize,
//!     provenance: &ProvenanceTrace,
//! ) -> Result<EntreeTrace, ErreurFormatTrace>;
//! ```
//!
//! L'implémentation de ce module est hors de ce commit : elle sera portée par
//! un autre agent, une fois ces contrats fusionnés sur `main`. Le verdict 14
//! suites appartient à l'orchestrateur et n'est ni relancé ni recopié ici.
//!
//! # Journal RED historique (avant armement, non rejoué)
//!
//! `cargo test --test w17_sio_format -- --ignored --nocapture` :
//! code 101 attendu, deux échecs sur l'absence de
//! `tests/tools/sio_trace_format.rs`, compilation intacte.

const CHEMIN_VALIDATEUR: &str = "tests/tools/sio_trace_format.rs";
const TABLE: &str = include_str!("cpu_halt_irq.rs");

/// Lecture sans panique : un fichier absent donne une chaîne vide, ce qui
/// fait échouer l'assertion concernée avec un diagnostic explicite.
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust en conservant les sauts de ligne : seuls les
/// usages réels du code sont vérifiés (modèle `tests/w16_sio_diff.rs`).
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

/// Constructions qui paniquent, assemblées à l'exécution pour que le contrat
/// puisse s'appliquer sans les employer lui-même.
fn constructions_paniquantes() -> [&'static str; 6] {
    [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!"),
        concat!("un", "reachable!"),
        concat!("un", "impl", "emented!"),
        concat!("un", "safe"),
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

/// Source du validateur sans commentaires. Absent = chaîne vide = échec
/// matériel, avec diagnostic sur l'interface documentée plus haut.
fn source_validateur() -> String {
    sans_commentaires(&lire(CHEMIN_VALIDATEUR))
}

/// RED 1 — le validateur doit exister et exposer une interface documentée :
/// une erreur explicite et `valider_ligne(ligne, …) -> Result<…>`. La
/// provenance est une entrée externe, jamais un fichier encastré.
#[test]
fn validateur_format_existe_avec_interface_documentee() {
    let code = source_validateur();
    assert!(
        !code.trim().is_empty(),
        "W17-03 : AUCUN VALIDATEUR ({CHEMIN_VALIDATEUR}) — il doit valider chaque entrée \
         de la trace externe avant comparaison ; interface documentée en tête de ce fichier"
    );
    let erreurs: Vec<&str> = types_publics(&code)
        .into_iter()
        .filter(|nom| nom.to_ascii_lowercase().contains("erreur"))
        .collect();
    assert!(
        !erreurs.is_empty(),
        "le validateur doit déclarer une erreur publique explicite (ErreurFormatTrace)"
    );
    let (signature, _) = fonction(&code, "valider_ligne");
    assert!(
        !signature.is_empty(),
        "le validateur doit exposer valider_ligne(ligne, numero, provenance)"
    );
    assert!(
        signature.contains("Result<"),
        "valider_ligne doit retourner Result<EntreeTrace, Erreur…>, jamais une comparaison silencieuse"
    );
    assert!(
        signature.contains("&str"),
        "valider_ligne doit recevoir la ligne brute en entrée"
    );
    assert!(
        code.to_ascii_lowercase().contains("provenance"),
        "chaque entrée doit porter sa provenance : origine externe de la trace"
    );
    assert!(
        code.contains("GBA_SIO_TRACE"),
        "la provenance doit être l'entrée externe nommée GBA_SIO_TRACE"
    );
    assert!(
        !code.contains("include_str!") && !code.contains("include_bytes!"),
        "la trace ne peut pas être encastrée à la compilation (ADR-003)"
    );
}

/// RED 2 — chaque entrée porte `pc`, `mnemonic`, `cycles` et la provenance ;
/// une entrée incomplète est refusée par une erreur explicite, sans panique.
#[test]
fn entree_incomplete_refusee_sans_paniquer() {
    let code = source_validateur();
    assert!(!code.trim().is_empty(), "W17-03 : RED 1, validateur absent");
    let entrees: Vec<&str> = types_publics(&code)
        .into_iter()
        .filter(|nom| nom.to_ascii_lowercase().contains("entree"))
        .collect();
    assert!(
        !entrees.is_empty(),
        "le validateur doit déclarer une entrée publique (EntreeTrace)"
    );
    let corps_entree =
        declaration(&code, entrees.first().copied().unwrap_or("")).to_ascii_lowercase();
    for champ in ["pc", "mnemonic", "cycles", "provenance"] {
        assert!(
            a_identifiant(&corps_entree, champ),
            "chaque entrée doit porter le champ matériel « {champ} » (et sa provenance)"
        );
    }
    let (signature, corps) = fonction(&code, "valider_ligne");
    assert!(
        signature.contains("Result<") && corps.contains("Err("),
        "une entrée incomplète doit être refusée par une erreur explicite"
    );
    let bas = code.to_ascii_lowercase();
    assert!(
        a_identifiant(&bas, "ok_or")
            || a_identifiant(&bas, "manquant")
            || a_identifiant(&bas, "absent")
            || a_identifiant(&bas, "invalide"),
        "le validateur doit nommer le champ refusé sur une entrée incomplète"
    );
    let paniques: Vec<&str> = constructions_paniquantes()
        .iter()
        .copied()
        .filter(|motif| code.contains(*motif))
        .collect();
    assert!(
        paniques.is_empty(),
        "le validateur doit refuser sans paniquer, constructions interdites : {paniques:?}"
    );
}

/// Garde verte — ni le contrat, ni le harnais W16-02 ne contiennent oracle,
/// lecture de ROM, colonne d'attendu, offset ou ancre ; la table `1S+nI` reste
/// intacte.
#[test]
fn contrats_sans_oracle_ni_lecture_rom() {
    let code = sans_commentaires(&lire("tests/w17_sio_format.rs"));
    assert_sans_motifs(&code, "le contrat W17-03");
    let harnais = sans_commentaires(&lire("tests/tools/sio_diff.rs"));
    assert_sans_motifs(&harnais, "le harnais de mesure SIO");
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
