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

    /// Avance le temps de `cycles` cycles **au milieu d'une instruction**
    /// (S2-07 : boucle d'attente `Halt` / `IntrWait` / `VBlankIntrWait` en
    /// fast-forward — jusqu'à ~280 896 cycles en une seule instruction)
    /// **sans clore la fenêtre d'exécution** ouverte par
    /// [`Bus::set_exec_context`] (granularité intra-instruction S2-16,
    /// ADR-004 §3).
    ///
    /// # Comptabilité des cycles
    ///
    /// Les cycles passés ici appartiennent au **total de l'instruction** :
    /// `Cpu::step_instruction` doit les inclure dans le total transmis au
    /// [`Bus::tick`] de fin d'instruction, qui **ne doit pas** les
    /// recompter — les bus à fenêtre S2-16 les accumulent (avec ceux des
    /// lectures de compteur `TMxCNT_L`) et le tick de fin décompte
    /// `total − cumul`. La frontière `départ + total` reste donc exacte et
    /// `run_frame` (ainsi que `gba-cli` / `gba-app`) ne comptabilise
    /// l'attente qu'une seule fois.
    ///
    /// # Invariant d'appel
    ///
    /// Appelable **uniquement** entre l'ouverture de la fenêtre
    /// ([`Bus::set_exec_context`]) et le [`Bus::tick`] de fin
    /// d'instruction. Invariant **documenté, non vérifié** : ni `unsafe`, ni
    /// panic (règle zéro panique) — hors de la fenêtre, le bus avance
    /// quand même le temps, mais la garantie de non-double-comptage S2-16
    /// n'est plus donnée.
    ///
    /// # Réveil associé
    ///
    /// La boucle d'attente couple cet appel avec [`Bus::wake_pending`]
    /// (GBATEK : « IE AND IF ≠ 0, IME don't care »).
    ///
    /// Implémentation par défaut : [`Bus::tick`] — comportement exact pour
    /// les bus **sans fenêtre** d'exécution (bus de test : `tick` y est un
    /// no-op, le résultat est identique). Les bus à granularité
    /// intra-instruction (`MemoryMap`, surcharge livrée avec
    /// l'implémentation S2-07 en `feat/*`) **doivent** surcharger : l'appel
    /// par défaut cloîtrait la fenêtre (`in_instruction` faux,
    /// `pre_ticked` à zéro) et le tick de fin recompterait l'attente.
    fn tick_during_instruction(&mut self, cycles: u64) {
        self.tick(cycles);
    }

    /// Consomme et retourne les cycles d'accès mémorisés pour l'instruction
    /// en cours (waitstates — ADR-004 §3). Défaut : 0.
    fn take_access_cycles(&mut self) -> u64 {
        0
    }

    /// Remet à zéro le compteur d'accès de l'instruction en cours (ADR-004 §3).
    fn reset_access_cycles(&mut self) {}

    /// **Waitstates du pré-fetch** à `addr` (ADR-004 §3) : coût « S » de la
    /// région pour le mode `thumb` (S16) ou ARM (S32) — la formule
    /// `1 + S` (mGBA `ARM/THUMB_PREFETCH_CYCLES`) est appliquée par le CPU
    /// (le `1` = cycle interne de base).
    ///
    /// Implémentation par défaut : `0` — les bus sans timing (`FlatBus`,
    /// bus de test) conservent 1 cycle par instruction.
    fn fetch_cycles(&mut self, addr: u32, thumb: bool) -> u64 {
        let _ = (addr, thumb);
        0
    }

    /// **Rechargement de pipeline après branchement** à `addr` (mGBA
    /// `ARMWritePC`/`ThumbWritePC`) : `2 + N + S` de la région cible
    /// (les deux mots/demi-mots rechargés, premier en accès non
    /// séquentiel). Le CPU l'ajoute quand une instruction écrit le PC.
    ///
    /// Implémentation par défaut : `0`.
    fn branch_refill_cycles(&mut self, addr: u32, thumb: bool) -> u64 {
        let _ = (addr, thumb);
        0
    }

    /// **Surcoût `N − S`** de la région d'exécution pour une instruction
    /// de lecture/écriture (mGBA `ARM/THUMB_LOAD/STORE_POST_BODY`) — le
    /// fetch est séquentiel, l'accès de données force un cycle `N`.
    ///
    /// Implémentation par défaut : `0`.
    fn access_penalty_cycles(&mut self, addr: u32, thumb: bool) -> u64 {
        let _ = (addr, thumb);
        0
    }

    /// **Contexte d'exécution** courant (S2-15, buffer de prefetch Game
    /// Pak) : appelé par le CPU au début de chaque instruction avec
    /// l'adresse du fetch et le mode.
    ///
    /// Le bus en déduit deux informations nécessaires à la règle mGBA
    /// `GBAMemoryStall` :
    /// - la **région d'exécution** — GBATEK : « The prefetch feature works
    ///   only with opcodes fetched from Game Pak ROM » (le réglage ne
    ///   s'applique donc que si le CPU exécute en ROM) ;
    /// - le PC du fil d'eau `lastPrefetchedPc`, réinitialisé à toute
    ///   discontinuité du PC (mGBA `GBASetActiveRegion`, appelé par
    ///   `ARMWritePC`/`ThumbWritePC`).
    ///
    /// Implémentation par défaut : no-op (les bus sans timing ignorent le
    /// contexte).
    fn set_exec_context(&mut self, pc: u32, thumb: bool) {
        let _ = (pc, thumb);
    }

    /// **Buffer de prefetch Game Pak** — mGBA `GBAMemoryStall` (S2-15) :
    /// ajuste une attente `wait` lorsque le CPU exécute en ROM avec le
    /// bit 14 de WAITCNT posé, en tenant compte des demis-mots déjà
    /// remplis dans le buffer (8 × 16 bits, GBATEK « Game Pak Prefetch
    /// Buffer »).
    ///
    /// Le résultat peut être **inférieur à `wait`, y compris négatif** :
    /// le buffer est rempli pendant les temps morts, ce qui compense
    /// l'accès courant. Retourne `wait` inchangé hors de ce cas (prefetch
    /// désactivé, ou exécution hors ROM).
    ///
    /// Appelé par le bus pour les accès de données et par le CPU pour les
    /// attentes internes (multiplications — mGBA `ARM_WAIT_*MUL`).
    ///
    /// Implémentation par défaut : identité (bus sans timing).
    fn prefetch_stall(&mut self, wait: i64) -> i64 {
        wait
    }

    /// Exclut les accès suivants du compteur d'accès : le CPU l'entoure
    /// autour des lectures du **pré-fetch spéculatif** (open bus, ADR-004
    /// §2) et du fetch réel — leur coût est porté par [`Bus::fetch_cycles`],
    /// pas par l'accès de données.
    ///
    /// Implémentation par défaut : no-op.
    fn set_speculative(&mut self, speculative: bool) {
        let _ = speculative;
    }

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

    /// Remplit la région **BIOS** (16 Ko) avec une image système.
    ///
    /// Protection BIOS (GBATEK « BIOS Readonly Memory ») : sans image, la
    /// région `bios` de `gba-mem` contient uniquement le stub de dispatch
    /// IRQ documenté ; avec image, les lectures de **données** restituent
    /// le *dernier opcode fetché* ([`Bus::note_swi`],
    /// [`Bus::set_bios_exec`]) pendant que l'exécution lit l'image brute.
    ///
    /// Implémentation par défaut : no-op — les bus sans région BIOS
    /// (`FlatBus`, bus de test) sont inchangés.
    fn load_bios(&mut self, image: &[u8]) {
        let _ = image;
    }

    /// Région d'exécution du CPU (GBATEK « BIOS Readonly Memory », mGBA
    /// `GBASetActiveRegion`) : `in_bios` vrai tant que le PC exécute dans
    /// `00000000h-00003FFFh`, `prefetch` = mot pré-fetché à `PC+8` de
    /// l'instruction précédente.
    ///
    /// À la **sortie** de la région BIOS, `prefetch` devient le *dernier
    /// opcode fetché* : c'est lui que les lectures de données vers le BIOS
    /// restituent ensuite (protection BIOS). Pendant l'exécution, le bus
    /// sert l'image brute (fetch et accès relatifs du dispatch IRQ).
    ///
    /// Implémentation par défaut : no-op — les bus sans notion de région
    /// d'exécution sont inchangés.
    fn set_bios_exec(&mut self, in_bios: bool, prefetch: u32) {
        let _ = (in_bios, prefetch);
    }

    /// Fin d'un `SWI` pris en charge en HLE (GBATEK « BIOS Interrupt
    /// Functions ») : le BIOS matériel serait entré par le vecteur `08h`,
    /// exécuté le handler puis serait revenu par `movs pc, lr` (`188h`) —
    /// le pipeline pré-fetche alors `[18Ch, 190h]`, si bien que le *dernier
    /// opcode fetché* devient le mot à `190h` (`mov r2, #4` = `E3A02004`) —
    /// valeur identique sur l'image officielle et sur le HLE-BIOS de mGBA,
    /// tous deux identiques à cet endroit — suite `mgba-emu/suite`, section
    /// « BIOS load »).
    ///
    /// Implémentation par défaut : no-op — les bus sans région BIOS sont
    /// inchangés.
    fn note_swi(&mut self) {}

    /// Ligne d'interruption matérielle (`IME && (IE & IF)`, ticket S2-04).
    ///
    /// Implémentation par défaut : `false` — les bus sans contrôleur
    /// d'interruptions (`FlatBus`, bus de test) ne déclenchent jamais d'IRQ.
    /// Le masque `CPSR.I` reste du ressort du CPU (gba-cpu).
    fn irq_pending(&self) -> bool {
        false
    }

    /// Condition de réveil des attentes **Halt / IntrWait / VBlankIntrWait**
    /// (S2-07) : GBATEK (HALTCNT) — le CPU reste suspendu « until IE AND IF
    /// becomes nonzero (**IME don't care**) ». Contrairement à
    /// [`Bus::irq_pending`] (`IME && (IE & IF)`), l'état de `IME` est donc
    /// **indifférent** au réveil.
    ///
    /// Retourne `true` quand l'attente doit prendre fin, c.-à-d. dès que
    /// `IE & IF ≠ 0`. La boucle d'attente (`Cpu::exec_swi`) fait alors
    /// avancer le temps par [`Bus::tick_during_instruction`] **sans
    /// exécuter d'instruction** (fast-forward).
    ///
    /// Implémentation par défaut : `true` — un bus sans contrôleur
    /// d'interruptions (bus de test) n'a aucune attente possible : le
    /// réveil est satisfait d'emblée et `step_instruction` ne se suspend
    /// pas indéfiniment (un défaut `false` y formerait une boucle
    /// interminable). Les bus dotés d'un contrôleur (`MemoryMap`, surcharge
    /// livrée avec l'implémentation S2-07 en `feat/*`) retournent le
    /// `IE & IF ≠ 0` réel.
    ///
    /// Côté matériel réel, une attente dont `IE & IF` ne devient jamais non
    /// nul ne se termine pas (comportement fidèle) : la borne éventuelle
    /// d'attente est du ressort de l'appelant.
    fn wake_pending(&self) -> bool {
        true
    }
}
