//! Contrat de bus mémoire ([`Bus`]).
//!
//! Toutes les accès mémoire du CPU, du PPU et du DMA transitent par ce trait.
//! L'implémentation de référence est portée par `gba-mem` (carte mémoire
//! complète, waitstates, DMA et Timers).
//!
//! Les adresses sont des adresses **bus** 32 bits (déjà masquées par le
//! décodeur d'accès) : voir GBATEK « Internal Memory Map ».
//!
//! Le trait porte aussi le pont d'écritures audio ([`crate::audio`], ADR-007) :
//! [`Bus::note_audio_write`] émet un miroir d'écriture I/O et
//! [`Bus::drain_audio_writes`] le transmet à un consommateur sans que le bus
//! connaisse l'APU.

use crate::audio::{AudioRegisterWrite, AudioWriteSink};
use crate::irq::IrqWindow;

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

    /// **Lecture pure d'observation** d'un demi-mot à l'adresse bus `addr`
    /// (ADR-011) : valeur actuellement détenue par la mémoire ou le registre
    /// partagé, telle qu'un périphérique (PPU, APU) peut la consulter sans
    /// être le propriétaire du bus.
    ///
    /// Cette méthode est le pendant **immuable** de [`Bus::read16`] (`&mut
    /// self`, waitstates, effets de bord I/O) : elle n'avance pas le
    /// [`crate::Scheduler`], ne facture ni ne consomme de cycles d'accès, ne
    /// lève ni n'acquitte d'IRQ, ne déclenche pas de DMA, ne modifie ni
    /// l'open bus ni le prefetch et ne touche à aucun compteur de timer.
    /// Ce n'est **pas** un accès CPU : fetch, exécution et DMA continuent
    /// d'emprunter [`Bus::read16`] / [`Bus::write16`] (ADR-004).
    ///
    /// GBATEK « Internal Memory Map » : il n'existe qu'une RAM de palette
    /// (`05000000h-050003FFh`), qu'une VRAM (`06000000h-06017FFFh`, 96 Ko
    /// utiles dans une fenêtre de 128 Ko) et qu'une OAM
    /// (`07000000h-070003FFh`) ; le CPU y écrit par `strh`/`str`, le PPU doit
    /// y lire les mêmes données au moment de composer une scanline. Ces
    /// régions étant des bus 16 bits (GBATEK « Bus-Width »), l'observation
    /// canonique est un demi-mot aligné sur 2 — y compris pour les registres
    /// I/O tels que `DISPCNT` (`04000000h`). Les lectures I/O à effet de bord
    /// (acquittement, open bus) restent l'apanage de [`Bus::read16`].
    ///
    /// Le consommateur reçoit `&B` avec `B: Bus` (dispatch statique) : ni
    /// `dyn`, ni `Arc<Mutex<...>>`, aucune allocation, aucune file et aucun
    /// pointeur stocké dans `gba-core`. La valeur retournée dérive uniquement
    /// de l'état sérialisable du bus (ADR-001, *Time-Travel*) : deux appels
    /// sur un état identique donnent le même résultat.
    ///
    /// Implémentation par défaut : `0` — les bus sans régions partagées
    /// (`FlatBus`, bus de test) conservent strictement leur comportement et
    /// aucun appelant existant ne change. La surcharge de `gba-mem` est
    /// livrée (ticket W13-08) par une lecture directe de ses régions, sans
    /// passer par [`Bus::read16`], [`Bus::tick`] ni le `Scheduler`.
    fn raw_read16(&self, addr: u32) -> u16 {
        let _ = addr;
        0
    }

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
    /// La boucle d'attente couple cet appel avec [`Bus::wake_dispatchable`]
    /// (S2-18 lot A : échéance de dispatch due ; sans échéance, délègue à
    /// [`Bus::wake_pending`] — GBATEK : « IE AND IF ≠ 0, IME don't care »).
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

    /// **Échantillonnage d'un compteur `TMxCNT_L` au point de lecture**
    /// (W11 / S5-04, ADR-010) : cycles déjà écoulés dans l'instruction
    /// courante **au moment où le registre est lu** (`0x0400_0100 + 4n`,
    /// GBATEK « Timers »).
    ///
    /// Ces cycles sont **distincts** des waitstates de l'accès I/O : `1N + 1I`
    /// est facturé **une seule fois** par [`Bus::take_access_cycles`], qui
    /// consomme le compteur d'accès. La valeur retournée ici ne doit **ni**
    /// inclure ces `1N + 1I`, **ni** être versée dans le compteur d'accès :
    /// le temps de l'accès n'avance qu'une fois, à la frontière de fin
    /// d'accès (mGBA `io.c` L776-L788 : `GBAIORead` puis
    /// `GBATimerUpdateRegister(gba, n, 2, …)`).
    ///
    /// Cette méthode est **pure** : `&self`, aucun appel au `Scheduler`, aucun
    /// `advance_time`, aucune mutation de l'état matériel (registre, drapeau,
    /// file ou compteur d'accès). Un appel ne prélève pas non plus les cycles
    /// via [`Bus::take_access_cycles`] : c'est une lecture, pas une
    /// facturation — aucun second `advance_time` n'est autorisé.
    ///
    /// Implémentation par défaut : `0` — les bus sans compteurs de timers
    /// (`FlatBus`, `TraceBus`, bus de test) gardent leur comportement et
    /// aucun appelant existant ne change. La surcharge de `gba-mem` est
    /// livrée (ticket S2-27 ; le contrat initial relevait de S5-04).
    fn timer_read_elapsed_cycles(&self, addr: u32) -> u64 {
        let _ = addr;
        0
    }

    /// Ouvre une **fenêtre d'exécution imbriquée** (ticket *fenêtre
    /// imbriquée*, ADR-004 §3) : sauvegarde l'état de la fenêtre d'exécution
    /// courante, puis remet la fenêtre de travail dans l'état d'une
    /// instruction fraîche, pour que l'appelant exécute une **boucle
    /// d'instructions imbriquée** (entrée IRQ + stub BIOS + handler
    /// utilisateur) **au sein** d'un SWI `Halt`/`IntrWait` sans détruire la
    /// comptabilité de l'instruction externe. Restauration par la paire
    /// [`Bus::exit_nested_execution`] — **toujours par paires** : invariant
    /// d'appel documenté, non vérifié (même philosophie que
    /// [`Bus::tick_during_instruction`] : ni `unsafe`, ni panique).
    ///
    /// # État sauvegardé (bus à fenêtre)
    ///
    /// - **fenêtre S2-16** : `in_instruction` et le pré-tick `pre_ticked` ;
    /// - **compteur d'accès** : les waitstates déjà cumulés par l'instruction
    ///   externe ne doivent pas être perdus par les `reset_access_cycles` /
    ///   `take_access_cycles` des instructions imbriquées — ni le drapeau
    ///   spéculatif (`set_speculative`) ;
    /// - **contexte d'exécution S2-15** (`set_exec_context` : fetch, mode,
    ///   fil d'eau `last_prefetched_pc`) ;
    /// - **état BIOS** (`set_bios_exec` : `bios_exec` / `bios_prefetch`) —
    ///   sans quoi les fetch du stub de dispatch imbriqué écraseraient la
    ///   valeur posée par [`Bus::note_swi`] (suite Memory, 1552 tests).
    ///
    /// # Comptabilité des cycles
    ///
    /// Ni l'entrée ni la sortie n'avancent le temps matériel (aucun appel au
    /// `Scheduler`) : pendant la fenêtre, le temps n'avance que par les
    /// [`Bus::tick`] — et [`Bus::tick_during_instruction`] éventuels — des
    /// instructions **imbriquées** elles-mêmes. Les cycles imbriqués sont
    /// donc avancés et comptés **une seule fois**.
    ///
    /// **Responsabilité de l'appelant (`gba-cpu`)** : `Cpu::cycles`, le
    /// pré-fetch assemblé (`Cpu::prefetch`) et les registres vivent sur le
    /// CPU, hors du ressort de ce trait. En particulier, `exec_swi` ne doit
    /// **pas** inclure les cycles de la boucle imbriquée dans le total qu'il
    /// rend — ils ont déjà été avancés et comptés par la boucle ; seul le
    /// reliquat propre à l'instruction externe (dont l'attente S2-07
    /// restaurée dans `pre_ticked`) passe par son `tick` de fin, qui ne
    /// recompte que `total − pre_ticked` (invariant `t1 − t0 == cycles`
    /// préservé).
    ///
    /// # Imbriquement et déséquilibre (zéro panique)
    ///
    /// Réentrable en **LIFO** : [`Bus::exit_nested_execution`] restaure la
    /// fenêtre la plus récemment ouverte (un handler utilisateur peut
    /// lui-même déclencher un SWI). Si l'appelant déséquilibre les paires :
    /// `exit` **sans** fenêtre ouverte est un no-op ; un `enter` non
    /// refermé laisse l'instantané en place, remplacé au prochain `enter`.
    /// Aucune de ces situations ne panique — l'alternance `enter`/`exit` est
    /// de la responsabilité de l'appelant.
    ///
    /// Implémentation par défaut : **no-op** — les bus sans fenêtre
    /// d'exécution (`StubBus`, `TestBus`, `BusReveil`) sont inchangés et
    /// aucun test existant n'a à écrire de code ; `MemoryMap` ne surcharge
    /// qu'en `feat/*` (tant que rien n'appelle ces méthodes, aucun
    /// comportement ne bouge).
    fn enter_nested_execution(&mut self) {}

    /// Ferme la fenêtre d'exécution imbriquée ouverte par
    /// [`Bus::enter_nested_execution`] : restaure l'instantané à
    /// l'identique (fenêtre S2-16, compteur d'accès, contexte S2-15, état
    /// BIOS) et **re-rend la fenêtre à l'état où `enter` l'a trouvée** —
    /// l'instruction externe étant toujours en cours, elle redevient active
    /// et son `tick` de fin la clôturera normalement.
    ///
    /// Aucune instruction imbriquée ne laisse donc de trace dans la fenêtre
    /// : les waitstates de l'externe sont intacts, `pre_ticked` est restauré
    /// (le `tick` de fin décompte `total − pre_ticked` comme si la boucle
    /// n'avait pas eu lieu) et l'état BIOS protégé (Protection BIOS,
    /// ADR-004 §2 — interaction avec `note_swi` tranchée en ADR-004 §3)
    /// tient jusqu'au retour à l'application.
    ///
    /// Implémentation par défaut : no-op — aucun instantané à restaurer.
    /// Un appel **sans** fenêtre ouverte est également un no-op (zéro
    /// panique ; voir [`Bus::enter_nested_execution`]).
    fn exit_nested_execution(&mut self) {}

    /// **Description matérielle de la fenêtre d'IRQ** (ADR-009) : points de
    /// passage que le CPU doit suivre quand il exécute réellement une
    /// interruption — vecteur BIOS, pointeur du handler utilisateur, miroir de
    /// l'*Interrupt Check Flag* et registres préservés par le stub.
    ///
    /// La paire [`Bus::enter_nested_execution`] / [`Bus::exit_nested_execution`]
    /// définit la *portée* de la fenêtre ; celle-ci définit son *contenu
    /// matériel*. Le contrat ne contient **aucun cycle** : le coût de chaque
    /// instruction (`hle-bios.s::irqBase` puis l'éventuel `IntrMain`
    /// applicatif) est dérivé par `@qa-reviewer` dans ses tests et jamais
    /// encodé dans `gba-core` (décision CP S2-17 : pas d'ajustement empirique).
    /// Le CPU démarre au [`IrqWindow::vector`], charge le dispatcher depuis
    /// [`IrqWindow::handler_pointer`], met à jour [`IrqWindow::flag`] comme
    /// le fait le code applicatif, puis restaure [`IrqWindow::saved_registers`]
    /// avant de revenir à l'instruction interrompue.
    ///
    /// Implémentation par défaut : [`IrqWindow::GBATEK`]. Tous les bus
    /// existants (`MemoryMap`, `StubBus`, `TestBus`, `BusReveil`) gardent donc
    /// leur comportement : la valeur est descriptive et aucune implémentation
    /// existante n'est modifiée. Le CPU la consomme désormais sur le chemin
    /// `Halt` (ticket S2-26). Un bus chargeant une image BIOS différente peut
    /// surcharger la méthode sans toucher au CPU (généricité statique, pas de
    /// `dyn`).
    fn irq_window(&self) -> IrqWindow {
        IrqWindow::GBATEK
    }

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

    /// **Ligne** d'interruption matérielle (`IME && (IE & IF)`, ticket S2-04).
    ///
    /// Sémantique de **latch** : `IF` est posé au cycle de la levée et cette
    /// méthode le reflète **immédiatement**, sans appliquer la latence de
    /// dispatch (S2-18 lot A : mGBA `GBATestIRQ` programme un événement
    /// différé de 7 cycles, `GBA_IRQ_DELAY`). C'est le prédicat de *ligne*,
    /// pas de *dispatch* : pour savoir si le CPU peut consommer l'instruction
    /// courante pour entrer en IRQ, utiliser [`Bus::irq_dispatchable`].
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
    /// Sémantique de **ligne** : retourne `true` dès que `IE & IF ≠ 0`, sans
    /// latence. Depuis S2-18 lot A, la boucle d'attente teste
    /// [`Bus::wake_dispatchable`] (échéance de l'événement IRQ) ; ce prédicat
    /// reste le repli quand aucune échéance n'est armée (bus de test, ligne
    /// déjà haute).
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

    /// **Dispatch d'IRQ dû** (S2-18 lot A, ADR-004 §3) : `true` quand le CPU
    /// peut consommer l'instruction courante pour entrer en IRQ.
    ///
    /// mGBA ne dispatche pas une IRQ au cycle de la levée : `GBATestIRQ`
    /// (`src/gba/gba.c` L591-597) programme l'événement `irqEvent` à
    /// `GBA_IRQ_DELAY − cyclesLate` (`GBA_IRQ_DELAY = 7`, L28), et
    /// `_triggerIRQ` (L1035-1047) ne lève l'IRQ qu'à l'échéance. Ce prédicat
    /// est le point de décision du CPU (`Cpu::step_instruction`) : il exige
    /// la **ligne** ([`Bus::irq_pending`]) **et** que l'échéance programmée
    /// par la dernière levée soit atteinte — levée matérielle : `+7` cycles ;
    /// écriture `IE`/`IF`/`IME` : `+6` cycles (`GBATestIRQ(gba, 1)`, le
    /// cycle du store déjà consommé). Le latch `IF` reste immédiat.
    ///
    /// Sans échéance armée, le prédicat retombe sur la ligne : une ligne
    /// déjà haute reste dispatchable (les bus sans timing et les bus de test
    /// gardent leur comportement, et une ligne acquittée après l'échéance ne
    /// bloque pas le CPU). Le masque `CPSR.I` reste du ressort du CPU.
    ///
    /// Implémentation par défaut : [`Bus::irq_pending`] — aucune latence
    /// modélisée (bus sans contrôleur ou sans horloge). `MemoryMap` surcharge
    /// avec l'échéance (implémentation `feat/*`) ; les quatre impls
    /// existantes restent inchangées tant que le CPU n'appelle pas ce
    /// prédicat.
    fn irq_dispatchable(&self) -> bool {
        self.irq_pending()
    }

    /// **Réveil d'attente dû** (S2-18 lot A, ADR-004 §3) : `true` quand la
    /// boucle de fast-forward `Halt` / `IntrWait` / `VBlankIntrWait`
    /// ([`Bus::tick_during_instruction`]) doit rendre la main.
    ///
    /// mGBA `_triggerIRQ` (`src/gba/gba.c` L1035-1047) réveille
    /// (`halted = 0`) **à l'échéance** de l'événement IRQ, **avant** de
    /// re-tester `IE & IF` : le réveil dépend donc de l'échéance, pas de
    /// l'état de la ligne à cet instant. Une extinction de `IE & IF`
    /// survenue entre la levée et l'échéance n'annule pas le réveil (elle
    /// annule seulement l'entrée en IRQ, qui exige
    /// [`Bus::irq_dispatchable`]).
    ///
    /// Sans échéance armée, le prédicat retombe sur la ligne
    /// ([`Bus::wake_pending`]).
    ///
    /// Implémentation par défaut : [`Bus::wake_pending`] — les bus de test
    /// gardent leur réveil immédiat. `MemoryMap` surcharge avec l'échéance
    /// (implémentation `feat/*`).
    fn wake_dispatchable(&self) -> bool {
        self.wake_pending()
    }

    /// **Blocage CPU par DMA** (S2-19c) : `true` pendant qu'au moins un
    /// transfert DMA est en cours. mGBA pose `gba->cpuBlocked = true` dans
    /// `GBADMAService` (`src/gba/dma.c` L270) et ne le remet à `false` que
    /// dans `GBADMAUpdate` (L255), quand plus aucun canal n'est actif.
    ///
    /// `GBAProcessEvents` (`src/gba/gba.c` L331-359) ne rend pas la main au
    /// CPU tant que ce drapeau est posé : l'horloge avance, les services DMA
    /// sont consommés, puis l'instruction interrompue reprend à l'échéance.
    /// Ce prédicat est destiné à `Cpu::step_instruction`, avant le fetch.
    ///
    /// Implémentation par défaut : `false` — un bus sans DMA (`FlatBus`, bus
    /// de test) ne bloque jamais le CPU.
    fn cpu_blocked(&self) -> bool {
        false
    }

    /// Avance l'horloge du bus jusqu'à la fin du blocage CPU et retourne le
    /// nombre de cycles matériels consommés (S2-19c).
    ///
    /// Pendant un DMA, mGBA continue de faire ticker le `Scheduler` sans
    /// décoder d'instruction (`GBAProcessEvents`, L337-343). L'implémentation
    /// doit donc :
    ///
    /// - ne rien faire et retourner `0` quand [`Bus::cpu_blocked`] est faux ;
    /// - avancer **elle-même** l'horloge du bus jusqu'à la levée du drapeau ;
    /// - retourner exactement les cycles ainsi avancés, **déjà portés par le
    ///   bus** : l'appelant ne doit PAS les repasser à [`Bus::tick`], sous
    ///   peine de double comptage. Il les ajoute seulement au total de cycles
    ///   rapporté par l'instruction.
    ///
    /// Le résultat doit être déterministe et borné par la fin du transfert
    /// matériel — jamais de boucle sans échéance.
    ///
    /// Implémentation par défaut : `0`, cohérent avec le défaut de
    /// [`Bus::cpu_blocked`].
    fn tick_until_cpu_ready(&mut self) -> u64 {
        0
    }

    /// **Miroir d'écriture audio/timer** (ADR-007) : le bus dépose une copie
    /// d'une écriture 16 bits **déjà effectuée** dans son état I/O. Le cas
    /// visé est GBATEK `TMnCNT_L` = `0x0400_0100 + 4n` (recharge) et
    /// `TMnCNT_H` = `0x0400_0102 + 4n` (bit 7 = validation, bits 0-1 =
    /// préscaleur), mais le contrat accepte toute adresse de registre audio :
    /// c'est au consommateur de filtrer (`Apu::write16` ignore les adresses
    /// inconnues).
    ///
    /// Ce n'est **pas** un changement de modèle de cycles : aucune échéance
    /// n'est armée ou déplacée, le `Scheduler` et les compteurs de timers du
    /// bus ne sont pas touchés. La valeur notifiée est un
    /// [`AudioRegisterWrite`] pur, sérialisable : l'émetteur la conserve dans
    /// sa propre file d'état (Time-Travel, ADR-001), sans `dyn` ni pointeur
    /// vers l'APU. Les écritures octet par octet sont **coalescées par
    /// l'émetteur** en une écriture 16 bits canonique alignée sur 2 octets.
    ///
    /// Implémentation par défaut : **no-op**. Les bus sans registres audio
    /// (`FlatBus`, bus de test) restent inchangés ; `MemoryMap` surcharge en
    /// `feat/*` (ticket F4).
    fn note_audio_write(&mut self, write: AudioRegisterWrite) {
        let _ = write;
    }

    /// **Livraison des miroirs d'écriture audio** au consommateur (ADR-007) :
    /// transmet les notifications en attente à `sink` **dans l'ordre d'émission**,
    /// en vidant la file de l'émetteur. Une seule notification est remise une
    /// seule fois : la file est vide après l'appel.
    ///
    /// Le consommateur est un `AudioWriteSink` générique (`&mut S`) : aucun
    /// `dyn`, aucun `Arc<Mutex<...>>`, aucune allocation imposée par le
    /// contrat. Côté `gba-apu`, l'implémentation se résume à
    /// `self.write16(write.addr, write.value)` ; c'est l'hôte de la boucle
    /// d'émulation qui appelle cette méthode sur le bus avant de faire
    /// consommer les cycles à l'APU.
    ///
    /// Implémentation par défaut : **no-op** — les bus qui n'émettent rien
    /// n'ont aucune file à vider et tous les bus existants gardent leur
    /// comportement.
    fn drain_audio_writes<S: AudioWriteSink>(&mut self, sink: &mut S) {
        let _ = sink;
    }
}
