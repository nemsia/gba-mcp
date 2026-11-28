//! `gba-cli` — exécution **headless** de la console (ADR-002).
//!
//! Périmètre exclusif de `@dev-core`. Ce binaire orchestre uniquement : il
//! parse les arguments, construit la machine via le trait `gba_core::Machine`,
//! exécute et rapporte le résultat à CI. **Aucune logique d'émulation** ne vit
//! ici, aucune dépendance d'interface graphique ou audio.
//!
//! # Usage (ticket S1-08)
//!
//! ```text
//! gba-cli --rom <fichier.gba> [--frames <n>] [--trace]
//! ```
//!
//! - `--rom` : image à charger (header validé par `Machine::load_rom`) ;
//! - `--frames` : nombre de trames à exécuter (défaut : 1) ;
//! - `--trace` : journalisation des instructions exécutées.
//!
//! Code de retour `0` en cas de succès, non nul sinon (contrat CI).
//!
//! # État d'avancement
//!
//! Squelette initial : le parsing des arguments et le pilotage d'une
//! implémentation de `gba_core::Machine` arrivent avec le ticket S1-08, dès que
//! `gba_cpu::Cpu<B: Bus>` (ticket S1-02) sait s'instancier.

fn main() {
    println!("gba-cli {}", env!("CARGO_PKG_VERSION"));
    println!("Usage : gba-cli --rom <fichier.gba> [--frames <n>] [--trace]");
}
