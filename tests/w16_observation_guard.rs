//! Contrats TDD W16-03 — garde de passivité du point d'observation.
//!
//! Périmètre `@qa-reviewer`, fichier nouveau et disjoint de tous les autres
//! tests : aucun `crates/*`, aucun `docs/`, aucun script, aucun manifeste,
//! aucun LEDGER, aucune lecture de `roms/`.
//!
//! # Ce qui est verrouillé
//!
//! `InstructionObservation` (livré W15-02) doit rester un point d'observation
//! **passif** : `Copy` à mnémonique `&'static str` sans allocation, champ
//! `#[serde(skip)]` du `Cpu` (format de savestate inchangé), remis à zéro par
//! `new` / `reset` / `load_rom`, publié **après** le `tick` du bus sans toucher
//! au calcul des cycles, au `Scheduler`, aux waitstates ni à la table `1S+nI`
//! de `tests/cpu_halt_irq.rs`.
//!
//! # Lacune de couverture historique → contrat depuis armé
//!
//! À la rédaction, l'implémentation était conforme, mais **aucun test nominatif
//! ne vérifiait la remise à zéro** : le seul test qui lisait l'observation
//! (`crates/gba-cpu/src/cpu.rs::observation_suit_pc_et_cycles_a_chaque_pas`)
//! contrôlait l'état initial après `load_rom` sur un CPU neuf puis des valeurs
//! **non nulles** après un pas — jamais un retour à `default()` après un pas.
//! Le premier contrat ci-dessous est donc resté `#[ignore = "WIP"]` et **rouge**
//! sur la base : il exigeait l'existence d'un tel test nominatif (cause
//! matérielle, jamais une erreur de compilation ni une fixture absente).
//!
//! Depuis la livraison, la couverture nominative existe et le contrat est armé
//! et vert : l'attribut a déjà été retiré ; les trois autres contrats restent
//! des gardes vertes de non-régression.
//!
//! # Ce que ce fichier ne fait pas
//!
//! - aucune valeur d'oracle, aucune colonne `expected`, aucun `+22`, aucun
//!   offset plat, aucune ancre de score n'est lue ni recopiée ;
//! - aucun verdict de référence n'est rejoué ni inscrit dans une assertion ;
//! - la table `1S+nI` et toutes les assertions existantes sont immuables ;
//! - aucun cycle n'est modifié, aucune source de `crates/*` n'est écrite.
//!
//! # Journal RED historique (avant armement, non rejoué)
//!
//! `cargo test --test w16_observation_guard -- --ignored --nocapture`
//! (code 101 attendu : échec sur l'absence de test nominatif de remise à zéro).

use gba_core::Machine;
use gba_cpu::{Cpu, InstructionObservation, ROM_BASE};
use serde::{Deserialize, Serialize};

const CPU_LIB: &str = include_str!("../crates/gba-cpu/src/lib.rs");
const CPU_CPU: &str = include_str!("../crates/gba-cpu/src/cpu.rs");
const CPU_EXEC: &str = include_str!("../crates/gba-cpu/src/exec.rs");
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

/// Nom immédiatement après une position (identifiant ASCII), sans panique.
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

/// Noms des fonctions portant `#[test]` dans une source sans commentaires.
fn noms_tests(source: &str) -> Vec<String> {
    let mut resultats = Vec::new();
    let mut curseur = 0_usize;
    while let Some(decalage) = source[curseur..].find("#[test]") {
        let position = curseur + decalage;
        let apres = &source[position + "#[test]".len()..];
        let Some(fn_pos) = apres.find("fn ") else {
            break;
        };
        let depart = fn_pos + 3;
        let nom = nom_apres(apres, depart);
        if nom.is_empty() {
            break;
        }
        resultats.push(nom.to_string());
        curseur = position + "#[test]".len() + depart + nom.len();
    }
    resultats
}

/// Corps d'un test nommé, sans panique.
fn corps_test<'a>(source: &'a str, nom: &str) -> &'a str {
    let signature = format!("fn {nom}()");
    match source.find(signature.as_str()) {
        Some(position) => corps_apres(source, position, '{', '}'),
        None => "",
    }
}

/// Un test couvre la remise à zéro s'il exécute un pas, puis demande un repli
/// (`reset` / `load_rom`) et relit l'observation en attestant d'un retour à
/// zéro / `default()`. L'ordre est essentiel : lire zéro sur un CPU neuf
/// avant un pas ne couvre pas la remise à zéro d'une observation non nulle.
fn couvre_remise_a_zero(corps: &str) -> bool {
    let Some(pas) = corps.find("step_instruction(") else {
        return false;
    };
    let apres = &corps[pas..];
    let repli = apres.contains(".reset()") || apres.contains("load_rom(");
    let relecture = apres.contains("last_observation()");
    let zero = apres.contains("default()") || apres.contains("== 0") || apres.contains(", 0");
    repli && relecture && zero
}

/// Sources de test susceptibles de porter le test nominatif, hors ce fichier
/// (qui ne vérifie que la couverture et ne doit pas se compter lui-même).
fn sources_tests_hors_garde() -> Vec<(String, String)> {
    let mut resultats = Vec::new();
    let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    if let Ok(entrees) = std::fs::read_dir(dossier) {
        for entree in entrees.flatten() {
            let chemin = entree.path();
            let Some(nom) = chemin.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !nom.ends_with(".rs") || nom == "w16_observation_guard.rs" {
                continue;
            }
            if let Ok(contenu) = std::fs::read_to_string(&chemin) {
                resultats.push((nom.to_string(), contenu));
            }
        }
    }
    resultats
}

/// Bus plat de test : suffisant pour exécuter un `MOV` et sérialiser le `Cpu`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct BusPlat {
    mem: Vec<u8>,
}

impl BusPlat {
    fn new() -> Self {
        Self {
            mem: vec![0; 0x1000],
        }
    }

    fn index(addr: u32) -> usize {
        let offset = addr.wrapping_sub(ROM_BASE) % 0x1000;
        usize::try_from(offset).unwrap_or(0)
    }
}

impl gba_core::Bus for BusPlat {
    fn read8(&mut self, addr: u32) -> u8 {
        let index = Self::index(addr);
        self.mem.get(index).copied().unwrap_or(0)
    }

    fn read16(&mut self, addr: u32) -> u16 {
        let index = Self::index(addr);
        let low = u16::from(self.read8(addr));
        let high = u16::from(self.mem.get(index.wrapping_add(1)).copied().unwrap_or(0));
        low | (high << 8)
    }

    fn read32(&mut self, addr: u32) -> u32 {
        let low = u32::from(self.read16(addr));
        let high = u32::from(self.read16(addr.wrapping_add(2)));
        low | (high << 16)
    }

    fn write8(&mut self, addr: u32, value: u8) {
        let index = Self::index(addr);
        if let Some(slot) = self.mem.get_mut(index) {
            *slot = value;
        }
    }

    fn write16(&mut self, addr: u32, value: u16) {
        self.write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
        self.write8(addr.wrapping_add(1), u8::try_from(value >> 8).unwrap_or(0));
    }

    fn write32(&mut self, addr: u32, value: u32) {
        self.write16(addr, u16::try_from(value & 0xFFFF).unwrap_or(0));
        self.write16(
            addr.wrapping_add(2),
            u16::try_from(value >> 16).unwrap_or(0),
        );
    }
}

fn image_avec(code: &[u8]) -> Vec<u8> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    for (index, byte) in code.iter().enumerate() {
        if let Some(slot) = rom.get_mut(index) {
            *slot = *byte;
        }
    }
    rom
}

/// RED — lacune de couverture réelle à la rédaction : personne ne vérifiait
/// nominativement que `reset()` / `load_rom()` ramènent une observation non
/// nulle à `default()`. La garde nominative existe désormais et le contrat est
/// armé et vert. Échec matériel constaté alors, compilation intacte, aucune API
/// inexistante appelée.
#[test]
fn remise_a_zero_couverte_par_un_test_nominatif() {
    let mut trouves: Vec<String> = Vec::new();

    let cpu = sans_commentaires(CPU_CPU);
    for nom in noms_tests(&cpu) {
        if couvre_remise_a_zero(corps_test(&cpu, &nom)) {
            trouves.push(format!("crates/gba-cpu/src/cpu.rs::{nom}"));
        }
    }
    for (fichier, source) in sources_tests_hors_garde() {
        let code = sans_commentaires(&source);
        for nom in noms_tests(&code) {
            if couvre_remise_a_zero(corps_test(&code, &nom)) {
                trouves.push(format!("{fichier}::{nom}"));
            }
        }
    }

    assert!(
        !trouves.is_empty(),
        "lacune de couverture : aucun test nominatif ne vérifie que reset()/load_rom() \
         remettent last_observation à zéro APRÈS une instruction exécutée \
         (observation non nulle → default()) ; la passivité est implémentée mais non verrouillée"
    );
}

/// Garde verte — structure passive : `Copy`, mnémonique statique sans
/// allocation, `#[serde(skip)]`, remise à zéro dans les trois constructors et
/// publication après le `tick` du bus sans toucher au calcul des cycles.
#[test]
fn observation_reste_un_point_passif() {
    let source = sans_commentaires(CPU_CPU);

    let debut = source
        .find("pub struct InstructionObservation")
        .unwrap_or(0);
    let avant = &source[debut.saturating_sub(240)..debut];
    assert!(
        avant.contains("derive") && a_identifiant(avant, "Copy"),
        "InstructionObservation doit rester Copy (collecte de trace sans allocation)"
    );
    let corps = corps_apres(&source, debut, '{', '}');
    assert!(
        corps.contains("&'static str"),
        "le mnémonique doit rester &'static str, jamais une chaîne possédée"
    );
    for interdit in ["String", "Vec", "Box", "format!", "to_string", "alloc::"] {
        assert!(
            !corps.contains(interdit),
            "« {interdit} » introduit une allocation dans le point d'observation"
        );
    }

    let champ = "last_observation";
    let position = source.find(champ).unwrap_or(0);
    let precede = &source[position.saturating_sub(160)..position];
    assert!(
        precede.contains("serde(skip"),
        "last_observation doit rester #[serde(skip)] : format de savestate inchangé"
    );

    for signature in ["pub fn new(", "pub fn reset(", "fn load_rom("] {
        let corps = corps_fonction(&source, signature);
        assert!(
            corps.contains("InstructionObservation::default()"),
            "{signature} doit remettre l'observation à zéro"
        );
    }

    let exec = sans_commentaires(CPU_EXEC);
    let pas = corps_fonction(&exec, "pub fn step_instruction");
    assert!(
        !pas.is_empty(),
        "Cpu::step_instruction introuvable dans crates/gba-cpu/src/exec.rs"
    );
    let publie = pas.find("self.last_observation").unwrap_or(0);
    assert!(
        publie > 0 && pas[..publie].contains("self.bus.tick("),
        "l'observation doit être publiée APRÈS le tick du bus"
    );
    let fin = pas[publie..].find(';').unwrap_or(pas.len() - publie);
    let affectation = &pas[publie..publie + fin];
    assert!(
        affectation.contains("fetch")
            && affectation.contains("mnemonic")
            && affectation.contains("cycles"),
        "l'observation doit projeter fetch / mnémonique / cycles déjà calculés"
    );
    for interdit in [
        "saturating_add",
        "take_access_cycles",
        "fetch_cycles",
        "branch_refill_cycles",
        "Scheduler",
        "self.cycles",
        "bus.tick",
    ] {
        assert!(
            !affectation.contains(interdit),
            "« {interdit} » dans la publication : l'observation ne doit pas toucher au timing"
        );
    }

    // Le type reste exporté à la racine (un harnais extérieur doit le nommer).
    assert!(
        CPU_LIB.contains("pub use") && CPU_LIB.contains("InstructionObservation"),
        "InstructionObservation doit rester ré-exporté par gba-cpu"
    );
}

/// Garde verte — le format de savestate est inchangé : le JSON du `Cpu` ne
/// contient pas l'observation, et une restauration la retrouve à zéro alors
/// que l'observation vivante était non nulle.
#[test]
fn savestate_inchange_et_observation_restauree_a_zero() {
    let mut cpu = Cpu::new(BusPlat::new());
    let rom = image_avec(&[0x42, 0x00, 0xA0, 0xE3]); // MOV r0, #0x42 (ARM).
    assert_eq!(cpu.load_rom(&rom), Ok(()));

    let cycles = cpu.step_instruction();
    let vivante = cpu.last_observation();
    assert_eq!(vivante.pc, ROM_BASE);
    assert_eq!(vivante.cycles, cycles);
    assert_ne!(vivante, InstructionObservation::default());

    let json = serde_json::to_string(&cpu).unwrap_or_default();
    assert!(!json.is_empty(), "le Cpu doit rester sérialisable");
    assert!(
        json.contains("registers"),
        "champ d'état matériel absent du JSON"
    );
    assert!(json.contains("cycles"), "compteur de cycles absent du JSON");
    assert!(
        !json.contains("last_observation"),
        "le champ passif ne doit pas apparaître dans le savestate"
    );

    let restaure: Cpu<BusPlat> = serde_json::from_str(&json).unwrap_or_else(|_| {
        // Aucune panique : un échec de désérialisation est un échec d'assertion.
        Cpu::new(BusPlat::new())
    });
    assert_eq!(
        restaure.last_observation(),
        InstructionObservation::default(),
        "après restauration l'observation doit être nulle"
    );
}

/// Garde verte — aucun oracle, aucune ancre de score, aucune lecture de ROM
/// dans le harnais ; table `1S+nI` intacte. Les motifs interdits sont assemblés
/// à l'exécution pour que la garde s'applique aussi à son propre code source.
#[test]
fn harnais_sans_oracle_et_table_intacte() {
    let code = sans_commentaires(&lire("tests/w16_observation_guard.rs"));
    let motifs = [
        concat!("expect", "ed"),
        concat!("sio-timing", ".c"),
        concat!("+", "22"),
        concat!("OFFSET", "_PLAT"),
    ];
    for motif in motifs {
        assert!(
            !code.contains(motif),
            "motif interdit « {motif} » présent dans le harnais de garde"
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
            "ancre de score « {ancre} » présente dans le harnais de garde"
        );
    }
    for lecture_rom in [
        concat!("include_", "bytes!"),
        concat!("roms/", "mgba-suite"),
    ] {
        assert!(
            !code.contains(lecture_rom),
            "aucune lecture de ROM de référence dans un test"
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
