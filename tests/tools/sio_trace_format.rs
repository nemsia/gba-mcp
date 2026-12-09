//! Validateur du format de la trace SIO externe (W17-03).
//!
//! Outil de test, inclus en lecture seule par un pilote au moyen de
//! `#[path = "tools/sio_trace_format.rs"] mod sio_trace_format;`. Aucune
//! logique d'émulation n'est ajoutée ici : ce module vérifie uniquement la
//! forme d'une ligne de trace fournie **depuis l'extérieur du dépôt**.
//!
//! GBATEK reste la source de vérité matérielle. Les trois champs matériels
//! sont ceux du point d'observation `gba_cpu::InstructionObservation` :
//! adresse de fetch (`pc`), mnémonique de base (`mnemonic`) et coût de
//! l'instruction (`cycles`). La provenance est toujours externe : elle porte
//! le chemin déclaré par `GBA_SIO_TRACE`, jamais un fichier du dépôt.
//!
//! Aucune ROM ni aucun BIOS n'est ouvert (ADR-003) : la trace est une entrée
//! explicite, transmise par chemin, jamais encastrée à la compilation. Aucune
//! valeur d'oracle, aucune colonne de comparaison, aucun offset, aucune ancre
//! de score et aucun ajustement ne sont codés ici. Une entrée incomplète ou
//! invalide est refusée par une erreur explicite qui nomme le champ, sans
//! paniquer.
//!
//! Le mnémonique est un texte **possédé** (`String`) : chaque ligne validée
//! produit une copie minuscule libérée avec son entrée. `valider_trace` peut
//! donc itérer une grande trace sans fuite, même si elle est appelée en boucle.
//! Cet outil n'intervient ni dans la PPU ni dans l'APU.

#![allow(dead_code)]
#![allow(unreachable_pub)]

use serde_json::Value;

/// Refus explicite d'une entrée de trace, avec numéro de ligne un-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErreurFormatTrace {
    /// Aucun chemin de trace n'a été déclaré dans l'environnement.
    TraceAbsente,
    /// La ligne n'est pas un objet JSON valide.
    LigneInvalide(usize),
    /// Champ obligatoire absent (numéro de ligne, nom du champ).
    ChampManquant(usize, &'static str),
    /// Champ présent mais hors domaine (numéro de ligne, nom du champ).
    ValeurInvalide(usize, &'static str),
}

/// Origine déclarée de la trace : toujours externe au dépôt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProvenanceTrace {
    /// Chemin fourni par l'environnement, jamais un fichier versionné.
    Externe { chemin: String },
}

impl ProvenanceTrace {
    /// Lit le chemin déclaré par `GBA_SIO_TRACE`.
    ///
    /// Une variable absente est une erreur de format explicite, pas une
    /// panique et pas un repli silencieux vers un fichier local.
    pub fn depuis_environnement() -> Result<Self, ErreurFormatTrace> {
        Self::depuis_valeur(std::env::var("GBA_SIO_TRACE"))
    }

    /// Mappe le résultat brut de la lecture de `GBA_SIO_TRACE` sans toucher à
    /// l'environnement : le chemin absent reste testable de façon déterministe,
    /// même lorsque la variable est fournie par la plateforme d'intégration.
    pub fn depuis_valeur(
        chemin: Result<String, std::env::VarError>,
    ) -> Result<Self, ErreurFormatTrace> {
        let chemin = chemin.map_err(|_| ErreurFormatTrace::TraceAbsente)?;
        Ok(Self::Externe { chemin })
    }
}

/// Une entrée validée de la trace externe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntreeTrace {
    pub pc: u32,
    /// Mnémonique de base en minuscules, possédé par l'entrée (aucune fuite).
    pub mnemonic: String,
    pub cycles: u64,
    pub provenance: ProvenanceTrace,
}

/// Valide une ligne de trace et renvoie son entrée matérielle.
///
/// Format accepté : un objet JSON par ligne avec `pc`, `mnemonic` et
/// `cycles`. Les nombres sont décimaux ou hexadécimaux préfixés ; le
/// mnémonique est ramené en minuscules avant stockage. La provenance est
/// fournie par l'appelant : aucune ligne n'est acceptée sans elle.
pub fn valider_ligne(
    ligne: &str,
    numero_ligne: usize,
    provenance: &ProvenanceTrace,
) -> Result<EntreeTrace, ErreurFormatTrace> {
    if ligne.trim().is_empty() {
        return Err(ErreurFormatTrace::LigneInvalide(numero_ligne));
    }
    let valeur: Value =
        serde_json::from_str(ligne).map_err(|_| ErreurFormatTrace::LigneInvalide(numero_ligne))?;

    let pc_brut = lire_entier(&valeur, numero_ligne, "pc")?;
    let pc = u32::try_from(pc_brut)
        .map_err(|_| ErreurFormatTrace::ValeurInvalide(numero_ligne, "pc"))?;
    let cycles = lire_entier(&valeur, numero_ligne, "cycles")?;
    let mnemonic = lire_mnemonic(&valeur, numero_ligne)?;

    Ok(EntreeTrace {
        pc,
        mnemonic,
        cycles,
        provenance: provenance.clone(),
    })
}

/// Valide une trace complète, ligne par ligne, sans comparer ni scorer.
///
/// Les lignes vides sont ignorées ; la numérotation reste celle du fichier
/// externe (première ligne = 1) afin que le diagnostic pointe la bonne ligne.
pub fn valider_trace(
    contenu: &str,
    provenance: &ProvenanceTrace,
) -> Result<Vec<EntreeTrace>, ErreurFormatTrace> {
    let mut entrees = Vec::new();
    for (index, ligne) in contenu.lines().enumerate() {
        if ligne.trim().is_empty() {
            continue;
        }
        entrees.push(valider_ligne(ligne, index.saturating_add(1), provenance)?);
    }
    Ok(entrees)
}

/// Lit un champ numérique décimal ou hexadécimal préfixé.
fn lire_entier(
    valeur: &Value,
    numero_ligne: usize,
    champ: &'static str,
) -> Result<u64, ErreurFormatTrace> {
    let donnee = valeur
        .get(champ)
        .ok_or(ErreurFormatTrace::ChampManquant(numero_ligne, champ))?;
    if let Some(nombre) = donnee.as_u64() {
        return Ok(nombre);
    }
    let texte = donnee
        .as_str()
        .ok_or(ErreurFormatTrace::ValeurInvalide(numero_ligne, champ))?;
    let (base, chiffres) = if let Some(reste) = texte.strip_prefix("0x") {
        (16_u32, reste)
    } else if let Some(reste) = texte.strip_prefix("0X") {
        (16_u32, reste)
    } else {
        (10_u32, texte)
    };
    u64::from_str_radix(chiffres, base)
        .map_err(|_| ErreurFormatTrace::ValeurInvalide(numero_ligne, champ))
}

/// Lit le mnémonique de base et le ramène à la casse matérielle basse.
fn lire_mnemonic(valeur: &Value, numero_ligne: usize) -> Result<String, ErreurFormatTrace> {
    let brut = valeur
        .get("mnemonic")
        .ok_or(ErreurFormatTrace::ChampManquant(numero_ligne, "mnemonic"))?
        .as_str()
        .ok_or(ErreurFormatTrace::ValeurInvalide(numero_ligne, "mnemonic"))?;
    let texte = brut.trim();
    if texte.is_empty()
        || !texte.chars().all(|caractere| {
            caractere.is_ascii_alphanumeric() || caractere == '_' || caractere == '.'
        })
    {
        return Err(ErreurFormatTrace::ValeurInvalide(numero_ligne, "mnemonic"));
    }
    // Copie possédée et bornée : une entrée = un `String`, libéré avec elle.
    // `valider_trace` peut donc parcourir une grande trace sans accumuler de
    // mnémoniques fuités.
    Ok(texte.to_ascii_lowercase())
}
