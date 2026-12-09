//! Harnais de mesure différentielle SIO (W16-02) — outil de test, inclus par
//! un pilote au moyen de `#[path = "tools/sio_diff.rs"] mod sio_diff;`.
//!
//! Ce module ne corrige aucun cycle et n'annonce aucun gain. Il collecte les
//! observations passives publiées par le CPU, charge une trace de référence
//! fournie **depuis l'extérieur du dépôt** par `GBA_SIO_TRACE`, puis renvoie
//! la première divergence structurée : `(rang, observation, référence)`.
//!
//! La collecte est sans allocation dans la boucle d'exécution : le vecteur est
//! dimensionné avant le premier pas, et chaque itération ne fait que lire le
//! point d'observation `Copy` publié par le CPU.
//!
//! Aucune ROM ni aucun BIOS n'est lu ici (ADR-003) : la trace de référence
//! est produite par un outil externe et transmise par chemin. Aucune valeur
//! d'oracle, aucune ancre de score et aucun ajustement ne sont codés ici.

#![allow(dead_code)]
#![allow(unreachable_pub)]

use std::sync::OnceLock;

use gba_core::Bus;
use gba_cpu::{Cpu, InstructionObservation};

/// Première divergence entre la suite observée et la trace de référence.
///
/// Les deux côtés portent les trois champs matériels du point d'observation :
/// adresse de fetch, mnémonique de base et coût cyclique. Aucun score ni
/// texte mis en forme : le résultat est un simple enregistrement comparable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DivergenceSio {
    pub rang: usize,
    pub observe: InstructionObservation,
    pub reference: InstructionObservation,
}

/// Erreurs de chargement de la trace de référence externe.
#[derive(Debug)]
pub enum ErreurTrace {
    /// Variable d'environnement absente : aucune trace n'a été fournie.
    TraceAbsente,
    /// Le chemin fourni n'a pas pu être lu.
    LectureImpossible(std::io::Error),
    /// Ligne JSON invalide (numéro de ligne un-based).
    LigneInvalide(usize),
    /// Champ absent ou valeur hors domaine (numéro de ligne, nom du champ).
    ChampInvalide(usize, &'static str),
}

/// Avance pas à pas sur la fenêtre et collecte chaque observation publiée.
///
/// `nombre_pas` borne strictement la marche : aucun appel à `run_frame`, dont
/// le budget de trame écraserait les observations intermédiaires. Le vecteur
/// est réservé **avant** la boucle ; le pas lui-même n'alloue pas.
///
/// Sur les sorties anticipées de `step_instruction` (blocage DMA, entrée
/// IRQ), le coût du pas diffère du coût publié et l'observation est périmée :
/// un trou explicitement étiqueté est collecté à la place d'un PC faux.
pub fn collecter_observations<B: Bus>(
    cpu: &mut Cpu<B>,
    nombre_pas: usize,
) -> Vec<InstructionObservation> {
    let mut observations = Vec::with_capacity(nombre_pas);
    for _ in 0..nombre_pas {
        let avant = cpu.cycle();
        cpu.step_instruction();
        let observation = cpu.last_observation();
        let delta = cpu.cycle().saturating_sub(avant);
        if observation.mnemonic.is_empty() || observation.cycles != delta {
            observations.push(InstructionObservation {
                pc: 0,
                mnemonic: "<unobserved>",
                cycles: delta,
            });
        } else {
            observations.push(observation);
        }
    }
    observations
}

/// Nombre maximal de mnémoniques distincts conservés par l'internant borné.
///
/// Borne d'outillage, pas valeur matérielle : aucun score, aucune ancre et
/// aucun réglage de cycles. Au-delà, la trace est refusée explicitement au
/// lieu de faire croître la mémoire sans limite sur une grande trace externe.
pub(crate) const CAPACITE_INTERNANT: usize = 256;

/// Emplacements statiques possédant les mnémoniques internés une seule fois.
static MNEMONIQUES: [OnceLock<String>; CAPACITE_INTERNANT] =
    [const { OnceLock::new() }; CAPACITE_INTERNANT];

/// Internant borné : texte possédé par un emplacement statique, réutilisé
/// pour toutes les occurrences du même mnémonique. Aucune allocation par
/// occurrence, aucune libération différée, aucune croissance au-delà de la
/// borne ; `None` signale un dépassement de capacité, jamais une fuite.
pub(crate) fn interner_mnemonic(texte: &str) -> Option<&'static str> {
    for emplacement in &MNEMONIQUES {
        if let Some(connu) = emplacement.get() {
            if connu.as_str() == texte {
                return Some(connu.as_str());
            }
        }
    }

    let mut valeur = texte.to_owned();
    for emplacement in &MNEMONIQUES {
        match emplacement.set(valeur) {
            Ok(()) => return emplacement.get().map(String::as_str),
            Err(rendu) => valeur = rendu,
        }
    }
    None
}

/// Charge la trace de référence depuis le chemin fourni par l'environnement.
///
/// Format attendu : une entrée JSON par ligne avec `pc` (décimal ou préfixé
/// `0x`), `mnemonic` (déjà ramené à la base lowercase par le producteur) et
/// `cycles` (coût de l'instruction, jamais un compteur absolu). Aucun fichier
/// du dépôt n'est consulté : la trace est une entrée externe explicite.
pub fn charger_trace_reference() -> Result<Vec<InstructionObservation>, ErreurTrace> {
    let chemin = std::env::var("GBA_SIO_TRACE").map_err(|_| ErreurTrace::TraceAbsente)?;
    let contenu = std::fs::read_to_string(chemin).map_err(ErreurTrace::LectureImpossible)?;
    let mut observations = Vec::new();
    for (index, ligne) in contenu.lines().enumerate() {
        if ligne.trim().is_empty() {
            continue;
        }
        let valeur: serde_json::Value =
            serde_json::from_str(ligne).map_err(|_| ErreurTrace::LigneInvalide(index + 1))?;
        let pc = u32::try_from(lire_entier(&valeur, index + 1, "pc")?)
            .map_err(|_| ErreurTrace::ChampInvalide(index + 1, "pc"))?;
        let cycles = lire_entier(&valeur, index + 1, "cycles")?;
        let mnemonic = lire_mnemonic(&valeur, index + 1)?;
        // Le point d'observation exige un texte statique. L'internant borné
        // possède chaque mnémonique distinct une seule fois et le réutilise :
        // ni fuite sur une grande trace, ni table d'ancres figée, ni score.
        // Un dépassement de capacité est une valeur hors domaine explicite.
        let mnemonic =
            interner_mnemonic(mnemonic).ok_or(ErreurTrace::ChampInvalide(index + 1, "mnemonic"))?;
        observations.push(InstructionObservation {
            pc,
            mnemonic,
            cycles,
        });
    }
    Ok(observations)
}

/// Lit un champ numérique, en décimal ou en hexadécimal préfixé.
fn lire_entier(
    valeur: &serde_json::Value,
    ligne: usize,
    champ: &'static str,
) -> Result<u64, ErreurTrace> {
    let donnee = valeur
        .get(champ)
        .ok_or(ErreurTrace::ChampInvalide(ligne, champ))?;
    if let Some(nombre) = donnee.as_u64() {
        return Ok(nombre);
    }
    let texte = donnee
        .as_str()
        .ok_or(ErreurTrace::ChampInvalide(ligne, champ))?;
    let hexadecimal = texte.starts_with("0x");
    let chiffres = if hexadecimal { &texte[2..] } else { texte };
    let base = if hexadecimal { 16 } else { 10 };
    u64::from_str_radix(chiffres, base).map_err(|_| ErreurTrace::ChampInvalide(ligne, champ))
}

/// Lit le mnémonique de base d'une entrée de trace.
fn lire_mnemonic(valeur: &serde_json::Value, ligne: usize) -> Result<&str, ErreurTrace> {
    valeur
        .get("mnemonic")
        .and_then(serde_json::Value::as_str)
        .ok_or(ErreurTrace::ChampInvalide(ligne, "mnemonic"))
}

/// Comparaison de mnémoniques déjà normalisés par le producteur de la trace.
fn mnemoniques_egaux(observe: &str, reference: &str) -> bool {
    observe.trim().eq_ignore_ascii_case(reference.trim())
}

/// Renvoie la première divergence, en comparant les suites **par index**.
///
/// Ordre de comparaison : PC, puis mnémonique, puis cycles. Aucune recherche
/// de décalage ni distance d'édition : une insertion ou une suppression est
/// une divergence, jamais un paramètre de calage. Si les longueurs diffèrent,
/// la divergence est rendue au premier index commun manquant avec une
/// observation nulle du côté court.
pub fn premiere_divergence(
    observe: &[InstructionObservation],
    reference: &[InstructionObservation],
) -> Option<DivergenceSio> {
    let commun = observe.len().min(reference.len());
    for rang in 0..commun {
        let observe_rang = observe[rang];
        let reference_rang = reference[rang];
        if observe_rang.pc != reference_rang.pc
            || !mnemoniques_egaux(observe_rang.mnemonic, reference_rang.mnemonic)
            || observe_rang.cycles != reference_rang.cycles
        {
            return Some(DivergenceSio {
                rang,
                observe: observe_rang,
                reference: reference_rang,
            });
        }
    }
    if observe.len() != reference.len() {
        let (observe_rang, reference_rang) = if observe.len() > reference.len() {
            (observe[commun], InstructionObservation::default())
        } else {
            (InstructionObservation::default(), reference[commun])
        };
        return Some(DivergenceSio {
            rang: commun,
            observe: observe_rang,
            reference: reference_rang,
        });
    }
    None
}
