//! Description matérielle de la **fenêtre d'IRQ** exécutée par le CPU (ADR-009).
//!
//! Le trait [`Bus`](crate::Bus) porte déjà la *portée* d'une fenêtre
//! d'exécution imbriquée ([`Bus::enter_nested_execution`](crate::Bus::enter_nested_execution)
//! / [`Bus::exit_nested_execution`](crate::Bus::exit_nested_execution)), mais
//! pas les **points de passage matériels** que le CPU doit suivre quand il
//! exécute réellement une interruption. Ce module fournit ces points sous la
//! forme d'une valeur sérialisable, sans table de cycles et sans logique
//! d'exécution : le décompte instruction par instruction reste la propriété
//! des contrats de test (`@qa-reviewer`), l'exécution celle de `gba-cpu`
//! (`@dev-core`).
//!
//! # Sémantique GBATEK (source de vérité)
//!
//! À la levée d'une interruption, le CPU entre par le vecteur BIOS `00000018h`.
//! Le stub BIOS (`hle-bios.s::irqBase` de mGBA, identique au stub documenté
//! par GBATEK) empile `r0-r3`, `r12` et `lr` sur la pile IRQ, charge
//! l'adresse du handler utilisateur depuis `03007FFCh`, lui rend la main,
//! puis restaure les six registres et revient par `subs pc, lr, #4`.
//! Le dispatcher libgba (`InterruptDispatcher.s::IntrMain`) est, lui, du code
//! applicatif : il complète le miroir `03007FF8h` (*Interrupt Check Flag*,
//! nécessaire à `IntrWait`) et acquitte `IF` avant d'appeler le handler
//! enregistré. Ses propres sauvegardes internes ne font pas partie du contrat
//! matériel ci-dessous — elles sont exécutées comme des instructions ordinaires
//! de la fenêtre.
//!
//! Aucune durée n'est codée ici : ni coût d'entrée, ni coût de stub, ni
//! latence de dispatch. Ces valeurs sont dérivées par les tests depuis les
//! sources versionnées, jamais lues depuis ce type.

use serde::{Deserialize, Serialize};

/// Adresse du vecteur d'entrée IRQ du BIOS (GBATEK, `00000018h`).
pub const IRQ_VECTOR_ADDR: u32 = 0x0000_0018;

/// Adresse du pointeur du handler utilisateur (GBATEK, `03007FFCh`).
///
/// Le stub BIOS lit cette adresse pour charger le PC du dispatcher
/// (`ldr pc, [r0, #-4]` dans `hle-bios.s::irqBase`).
pub const IRQ_HANDLER_POINTER_ADDR: u32 = 0x0300_7FFC;

/// Adresse du miroir de l'*Interrupt Check Flag* du BIOS
/// (GBATEK, `03007FF8h`, miroir `03FFFFF8h`).
///
/// `IntrMain` y dépose `IE & IF` ; c'est ce front que `IntrWait` re-consulte.
pub const IRQ_FLAG_ADDR: u32 = 0x0300_7FF8;

/// Registre du jeu sauvegardé et restauré par le stub BIOS à l'entrée IRQ.
///
/// Les variantes correspondent exactement aux registres de
/// `stmfd sp!, {r0-r3, r12, lr}` / `ldmfd sp!, {r0-r3, r12, lr}` du stub
/// GBATEK et de `hle-bios.s::irqBase`. Le `lr` sauvegardé est le `lr_irq` qui
/// sert au retour `subs pc, lr, #4` ; il n'est pas confondu avec le `lr` du
/// dispatcher applicatif.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IrqRegister {
    /// Registre `r0`.
    R0,
    /// Registre `r1`.
    R1,
    /// Registre `r2`.
    R2,
    /// Registre `r3`.
    R3,
    /// Registre `r12`.
    R12,
    /// Registre de lien du mode IRQ (`r14`).
    Lr,
}

/// Description matérielle d'une fenêtre d'IRQ exécutable par le CPU.
///
/// Cette valeur est un **contrat de passage**, pas un état d'exécution : elle
/// n'a ni compteur de cycles, ni pile, ni pointeur de fonction. Elle dérive
/// `Serialize`/`Deserialize` comme toute donnée matérielle du projet
/// (ADR-001), ce qui permet de la transporter dans un savestate ou une trace
/// sans `dyn` ni allocation imposée.
///
/// Le CPU lit [`Self::vector`] pour charger le PC à l'entrée,
/// [`Self::handler_pointer`] pour atteindre le dispatcher utilisateur et
/// [`Self::flag`] pour le miroir consulté par `IntrWait` ;
/// [`Self::saved_registers`] énumère les registres que le stub doit
/// préserver. Le jeu par défaut est celui du matériel GBA décrit par GBATEK.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrqWindow {
    /// Adresse du vecteur BIOS d'entrée (`00000018h` sur GBA).
    pub vector: u32,
    /// Adresse du pointeur du handler utilisateur (`03007FFCh` sur GBA).
    pub handler_pointer: u32,
    /// Adresse du miroir de l'*Interrupt Check Flag* (`03007FF8h` sur GBA).
    pub flag: u32,
    /// Registres sauvegardés puis restaurés par le stub BIOS, dans l'ordre
    /// de la pile (`r0`, `r1`, `r2`, `r3`, `r12`, `lr`).
    pub saved_registers: [IrqRegister; 6],
}

impl IrqWindow {
    /// Description du matériel GBA (GBATEK), valeur retournée par défaut par
    /// [`Bus::irq_window`](crate::Bus::irq_window).
    pub const GBATEK: Self = Self {
        vector: IRQ_VECTOR_ADDR,
        handler_pointer: IRQ_HANDLER_POINTER_ADDR,
        flag: IRQ_FLAG_ADDR,
        saved_registers: [
            IrqRegister::R0,
            IrqRegister::R1,
            IrqRegister::R2,
            IrqRegister::R3,
            IrqRegister::R12,
            IrqRegister::Lr,
        ],
    };

    /// Construit une description explicitement paramétrée.
    ///
    /// Aucune validation n'est effectuée ici : un bus qui charge une image
    /// BIOS modifiée peut déclarer ses propres points de passage, et le CPU
    /// reste libre de les utiliser tels quels (zéro panique, aucun `Result`
    /// imposé par le contrat).
    pub const fn new(
        vector: u32,
        handler_pointer: u32,
        flag: u32,
        saved_registers: [IrqRegister; 6],
    ) -> Self {
        Self {
            vector,
            handler_pointer,
            flag,
            saved_registers,
        }
    }

    /// Vrai si `reg` fait partie des registres préservés par le stub.
    pub fn preserves(&self, reg: IrqRegister) -> bool {
        self.saved_registers.contains(&reg)
    }
}

impl Default for IrqWindow {
    fn default() -> Self {
        Self::GBATEK
    }
}
