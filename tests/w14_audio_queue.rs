//! Contrats TDD — file `audio_writes` du pont ADR-007 (finding F2, audit W13).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : **GBATEK** « Timers » /
//! « Sound » / « DMA » et **ADR-007** (pont d'écritures audio bus → APU).
//!
//! L'audit W13 a relevé (F2) que `audio_writes` est construite par
//! `VecDeque::new()` et vidée par `std::mem::take` : la première écriture I/O
//! alloue, le drain rend la capacité, et la file peut croître sans borne
//! entre deux points de consommation. ADR-007 §2 impose une valeur pure
//! sérialisable détenue par l'émetteur ; §3 impose un drain déterministe
//! avant `Apu::step(cycles)`. GBATEK fixe le cadre matériel : timers
//! `04000100h + 4n` / `04000102h + 4n`, FIFO A `040000A0h`, et `CNT_L` de DMA
//! codé sur 14 bits (`0` = 16384 mots, soit deux demi-mots par mot).
//!
//! Ces contrats verrouillent une file **pré-allouée à capacité nommée**, un
//! émetteur **borné sans allocation** et un drain qui **conserve son
//! stockage**. Aucune valeur d'oracle n'est recopiée, aucune mesure de
//! performance n'est calée : la capacité attendue est un identifiant déclaré
//! dans `gba-mem`, et la rafale de stress est dérivée de la largeur du
//! compteur DMA GBATEK. Les tests restent `#[ignore = "WIP"]` jusqu'à la
//! branche `feat/*` qui livrera le correctif ; seul le retrait de l'attribut
//! sera alors autorisé.

use gba_apu::Apu;
use gba_core::Bus;
use gba_core::audio::{AudioRegisterWrite, AudioWriteSink};
use gba_core::constants::{TIMER_ENABLE_MASK, TMNCNT_H_BASE, TMNCNT_L_BASE};
use gba_mem::MemoryMap;

/// Données FIFO A (GBATEK) : registre de poids faible d'une écriture 32 bits.
const FIFO_A: u32 = 0x0400_00A0;

/// Recharge du Timer 0 (GBATEK) : `FE00h`, débordement après
/// `1_0000h − FE00h = 512` cycles CPU, donc un échantillon par `Apu::step`.
const RECHARGE_TM0: u16 = 0xFE00;

/// `1_0000h − recharge` cycles CPU par débordement du Timer 0 (GBATEK).
fn periode_tm0() -> u64 {
    0x1_0000 - u64::from(RECHARGE_TM0)
}
/// Échantillon signé injecté par le bus, sans appel direct à `write_fifo`.
const ECHANTILLON: i16 = 0x1234;

/// GBATEK « DMA » : `CNT_L` est codé sur 14 bits (`0` = 16384 mots). Un mot
/// couvre deux demi-mots canoniques : une rafale maximale produit au plus
/// `(0x3FFF + 1) * 2` écritures audio. Aucune valeur de verdict ni d'oracle.
const DEMI_MOTS_DMA_MAX: usize = (0x3FFF_usize + 1) * 2;

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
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

/// Extrait le corps délimité par accolades qui suit une signature exacte.
fn corps_apres<'a>(source: &'a str, signature: &str) -> &'a str {
    let Some(debut) = source.find(signature) else {
        return "";
    };
    let reste = &source[debut..];
    let Some(ouverture) = reste.find('{') else {
        return "";
    };
    let mut profondeur = 0_i32;
    for (index, caractere) in reste[ouverture..].char_indices() {
        match caractere {
            '{' => profondeur += 1,
            '}' => {
                profondeur -= 1;
                if profondeur == 0 {
                    return &reste[ouverture..ouverture + index + 1];
                }
            }
            _ => {}
        }
    }
    ""
}

/// Argument d'un `with_capacity(...)` : la capacité attendue est un nom,
/// jamais une valeur numérique recopiée d'une mesure.
fn argument_capacite(initialiseur: &str) -> &str {
    initialiseur
        .split_once("with_capacity(")
        .map_or("", |(_, reste)| {
            reste
                .split_once(')')
                .map_or("", |(dedans, _)| dedans.trim())
        })
}

/// Consommateur témoin : compte, vérifie l'ordre et détecte toute adresse
/// fabriquée, sans stocker la rafale entière.
#[derive(Debug, Default)]
struct Compteur {
    livrees: usize,
    premiere: Option<u16>,
    dernier: Option<u16>,
    ordre: bool,
    adresses_etrangeres: usize,
}

impl AudioWriteSink for Compteur {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        if write.addr != FIFO_A {
            self.adresses_etrangeres += 1;
            return;
        }
        self.livrees += 1;
        match self.dernier {
            None => {
                self.premiere = Some(write.value);
                self.ordre = true;
            }
            Some(precedent) => self.ordre &= write.value >= precedent,
        }
        self.dernier = Some(write.value);
    }
}

/// F2 W13 : la file doit être pré-allouée à la construction, avec une
/// capacité nommée déclarée dans `gba-mem` — pas `VecDeque::new()`.
#[test]
#[ignore = "WIP"]
fn file_preallouee_a_la_construction_avec_une_capacite_nommee() {
    let source = sans_commentaires(&lire("crates/gba-mem/src/map.rs"));
    let constructeur = corps_apres(&source, "pub fn new() -> Self");
    let initialiseur = constructeur
        .lines()
        .find(|ligne| ligne.contains("audio_writes:"))
        .unwrap_or_default();

    assert!(
        !initialiseur.contains("VecDeque::new()"),
        "F2 W13 : `audio_writes: VecDeque::new()` alloue à la première écriture I/O"
    );
    assert!(
        initialiseur.contains("with_capacity("),
        "ADR-007 §2 : `audio_writes` doit réserver sa capacité à la construction"
    );

    let capacite = argument_capacite(initialiseur);
    assert!(
        !capacite.is_empty()
            && capacite
                .chars()
                .all(|caractere| caractere.is_ascii_alphanumeric() || caractere == '_'),
        "la capacité doit être un identifiant, jamais une valeur d'oracle : {capacite}"
    );
    assert!(
        source.contains(&format!("const {capacite}")),
        "la capacité `{capacite}` doit être une constante nommée dérivée de la specification"
    );
}

/// Aucune allocation sur le chemin de la première écriture I/O, et bornage
/// explicite de la file avant l'ajout d'un miroir.
#[test]
#[ignore = "WIP"]
fn emission_bornee_sans_allocation_sur_la_premiere_ecriture_io() {
    let source = sans_commentaires(&lire("crates/gba-mem/src/map.rs"));
    let emission = corps_apres(
        &source,
        "fn note_audio_write(&mut self, write: AudioRegisterWrite)",
    );

    assert!(
        !emission.is_empty(),
        "le pont ADR-007 doit définir `note_audio_write` dans gba-mem"
    );
    for interdit in [
        "VecDeque::new(",
        "Vec::new(",
        "vec![",
        "with_capacity(",
        "reserve(",
        "try_reserve(",
        "Box::new(",
    ] {
        assert_eq!(
            u8::from(emission.contains(interdit)),
            0,
            "aucune allocation sur le chemin d'écriture I/O ({interdit})"
        );
    }
    assert!(
        emission.contains("audio_writes.len()") && emission.contains("pop_front("),
        "la file doit rester bornée à la capacité pré-allouée : retirer le plus ancien avant d'ajouter"
    );
}

/// Le drain doit consommer la file sans rendre sa capacité pré-allouée,
/// et ne livrer chaque miroir qu'une seule fois (ADR-007 §2).
#[test]
#[ignore = "WIP"]
fn drain_preserve_la_capacite_et_livre_une_seule_fois() {
    let source = sans_commentaires(&lire("crates/gba-mem/src/map.rs"));
    let drain = corps_apres(
        &source,
        "fn drain_audio_writes<S: AudioWriteSink>(&mut self, sink: &mut S)",
    );

    assert!(
        !drain.is_empty(),
        "le pont ADR-007 doit définir `drain_audio_writes` dans gba-mem"
    );
    for interdit in ["std::mem::take", "VecDeque::new(", "with_capacity("] {
        assert_eq!(
            u8::from(drain.contains(interdit)),
            0,
            "le drain ne doit pas rendre la capacité pré-allouée ({interdit})"
        );
    }
    assert!(
        drain.contains("pop_front(") || drain.contains("drain("),
        "le drain doit vider la file en conservant son stockage"
    );

    let mut bus = MemoryMap::new();
    bus.write16(FIFO_A, 0x1111);
    let mut compteur = Compteur::default();
    bus.drain_audio_writes(&mut compteur);
    bus.drain_audio_writes(&mut compteur);
    assert_eq!(
        compteur.livrees, 1,
        "ADR-007 §2 : chaque miroir n'est livré qu'une fois"
    );
}

/// Une rafale de taille maximale pour un transfert DMA GBATEK ne doit pas
/// remplir la file : celle-ci reste bornée, sans miroir fabriqué ni perte
/// de l'ordre d'émission.
#[test]
#[ignore = "WIP"]
fn rafale_dma_maximale_reste_bornee_sans_miroir_fabrique() {
    let mut bus = MemoryMap::new();
    for index in 0..DEMI_MOTS_DMA_MAX {
        let valeur = u16::try_from(index % 0x8000).unwrap_or_default();
        bus.write16(FIFO_A, valeur);
    }
    let mut compteur = Compteur::default();
    bus.drain_audio_writes(&mut compteur);

    assert!(
        compteur.livrees > 0,
        "le pont doit émettre les miroirs de la rafale"
    );
    assert!(
        compteur.livrees < DEMI_MOTS_DMA_MAX,
        "file non bornée : {} miroirs retenus pour {} écritures I/O",
        compteur.livrees,
        DEMI_MOTS_DMA_MAX
    );
    assert_eq!(
        compteur.adresses_etrangeres, 0,
        "aucune adresse fabriquée : seules les écritures I/O vers FIFO A sont notifiées"
    );
    assert!(
        compteur.ordre && compteur.premiere.is_some() && compteur.dernier.is_some(),
        "le bornage ne doit ni fabriquer de valeur ni inverser l'ordre GBATEK"
    );
}

/// Séquence ADR-007 §3 : drainer avant `Apu::step(cycles)` donne un
/// échantillon déterministe, sans cycle propre, et l'absence de drain avant
/// l'échéance ne le donne pas.
#[test]
#[ignore = "WIP"]
fn drain_avant_step_est_deterministe_et_sans_cycle_propre() {
    fn montage() -> (MemoryMap, Apu) {
        let mut bus = MemoryMap::new();
        let apu = Apu::new();
        bus.write16(TMNCNT_L_BASE, RECHARGE_TM0);
        bus.write16(TMNCNT_H_BASE, TIMER_ENABLE_MASK);
        bus.write16(FIFO_A, u16::try_from(ECHANTILLON).unwrap_or_default());
        (bus, apu)
    }

    let (mut bus, mut apu) = montage();
    let cycle = bus.scheduler().now();
    bus.drain_audio_writes(&mut apu);
    assert_eq!(
        bus.scheduler().now(),
        cycle,
        "ADR-007 §3 : le pont ne cadence ni le Scheduler ni les timers du bus"
    );
    apu.step(periode_tm0());
    let premier = apu.sample();
    assert_eq!(
        premier, ECHANTILLON,
        "drain avant step : l'échantillon de la FIFO est maintenu à l'échéance GBATEK"
    );

    let (mut bus2, mut apu2) = montage();
    bus2.drain_audio_writes(&mut apu2);
    apu2.step(periode_tm0());
    assert_eq!(
        apu2.sample(),
        premier,
        "la séquence drain → step doit être déterministe d'une exécution à l'autre"
    );

    let (mut bus3, mut apu3) = montage();
    apu3.step(periode_tm0());
    bus3.drain_audio_writes(&mut apu3);
    assert_ne!(
        apu3.sample(),
        ECHANTILLON,
        "sans drain avant step, l'échéance sur file vide ne livre pas l'échantillon"
    );
}
