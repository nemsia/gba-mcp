//! Contrats TDD W15-02 — point d'observation instruction par instruction.
//!
//! Périmètre `@qa-reviewer`, fichier nouveau et disjoint de tous les autres
//! tests : aucun `crates/*`, aucun `docs/`, aucun script, aucun manifeste,
//! aucun LEDGER. Les trois contrats ci-dessous sont restés `#[ignore = "WIP"]`
//! et **rouges sur la base** : ils échouaient sur l'absence matérielle d'un
//! point d'observation public dans `gba-cpu`, jamais sur une erreur de
//! compilation (ils n'appellent aucune API inexistante : ils inspectent les
//! sources) — état à la rédaction. La quatrième fonction est une garde verte
//! de non-régression.
//!
//! Depuis la livraison, les trois contrats sont armés et verts : l'attribut a
//! déjà été retiré, sans modifier la moindre vérification.
//!
//! # Ce que le point d'observation doit fournir
//!
//! Un type public, ré-exporté à la racine de `gba_cpu`, **copiable sans
//! allocation**, portant trois informations par instruction exécutée :
//! le **PC** (adresse de fetch), le **mnémonique** (texte statique, pas un
//! `String` fabriqué dans la boucle) et le **coût cyclique** de l'instruction.
//! Il doit être publié par `Cpu::step_instruction` (pas une seule fois par
//! trame) et rester lisible par un accesseur public, afin qu'un harnais
//! extérieur collecte une suite ordonnée `(PC, mnémonique, cycles)` et la
//! compare à une trace mGBA instrumentée.
//!
//! # Ce que ce fichier ne fait pas
//!
//! - aucune valeur de la colonne `expected` de `roms/mgba-suite/src/sio-timing.c`
//!   n'est lue, recopiée ou comparée ; aucun journal de sonde n'est réutilisé ;
//! - aucun `+22`, aucun offset plat, aucune ancre de score (`6028/6998`,
//!   `0x0800298A`, `528/5951/5907`) n'est introduit — y compris sous forme de
//!   motif de recherche littéral : les motifs interdits sont assemblés à
//!   l'exécution pour que la garde puisse s'appliquer à son propre code ;
//! - la table `1S+nI` de `tests/cpu_halt_irq.rs` et ce fichier sont immuables :
//!   aucune assertion existante n'est modifiée, aucun `#[ignore]` n'est ajouté
//!   ailleurs, aucun contrat d'ajustement ni gain annoncé n'est écrit ici ;
//! - le verdict de référence (14 suites) appartient à l'orchestrateur : il
//!   n'est ni relancé ici, ni recopié dans une assertion.
//!
//! # Journal RED historique (avant armement, non rejoué)
//!
//! `cargo test --test w15_sio_trace -- --ignored --nocapture`
//! (code 101 attendu : 3 échecs sur l'absence du point d'observation).

const CPU_LIB: &str = include_str!("../crates/gba-cpu/src/lib.rs");
const CPU_CPU: &str = include_str!("../crates/gba-cpu/src/cpu.rs");
const CPU_EXEC: &str = include_str!("../crates/gba-cpu/src/exec.rs");
const CPU_DECODE: &str = include_str!("../crates/gba-cpu/src/decode.rs");
const CPU_REGISTERS: &str = include_str!("../crates/gba-cpu/src/registers.rs");
const TABLE: &str = include_str!("cpu_halt_irq.rs");

/// Lecture sans panique : un fichier absent donne une chaîne vide, ce qui
/// fait échouer l'assertion concernée avec un diagnostic explicite.
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust : seuls les usages réels du code sont vérifiés.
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

/// Sources de `gba-cpu` sans commentaires : la détection porte sur le code,
/// pas sur une prose qui mentionnerait le point d'observation à livrer.
fn sources_cpu() -> [String; 5] {
    [
        sans_commentaires(CPU_LIB),
        sans_commentaires(CPU_CPU),
        sans_commentaires(CPU_EXEC),
        sans_commentaires(CPU_DECODE),
        sans_commentaires(CPU_REGISTERS),
    ]
}

/// Identifiant entier dans une portion de code (découpage sur les
/// non-alphanumériques), sans expression régulière ni allocation de cache.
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
            profondeur += 1;
        } else if caractere == fermant {
            profondeur -= 1;
            if profondeur == 0 {
                return &source[some..some + decalage + 1];
            }
        }
    }
    &source[some..]
}

/// Corps d'une fonction à partir de sa signature, sans panique.
fn corps_fonction<'a>(source: &'a str, signature: &str) -> &'a str {
    match source.find(signature) {
        Some(position) => corps_apres(source, position, '{', '}'),
        None => "",
    }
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

/// Tous les types publics déclarés dans une source de `gba-cpu`.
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

/// Le type doit être exporté depuis la racine de la crate (`pub use …`),
/// condition nécessaire pour qu'un harnais extérieur puisse le nommer.
fn exporte_depuis_la_racine(nom: &str) -> bool {
    CPU_LIB
        .split("pub use")
        .skip(1)
        .any(|bloc| bloc.split(';').next().unwrap_or("").contains(nom))
}

/// Le point d'observation attendu : un type public exporté dont la
/// déclaration porte PC, mnémonique et coût cyclique. Retourne le nom et la
/// source quand il existe.
fn point_observation() -> Option<(String, String)> {
    for source in sources_cpu() {
        let noms: Vec<String> = types_publics(&source)
            .into_iter()
            .map(|nom| nom.to_string())
            .collect();
        for nom in noms {
            let corps = declaration(source.as_str(), nom.as_str());
            let bas = corps.to_ascii_lowercase();
            let a_pc = a_identifiant(&bas, "pc");
            let a_mnemonique = [
                "mnemonic",
                "mnemonique",
                "mnem",
                "instruction",
                "instr",
                "opcode",
            ]
            .iter()
            .any(|mot| a_identifiant(&bas, mot));
            let a_cycles = ["cycles", "cycle", "cout", "cost"]
                .iter()
                .any(|mot| a_identifiant(&bas, mot));
            if a_pc && a_mnemonique && a_cycles && exporte_depuis_la_racine(&nom) {
                return Some((nom, source));
            }
        }
    }
    None
}

/// RED 1 — le point d'observation doit exister, être public et porter les
/// trois champs. Échec matériel sur l'absence du point, compilation intacte.
#[test]
fn point_observation_public_expose_pc_mnemonique_et_cycles() {
    let (nom, _) = point_observation().unwrap_or((String::new(), String::new()));
    assert!(
        !nom.is_empty(),
        "aucun point d'observation public (PC, mnémonique, cycles) exporté par gba-cpu : \
         un type Copy portant ces trois champs doit être ré-exporté à la racine"
    );
}

/// RED 2 — le point doit être copiable et ne pas allouer : le mnémonique est
/// un texte statique, jamais un `String`/`Vec`/`Box`/`format!` construit dans
/// la collecte de la trace.
#[test]
fn point_observation_est_copiable_sans_allocation() {
    let (nom, source) = point_observation().unwrap_or((String::new(), String::new()));
    assert!(!nom.is_empty(), "RED 1 : point d'observation absent");
    let corps = declaration(source.as_str(), nom.as_str()).to_string();
    let debut = source
        .find(format!("pub struct {nom}").as_str())
        .or_else(|| source.find(format!("pub enum {nom}").as_str()))
        .unwrap_or(0);
    let avant = &source[debut.saturating_sub(200)..debut];
    assert!(
        avant.contains("derive") && a_identifiant(avant, "Copy"),
        "{nom} doit dériver Copy : la collecte de la trace ne peut pas allouer"
    );
    assert!(
        corps.contains("&'static str"),
        "{nom} doit porter un mnémonique &str statique, sans chaîne possédée"
    );
    for interdit in ["String", "Vec", "Box", "format!", "to_string", "alloc::"] {
        assert!(
            !corps.contains(interdit),
            "{nom} contient « {interdit} » : allocation interdite dans le point d'observation"
        );
    }
}

/// RED 3 — le point doit être publié à chaque instruction et relisible par
/// un accesseur public : sans cela, aucune comparaison différentielle avec
/// une trace mGBA instrumentée n'est possible.
#[test]
fn trace_differentielle_lisible_apres_chaque_instruction() {
    let (nom, _) = point_observation().unwrap_or((String::new(), String::new()));
    assert!(!nom.is_empty(), "RED 1 : point d'observation absent");
    let exec = sans_commentaires(CPU_EXEC);
    let pas = corps_fonction(&exec, "pub fn step_instruction").to_string();
    assert!(
        !pas.is_empty(),
        "Cpu::step_instruction introuvable dans crates/gba-cpu/src/exec.rs"
    );
    assert!(
        pas.contains(nom.as_str()) || a_identifiant(&pas.to_ascii_lowercase(), "observation"),
        "step_instruction doit publier l'observation à chaque instruction"
    );
    let api = sans_commentaires(CPU_CPU) + &sans_commentaires(CPU_EXEC);
    let accesseur = api.split("pub fn").skip(1).any(|bloc| {
        let signature = bloc.split('{').next().unwrap_or("");
        signature.contains(nom.as_str()) && !signature.contains("step_instruction")
    });
    assert!(
        accesseur,
        "un accesseur public doit rendre la dernière observation au harnais de trace"
    );
}

/// Garde verte — le harnais ne lit aucun oracle, n'introduit aucune ancre de
/// score, et la table `1S+nI` reste intacte. Les motifs interdits sont
/// assemblés à l'exécution pour que la garde s'applique aussi à son propre
/// code source (aucun motif littéral à ne pas recopier).
#[test]
fn harnais_sans_lecture_doracle_ni_ancre_de_score() {
    let code = sans_commentaires(&lire("tests/w15_sio_trace.rs"));
    let motifs = [
        concat!("expect", "ed"),
        concat!("sio-timing", ".c"),
        concat!("+", "22"),
        concat!("OFFSET", "_PLAT"),
    ];
    for motif in motifs {
        assert!(
            !code.contains(motif),
            "motif interdit « {motif} » présent dans le harnais de trace"
        );
    }
    let ancres = [
        concat!("60", "28"),
        concat!("69", "98"),
        concat!("0x0800", "298A"),
        concat!("5", "28"),
        concat!("59", "51"),
        concat!("59", "07"),
    ];
    for ancre in ancres {
        assert!(
            !code.contains(ancre),
            "ancre de score « {ancre} » présente dans le harnais de trace"
        );
    }

    for source in sources_cpu() {
        assert!(
            !source.contains(concat!("sio-timing", ".c")),
            "le point d'observation ne peut pas lire la ROM d'oracle"
        );
    }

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
