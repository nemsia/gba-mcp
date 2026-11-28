//! Contrat de sérialisation appliqué à toute structure d'état matériel.

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Tout état matériel **doit** être sérialisable/désérialisable.
///
/// Le mode *Time-Travel* repose sur la capture complète de l'état de la
/// console dans un tampon circulaire toutes les *N* frames : toute structure
/// représentant un état matériel doit donc dériver [`Serialize`] et
/// [`Deserialize`] dès sa création, sans pointeur brut ni closure.
///
/// L'implémentation est automatique (`blanket`) : il suffit de dériver les deux
/// traits pour obtenir le contrat.
pub trait Savestate: Serialize + DeserializeOwned {}

impl<T> Savestate for T where T: Serialize + DeserializeOwned {}
