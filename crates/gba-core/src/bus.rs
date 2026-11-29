//! Contrat de bus mémoire ([`Bus`]).
//!
//! Toutes les accès mémoire du CPU, du PPU et du DMA transitent par ce trait.
//! L'implémentation de référence est portée par `gba-mem` (carte mémoire
//! complète, waitstates, DMA et Timers).
//!
//! Les adresses sont des adresses **bus** 32 bits (déjà masquées par le
//! décodeur d'accès) : voir GBATEK « Internal Memory Map ».

/// Bus mémoire de la console.
///
/// Décrit le minimum vital de lecture/écriture sur le bus. Les implémentations
/// doivent être déterministes : la même séquence d'accès sur le même état
/// produit toujours les mêmes valeurs et les mêmes effets de bord.
///
/// La généricité statique `<B: Bus>` est privilégiée sur `dyn Bus` dans les
/// boucles critiques (CPU/PPU) afin d'éviter tout dispatch dynamique.
pub trait Bus {
    /// Lit un octet à `addr`.
    fn read8(&mut self, addr: u32) -> u8;

    /// Lit un demi-mot (16 bits) à `addr` — accès aligné sur 2 octets.
    fn read16(&mut self, addr: u32) -> u16;

    /// Lit un mot (32 bits) à `addr` — accès aligné sur 4 octets.
    fn read32(&mut self, addr: u32) -> u32;

    /// Écrit un octet à `addr`.
    fn write8(&mut self, addr: u32, value: u8);

    /// Écrit un demi-mot (16 bits) à `addr`.
    fn write16(&mut self, addr: u32, value: u16);

    /// Écrit un mot (32 bits) à `addr`.
    fn write32(&mut self, addr: u32, value: u32);

    /// Fait avancer le **temps matériel** lié à ces accès : le bus propriétaire
    /// fait avancer son `Scheduler` et émet HBlank/VBlank/Timers/DMA (ADR-004 §1).
    ///
    /// Implémentation par défaut : no-op — les bus sans timing (`FlatBus`,
    /// bus de test) ne font rien et les suites restent identiques.
    fn tick(&mut self, cycles: u64) {
        let _ = cycles;
    }

    /// Consomme et retourne les cycles d'accès mémorisés pour l'instruction
    /// en cours (waitstates — ADR-004 §3). Défaut : 0.
    fn take_access_cycles(&mut self) -> u64 {
        0
    }

    /// Remet à zéro le compteur d'accès de l'instruction en cours (ADR-004 §3).
    fn reset_access_cycles(&mut self) {}

    /// **Open bus** I/O (ADR-004 §2, révisé sur preuve — suite
    /// `mgba-emu/suite`, tests *I/O read*) : valeur en cours sur le bus de
    /// données, c'est-à-dire la **dernière instruction pré-fetchée**. Le bus
    /// la restitue lors des lectures des registres I/O *write-only* ou non
    /// mappés (zone `04000400h-0FFFFFFFh`), conformément à GBATEK.
    ///
    /// Appelée par le CPU avant chaque instruction exécutée (pipeline à deux
    /// profondeurs : Thumb = demi-mot à `fetch + 4`, ARM = mot à `fetch + 8`).
    ///
    /// Implémentation par défaut : `0` — les bus sans notion de pipeline
    /// (`FlatBus`, bus de test) conservent le comportement historique.
    fn set_open_bus(&mut self, value: u16) {
        let _ = value;
    }

    /// Remplit le bus avec une **image ROM** (chargement d'image).
    ///
    /// Les écritures *applicatives* vers la région GamePak sont ignorées
    /// (GBATEK « Bus-Width » : ROM = Write `-` ; les cartouches Flash
    /// réintroduiront leur protocole d'écriture dans un ticket save dédié) :
    /// le contrat fournit donc un chemin de chargement **dédié**, distinct
    /// des écritures mémoire.
    ///
    /// Implémentation par défaut : remplissage octet par octet via `write8`
    /// à `0x0800_0000` — le comportement historique, valide pour les bus de
    /// test qui acceptent encore les écritures ROM. `gba-mem` le surcharge
    /// par un remplissage direct de sa fenêtre ROM.
    fn load_rom(&mut self, image: &[u8]) {
        for (index, byte) in image.iter().enumerate() {
            let offset = u32::try_from(index).unwrap_or(u32::MAX);
            self.write8(0x0800_0000u32.wrapping_add(offset), *byte);
        }
    }

    /// Ligne d'interruption matérielle (`IME && (IE & IF)`, ticket S2-04).
    ///
    /// Implémentation par défaut : `false` — les bus sans contrôleur
    /// d'interruptions (`FlatBus`, bus de test) ne déclenchent jamais d'IRQ.
    /// Le masque `CPSR.I` reste du ressort du CPU (gba-cpu).
    fn irq_pending(&self) -> bool {
        false
    }
}
