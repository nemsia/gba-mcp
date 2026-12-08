//! Carte mémoire complète de la GBA (ticket **S2-02**, ADR-004).
//!
//! Régions contiguës, miroirs matériels, fenêtre I/O — implémente
//! [`gba_core::Bus`]. Les waitstates et le prefetch sont facturés par
//! [`gba_core::Bus::take_access_cycles`] (ADR-004 §3, S2-12) ; depuis
//! S2-15b, le cycle de contribution bus supplémentaire à `S = 1` ne
//! s'applique qu'aux **chargements Thumb** en ROM.

use gba_core::audio::{AudioRegisterWrite, AudioWriteSink};
use gba_core::constants::MASTER_CLOCK_HZ;
use gba_core::{
    Bus, CYCLES_PER_HBLANK, CYCLES_PER_SCANLINE, CycleCount, Event, SCANLINES_PER_FRAME, Scheduler,
    VISIBLE_SCANLINES,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Taille du BIOS (16 Ko).
const BIOS_SIZE: usize = 0x4000;

// ---------------------------------------------------------------------------
// Touches (GBATEK « GBA Keypad Input ») — masques **actifs à haut** pour
// l'injection ; le registre `KEYINPUT` lui est actif à bas.
// ---------------------------------------------------------------------------
/// Touche **A** (bit 0).
pub const KEY_A: u16 = 1 << 0;
/// Touche **B** (bit 1).
pub const KEY_B: u16 = 1 << 1;
/// Touche **Select** (bit 2).
pub const KEY_SELECT: u16 = 1 << 2;
/// Touche **Start** (bit 3).
pub const KEY_START: u16 = 1 << 3;
/// Direction **Droite** (bit 4).
pub const KEY_RIGHT: u16 = 1 << 4;
/// Direction **Gauche** (bit 5).
pub const KEY_LEFT: u16 = 1 << 5;
/// Direction **Haut** (bit 6).
pub const KEY_UP: u16 = 1 << 6;
/// Direction **Bas** (bit 7).
pub const KEY_DOWN: u16 = 1 << 7;
/// Gâchette **R** (bit 8).
pub const KEY_R: u16 = 1 << 8;
/// Gâchette **L** (bit 9).
pub const KEY_L: u16 = 1 << 9;
/// Taille de l'EWRAM (256 Ko).
const EWRAM_SIZE: usize = 0x4_0000;
/// Base de la RAM interne (IWRAM).
pub const IWRAM_BASE: u32 = 0x0300_0000;
/// Taille de l'IWRAM (32 Ko).
const IWRAM_SIZE: usize = 0x8000;
/// Fenêtre d'I/O (1 Ko).
const IO_SIZE: usize = 0x400;
/// Offset `KEYINPUT` (0x04000130) — **lecture seule** (GBATEK « R »).
const KEYINPUT_OFFSET: usize = 0x130;
/// Octet haut de `KEYINPUT` (bits 8..9 ; les bits 10..15 ne sont pas
/// utilisés et restent à 0).
const KEYINPUT_HIGH: usize = 0x131;
/// 10 bits utilisés de `KEYINPUT` — **actifs à 0** (0 = pressée).
const KEYINPUT_MASK: u16 = 0x03FF;
/// DISPSTAT (bits 0..7) : drapeaux matériels + bits d'enregistrement.
const DISPSTAT_OFFSET: usize = 4;
/// VCOUNT (bit 0..7) : numéro de scanline courant — lecture seule (S2-08).
const VCOUNT_OFFSET: usize = 6;
/// Offset `IE` (16 bits) — masque d'interruptions autorisées.
const IE_OFFSET: usize = 0x200;
/// Offset `IF` (16 bits) — **écriture « 1 pour effacer »** (GBATEK).
const IF_OFFSET: usize = 0x202;
/// Offset `IME` (bit 0) — validation globale.
const IME_OFFSET: usize = 0x208;
/// **Latence de dispatch IRQ** (S2-18 lot A, ADR-004 §3) — mGBA
/// `GBA_IRQ_DELAY = 7` (`src/gba/gba.c` L28).
///
/// mGBA ne dispatche pas une IRQ au cycle où `IE & IF` devient non nul :
/// `GBATestIRQ` (`src/gba/gba.c` L591-597) programme l'événement `irqEvent`
/// à `GBA_IRQ_DELAY − cyclesLate`, et seulement s'il n'est pas déjà
/// programmé (`mTimingIsScheduled`). Levée **matérielle** (Timer/HBlank/
/// VBlank/VCount/DMA) : `+7` (`GBATestIRQ(gba, 0)`) ; écriture
/// `IE`/`IF`/`IME` : `+6` (`GBATestIRQ(gba, 1)` — le cycle du store est
/// déjà consommé).
const IRQ_DELAY_HARDWARE: u64 = 7;
const IRQ_DELAY_WRITE: u64 = 6;
/// Étendue `IE`/`IF`/`IME` (S2-18 lot A) : `IE`+`IF` forment un bloc de
/// 4 octets (`04000200h-04000203h`), `IME` un demi-mot (`04000208h-04000209h`).
/// Une écriture dont l'étendue **recouvre** l'un de ces blocs ré-arme
/// l'échéance à `+6` (mGBA : toute écriture du contrôleur passe par
/// `GBATestIRQ(gba, 1)`).
const IRQ_IE_IF_LEN: usize = 4;
const IRQ_IME_LEN: usize = 2;
/// DISPSTAT : enable IRQ VBlank (bit 3) / HBlank (bit 4) / VCount (bit 5).
const DISPSTAT_VBLANK_IRQ: u8 = 0b0000_1000;
const DISPSTAT_HBLANK_IRQ: u8 = 0b0001_0000;
const DISPSTAT_VCOUNT_IRQ: u8 = 0b0010_0000;
/// Masque des bits matériels en écriture (lecture seule).
const DISPSTAT_HARDWARE_BITS: u8 = 0b0000_0111;
/// Début des registres Timer (`TM0CNT_L` = `0x0400_0100`) — **pas de 4** :
/// `TMxCNT_L` à `+0`, `TMxCNT_H` à `+2` (GBATEK « Timers », carte
/// corrigée par `fix/mem-timer-map`).
const TIMER_BASE: usize = 0x100;
/// Début des registres SIO (`04000120h`, GBATEK « Serial I/O (SIO) »).
const SIO_BASE: usize = 0x120;
/// `SIOCNT` (`04000128h`) : bits 12-13 = mode, bit 14 = IRQ.
const SIOCNT_OFFSET: usize = 0x128;
/// `RCNT` (`04000134h`) : bits 14-15 = mode, bits 0-8 = lignes/directions.
const RCNT_OFFSET: usize = 0x134;
/// `JOYCNT` (`04000140h`) : bit 6 lu à 1, bits 0-2 « 1 pour acquitter ».
const JOYCNT_OFFSET: usize = 0x140;
/// Fin de la plage SIO traitée (`JOYSTAT`, `0400015Ah`).
const SIO_END: usize = 0x15A;
/// Masque d'écriture `SIOCNT` (mGBA `io.c` L479-481) : bit 15 réservé.
const SIOCNT_WRITE_MASK: u16 = 0x7FFF;
/// Masque d'écriture `RCNT` (mGBA `io.c` L483-485) : bits 9-13 réservés.
const RCNT_WRITE_MASK: u16 = 0xC1FF;
/// `SIOCNT` lu : bits 4-6 non implantés, SI/SO (bits 2-3) tirés au haut.
const SIOCNT_READ_IDLE: u16 = 0x000C;
const SIOCNT_READ_MASK: u16 = 0x7F8F;
/// En UART, `RTS` (bit 5) est haut en l'absence de liaison.
const SIOCNT_UART_READ_MASK: u16 = 0x7FAF;
/// `RCNT` lu : en NORMAL, `SD`/`SO` (bits 1, 3) sont à 0 ; en JOYBUS,
/// `SC`/`SD` (bits 0, 1) sont à 0 (GBATEK + oracle `sio-read.c`).
const RCNT_NORMAL_READ_MASK: u16 = 0xC1F5;
const RCNT_JOYBUS_READ_MASK: u16 = 0xC1FC;
/// `SIOCNT` bit 7 — lancement d'un transfert Normal (mGBA
/// `GBASIONormalStart`, `sio.h`).
const SIOCNT_START: u16 = 1 << 7;
/// `SIOCNT` bit 1 — horloge interne (mGBA `GBASIONormalInternalSc`) :
/// diviseur 2048 contre 256 pour l'horloge externe (`GBASIOTransferCycles`).
const SIOCNT_INTERNAL_SC: u16 = 1 << 1;
/// `SIOCNT` bit 14 — requête d'IRQ à l'achèvement (mGBA `GBASIONormalIrq`).
const SIOCNT_IRQ: u16 = 1 << 14;
/// `IF` bit 7 — ligne `SIO` (GBATEK « Interrupt Control »).
const IRQ_SIO_BIT: u8 = 7;
/// `WAITCNT` (`04000204h`, ADR-004 §3) — lu brut dans la fenêtre I/O.
const WAITCNT_OFFSET: usize = 0x204;
/// `TMxCNT_H` : enable (bit 7).
const TIMER_ENABLE: u8 = 0x80;
/// `TMxCNT_H` : IRQ de débordement (bit 6).
const TIMER_IRQ: u8 = 0x40;
/// `TMxCNT_H` : mode cascade / comptage sur débordement du timer n-1 (bit 2).
const TIMER_CASCADE: u8 = 0x04;
/// `TMxCNT_H` : préscaleur (bits 1..0) : 0=1, 1=64, 2=256, 3=1024.
const TIMER_PRESCALER_MASK: u8 = 0x03;
/// Début des registres sonores GBATEK (`SOUND1CNT_L` = `0400_0060h`) ;
/// `SOUND1CNT_X` est le dernier du bloc notifié au pont ADR-007.
const SOUND1CNT_BASE: usize = 0x60;
const SOUND1CNT_X_OFFSET: usize = 0x64;
/// Registres de données Direct Sound (GBATEK) : FIFO A en `040000A0h`,
/// FIFO B en `040000A4h` (le demi-mot haut d'un accès 32 bits suit à +2).
const FIFO_A_OFFSET: usize = 0xA0;
const FIFO_A_HI_OFFSET: usize = 0xA2;
const FIFO_B_OFFSET: usize = 0xA4;
const FIFO_B_HI_OFFSET: usize = 0xA6;
/// Début des registres DMA (`DMA0SAD` = `0x0400_00B0`).
const DMA_BASE: usize = 0xB0;
/// Registres par canal : SAD(4) + DAD(4) + CNT_L(2) + CNT_H(2).
const DMA_STRIDE: usize = 12;
/// `CNT_H` — carte GBATEK (revue S2-10) : bits 5-6 destination,
/// 7-8 source, 9 repeat, 10 type (1 = 32 bits), 12-13 timing,
/// 14 IRQ, 15 enable.
const DMA_DEST_SHIFT: u16 = 5;
const DMA_SRC_SHIFT: u16 = 7;
const DMA_REPEAT: u16 = 1 << 9;
const DMA_WORD32: u16 = 1 << 10;
const DMA_TIMING_SHIFT: u16 = 12;
const DMA_IRQ: u16 = 1 << 14;
const DMA_ENABLE: u16 = 1 << 15;
/// `CNT_H` écrit par octet : enable = bit 7 de l'octet haut (bit 15).
const DMA_ENABLE_HIGH: u8 = 0x80;
/// Masques d'adresse SAD/DAD (GBATEK) : mémoire **interne** = 27 bits
/// (DMA0 SAD, DMA0-2 DAD — « max 07FFFFFFh internal memory »),
/// « any memory » = 28 bits (DMA1-3 SAD, DMA3 DAD — « max 0FFFFFFFh »).
const DMA_ADDR_INTERNAL: u32 = 0x07FF_FFFF;
const DMA_ADDR_ANY: u32 = 0x0FFF_FFFF;
/// Début de la VRAM OBJ (`0x0601_0000`) : écritures octet ignorées.
const OBJ_VRAM_START: usize = 0x10_000;
/// Palette (1 Ko).
const PALETTE_SIZE: usize = 0x400;
/// VRAM : 96 Ko utiles.
const VRAM_SIZE: usize = 0x18_000;
/// OAM (1 Ko).
const OAM_SIZE: usize = 0x400;
/// SRAM/Flash (64 Ko, bus 8 bits).
const SRAM_SIZE: usize = 0x1_0000;
/// Fenêtre GamePak : 32 Mo (miroirs 0x08/0x0A/0x0C).
const ROM_WINDOW: u32 = 0x0200_0000;
/// Début de la fenêtre cartouche (`08000000h`) — borne de la condition
/// `address < GBA_BASE_ROM0` de mGBA (`GBAMemoryStall`) et région
/// d'exécution « ROM » (`GBA_REGION_ROM0` = 8 dans `addr >> 24`).
const ROM_BASE: u32 = 0x0800_0000;
/// Indice de région mGBA `GBA_REGION_ROM0` (8) : `addr >> 24 >= 8` désigne
/// toute la cartouche (fenêtres ROM0/1/2 + SRAM).
const ROM_REGION: u32 = 8;
/// Début de la fenêtre SRAM (`0E000000h`, mGBA `GBA_BASE_SRAM`) — borne
/// haute de la plage « source cartouche » `[08000000h, 0E000000h)` où mGBA
/// **force l'incrément source** quel que soit le réglage (R3, `dma.c`).
const SRAM_BASE: u32 = 0x0E00_0000;
/// **Garde anti-boucle** de l'attente CPU pendant un DMA (S2-19c) : le pire
/// cas matériel est DMA3 avec `CNT_L = 0` (65 536 unités, GBATEK), soit un
/// service par unité puis la finalisation. La borne vaut donc ce maximum
/// plus une marge pour les événements PPU et les 4 canaux : déterministe,
/// jamais atteinte sur un transfert valide, elle interdit toute boucle sans
/// échéance.
const PAS_MAX_BLOCAGE_CPU: usize = 0x1_0000 + 16;

/// **Capacité de la file de miroirs audio** (ADR-007 §2, GBATEK « Timers » /
/// « Sound » / « DMA ») : un inventaire complet des registres notifiés par
/// `MemoryMap::note_audio_io_write` tient dans la file — 4 timers × 2
/// registres (`TMnCNT_L`/`TMnCNT_H`), 3 registres `SOUND1CNT_L/H/X` et
/// 2 FIFO × 2 demi-mots. La borne est **structurelle** : aucune mesure de
/// performance, aucune valeur de verdict. Au-delà de cet inventaire, le
/// miroir le plus ancien est écarté au profit du plus récent, comme un
/// registre matérialise la dernière écriture reçue ; aucun miroir n'est
/// fabriqué, l'ordre d'émission est préservé. Le stockage est réservé une
/// fois à la construction et conservé par le drain (pas de cycle propre).
const CAPACITE_MIROIRS_AUDIO: usize = 4 * 2 + 3 + 2 * 2;

/// Régions physiques mappées.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Region {
    Bios,
    Ewram,
    Iwram,
    Io,
    Palette,
    Vram,
    Oam,
    Rom,
    Sram,
}

/// Mode de l'interface série, d'après `_switchMode` (mGBA `sio.c` L40-67) :
/// `((rcnt & C000h) | (siocnt & 3000h)) >> 12`, puis `& 3` sous 8 et `& 0xC`
/// au-delà. Simple vue dérivée de l'état — non stockée (l'état reste `io`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum SioMode {
    Normal8,
    Normal32,
    Multi,
    Uart,
    Gpio,
    Joybus,
}

/// Carte mémoire complète, sérialisable (état *Time-Travel*, ADR-001).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryMap {
    bios: Vec<u8>,
    ewram: Vec<u8>,
    iwram: Vec<u8>,
    io: Vec<u8>,
    palette: Vec<u8>,
    vram: Vec<u8>,
    oam: Vec<u8>,
    rom: Vec<u8>,
    sram: Vec<u8>,
    /// **Protection BIOS** (GBATEK « BIOS Readonly Memory ») : le *dernier
    /// opcode fetché* — les lectures de données vers la région BIOS hors
    /// exécution le restituent (lanes par adresse, mGBA `biosPrefetch`).
    bios_prefetch: u32,
    /// Le CPU exécute-t-il actuellement dans la région BIOS ? (Fetch et
    /// accès PC-relatifs du dispatch IRQ lisent alors l'image brute.)
    bios_exec: bool,
    /// Waitstates : cycles d'accès accumulés pour l'instruction en cours
    /// (ADR-004 §3 — consommés par `take_access_cycles`).
    access_cycles: u64,
    /// Profondeur d'imbrication des lectures/écritures (un accès 32 bits
    /// s'assemble via 16 puis 8 : seul le plus externe est compté).
    access_depth: u32,
    /// Pré-fetch spéculatif du pipeline (open bus, ADR-004 §2) : accès
    /// non comptabilisés — leur coût porte sur `fetch_cycles`.
    speculative: bool,
    /// Adresse de l'instruction en cours (S2-15) : région d'exécution et
    /// repère du fil d'eau du buffer de prefetch.
    exec_pc: u32,
    /// Mode de l'instruction en cours (`true` = Thumb) — S2-15.
    exec_thumb: bool,
    /// Fetch de l'instruction précédente : détecte une discontinuité du
    /// PC (mGBA `GBASetActiveRegion`, appelé par `ARMWritePC`, remet
    /// `lastPrefetchedPc` à zéro à chaque branche).
    last_exec: Option<(u32, bool)>,
    /// Fil d'eau `lastPrefetchedPc` de mGBA : adresse jusqu'à laquelle le
    /// buffer de prefetch (8 demi-mots, GBATEK) est déjà rempli.
    last_prefetched_pc: u32,
    /// L'instruction courante a effectué un accès de données **vers une
    /// région située sous la cartouche** (`addr < 08000000h`) : seul ce
    /// cas est ajusté par `prefetch_stall` (mGBA `GBAMemoryStall`).
    access_stall: bool,
    /// Nature de l'accès qui a armé [`Self::access_stall`] : `true` pour
    /// une **lecture**, `false` pour une écriture (S2-15b). En Thumb à
    /// `S = 1`, la table `timing.c` n'accorde le cycle de contribution
    /// bus supplémentaire qu'aux chargements (`ldrh`/`ldr`) ; les
    /// écritures (`strh`/`str`) gardent la compensation mGBA intégrale.
    /// `#[serde(default)]` : les instantanés antérieurs (Time-Travel)
    /// relisent le comportement historique, sans cycle ajouté.
    #[serde(default)]
    access_stall_lecture: bool,
    /// Ordonnanceur partagé (ADR-004 §1 : le bus en est propriétaire).
    scheduler: Scheduler,
    /// Prochaine scanline dont le HBlank sera émis (0..228).
    hblank_index: u64,
    /// VBlank déjà émis pour la trame courante.
    vblank_emitted: bool,
    /// Cycle de début de trame courant (repère absolu).
    frame_base: CycleCount,
    /// Événements émis et en attente de consommation.
    pending: Vec<Event>,
    /// Dernière scanline observée (détection du front VCount, S2-08).
    last_line: u8,
    /// Touches pressées, **actifs à haut** (bit *i* = touche *i*) — S2-10.
    /// `KEYINPUT` les restitue inversés sur 10 bits ; initialement 0 donc
    /// `0x03FF` = aucune touche (GBATEK).
    keys: u16,
    /// Valeurs de recharge (`TMxCNT_L` en écriture) des 4 Timers.
    timer_reload: [u16; 4],
    /// Accumulateurs fractionnaires des préscaleurs (S2-06).
    timer_fraction: [u64; 4],
    /// **Granularité intra-instruction** (S2-16, ADR-004 §3) : une écriture
    /// du front montant d'`enable` effectuée **pendant** une instruction
    /// recharge le compteur au dernier temps de cette instruction — le tick
    /// qui suit ne doit donc pas l'avancer (C1/C3 : le coût de
    /// l'instruction d'écriture n'est jamais pré-compté).
    timer_recharge_pending: [bool; 4],
    /// Instruction en cours d'exécution (S2-16) : positionne par
    /// [`Bus::set_exec_context`] au début de chaque instruction, consommé par
    /// le tick de fin d'instruction — les lectures de compteur effectuées
    /// entre les deux voient l'avancement intra-instruction.
    in_instruction: bool,
    /// Cycles déjà avancés pendant l'instruction en cours (S2-16) : le tick
    /// de fin d'instruction les décompte pour que la frontière
    /// `départ + cycles` reste exacte (aucun cycle perdu ni compté deux fois).
    pre_ticked: u64,
    /// **Traces de bus DMA** (GBATEK « Unpredictable Things ») : dernière
    /// unité de données transférée par un canal DMA — les lectures DMA des
    /// régions BIOS/inutilisées la restituent (suite.gba : `0xFEEDFACE`,
    /// issue du transfert de purge depuis r2). S2-10.
    dma_bus: u32,
    /// **État des 4 canaux DMA** (S2-19b) : compteur figé au front d'enable
    /// (mGBA `GBADMAReload`), pointeurs et contrôle latches, service **mot
    /// par mot** dans le scheduler (`GBADMAService`), échéance finale.
    dma: [DmaState; 4],
    /// Cycle du dernier service DMA et PC d'exécution à ce moment — condition
    /// `GBALoadBad` de mGBA (`memory.c` L447) pour la lecture « bad ».
    dma_service: Option<(CycleCount, u32)>,
    /// **Open bus** (ADR-004 §2) : dernière instruction pré-fetchée, poussée
    /// par le CPU avant chaque instruction — restituée par les lectures I/O
    /// *write-only* et la zone `04000400h-0FFFFFFFh` (S2-10, revue des 130
    /// tests *I/O read*).
    open_bus: u16,
    /// **Miroirs d'écritures audio en attente** (S4-08, ADR-007) : file FIFO
    /// d'écritures I/O déjà effectuées dans [`Self::io`], à livrer à
    /// l'APU par [`Bus::drain_audio_writes`]. L'émetteur est le bus, qui ne
    /// connaît aucun consommateur : la file est un champ de l'état matériel
    /// **sérialisé** (ADR-001 Time-Travel — aucun `serde(skip)`), sans `dyn`
    /// ni pointeur. Aucune échéance du `Scheduler` n'est touchée : le miroir
    /// n'est qu'une copie d'une écriture déjà comptabilisée. Pré-allouée à
    /// [`CAPACITE_MIROIRS_AUDIO`], bornée à l'émission, vidée en place par le
    /// drain (S4-08/W14).
    #[serde(default)]
    audio_writes: VecDeque<AudioRegisterWrite>,
    /// Adresse canonique du dernier miroir issu d'un accès **octet** en
    /// attente de son complément (S4-08) : les deux `write8` d'un même
    /// demi-mot ne produisent qu'une notification, avec la valeur finale.
    /// État sérialisé comme la file (Time-Travel, ADR-001).
    #[serde(default)]
    audio_byte_addr: Option<u32>,
    /// Jeton de l'unique échéance d'achèvement SIO sur le `Scheduler`
    /// (mGBA `sio->completeEvent` : `_startTransfer` déschedule puis
    /// re-schedule). `#[serde(default)]` : les instantanés antérieurs au
    /// ticket S2-24 relisent `None`.
    #[serde(default)]
    sio_token: Option<u64>,
    /// **Latence de dispatch IRQ** (S2-18 lot A, ADR-004 §3) : cycle
    /// **absolu** du `Scheduler` auquel l'événement `irqEvent` de mGBA
    /// (`GBATestIRQ`) doit sonner — `None` quand aucun événement n'est
    /// programmé (`mTimingIsScheduled` faux).
    ///
    /// **Piège de conception — l'échéance expirée est CONSOMMÉE, jamais
    /// conservée comme « due en permanence »** : à l'échéance,
    /// `advance_time` la retire (`None`) et ne laisse que [`Self::irq_wake`]
    /// témoigner du réveil (mGBA retire l'événement de la file `mTiming`).
    /// Garder une échéance expirée rendrait toute `swi Halt` ultérieure
    /// (après acquittement d'IRQ) immédiatement réveillée et casserait la
    /// suite. `#[serde(default)]` : les instantanés antérieurs (Time-Travel)
    /// relisent `None`.
    #[serde(default)]
    irq_deadline: Option<u64>,
    /// L'événement IRQ a **sonné** (échéance consommée) : le réveil d'une
    /// attente `Halt`/`IntrWait` est dû — mGBA `_triggerIRQ`
    /// (`src/gba/gba.c` L1035-1047) pose `halted = 0` **avant** de re-tester
    /// `IE & IF`.
    ///
    /// Ce drapeau **ne survit pas à une frontière d'instruction** : il est
    /// remis à `false` par [`Bus::reset_access_cycles`] (début de chaque
    /// instruction). Il doit en revanche être observable **pendant** une
    /// boucle d'attente (`tick_during_instruction` + `wake_dispatchable`,
    /// contrat A4b) et rester posé après un `tick` autonome précédant un
    /// `swi Halt` (A4a, où le repli de ligne [`Self::wake_pending`] prend
    /// ensuite le relais). Sans cette remise à zéro, un réveil dû resterait
    /// vrai à jamais et toute halte ultérieure rendrait la main
    /// immédiatement. `#[serde(default)]` : instantanés antérieurs = `false`.
    #[serde(default)]
    irq_wake: bool,
    /// **Pile de fenêtres d'exécution imbriquées** (ticket count-up, contrat
    /// PR #41, ADR-004 §3) : instantanés LIFO posés par
    /// [`Bus::enter_nested_execution`] et consommés par
    /// [`Bus::exit_nested_execution`]. Vide à toute frontière de
    /// sérialisation (la fenêtre est toujours restaurée avant le retour au
    /// scheduler) — le champ n'est donc transitoire comme l'est son
    /// contenu, mais dérive serde au cas où un état déséquilibré serait
    /// capturé (règle du dépôt : tout champ sérialisable).
    fenetres: Vec<FenetreImbree>,
}

/// Instantané d'une **fenêtre d'exécution imbriquée** (PR #41, ADR-004 §3).
///
/// Inventaire complet (audit PR #40 §3 + revue des champs de
/// [`MemoryMap`] — au-delà de la liste du contrat) :
///
/// - **fenêtre S2-16** : `in_instruction` / `pre_ticked` ;
/// - **compteur d'accès** : `access_cycles` + `access_stall` +
///   `access_stall_lecture` + `access_depth` (sinon les waitstates du SWI
///   externe sont perdus au premier `reset_access_cycles` d'une
///   instruction imbriquée) ;
/// - **fenêtre spéculative** : `speculative` (fetch open bus) ;
/// - **contexte d'exécution S2-15** : `exec_pc` / `exec_thumb` /
///   `last_exec` / `last_prefetched_pc` (fil d'eau du buffer de prefetch) ;
/// - **état BIOS** : `bios_exec` / `bios_prefetch` — critique pour la
///   protection BIOS (suite Memory, 1552 tests) ;
/// - **`entree`** : cycle d'ouverture du scheduler — à la fermeture,
///   l'écart `now − entree` est le temps **réellement écoulé** dans la
///   fenêtre, pré-billé dans `pre_ticked` (voir
///   [`Bus::exit_nested_execution`]).
///
/// **Tout le reste fluxe** : contenus mémoire (les écritures du handler —
/// marqueur IWRAM, `IF`, drapeau — doivent persister), Timers, DMA,
/// événements, `open_bus` (documenté hors inventaire dans
/// `tests/cpu_swi_nested.rs`) — le temps matériel avance pendant la
/// fenêtre, c'est le principe.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct FenetreImbree {
    /// Cycle d'ouverture (scheduler) — voir ci-dessus.
    entree: CycleCount,
    /// Instruction externe en cours (S2-16).
    in_instruction: bool,
    /// Cycles déjà avancés par l'instruction externe (S2-16).
    pre_ticked: u64,
    /// Waitstates cumulés par l'instruction externe (ADR-004 §3).
    access_cycles: u64,
    /// Profondeur d'imbrication des accès de l'instruction externe.
    access_depth: u32,
    /// Ajustement prefetch de l'instruction externe (`GBAMemoryStall`).
    access_stall: bool,
    /// Nature de l'accès ajusté (lecture/écriture) de l'externe (S2-15b).
    #[serde(default)]
    access_stall_lecture: bool,
    /// Fenêtre spéculative de l'instruction externe (open bus).
    speculative: bool,
    /// Fetch de l'instruction externe (S2-15).
    exec_pc: u32,
    /// Mode de l'instruction externe (S2-15).
    exec_thumb: bool,
    /// Dernier fetch connu de l'externe (détection de discontinuité).
    last_exec: Option<(u32, bool)>,
    /// Fil d'eau `lastPrefetchedPc` de l'externe (S2-15).
    last_prefetched_pc: u32,
    /// Région d'exécution BIOS de l'externe (protection BIOS).
    bios_exec: bool,
    /// Dernier opcode fetché de l'externe (protection BIOS).
    bios_prefetch: u32,
}

/// État d'un canal DMA en cours de transfert (S2-19b, oracle mGBA
/// `src/gba/dma.c`) : le front 0→1 de `CNT_H` latche le compteur, la source,
/// la destination et le contrôle ; le service consomme **un mot par
/// échéance** (`GBADMAService`) jusqu'au mot final, puis applique la
/// pénalité `+2` (`_dmaEvent`) avant d'effacer l'enable one-shot.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct DmaState {
    /// `nextCount` mGBA non nul : un service est programmé pour ce canal.
    actif: bool,
    /// Unités restantes (`nextCount` bas) — `0` avec `fin` posé = mot final
    /// servi, en attente de la finalisation.
    restant: u32,
    /// Compte figé au front d'enable (`dma->count`, `GBADMAReload`) puis
    /// relu à la finalisation d'un transfert `repeat` — GBATEK : `CNT_L`
    /// est write-only et n'est pas relu à chaque mot (T4).
    count: u32,
    /// Source courante (`nextSource`) — latched puis incrémentée/décrémentée.
    source: u32,
    /// Destination courante (`nextDest`) — latched puis incrémentée/décrémentée.
    destination: u32,
    /// Destination latched au front d'enable : rechargeée à la finalisation
    /// quand l'ajustement de destination vaut 3 (mGBA `_dmaEvent` L336).
    destination_base: u32,
    /// `CNT_H` latched au front d'enable (mGBA `dma->reg`).
    control: u16,
    /// Premier mot du transfert (`count == nextCount` dans mGBA) :
    /// waitstates **nonseq**.
    premier: bool,
    /// Échéance de finalisation (mot final + pénalité éventuelle).
    fin: Option<CycleCount>,
    /// Jeton de l'**unique** événement `DmaRequest` programmé pour ce canal.
    /// mGBA ne possède qu'un `dmaEvent` dans `mTiming` : `GBADMAUpdate` le
    /// déschedule avant de le replacer. Sans jeton, chaque écriture/front
    /// HBlank empilerait des services concurrents pour le même canal, qui se
    /// re-armeraient mutuellement (embalement du verdict 14 suites, S2-19b).
    token: Option<u64>,
}

impl Default for DmaState {
    fn default() -> Self {
        Self {
            actif: false,
            restant: 0,
            count: 0,
            source: 0,
            destination: 0,
            destination_base: 0,
            control: 0,
            premier: true,
            fin: None,
            token: None,
        }
    }
}

/// Résultat de l'avance **O(1)** d'un Timer sur un chunk (S2-16b, ADR-004
/// §3 « granularité exacte »).
///
/// Les débordements d'un Timer forment une suite arithmétique : le premier
/// tombe à [`Self::premier`], puis tous les [`Self::periode`] cycles. La
/// levée IRQ propagée est celle du **premier** débordement (spec S2-16b) :
/// l'échéance est armée à `premier + 7`, comme `GBATimerUpdate` qui passe son
/// `cyclesLate` à `GBATestIRQ` ; les débordements suivants du même chunk
/// ont déjà latché `IF`, sans repousser une échéance en cours
/// (`mTimingIsScheduled`). Seul le compteur final intègre tous les
/// débordements (O(1)).
#[derive(Debug, Clone, Copy)]
struct AvanceTimer {
    /// Nombre de débordements survenus pendant le chunk.
    overflows: u64,
    /// Cycle **absolu** du premier débordement (`None` si aucun).
    premier: Option<CycleCount>,
    /// Période entre deux débordements (cycles) — `0` si `overflows <= 1`.
    periode: u64,
}

/// Dispatch IRQ du BIOS, **documenté par GBATEK** (« BIOS Interrupt
/// handling ») — HLE S2-10 : sans BIOS réel dans le dépôt, la région
/// `bios` embarque les 7 instructions officielles du vecteur `0x18` :
///
/// ```text
/// 00000018  b      128h               ; vecteur -> vrai handler
/// 00000128  stmfd  r13!,r0-r3,r12,r14 ; contexte sur SP_irq
/// 0000012C  mov    r0,4000000h
/// 00000130  add    r14,r15,0h         ; LR = 138h (retour du handler)
/// 00000134  ldr    r15,[r0,-4h]       ; -> handler utilisateur [03007FFC]
/// 00000138  ldmfd  r13!,r0-r3,r12,r14 ; restaure le contexte
/// 0000013C  subs   r15,r14,4h         ; RETOUR : PC = LR-4, CPSR = SPSR
/// ```
///
/// Le CPU exécute donc de vraies instructions (aucun cas particulier dans
/// `gba-cpu`) ; une image de BIOS réelle, si elle est chargée plus tard,
/// écrase ce stub — comportement correct.
const BIOS_IRQ_DISPATCH: &[(usize, u32)] = &[
    (0x18, 0xEA00_0042),  // b 0x128
    (0x128, 0xE92D_500F), // stmfd sp!, {r0-r3, r12, lr}
    (0x12C, 0xE3A0_0301), // mov r0, #0x04000000
    (0x130, 0xE28F_E000), // add lr, pc, #0  (LR = 0x138)
    (0x134, 0xE510_F004), // ldr pc, [r0, #-4] -> [0x03007FFC]
    (0x138, 0xE8BD_500F), // ldmfd sp!, {r0-r3, r12, lr}
    (0x13C, 0xE25E_F004), // subs pc, lr, #4
];

impl Default for MemoryMap {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryMap {
    /// Carte vide, toutes les régions à zéro (la ROM grossit à la demande
    /// lors du chargement — aucune allocation dans les lectures).
    pub fn new() -> Self {
        let mut bios = vec![0; BIOS_SIZE];
        // HLE S2-10 : dispatch IRQ documenté GBATEK (voir BIOS_IRQ_DISPATCH).
        for (offset, word) in BIOS_IRQ_DISPATCH {
            let start = *offset;
            if let Some(slot) = bios.get_mut(start..start + 4) {
                slot.copy_from_slice(&word.to_le_bytes());
            }
        }
        Self {
            bios,
            ewram: vec![0; EWRAM_SIZE],
            iwram: vec![0; IWRAM_SIZE],
            io: vec![0; IO_SIZE],
            palette: vec![0; PALETTE_SIZE],
            vram: vec![0; VRAM_SIZE],
            oam: vec![0; OAM_SIZE],
            rom: Vec::new(),
            sram: vec![0; SRAM_SIZE],
            scheduler: Scheduler::new(),
            hblank_index: 0,
            vblank_emitted: false,
            frame_base: 0,
            pending: Vec::new(),
            last_line: 0,
            keys: 0,
            timer_reload: [0; 4],
            timer_fraction: [0; 4],
            timer_recharge_pending: [false; 4],
            in_instruction: false,
            pre_ticked: 0,
            dma_bus: 0,
            dma: std::array::from_fn(|_| DmaState::default()),
            dma_service: None,
            open_bus: 0,
            audio_writes: VecDeque::with_capacity(CAPACITE_MIROIRS_AUDIO),
            audio_byte_addr: None,
            // Aucun transfert SIO en cours au démarrage (S2-24).
            sio_token: None,
            // Latence de dispatch IRQ (S2-18 lot A) : aucun événement
            // programmé, aucun réveil dû au démarrage.
            irq_deadline: None,
            irq_wake: false,
            // Protection BIOS (GBATEK, ADR-004 §2) : pas de SWI ni de
            // sortie de région exécutée au démarrage → 0 (iso mGBA).
            bios_prefetch: 0,
            bios_exec: false,
            access_cycles: 0,
            access_depth: 0,
            speculative: false,
            exec_pc: 0,
            exec_thumb: false,
            last_exec: None,
            last_prefetched_pc: 0,
            access_stall: false,
            access_stall_lecture: false,
            fenetres: Vec::new(),
        }
    }

    /// Demi-mot I/O brut (sans masque de lecture), pour les registres SIO
    /// dont la valeur lue dépend du mode courant.
    fn io_half(&self, offset: usize) -> u16 {
        let low = u16::from(self.io.get(offset).copied().unwrap_or(0));
        let high = u16::from(self.io.get(offset + 1).copied().unwrap_or(0));
        low | (high << 8)
    }

    /// Écrit un demi-mot I/O brut (sans passer par `write8` : évite toute
    /// récursion depuis l'enveloppe d'écriture demi-mot).
    fn set_io_half(&mut self, offset: usize, value: u16) {
        let [low, high] = value.to_le_bytes();
        if let Some(slot) = self.io.get_mut(offset) {
            *slot = low;
        }
        if let Some(slot) = self.io.get_mut(offset + 1) {
            *slot = high;
        }
    }

    /// Registres SIO dont l'écriture est traitée par demi-mot complet
    /// (GBATEK + mGBA `io.c` : `GBAIOWrite8` reconstruit le demi-mot avant
    /// `GBAIOWrite`). `KEYINPUT` (0x130) est exclu : lecture seule.
    fn est_registre_sio(offset: usize) -> bool {
        (SIO_BASE..=SIO_END).contains(&offset)
            && !matches!(
                offset,
                0x12C | 0x12E | 0x130 | 0x132 | 0x138 | 0x13A | 0x13C | 0x13E
            )
    }

    /// Mode courant (voir [`SioMode`]) — dérivé des bits de mode bruts de
    /// `SIOCNT`/`RCNT`, exactement comme mGBA `_switchMode`.
    fn sio_mode(&self) -> SioMode {
        let siocnt = self.io_half(SIOCNT_OFFSET);
        let rcnt = self.io_half(RCNT_OFFSET);
        let brut = ((rcnt & 0xC000) | (siocnt & 0x3000)) >> 12;
        let mode = if brut < 8 { brut & 3 } else { brut & 0xC };
        match mode {
            0 => SioMode::Normal8,
            1 => SioMode::Normal32,
            2 => SioMode::Multi,
            3 => SioMode::Uart,
            8 => SioMode::Gpio,
            _ => SioMode::Joybus,
        }
    }

    /// Lecture d'un registre SIO piloté par le mode : `SIOCNT` et `RCNT`
    /// (mGBA `io.c` L820-822 renvoie `sio.siocnt` / `sio.rcnt`, pas `io[]`).
    fn sio_read_half(&self, offset: usize) -> u16 {
        match offset {
            SIOCNT_OFFSET => {
                let brut = self.io_half(SIOCNT_OFFSET) & SIOCNT_WRITE_MASK;
                let masque = if self.sio_mode() == SioMode::Uart {
                    SIOCNT_UART_READ_MASK
                } else {
                    SIOCNT_READ_MASK
                };
                (brut & masque) | SIOCNT_READ_IDLE
            }
            RCNT_OFFSET => {
                let brut = self.io_half(RCNT_OFFSET) & RCNT_WRITE_MASK;
                let masque = match self.sio_mode() {
                    SioMode::Normal8 | SioMode::Normal32 => RCNT_NORMAL_READ_MASK,
                    SioMode::Joybus => RCNT_JOYBUS_READ_MASK,
                    _ => RCNT_WRITE_MASK,
                };
                brut & masque
            }
            _ => self.io_half(offset),
        }
    }

    /// Écriture d'un registre SIO (demi-mot complet).
    ///
    /// Les **masques d'écriture** viennent de `GBAIOWrite` (`io.c` L479-485)
    /// et le **mode courant** est recalculé depuis `SIOCNT`/`RCNT` comme
    /// `_switchMode` (`sio.c` L40-67), avant tout routage. Le **routage des
    /// registres de données** suit `GBASIOWriteRegister` (`sio.c` L241-355) :
    /// aucun pilote extérieur n'étant connecté, un registre non valide dans
    /// le mode courant conserve sa valeur. Les **valeurs de lecture** de
    /// `SIOCNT`/`RCNT` (bits SI/SO tirés au haut, bits non implantés à 0)
    /// sont vérifiées séparément par l'oracle `sio-read.c` dans
    /// [`Self::sio_read_half`] (finding LOW resté ouvert en W6) : une
    /// écriture acceptée ne doit jamais contredire ce masque de lecture.
    fn sio_write_half(&mut self, offset: usize, value: u16) {
        match offset {
            SIOCNT_OFFSET => {
                let precedent = self.io_half(SIOCNT_OFFSET);
                let value = value & SIOCNT_WRITE_MASK;
                self.set_io_half(SIOCNT_OFFSET, value);
                // mGBA `GBASIOWriteSIOCNT` (`sio.c` L213-214) : seul le front
                // montant 0→1 de `Start` lance un transfert Normal8/Normal32.
                // En Multi, sans liaison physique, aucun transfert n'achève :
                // ni registre de données modifié, ni IRQ bit 7 levée. Le
                // réveil des quatre scénarios `sio-timing.c` L26-L29 vient
                // uniquement du garde Timer1 (recharge FFFEh, cascade TM0,
                // IRQ bit 4) : 2 débordements de TM0 = 2 × 0x10000 cycles
                // après l'armement, levée et dispatch à +7 par le chemin
                // générique des timers — aucune reconnaissance de ROM,
                // d'adresse d'exécution ni de touche ici.
                if value & SIOCNT_START != 0
                    && precedent & SIOCNT_START == 0
                    && matches!(self.sio_mode(), SioMode::Normal8 | SioMode::Normal32)
                {
                    self.sio_arme_transfert();
                }
            }
            RCNT_OFFSET => self.set_io_half(RCNT_OFFSET, value & RCNT_WRITE_MASK),
            JOYCNT_OFFSET => {
                // mGBA `GBASIOWriteRegister` : bit 6 toujours haut, bits 0-2
                // effacés par écriture « 1 pour effacer ».
                let old = self.io_half(JOYCNT_OFFSET);
                let new = (value & 0x0040) | (old & !(value & 0x0007) & !0x0040);
                self.set_io_half(JOYCNT_OFFSET, new);
            }
            // Réserves SIO et registres JOYBUS sans pilote connecté : aucune
            // écriture n'est retenue (oracle `sio-read.c`, 6 modes × 15 cas).
            0x136 | 0x142 | 0x150 | 0x152 | 0x154 | 0x156 | 0x15A => {}
            _ => {
                let mode = self.sio_mode();
                let valide = match offset {
                    0x120 | 0x122 => mode == SioMode::Normal32,
                    0x12A => matches!(
                        mode,
                        SioMode::Normal8
                            | SioMode::Normal32
                            | SioMode::Multi
                            | SioMode::Gpio
                            | SioMode::Joybus
                    ),
                    _ => false,
                };
                if valide {
                    self.set_io_half(offset, value);
                }
            }
        }
    }

    /// `GBASIOTransferCycles` (mGBA `sio.c` L351-366) : un transfert Normal
    /// dure `8`/`32` bits × `MASTER_CLOCK_HZ` / ((horloge interne ? 2048 :
    /// 256) × 1024). Le diviseur est le **bit 1** de `SIOCNT` (`InternalSc`),
    /// pas la baudrate Multi. Comme `_startTransfer` (`sio.c` L142-154),
    /// l'échéance précédente est déscheduleée avant d'armer la nouvelle.
    fn sio_arme_transfert(&mut self) {
        if let Some(token) = self.sio_token.take() {
            let _ = self.scheduler.cancel(token);
        }
        let siocnt = self.io_half(SIOCNT_OFFSET);
        let bits: u64 = if self.sio_mode() == SioMode::Normal32 {
            32
        } else {
            8
        };
        let diviseur: u64 = if siocnt & SIOCNT_INTERNAL_SC != 0 {
            2048
        } else {
            256
        };
        let cycles = bits * MASTER_CLOCK_HZ / (diviseur * 1024);
        let token = self.scheduler.schedule(cycles, Event::SioComplete);
        self.sio_token = Some(token);
    }

    /// `GBASIONormal8FinishTransfer` / `GBASIONormal32FinishTransfer`
    /// (mGBA `sio.c` L391-405) : `Start` est effacé puis, si le bit `Irq` est
    /// posé, `GBARaiseIRQ(..., GBA_IRQ_SIO, cyclesLate)` lève `IF` bit 7 avec
    /// la latence matérielle `+7` appliquée par
    /// [`Self::set_interrupt_flag_at`]. Sans pilote connecté, les registres
    /// de données gardent leur valeur courante.
    ///
    /// **Réveil de l'attente (S2-25)** : `sio-timing.c` L79 exécute
    /// `swi 0x20000` = `Halt` (SWI 0x02, GBATEK « BIOS Functions »). mGBA
    /// `GBATestIRQ` (`gba.c` L591-597) programme `irqEvent` à `at + 7` et
    /// `_triggerIRQ` (`gba.c` L1035-1047) n'y pose `halted = 0` puis ne
    /// re-teste `IE & IF` qu'à cette échéance. [`Self::set_interrupt_flag_at`]
    /// lève donc `IF` bit 7 à `at` **et arme l'échéance `at + 7`** comme toute
    /// levée matérielle ; le bus ne consomme rien ici — l'échéance sonne
    /// naturellement dans `advance_time`, sans voler celle d'une autre source.
    /// [`Bus::wake_dispatchable`] / [`Bus::irq_dispatchable`] restent faux
    /// jusqu'à `at + 7` (contrat T8).
    fn sio_acheve_transfert(&mut self, at: CycleCount) {
        self.sio_token = None;
        let siocnt = self.io_half(SIOCNT_OFFSET);
        self.set_io_half(SIOCNT_OFFSET, siocnt & !SIOCNT_START);
        if siocnt & SIOCNT_IRQ != 0 {
            self.set_interrupt_flag_at(IRQ_SIO_BIT, at);
        }
    }

    /// Compteur courant du Timer `index` (TMxCNT_L en lecture).
    fn timer_counter(&self, index: usize) -> u16 {
        let offset = TIMER_BASE + index * 4;
        let low = u16::from(self.io.get(offset).copied().unwrap_or(0));
        let high = u16::from(self.io.get(offset + 1).copied().unwrap_or(0));
        low | (high << 8)
    }

    /// Offset d'un `TMxCNT_L` (`0x0400_0100 + 4n`, octets pair et impair) —
    /// GBATEK « Timers ». Test sans effet de bord, partagé par l'accesseur pur
    /// ADR-010 et par le chemin de lecture.
    fn est_offset_compteur_timer(offset: usize) -> bool {
        matches!(
            offset,
            0x100 | 0x101 | 0x104 | 0x105 | 0x108 | 0x109 | 0x10C | 0x10D
        )
    }

    /// L'adresse désigne-t-elle un `TMxCNT_L` ? (GBATEK « Timers ».)
    fn est_compteur_timer(addr: u32) -> bool {
        match Self::locate(addr) {
            Some((Region::Io, offset)) => Self::est_offset_compteur_timer(offset),
            _ => false,
        }
    }

    /// Cycles **déjà écoulés** dans l'instruction courante au point où un
    /// `TMxCNT_L` est lu (W11 / S5-04, ADR-010) : `S(fetch) + (N − S)`, ou
    /// `S(fetch) − 1` quand le prefetch ROM est actif — exactement la
    /// dérivation du contrat W10 (`tests/mem_sio_timing.rs`), sans les
    /// `1N + 1I` facturés une seule fois par [`Bus::take_access_cycles`].
    ///
    /// **Fonction pure** : `&self`, aucun appel au `Scheduler`, aucun
    /// `advance_time`, aucune mutation de `pre_ticked`, de registre, de
    /// drapeau IRQ ou d'échéance. Hors fenêtre d'instruction (ou pendant un
    /// pré-fetch spéculatif), aucun cycle intra-instruction n'est à attribuer.
    fn cycles_lecture_compteur(&self, addr: u32) -> u64 {
        if !self.in_instruction || self.speculative || !Self::est_compteur_timer(addr) {
            return 0;
        }
        let (n16, s16, n32, s32) = self.region_waits(self.exec_pc);
        let fetch = if self.exec_thumb { s16 } else { s32 };
        if self.prefetch_enabled() && self.exec_pc >> 24 >= ROM_REGION {
            fetch.saturating_sub(1)
        } else {
            let penalty = if self.exec_thumb {
                n16.saturating_sub(s16)
            } else {
                n32.saturating_sub(s32)
            };
            fetch.saturating_add(penalty)
        }
    }

    /// Valeur **projetée** d'un `TMxCNT_L` après `ecoules` cycles, sans effet
    /// de bord observable (W11 / S2-27). Miroir pur de
    /// [`Self::update_timers`] : préscaleur **absolu** (phase `timer_fraction`
    /// alignée sur les frontières), cascade (un enfant avance sur les
    /// débordements du parent) et repli à `0x1_0000` avec recharge — la valeur
    /// finale est identique à celle qu'aurait produite un `advance_time` du
    /// même chunk, mais **sans** écrire dans `io`, `timer_fraction`,
    /// `timer_recharge_pending`, `IF`, `IE` ni dans les échéances.
    ///
    /// Un front d'`enable` survenu pendant l'instruction arme
    /// `timer_recharge_pending` : comme dans `update_timers`, ce timer est
    /// exclu du chunk — le tick de fin d'instruction consomme l'armement.
    /// Un front **descendant** est appliqué dès l'écriture de `TMxCNT_H`
    /// (mGBA `GBATimerWriteTMCNT_HI` : `GBATimerUpdateRegister` est appelé
    /// AVANT les flags, à l'horodatage de l'écriture) : la projection lit
    /// donc `enable = 0` et gèle compteur, IRQ et cascade, exactement comme
    /// `update_timers` sur le chunk de fin d'instruction.
    fn counter_projected(&self, index: usize, cycles: u64) -> u16 {
        let maintenant = self.scheduler.now();
        let mut avances: [Option<AvanceTimer>; 4] = [None, None, None, None];
        let mut compteurs = [0_u16; 4];
        for i in 0..4 {
            let control = self.io.get(TIMER_BASE + i * 4 + 2).copied().unwrap_or(0);
            let counter = u64::from(self.timer_counter(i));
            let reload = u64::from(self.timer_reload[i]);
            if control & TIMER_ENABLE == 0
                || self.timer_recharge_pending.get(i).copied().unwrap_or(true)
            {
                compteurs[i] = u16::try_from(counter & 0xFFFF).unwrap_or(0);
                continue;
            }

            // Mêmes dérivations que `update_timers` (S2-16b) : en cascade,
            // le premier incrément et la période viennent du parent ; sinon
            // ils viennent du préscaleur absolu du timer.
            let (increments, premier_increment, periode) = if control & TIMER_CASCADE != 0 {
                if i == 0 {
                    (0_u64, 0_u64, 1_u64)
                } else {
                    match avances.get(i - 1).copied().flatten() {
                        Some(parent) if parent.overflows > 0 => {
                            let premier = parent
                                .premier
                                .map(|at| at.saturating_sub(maintenant))
                                .unwrap_or(0);
                            (parent.overflows, premier, parent.periode.max(1))
                        }
                        _ => (0, 0, 1),
                    }
                }
            } else {
                let prescaler = Self::timer_prescaler(control);
                let fraction = self.timer_fraction[i] % prescaler;
                let premier = if fraction == 0 {
                    prescaler
                } else {
                    prescaler - fraction
                };
                let increments = if cycles >= premier {
                    1 + (cycles - premier) / prescaler
                } else {
                    0
                };
                (increments, premier, prescaler)
            };

            let until_overflow = 0x1_0000_u64 - counter;
            let (final_counter, overflows, periode_overflow) = if increments < until_overflow {
                (counter + increments, 0_u64, 0_u64)
            } else {
                let restants = increments.saturating_sub(until_overflow);
                let periode_inc = 0x1_0000_u64 - reload; // >= 1
                (
                    reload.saturating_add(restants % periode_inc),
                    1_u64.saturating_add(restants / periode_inc),
                    periode_inc.saturating_mul(periode),
                )
            };
            compteurs[i] = u16::try_from(final_counter & 0xFFFF).unwrap_or(0);
            let premier_overflow = premier_increment
                .saturating_add(until_overflow.saturating_sub(1).saturating_mul(periode));
            avances[i] = Some(AvanceTimer {
                overflows,
                premier: (overflows > 0).then(|| maintenant.saturating_add(premier_overflow)),
                periode: periode_overflow,
            });
        }
        compteurs.get(index).copied().unwrap_or(0)
    }

    /// Écrit le compteur courant du Timer `index`.
    fn set_timer_counter(&mut self, index: usize, value: u16) {
        let offset = TIMER_BASE + index * 4;
        let bytes = value.to_le_bytes();
        if let Some(slot) = self.io.get_mut(offset) {
            *slot = bytes[0];
        }
        if let Some(slot) = self.io.get_mut(offset + 1) {
            *slot = bytes[1];
        }
    }

    /// Diviseur du préscaleur sélectionné par `TMxCNT_H` bits 0-1
    /// (GBATEK « Timers » : 0 = /1, 1 = /64, 2 = /256, 3 = /1024).
    fn timer_prescaler(control: u8) -> u64 {
        match control & TIMER_PRESCALER_MASK {
            0 => 1,
            1 => 64,
            2 => 256,
            _ => 1024,
        }
    }

    /// Écriture d'un octet d'un registre Timer (S2-06) :
    /// - `TMxCNT_L` (slots 0/1) : valeur de RECHARGE par octet ;
    /// - `TMxCNT_H` (slot 4) : contrôle ; un front montant d'`enable`
    ///   recharge le compteur (GBATEK).
    fn write_timer(&mut self, offset: usize, value: u8) {
        // Carte GBATEK : 4 Timers de 4 octets — `TMxCNT_L` (within 0-1)
        // = recharge, `TMxCNT_H` (within 2-3) = contrôle (byte bas) et
        // bits inutilisés (byte haut).
        let slot = offset - TIMER_BASE;
        let index = slot / 4;
        let within = slot % 4;
        if index > 3 {
            return;
        }
        match within {
            0 | 1 => {
                let current = self.timer_reload[index];
                let updated = if within == 0 {
                    (current & 0xFF00) | u16::from(value)
                } else {
                    (current & 0x00FF) | (u16::from(value) << 8)
                };
                self.timer_reload[index] = updated;
            }
            2 => {
                // L'écriture de `TMxCNT_H` est horodatée au DÉBUT de
                // l'instruction (mGBA `DEFINE_INSTRUCTION_ARM` / Thumb : le
                // BODY écrit avant `cpu->cycles += currentCycles`). Le
                // compteur est déjà à jour jusqu'à cet horodatage, donc
                // `GBATimerUpdateRegister` n'a rien à rattraper : le nouveau
                // contrôle s'applique immédiatement. Un front descendant
                // gèle ainsi compteur, `IF` et cascade pour tout le chunk de
                // l'instruction en cours (W13 D1/D2/D3).
                let control_offset = TIMER_BASE + index * 4 + 2;
                let previous = self.io.get(control_offset).copied().unwrap_or(0);
                if let Some(slot) = self.io.get_mut(control_offset) {
                    *slot = value;
                }
                if value & TIMER_ENABLE != 0 && previous & TIMER_ENABLE == 0 {
                    // **Alignement absolu du préscaleur** (S2-16b, mGBA
                    // `GBATimerUpdateRegister` : `currentTime &= ~tickMask`) :
                    // à l'activation, la phase est l'écart au dernier front
                    // absolu du préscaleur, pas 0. G3 : une activation à
                    // now = 5 en /64 incrémente à la frontière **64** (phase
                    // 5 ⇒ premier incrément à 59), pas à 69.
                    //
                    // **Pendant une instruction, cette phase est provisoire**
                    // (finding A, audit PR #53) : `scheduler.now()` vaut alors
                    // le DÉBUT de l'instruction, alors que l'écriture en est
                    // le dernier temps. [`MemoryMap::update_timers`] la
                    // recalcule sur la fin (`now % prescaler`) en consommant
                    // `timer_recharge_pending`. Hors instruction (harnais),
                    // la valeur posée ici est définitive (G3).
                    let prescaler = Self::timer_prescaler(value);
                    self.timer_fraction[index] = if value & TIMER_CASCADE != 0 {
                        // Cascade : la phase est portée par le parent.
                        0
                    } else {
                        self.scheduler.now() % prescaler
                    };
                    self.set_timer_counter(index, self.timer_reload[index]);
                    // Granularité intra-instruction (S2-16) : l'écriture est
                    // le dernier temps de son instruction (GBATEK) — mémorise
                    // que le tick qui suit ne doit PAS avancer ce timer
                    // (sinon le coût de l'instruction d'écriture serait
                    // pré-compté après la recharge — C1/C3). Écriture hors
                    // instruction (harnais) : le tick suivant avance
                    // normalement (C2).
                    if self.in_instruction {
                        self.timer_recharge_pending[index] = true;
                    }
                }
            }
            _ => {
                if let Some(slot) = self.io.get_mut(offset) {
                    *slot = value;
                }
            }
        }
    }

    /// **Pont audio (S4-08, ADR-007 ; extension W13)** : dépose un miroir de
    /// l'écriture I/O qui vient d'avoir lieu dans `04000100h-0400010Fh` (les
    /// 4 timers), `SOUND1CNT_L/H/X` (`04000060h/62h/64h`) ou les données
    /// Direct Sound FIFO A/B (`040000A0h`/`040000A4h`).
    ///
    /// `addr` est l'adresse **canonique du demi-mot** (bit 0 masqué par
    /// l'appelant) : les écritures octet par octet sont ainsi coalescées en
    /// une seule notification, avec la valeur complète lue dans l'état I/O
    /// **après** l'écriture — `TMxCNT_L` vit dans [`Self::timer_reload`] (et
    /// non dans `io`, qui porte le compteur), les autres registres dans `io`.
    /// Le miroir n'appelle ni le `Scheduler`, ni [`Self::advance_time`] : ni
    /// cycle, ni compteur de timer, ni waitstate ne sont modifiés. Les accès
    /// DMA passent par les mêmes enveloppes d'écriture (fenêtre spéculative)
    /// et sont donc notifiés exactement comme les accès CPU.
    fn note_audio_io_write(&mut self, addr: u32, octet: bool) {
        let Some((Region::Io, offset)) = Self::locate(addr) else {
            return;
        };
        let base = offset & !1;
        let timer = (TIMER_BASE..TIMER_BASE + 0x10).contains(&base);
        let son = (SOUND1CNT_BASE..=SOUND1CNT_X_OFFSET).contains(&base)
            || matches!(
                base,
                FIFO_A_OFFSET | FIFO_A_HI_OFFSET | FIFO_B_OFFSET | FIFO_B_HI_OFFSET
            );
        if !timer && !son {
            return;
        }
        let index = base.saturating_sub(TIMER_BASE) / 4;
        let value = if timer && (base - TIMER_BASE) % 4 == 0 {
            self.timer_reload.get(index).copied().unwrap_or(0)
        } else {
            self.io_half(base)
        };
        let canonique = 0x0400_0000_u32 | u32::try_from(base).unwrap_or(0);
        // Coalescence des accès octet : le second octet d'un même demi-mot
        // remplace le miroir provisoire posé par le premier, avec la valeur
        // complète désormais visible dans l'état I/O. Un accès 16/32 bits
        // clôt la paire et garde son propre miroir.
        if octet && self.audio_byte_addr == Some(canonique) {
            if let Some(dernier) = self.audio_writes.back_mut() {
                if dernier.addr == canonique {
                    *dernier = AudioRegisterWrite::new(canonique, value);
                    self.audio_byte_addr = None;
                    return;
                }
            }
        }
        if !octet {
            self.audio_byte_addr = None;
        }
        self.note_audio_write(AudioRegisterWrite::new(canonique, value));
        self.audio_byte_addr = octet.then_some(canonique);
    }

    /// **Waitstates** de la région de `addr` — table GBATEK dans la forme
    /// mGBA (`waitstates*` : temps d'accès **− 1**) : `(N16, S16, N32,
    /// S32)`. WAITCNT pilote SRAM (bits 0-1) et les trois fenêtres
    /// GamePak (N bits 2-3/5-6/8-9, S bits 4/7/10) ; EWRAM = 2/2/5/5
    /// (mGBA `GBAAdjustEWRAMWaitstates`, défaut GBATEK 3/6) ; interne et
    /// inutilisé = 0.
    fn region_waits(&self, addr: u32) -> (u64, u64, u64, u64) {
        const N: [u64; 4] = [4, 3, 2, 8]; // GBATEK WAITCNT « 4,3,2,8 »
        let waitcnt = u16::from(self.io.get(WAITCNT_OFFSET).copied().unwrap_or(0))
            | (u16::from(self.io.get(WAITCNT_OFFSET + 1).copied().unwrap_or(0)) << 8);
        match addr >> 24 {
            0x02 => (2, 2, 5, 5), // EWRAM : 16 = 3 clks, 32 = 6 clks
            0x08 | 0x09 => {
                let n = N[usize::from((waitcnt >> 2) & 3)];
                let s16 = if waitcnt & 0x0010 != 0 { 1 } else { 2 };
                (n, s16, n + 1 + s16, 2 * s16 + 1)
            }
            0x0A | 0x0B => {
                let n = N[usize::from((waitcnt >> 5) & 3)];
                let s16 = if waitcnt & 0x0080 != 0 { 1 } else { 4 };
                (n, s16, n + 1 + s16, 2 * s16 + 1)
            }
            0x0C | 0x0D => {
                let n = N[usize::from((waitcnt >> 8) & 3)];
                let s16 = if waitcnt & 0x0400 != 0 { 1 } else { 8 };
                (n, s16, n + 1 + s16, 2 * s16 + 1)
            }
            0x0E | 0x0F => {
                let w = N[usize::from(waitcnt & 3)];
                (w, w, 2 * w + 1, 2 * w + 1) // SRAM : bus 8 bits
            }
            _ => (0, 0, 0, 0), // BIOS/IWRAM/IO/palette/VRAM/OAM/inutilisé
        }
    }

    /// Bit 14 de WAITCNT (GBATEK « Game Pak Prefetch Buffer »).
    fn prefetch_enabled(&self) -> bool {
        self.io.get(WAITCNT_OFFSET + 1).copied().unwrap_or(0) & 0x40 != 0
    }

    /// Comptabilise un accès **de données** au compteur de l'instruction
    /// (mGBA : charge `N + 2`, écriture `N + 1`) — seul le plus externe
    /// des appels imbriqués compte (`access_depth`).
    fn note_access(&mut self, addr: u32, bytes: u32, write: bool) {
        let (n16, _, n32, _) = self.region_waits(addr);
        let n = if bytes == 4 { n32 } else { n16 };
        let extra = if write { 1 } else { 2 };
        self.access_cycles = self.access_cycles.saturating_add(n + extra);
        // Condition `address < GBA_BASE_ROM0` de mGBA : seuls les accès
        // vers les mémoires internes bénéficient du remplissage du buffer
        // de prefetch (les lectures de données en ROM, elles, non).
        if addr < ROM_BASE {
            self.access_stall = true;
            // La nature de l'accès est mémorisée avec l'armement : c'est
            // elle qui décide, en Thumb à `S = 1`, si le cycle de
            // contribution bus manquant est dû (lecture) ou non (écriture).
            self.access_stall_lecture = !write;
        }
    }

    // ---- Corps des accès (appelés par les enveloppes du trait) ----

    fn read8_body(&mut self, addr: u32) -> u8 {
        if self.dma_bus_visible(addr) {
            return u8::try_from((self.dma_bus >> ((addr & 3) * 8)) & 0xFF).unwrap_or(0);
        }
        match Self::locate(addr) {
            // DISPSTAT réel (S2-08) : drapeaux VBlank/HBlank/VCount calculés
            // depuis l'horloge — remplace le hack temporaire de l'ADR-003.
            Some((Region::Io, DISPSTAT_OFFSET)) => self.read_dispstat_low(),
            // VCOUNT : scanline courant, lecture seule.
            Some((Region::Io, VCOUNT_OFFSET)) => self.vcount(),
            // KEYINPUT : état du clavier (GBATEK « R », 10 bits actifs à 0).
            Some((Region::Io, KEYINPUT_OFFSET)) => self.keyinput_le()[0],
            Some((Region::Io, KEYINPUT_HIGH)) => self.keyinput_le()[1],
            // Fenêtre I/O : classement lecture (masque / *write-only* /
            // zone inutilisée → open bus — ADR-004 §2, suite io-read).
            Some((Region::Io, offset)) => self.io_read8(offset),
            Some((Region::Rom, offset)) => match self.rom.get(offset) {
                Some(byte) => *byte,
                // Hors bornes : bus cartouche — `(adresse >> 1)` par lane
                // (GBATEK/suite « ROM out-of-bounds load », mGBA `LOAD_CART`)
                // et non 0.
                None => oob_rom_byte(addr),
            },
            // Protection BIOS (GBATEK « BIOS Readonly Memory », ADR-004
            // §2) : hors exécution, la région BIOS restitue le **dernier
            // opcode fetché** isolé par lane selon l'adresse (mGBA
            // `GBALoad8` : `biosPrefetch >> ((addr & 3) * 8)`) — les
            // lectures 16/32 bits s'assemblent par ce chemin. Dans la
            // région `>= 4000h` (slot BIOS hors image), comportement
            // inchangé : `is_unused` du CPU intercepte les accès données.
            Some((Region::Bios, _)) if !self.bios_exec => {
                if addr < u32::try_from(BIOS_SIZE).unwrap_or(u32::MAX) {
                    u8::try_from((self.bios_prefetch >> ((addr & 3) * 8)) & 0xFF).unwrap_or(0)
                } else {
                    // Au-delà des 16 Ko de BIOS, le slot n'est **pas** un
                    // miroir : mGBA `LOAD_BIOS` appelle `GBALoadBad`, dont la
                    // valeur est portée par le CPU (`prefetch[1]`) ou par le
                    // bus DMA (`dma_bus_visible` ci-dessus). Renvoyer 0 ici
                    // laisse le CPU retomber sur son pré-fetch au lieu de
                    // lire une image BIOS inexistante.
                    0
                }
            }
            Some((region, offset)) => self.slice_of(region).get(offset).copied().unwrap_or(0),
            None => 0,
        }
    }

    /// Valeur laissée sur le bus par une DMA récente pour une lecture CPU
    /// « bad » (GBATEK « Unpredictable Things », mGBA `GBALoadBad`,
    /// `memory.c` L447) : la condition matérielle est `PC − dmaPC == 4`
    /// en ARM (instruction suivant immédiatement le store d'enable).
    /// Hors de cette fenêtre, la lecture inutilisée rend 0 et le CPU
    /// retombe sur son pré-fetch (ADR-004 §2).
    fn dma_bus_visible(&self, addr: u32) -> bool {
        if Self::locate(addr).is_some() {
            return false;
        }
        let Some((at, pc)) = self.dma_service else {
            return false;
        };
        self.scheduler.now() >= at && self.exec_pc.wrapping_sub(pc) == 4
    }

    fn read16_body(&mut self, addr: u32) -> u16 {
        if self.dma_bus_visible(addr) {
            return u16::try_from(self.dma_bus & 0xFFFF).unwrap_or(0);
        }
        // Bus 8 bits du SRAM : l'octet de l'adresse EXACTE est DUPliqué
        // sur les deux lanes (GBATEK + mGBA `GBALoad8(as-given)` ;
        // suite.gba : 06100061h après LDRH à l'adresse impaire).
        if matches!(Self::locate(addr), Some((Region::Sram, _))) {
            let byte = self.read8(addr);
            return u16::from(byte) | (u16::from(byte) << 8);
        }
        // Autres régions : les transferts demi-mot sont alignés (GBATEK
        // « ARM CPU Memory Alignments ») — le bit 0 est ignoré.
        let base = addr & !1;
        let low = u16::from(self.read8(base));
        let high = u16::from(self.read8(base.wrapping_add(1)));
        low | (high << 8)
    }

    fn read32_body(&mut self, addr: u32) -> u32 {
        if self.dma_bus_visible(addr) {
            return self.dma_bus;
        }
        if matches!(Self::locate(addr), Some((Region::Sram, _))) {
            let byte = u32::from(self.read8(addr));
            return byte | (byte << 8) | (byte << 16) | (byte << 24);
        }
        // Autres régions : alignement forcé sur 4 (GBATEK) puis lecture
        // des deux demi-mots alignés.
        let base = addr & !3;
        let low = u32::from(self.read16(base));
        let high = u32::from(self.read16(base.wrapping_add(2)));
        low | (high << 16)
    }

    fn write8_body(&mut self, addr: u32, value: u8) {
        // DMA : SAD/DAD/CNT écrits octet à octet ; CNT_H déclenche le mode
        // immédiat (S2-05).
        if let Some((Region::Io, offset)) = Self::locate(addr) {
            // KEYINPUT : registre en **lecture seule** (GBATEK « R ») —
            // une écriture ne doit pas altérer l'état injecté (S2-10).
            if offset == KEYINPUT_OFFSET || offset == KEYINPUT_HIGH {
                return;
            }
            if (DMA_BASE..DMA_BASE + 4 * DMA_STRIDE).contains(&offset) {
                let within = (offset - DMA_BASE) % DMA_STRIDE;
                if within == 10 || within == 11 {
                    self.write_dma_control(offset, value);
                } else if let Some(slot) = self.io.get_mut(offset) {
                    *slot = value;
                }
                return;
            }
        }
        // SIO : un accès octet est un read-modify-write du demi-mot complet
        // (mGBA `GBAIOWrite8`, `io.c` L672-674) avant masquage et routage.
        if let Some((Region::Io, offset)) = Self::locate(addr) {
            let base = offset & !1;
            if Self::est_registre_sio(base) {
                let old = self.io_half(base);
                let value16 = if offset & 1 == 0 {
                    (old & 0xFF00) | u16::from(value)
                } else {
                    (old & 0x00FF) | (u16::from(value) << 8)
                };
                self.sio_write_half(base, value16);
                return;
            }
        }
        // Timers : recharge (TMxCNT_L) et contrôle (TMxCNT_H) par octet.
        if let Some((Region::Io, offset)) = Self::locate(addr) {
            if (TIMER_BASE..TIMER_BASE + 0x20).contains(&offset) {
                self.write_timer(offset, value);
                return;
            }
        }
        // DISPSTAT : bits 0..2 en lecture seule ; VCOUNT : lecture seule (S2-08).
        if let Some((Region::Io, offset)) = Self::locate(addr) {
            if offset == DISPSTAT_OFFSET {
                if let Some(slot) = self.io.get_mut(DISPSTAT_OFFSET) {
                    *slot = value & !DISPSTAT_HARDWARE_BITS;
                }
                return;
            }
            if offset == VCOUNT_OFFSET {
                return;
            }
        }
        // IF : écriture « 1 pour effacer » (GBATEK).
        if let Some((Region::Io, offset)) = Self::locate(addr) {
            if offset == IF_OFFSET || offset == IF_OFFSET + 1 {
                if let Some(slot) = self.io.get_mut(offset) {
                    *slot &= !value;
                }
                return;
            }
        }
        match Self::locate(addr) {
            // BIOS = ROM système : écritures ignorées (GBATEK) ; GamePak
            // ROM : Write « - » (GBATEK « Bus-Width and Access Widths ») —
            // le chargement d'image passe par `Bus::load_rom` (contrat) et
            // les cartouches Flash réintroduiront leur protocole d'écriture
            // dans un ticket save dédié.
            Some((Region::Bios | Region::Rom, _)) => {}
            // GBATEK « Bus-Width » : palette et VRAM BG dupliquent l'octet
            // sur le demi-mot ; OBJ VRAM et OAM ignorent l'octet (écritures
            // 16/32 bits uniquement) — attentes suite.gba « VRAM store »
            // (0xD8D8) et « VRAM OBJ store »/« OAM store » (valeur ancienne).
            Some((Region::Palette, offset)) => {
                self.write_byte_duplicated(Region::Palette, offset, value);
            }
            Some((Region::Vram, offset)) => {
                if offset < OBJ_VRAM_START {
                    self.write_byte_duplicated(Region::Vram, offset, value);
                }
                // OBJ VRAM : l'octet est ignoré.
            }
            Some((Region::Oam, _)) => {
                // OAM : l'octet est ignoré.
            }
            Some((region, offset)) => {
                if let Some(slot) = self.slice_of(region).get_mut(offset) {
                    *slot = value;
                }
            }
            None => {}
        }
    }

    fn write16_body(&mut self, addr: u32, value: u16) {
        // IF : écriture « 1 pour effacer » (GBATEK).
        if let Some((Region::Io, offset)) = Self::locate(addr) {
            if offset == IF_OFFSET || offset == IF_OFFSET + 1 {
                let shift = (offset - IF_OFFSET) * 8;
                let mask = value << shift;
                if let Some(low) = self.io.get_mut(IF_OFFSET) {
                    *low &= !u8::try_from(mask & 0xFF).unwrap_or(0);
                }
                if let Some(high) = self.io.get_mut(IF_OFFSET + 1) {
                    *high &= !u8::try_from(mask >> 8).unwrap_or(0);
                }
                return;
            }
        }
        // SIO : masque d'écriture et routage par mode appliqués au demi-mot
        // entier — la décomposition en deux `write8` contournerait le routage
        // (registre invalide = valeur conservée).
        if let Some((Region::Io, offset)) = Self::locate(addr & !1) {
            if Self::est_registre_sio(offset) {
                self.sio_write_half(offset, value);
                return;
            }
        }
        if matches!(Self::locate(addr), Some((Region::Sram, _))) {
            // Bus 8 bits : l'adresse est utilisée TELLE QUE (bit 0 non
            // masqué sur un bus 8 bits) et seul l'octet de poids faible
            // est écrit — suite.gba : le STRH impair retombe sur l'octet
            // IMPAIR, laissant l'octet pair intact.
            self.write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
            return;
        }
        // Bus 16 bits (palette/VRAM/OAM) : alignement forcé (STRH) puis
        // demi-mot brut — la sémantique propre aux écritures OCTET vit
        // dans `write8` (GBATEK « Bus-Width »).
        if let Some((region @ (Region::Palette | Region::Vram | Region::Oam), offset)) =
            Self::locate(addr)
        {
            self.write_half_raw(region, offset & !1, value);
            return;
        }
        // Autres régions : alignement forcé du demi-mot (GBATEK « Mis-aligned
        // STRH (forced align) », quirk ref n°407).
        let base = addr & !1;
        self.write8(base, u8::try_from(value & 0xFF).unwrap_or(0));
        self.write8(base.wrapping_add(1), u8::try_from(value >> 8).unwrap_or(0));
    }

    fn write32_body(&mut self, addr: u32, value: u32) {
        if matches!(Self::locate(addr), Some((Region::Sram, _))) {
            // Bus 8 bits : adresse TELLE QUE, octet de poids faible seul
            // (GBATEK — suite.gba : le STR impair écrit l'octet impair).
            self.write8(addr, u8::try_from(value & 0xFF).unwrap_or(0));
            return;
        }
        // Autres régions : alignement forcé sur 4 (GBATEK « Mis-aligned
        // STR (forced align) »).
        let base = addr & !3;
        self.write16(base, u16::try_from(value & 0xFFFF).unwrap_or(0));
        self.write16(
            base.wrapping_add(2),
            u16::try_from(value >> 16).unwrap_or(0),
        );
    }

    /// Avance les 4 Timers de `cycles` et calcule leurs débordements **O(1)**
    /// (S2-06, réécrit S2-16b ADR-004 §3 « Timers O(1) exacts »).
    ///
    /// Pour chaque Timer **dans l'ordre 0 → 3** (un parent cascade est donc
    /// toujours traité avant son enfant) :
    ///
    /// - **non-cascade** : premier incrément à
    ///   `(prescaler − fraction) % prescaler` (ou `prescaler` si
    ///   `fraction == 0`), période `prescaler` ;
    /// - **cascade** : premier incrément = premier débordement du parent,
    ///   période = période de débordement du parent (récursion) ;
    /// - **premier débordement** :
    ///   `premier_incrément + (0x1_0000 − compteur − 1) × période` ;
    /// - **période de débordement suivante** :
    ///   `(0x1_0000 − reload) × période`.
    ///
    /// Les valeurs finales (`timer_counter`, `timer_fraction`) sont
    /// **identiques** à l'ancienne simulation incrément par incrément, mais
    /// calculées sans boucle (un chunk de 65 536 incréments reste O(1)).
    /// Retourne les levées IRQ exactes du chunk — **le premier débordement
    /// de chaque Timer** (`at` absolu, bit `3 + n`) — que
    /// [`MemoryMap::advance_time`] fusionne avec les événements PPU.
    ///
    /// **Zéro allocation** (finding E, audit PR #53) : le flux tient dans un
    /// tableau **sur la pile** de 4 entrées (au plus un débordement levé par
    /// Timer) accompagné de son nombre d'entrées vivantes ; `advance_time`
    /// est le chemin chaud (une fois par instruction), il ne doit pas
    /// allouer de `Vec`.
    fn update_timers(
        &mut self,
        cycles: u64,
        chunk_start: CycleCount,
    ) -> ([(CycleCount, u8); 4], usize) {
        // Recharge en attente (S2-16, C1/C3) : le front montant d'`enable`
        // a rechargé le compteur pendant l'instruction — CE tick ne doit pas
        // l'avancer (l'écriture est le dernier temps de l'instruction).
        //
        // **Recalage de la phase sur la FIN d'instruction** (finding A,
        // audit PR #53) : `write_timer` n'a pu poser qu'une phase provisoire
        // à `scheduler.now()`, qui vaut encore le DÉBUT de l'instruction (le
        // temps n'avance qu'à ce tick final). Ici `now` **est** cette fin :
        // la phase absolue du préscaleur s'y recalcule (`now % prescaler`,
        // mGBA `GBATimerUpdateRegister` aligne sur les frontières absolues).
        // G6 : `STRH` d'activation à 33..42 en /64 ⇒ phase 42, premier
        // incrément à la frontière **64** (et non 73). En cascade la phase
        // reste portée par le parent (0), et hors instruction G3 n'est pas
        // concerné (`timer_recharge_pending` faux).
        let mut skip = [false; 4];
        for (index, pending) in self.timer_recharge_pending.iter_mut().enumerate() {
            if !*pending {
                continue;
            }
            *pending = false;
            let control = self
                .io
                .get(TIMER_BASE + index * 4 + 2)
                .copied()
                .unwrap_or(0);
            if control & TIMER_ENABLE != 0 && control & TIMER_CASCADE == 0 {
                self.timer_fraction[index] = self.scheduler.now() % Self::timer_prescaler(control);
            }
            if let Some(slot) = skip.get_mut(index) {
                *slot = true;
            }
        }

        // Le contrôle vient directement de `io` : une désactivation a déjà
        // été appliquée par `write_timer` à l'horodatage de l'écriture (début
        // de l'instruction, mGBA `GBATimerWriteTMCNT_HI`). Le compteur, `IF`
        // et la cascade sont donc figés pour ce chunk (W13 D1/D2/D3).
        let mut flux = [(0_u64, 0_u8); 4];
        let mut flux_len = 0_usize;
        if cycles == 0 {
            return (flux, flux_len);
        }

        let mut avances: [Option<AvanceTimer>; 4] = [None, None, None, None];
        for index in 0..4 {
            let control = self
                .io
                .get(TIMER_BASE + index * 4 + 2)
                .copied()
                .unwrap_or(0);
            if control & TIMER_ENABLE == 0 || skip.get(index).copied().unwrap_or(true) {
                continue;
            }

            let cascade = control & TIMER_CASCADE != 0;
            // `premier_incrément` et `periode` sont **relatifs au début du
            // chunk** ; en cascade ils viennent du parent.
            let (increments, premier_increment, periode) = if cascade {
                if index == 0 {
                    (0_u64, 0_u64, 1_u64)
                } else {
                    match avances.get(index - 1).copied().flatten() {
                        Some(parent) if parent.overflows > 0 => {
                            let premier = parent
                                .premier
                                .map(|at| at.saturating_sub(chunk_start))
                                .unwrap_or(0);
                            (parent.overflows, premier, parent.periode.max(1))
                        }
                        _ => (0, 0, 1),
                    }
                }
            } else {
                let prescaler = match control & TIMER_PRESCALER_MASK {
                    0 => 1,
                    1 => 64,
                    2 => 256,
                    _ => 1024,
                };
                // `fraction` est maintenue dans `0..prescaler` (phase
                // absolue depuis le dernier front du préscaleur).
                let fraction = self.timer_fraction[index] % prescaler;
                let premier = if fraction == 0 {
                    prescaler
                } else {
                    prescaler - fraction
                };
                let increments = if cycles >= premier {
                    1 + (cycles - premier) / prescaler
                } else {
                    0
                };
                self.timer_fraction[index] = (fraction + cycles) % prescaler;
                (increments, premier, prescaler)
            };
            if increments == 0 {
                continue;
            }

            let counter = u64::from(self.timer_counter(index));
            let reload = u64::from(self.timer_reload[index]);
            // Incréments nécessaires pour atteindre 0x1_0000 (≥ 1).
            let until_overflow = 0x1_0000_u64 - counter;

            let (final_counter, overflows, premier_overflow, periode_overflow) =
                if increments < until_overflow {
                    // Aucun débordement : le compteur avance linéairement.
                    (counter + increments, 0_u64, 0_u64, 0_u64)
                } else {
                    let restants = increments - until_overflow;
                    // Recharge : `reload` est rechargé, puis déborde à
                    // nouveau tous les `0x1_0000 − reload` incréments.
                    let periode_inc = 0x1_0000_u64 - reload; // ≥ 1
                    let overflows = 1 + restants / periode_inc;
                    let final_counter = reload + (restants % periode_inc);
                    let premier = premier_increment
                        .saturating_add((until_overflow - 1).saturating_mul(periode));
                    let periode_ov = periode_inc.saturating_mul(periode);
                    (final_counter, overflows, premier, periode_ov)
                };

            self.set_timer_counter(index, u16::try_from(final_counter & 0xFFFF).unwrap_or(0));

            let avance = AvanceTimer {
                overflows,
                premier: (overflows > 0).then(|| chunk_start.saturating_add(premier_overflow)),
                periode: periode_overflow,
            };
            if let (true, Some(premier)) =
                (overflows > 0 && control & TIMER_IRQ != 0, avance.premier)
            {
                // GBA : débordements Timer0..3 = IF bits 3..6. Seul le
                // PREMIER débordement du chunk arme l'échéance (`premier + 7`) ;
                // les suivants ont déjà latché `IF` sans repousser l'échéance.
                if let Some(slot) = flux.get_mut(flux_len) {
                    *slot = (premier, 3 + u8::try_from(index).unwrap_or(0));
                    flux_len += 1;
                }
            }
            if let Some(slot) = avances.get_mut(index) {
                *slot = Some(avance);
            }
        }
        (flux, flux_len)
    }

    /// Numéro de scanline courant (0..=227).
    fn vcount(&self) -> u8 {
        let pos = self.scheduler.now().saturating_sub(self.frame_base);
        let line = pos / CYCLES_PER_SCANLINE;
        u8::try_from(line.min(u64::from(SCANLINES_PER_FRAME) - 1)).unwrap_or(0)
    }

    /// Octet de poids faible de DISPSTAT (S2-08) : drapeaux matériels
    /// synthétisés depuis l'horloge + bits d'enregistrement (3..7).
    fn read_dispstat_low(&self) -> u8 {
        let stored = self.io.get(DISPSTAT_OFFSET).copied().unwrap_or(0) & !DISPSTAT_HARDWARE_BITS;
        let pos = self.scheduler.now().saturating_sub(self.frame_base);
        let line = pos / CYCLES_PER_SCANLINE;
        let line_pos = pos % CYCLES_PER_SCANLINE;

        let vblank =
            u8::from(line >= u64::from(VISIBLE_SCANLINES) && line < u64::from(SCANLINES_PER_FRAME));
        let hblank = u8::from(line_pos >= CYCLES_PER_SCANLINE - CYCLES_PER_HBLANK);
        let setting = self.io.get(DISPSTAT_OFFSET + 1).copied().unwrap_or(0);
        let vcount = u8::from(line == u64::from(setting) && line < u64::from(SCANLINES_PER_FRAME));

        stored | vblank | (hblank << 1) | (vcount << 2)
    }

    /// Ordonnanceur partagé (lecture seule).
    /// Registre `KEYINPUT` en deux octets (octet bas à l'offset 0x130).
    fn keyinput_le(&self) -> [u8; 2] {
        self.keyinput().to_le_bytes()
    }

    /// Injecte l'état du clavier (ticket S2-10).
    ///
    /// `pressed` est un masque **actif à haut** (bit *i* = touche *i*
    /// pressée, cf. [`KEY_A`]…[`KEY_L`]), contrairement au registre
    /// matériel `KEYINPUT` qui est actif à bas. Les bits 10..15 ne sont pas
    /// utilisés (GBATEK) et sont masqués.
    pub fn set_keys(&mut self, pressed: u16) {
        self.keys = pressed & KEYINPUT_MASK;
    }

    /// Registre `KEYINPUT` (0x04000130) : état **actif à bas**, 10 bits.
    ///
    /// Sans injection (`set_keys(0)`) vaut `0x03FF` = aucune touche —
    /// la fenêtre I/O restant à 0 se lirait sinon « toutes touches
    /// pressées » et les menus de `suite.gba` s'exécuteraient seuls.
    pub fn keyinput(&self) -> u16 {
        (!self.keys) & KEYINPUT_MASK
    }

    pub fn scheduler(&self) -> &Scheduler {
        &self.scheduler
    }

    /// Ordonnanceur partagé (mutation — planification d'événements externes).
    pub fn scheduler_mut(&mut self) -> &mut Scheduler {
        &mut self.scheduler
    }

    /// Fait avancer le temps matériel et **émet les événements arrivés à
    /// échéance** (HBlank à `ligne × 1232 + 960`, VBlank à la ligne 160,
    /// fin de trame à `228 × 1232`) — ADR-004 §1.
    ///
    /// Granularité intra-instruction (S2-16) : seuls les cycles réellement
    /// avancés au milieu de l'instruction (attente `Halt`/`IntrWait`,
    /// `tick_during_instruction`) sont décomptés ici — une lecture de
    /// compteur est désormais **pure** (W11 / ADR-010) et n'y contribue pas.
    /// Le total `tick` par instruction reste exactement le coût de
    /// l'instruction (frontière `départ + cycles`).
    pub fn tick(&mut self, cycles: u64) {
        let rest = cycles.saturating_sub(self.pre_ticked);
        self.pre_ticked = 0;
        // Fin d'instruction : les écritures applicatives qui suivent (harnais,
        // DMA tardif) ne sont plus « pendant l'instruction ».
        self.in_instruction = false;
        self.advance_time(rest);
    }

    /// **Fast-forward d'attente** (S2-07, contrat PR #38, ADR-004 §3) :
    /// avance le temps **au milieu** d'une instruction (boucle d'attente
    /// `Halt` / `IntrWait` / `VBlankIntrWait`) **sans clore la fenêtre**
    /// S2-16 — contrairement à [`MemoryMap::tick`], `in_instruction` et
    /// `pre_ticked` restent en place : les cycles d'attente s'y accumulent et
    /// le `tick` de fin d'instruction ne recompte que `total − pre_ticked`.
    /// La lecture d'un compteur `TMxCNT_L` est pure (W11) et n'ajoute rien à
    /// `pre_ticked` ; sa valeur est projetée depuis l'état courant. La frontière
    /// `départ + total` reste donc exacte — le total renvoyé par
    /// `step_instruction` inclut l'attente comptée **une seule fois**.
    fn tick_during_instruction(&mut self, cycles: u64) {
        self.pre_ticked = self.pre_ticked.saturating_add(cycles);
        self.advance_time(cycles);
    }

    /// Cœur du passage du temps (S2-16) : séparé de [`MemoryMap::tick`] pour
    /// être aussi appelable **au milieu** d'une instruction (attente
    /// `Halt`/`IntrWait`). Les lectures de compteur ne l'appellent plus
    /// (W11 / ADR-010).
    ///
    /// # Granularité exacte des levées (S2-16b, ADR-004 §3)
    ///
    /// L'ordre est celui spécifié par l'ADR :
    ///
    /// 1. `chunk_start = now` **avant** `scheduler.advance` ;
    /// 2. avancer l'horloge puis calculer les levées Timer (offsets exacts)
    ///    et les événements PPU dus, avec leur cycle exact `at` ;
    /// 3. les **fusionner par `at` croissant** ;
    /// 4. pour chaque levée `at` : **consommer d'abord** toute échéance
    ///    `deadline <= at` (`deadline = None`, `irq_wake = true`), **puis**
    ///    poser `IF` et armer `at + 7` (mGBA `GBATestIRQ`) ; les effets de
    ///    bord PPU (DMA, `frame_base`, `hblank_index`) sont rejoués au même
    ///    `at` ;
    /// 5. en fin de chunk, consommer `deadline <= now`.
    ///
    /// La consommation **intercalée** est indispensable : avec
    /// `tick(197_120)`, le premier HBlank (960) armerait 967 ; le VBlank
    /// (197 120) verrait encore une échéance et ne ré-armerait pas, rendant
    /// l'IRQ dispatchable dès 197 120 au lieu de 197 127 (contrat A1 cassé).
    /// Les expirations intermédiaires sont **idempotentes** (`irq_wake`
    /// booléen, `IF` latché) : seule la dernière levée non consommée importe.
    ///
    /// **VCount** reste volontairement en fin de chunk (`at = now`) : sa
    /// propagation exacte (`frame_base + line × 1232`, avec itération des
    /// transitions de ligne) est rattachée à **S2-08**, hors périmètre de
    /// S2-16b (ADR-004 §3 : « à traiter avec S2-08 »).
    fn advance_time(&mut self, cycles: u64) {
        let chunk_start = self.scheduler.now();
        self.scheduler.advance(cycles);
        let now = self.scheduler.now();

        // 2. Levées Timer exactes (O(1)) : premier débordement de chaque
        //    Timer, à fusionner avec les événements PPU par `at` croissant.
        //    Tableau sur la pile (finding E, audit PR #53) : `advance_time`
        //    est le chemin chaud — aucune allocation.
        let (mut flux, mut flux_len) = self.update_timers(cycles, chunk_start);

        // Événements du Scheduler (services DMA, S2-19b) déjà arrivés à
        // échéance. Un service peut en programmer un autre **dans le même
        // chunk** : la file est donc vidée à chaque itération du merge.
        let mut planifies: Vec<(CycleCount, Event)> = Vec::new();

        // 3-4. Merge chronologique Scheduler × Timer × PPU, consommation
        // intercalée (ordonnanceur en tête à cycle égal : la DMA a la
        // priorité sur le CPU et les effets PPU — DMAs take 3 cycles).
        loop {
            /// Prochaine levée à traiter.
            enum Choix {
                Planifie(usize, CycleCount),
                Ppu(CycleCount, Event),
                Flux(usize, CycleCount),
            }

            while let Some((at, event)) = self.scheduler.pop_due() {
                planifies.push((at, event));
            }
            // À cycle égal, priorité DMA0 > DMA1 > DMA2 > DMA3 (invariant),
            // puis services DMA avant effets PPU (`GBADMAUpdate` choisit le
            // canal d'`when` minimal, à égalité le plus petit index).
            planifies.sort_by_key(|(at, event)| {
                (
                    *at,
                    match event {
                        Event::DmaRequest(canal) => (0_u8, *canal),
                        _ => (1, 0),
                    },
                )
            });

            let mut choix: Option<Choix> = None;
            for (index, (at, _)) in planifies.iter().enumerate() {
                let remplacer = match &choix {
                    None => true,
                    Some(Choix::Planifie(_, best) | Choix::Ppu(best, _) | Choix::Flux(_, best)) => {
                        *at < *best
                    }
                };
                if remplacer {
                    choix = Some(Choix::Planifie(index, *at));
                }
            }
            if let Some((at, event)) = self.next_event() {
                let remplacer = match &choix {
                    None => true,
                    Some(Choix::Planifie(_, best) | Choix::Ppu(best, _) | Choix::Flux(_, best)) => {
                        at < *best
                    }
                };
                if remplacer {
                    choix = Some(Choix::Ppu(at, event));
                }
            }
            for (index, (at, _)) in flux.iter().take(flux_len).enumerate() {
                let remplacer = match &choix {
                    None => true,
                    Some(Choix::Planifie(_, best) | Choix::Ppu(best, _) | Choix::Flux(_, best)) => {
                        *at < *best
                    }
                };
                if remplacer {
                    choix = Some(Choix::Flux(index, *at));
                }
            }
            let Some(choix) = choix else { break };

            match choix {
                Choix::Planifie(index, at) => {
                    self.consume_irq_deadline(at);
                    if let Some((_, event)) = planifies.get(index).copied() {
                        match event {
                            Event::DmaRequest(canal) => {
                                self.dma_service(usize::from(canal), at);
                            }
                            // Achèvement SIO (ADR-008) : événement de
                            // première classe, consommé ici et jamais
                            // transmis aux consommateurs de `drain_events`.
                            Event::SioComplete => {
                                self.sio_acheve_transfert(at);
                            }
                            _ => {
                                self.pending.push(event);
                                self.record_at(event, at);
                            }
                        }
                        planifies.swap_remove(index);
                    }
                }
                Choix::Ppu(at, event) => {
                    // Consomme AVANT de poser la nouvelle levée : une échéance
                    // déjà due ne doit jamais masquer cet événement (A1/G4).
                    self.consume_irq_deadline(at);
                    self.pending.push(event);
                    self.record_at(event, at);
                }
                Choix::Flux(index, at) => {
                    self.consume_irq_deadline(at);
                    if index < flux_len {
                        if let Some(&(_, bit)) = flux.get(index) {
                            // Retrait sans allocation, équivalent à
                            // `swap_remove` : l'entrée vivante de fin prend
                            // la place libérée (l'ordre des levées restantes
                            // n'importe pas — la recherche du minimum repart
                            // de zéro à chaque tour et les égalités sont
                            // idempotentes).
                            flux_len -= 1;
                            let deplace = flux.get(flux_len).copied().unwrap_or((at, bit));
                            if let Some(slot) = flux.get_mut(index) {
                                *slot = deplace;
                            }
                            self.set_interrupt_flag_at(bit, at);
                        }
                    }
                }
            }
        }

        // IRQ VCount (DISPSTAT bit 5) : front à chaque changement de ligne —
        // granularité fin de chunk conservée (hors périmètre S2-16b, S2-08).
        let line = self.vcount();
        if line != self.last_line {
            let setting = self.io.get(DISPSTAT_OFFSET + 1).copied().unwrap_or(0);
            let enabled = self.io.get(DISPSTAT_OFFSET).copied().unwrap_or(0) & DISPSTAT_VCOUNT_IRQ;
            if line == setting && enabled != 0 {
                self.set_interrupt_flag(2);
            }
            self.last_line = line;
        }

        // 5. Consommation de fin de chunk : une échéance expirée est retirée
        // (`deadline = None`) et laisse `irq_wake` témoigner du réveil — mGBA
        // `_triggerIRQ` (`src/gba/gba.c` L1035-1047) retire l'événement de la
        // file `mTiming`. On ne conserve **jamais** une échéance expirée comme
        // « due en permanence » (sinon toute `swi Halt` ultérieure rendrait la
        // main immédiatement).
        self.consume_irq_deadline(now);
    }

    /// Pose le bit `bit` dans `IF` puis arme l'événement IRQ différé au cycle
    /// **exact** de la levée + 7 (mGBA `GBATestIRQ(cyclesLate)` ; preuve
    /// ADR-004 §3 : `GBARaiseIRQ` → `GBATestIRQ` programme
    /// `GBA_IRQ_DELAY − cyclesLate`, soit `at + 7`, avec `at` le cycle de
    /// l'événement et non la fin de chunk).
    ///
    /// Point **unique** de levée matérielle (S2-16b) : débordements de Timer
    /// ([`MemoryMap::update_timers`]), HBlank/VBlank
    /// ([`MemoryMap::record_at`]) et IRQ DMA passent tous par ici avec leur
    /// `at` exact. Les levées dont le cycle exact n'est pas propagé (VCount
    /// fin de chunk, DMA immédiate) passent par
    /// [`MemoryMap::set_interrupt_flag`] (`at = now`).
    fn set_interrupt_flag_at(&mut self, bit: u8, at: CycleCount) {
        let offset = IF_OFFSET + usize::from(bit / 8);
        let mask = 1_u8 << (bit % 8);
        if let Some(slot) = self.io.get_mut(offset) {
            *slot |= mask;
        }
        // Armement à `at + 7` (latence matérielle) même si l'échéance n'est
        // plus dans le chunk courant : la consommation finale la retirera si
        // `deadline <= now`.
        self.arm_irq_deadline(at.saturating_add(IRQ_DELAY_HARDWARE));
    }

    /// Variante `at = now` de [`MemoryMap::set_interrupt_flag_at`] : utilisée
    /// par les levées sans cycle exact propagé (IRQ VCount en fin de chunk,
    /// DMA immédiate déclenchée par une écriture).
    fn set_interrupt_flag(&mut self, bit: u8) {
        let at = self.scheduler.now();
        self.set_interrupt_flag_at(bit, at);
    }

    /// Programme l'événement IRQ différé — mGBA `GBATestIRQ`
    /// (`src/gba/gba.c` L591-597) : si la ligne `IE & IF` est haute **et**
    /// qu'aucun événement n'est déjà programmé (`mTimingIsScheduled`),
    /// l'échéance vaut `deadline` (`at + 7` pour une levée matérielle).
    ///
    /// L'anti-ré-armement `deadline.is_some()` est essentiel : deux levées à
    /// quelques cycles d'intervalle conservent la **première** échéance
    /// (contrat A2), et les passes multiples d'une écriture 32 bits
    /// assemblée en 16/8 (ADR-004 §3) sont inoffensives. Une échéance due
    /// n'est jamais conservée ici : [`MemoryMap::advance_time`] l'a déjà
    /// consommée (`None`), donc la levée/écriture suivante ré-arme
    /// légitimement.
    fn arm_irq_deadline(&mut self, deadline: CycleCount) {
        if self.irq_deadline.is_some() {
            return;
        }
        if self.read_io16(IE_OFFSET) & self.read_io16(IF_OFFSET) == 0 {
            return;
        }
        self.irq_deadline = Some(deadline);
    }

    /// Programme l'événement IRQ à `now + delay` — utilisé par les écritures
    /// `IE`/`IF`/`IME` (`delay = 6`, mGBA `GBATestIRQ(gba, 1)` : le cycle du
    /// store est déjà consommé).
    fn arm_irq_event(&mut self, delay: u64) {
        let deadline = self.scheduler.now().saturating_add(delay);
        self.arm_irq_deadline(deadline);
    }

    /// **Consommation intercalée** de l'échéance de dispatch (S2-16b) : si
    /// une échéance est due **au plus tard à** `up_to`, elle est retirée et
    /// `irq_wake` témoigne du réveil (mGBA `_triggerIRQ`). Appelée avant
    /// chaque levée `at` (`up_to = at`, contrat `deadline <= at`) puis en fin
    /// de chunk (`up_to = now`) ; idempotente (`irq_wake` booléen).
    fn consume_irq_deadline(&mut self, up_to: CycleCount) {
        if let Some(deadline) = self.irq_deadline {
            if deadline <= up_to {
                self.irq_deadline = None;
                self.irq_wake = true;
            }
        }
    }

    /// Écriture d'un registre de contrôle du contrôleur d'interruptions
    /// (`IE`/`IF` à `04000200h-04000203h`, `IME` à `04000208h-04000209h`) :
    /// mGBA `GBATestIRQ(gba, 1)` arme à **+6** (le cycle du store déjà
    /// consommé). Appelé en fin d'entrée publique `write8`/`write16`/
    /// `write32` — l'étendue tient compte de l'alignement du bus
    /// (`write16` force `addr & !1`, `write32` `addr & !3`) et le
    /// recouvrement d'un bloc suffit ; l'anti-ré-armement rend le passage
    /// multiple (assemblage 32 → 16 → 8) inoffensif.
    ///
    /// Ne modifie **pas** l'ordre sémantique des écritures I/O : il est
    /// appelé après le corps (donc après le *write-1-clear* d'`IF`).
    fn arm_irq_on_io_write(&mut self, addr: u32, width: usize) {
        let Some((Region::Io, offset)) = Self::locate(addr) else {
            return;
        };
        let end = offset.saturating_add(width);
        let overlaps = |start: usize, len: usize| offset < start.saturating_add(len) && start < end;
        if overlaps(IE_OFFSET, IRQ_IE_IF_LEN) || overlaps(IME_OFFSET, IRQ_IME_LEN) {
            self.arm_irq_event(IRQ_DELAY_WRITE);
        }
    }

    /// Lit un registre I/O de 16 bits (`IE`, `IF`...).
    fn read_io16(&self, offset: usize) -> u16 {
        let low = u16::from(self.io.get(offset).copied().unwrap_or(0));
        let high = u16::from(self.io.get(offset + 1).copied().unwrap_or(0));
        low | (high << 8)
    }

    /// Retire et retourne les événements émis depuis le dernier appel.
    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.pending)
    }

    /// Consomme les événements en attente dans l'ordre d'émission (FIFO),
    /// sans allocation : la capacité du tampon interne est conservée.
    ///
    /// Complément de [`Self::drain_events`] pour un appelant qui possède le
    /// bus et observe les levées à la frontière d'une instruction. Les
    /// événements sont ceux déjà émis par l'ordonnanceur : aucun cycle n'est
    /// avancé et [`Scheduler`], IRQ, DMA, timers et waitstates sont intacts.
    pub fn pour_chaque_evenement<F: FnMut(Event)>(&mut self, mut consommer: F) {
        for evenement in self.pending.drain(..) {
            consommer(evenement);
        }
    }

    /// Registre 16 bits DMA (`CNT_L`, `CNT_H`).
    fn dma_control16(&self, offset: usize) -> u16 {
        let low = u16::from(self.io.get(offset).copied().unwrap_or(0));
        let high = u16::from(self.io.get(offset + 1).copied().unwrap_or(0));
        low | (high << 8)
    }

    /// Registre 32 bits DMA (`SAD`, `DAD`).
    fn dma_address32(&self, offset: usize) -> u32 {
        let mut value = 0_u32;
        for (index, shift) in [0u32, 8, 16, 24].iter().enumerate() {
            let byte = self.io.get(offset + index).copied().unwrap_or(0);
            value |= u32::from(byte) << shift;
        }
        value
    }

    /// Annule l'unique événement DMA programmé pour `index` et retire le
    /// transfert en cours — mGBA `GBADMAUpdate` déschedule `dmaEvent` dès que
    /// le canal n'est plus éligible (`enable` effacé par une écriture CNT_H,
    /// fin d'un transfert one-shot).
    fn dma_annule(&mut self, index: usize) {
        let Some(etat) = self.dma.get(index).copied() else {
            return;
        };
        if let Some(token) = etat.token {
            // `cancel` est sans effet sur un événement déjà consommé : c'est
            // précisément le cas du service en cours (`token` remis à None).
            let _ = self.scheduler.cancel(token);
        }
        if let Some(etat) = self.dma.get_mut(index) {
            etat.actif = false;
            etat.restant = 0;
            etat.fin = None;
            etat.token = None;
        }
    }

    /// Programme (ou décale) l'**unique** service du canal `index` au cycle
    /// absolu `at` — mGBA `GBADMAUpdate` : `mTimingDeschedule` puis
    /// `mTimingSchedule`. Le `Scheduler` ne connaît que des délais relatifs :
    /// un `at` déjà dépassé est servi au cycle courant (délai 0), exactement
    /// comme un `mTiming` programmé dans le passé.
    fn dma_programme_service(&mut self, index: usize, at: CycleCount) {
        if let Some(etat) = self.dma.get(index).copied() {
            if let Some(token) = etat.token {
                let _ = self.scheduler.cancel(token);
            }
        }
        let now = self.scheduler.now();
        let canal = u8::try_from(index).unwrap_or(3);
        let token = self
            .scheduler
            .schedule(at.saturating_sub(now), Event::DmaRequest(canal));
        if let Some(etat) = self.dma.get_mut(index) {
            etat.token = Some(token);
        }
    }

    /// Prochaine échéance utile à l'attente CPU (S2-19c) : la **finalisation**
    /// `fin` d'un canal actif dès qu'elle est datée (elle inclut la pénalité
    /// `+2` de `_dmaEvent`), sinon le plus proche événement du Scheduler — un
    /// `DmaRequest` pour un transfert actif. `None` = aucune échéance, cas
    /// dégénéré où l'attente s'arrête (déterminisme, zéro panique).
    ///
    /// S2-19d : une `fin` déjà atteinte (**péremption** par un ré-déclenchement
    /// PPU intervenu dans la fenêtre du dernier mot) est exclue : la rendre
    /// ferait tourner [`Self::tick_until_cpu_ready`] sur `advance_time(0)`
    /// jusqu'à épuiser [`PAS_MAX_BLOCAGE_CPU`]. Le repli est alors le prochain
    /// événement du Scheduler, qui porte le nouveau `when` du service.
    fn dma_echeance_attente(&self) -> Option<CycleCount> {
        let maintenant = self.scheduler.now();
        let fin = self
            .dma
            .iter()
            .filter(|etat| etat.actif)
            .filter_map(|etat| etat.fin)
            .filter(|fin| *fin > maintenant)
            .max();
        fin.or_else(|| self.scheduler.next_cycle())
    }

    /// Coût d'un mot DMA (S2-19b, mGBA `GBADMAService` L259+) : `2` cycles
    /// internes plus les waitstates de la source **et** de la destination,
    /// non séquentiels pour le premier mot, séquentiels pour les suivants.
    fn dma_cout_mot(&self, source: u32, destination: u32, word: bool, premier: bool) -> u64 {
        let (n16_s, s16_s, n32_s, s32_s) = self.region_waits(source);
        let (n16_d, s16_d, n32_d, s32_d) = self.region_waits(destination);
        let (att_s, att_d) = match (word, premier) {
            (true, true) => (n32_s, n32_d),
            (true, false) => (s32_s, s32_d),
            (false, true) => (n16_s, n16_d),
            (false, false) => (s16_s, s16_d),
        };
        2_u64.saturating_add(att_s).saturating_add(att_d)
    }

    /// Pénalité finale de `_dmaEvent` (mGBA `dma.c` L347-349) : `+2` cycles
    /// dès qu'une extrémité est **sous ROM0** (`source < 08000000h` ou
    /// `destination < 08000000h`). ROM→ROM n'en paie aucune.
    fn dma_penalite(source: u32, destination: u32) -> u64 {
        if source < ROM_BASE || destination < ROM_BASE {
            2
        } else {
            0
        }
    }

    /// Compte figé de `CNT_L` (mGBA `GBADMAReload`) : `CNT_L` est un registre
    /// **write-only** (lecture = 0), sa valeur est relue ici au front
    /// d'enable puis à la finalisation d'un transfert `repeat`.
    fn dma_count_latch(&self, index: usize) -> u32 {
        let base = DMA_BASE + index * DMA_STRIDE;
        let mask = if index == 3 { 0xFFFF_u16 } else { 0x3FFF };
        let field = self.dma_control16(base + 8) & mask;
        if field == 0 {
            if index == 3 { 0x1_0000 } else { 0x4000 }
        } else {
            u32::from(field)
        }
    }

    /// Front 0→1 de l'enable (mGBA `GBADMAWriteCNT_HI` L100-139) : latche
    /// SAD/DAD/CNT_L/CNT_H, mémorise le compte dans `count` (`GBADMAReload`)
    /// et ne programme un service immédiat que pour un DMA `NOW` (`when =
    /// now + 3`). Un DMA VBlank/HBlank reste **armé** : son service sera daté
    /// au déclenchement PPU (T4a). Le transfert n'est jamais synchrone à
    /// l'écriture.
    fn dma_latch_enable(&mut self, index: usize, now: CycleCount) {
        self.dma_annule(index);
        let base = DMA_BASE + index * DMA_STRIDE;
        let control = self.dma_control16(base + 10);
        let word = control & DMA_WORD32 != 0;
        let step = if word { 4_u32 } else { 2 };
        let count = self.dma_count_latch(index);
        let src_mask = if index == 0 {
            DMA_ADDR_INTERNAL
        } else {
            DMA_ADDR_ANY
        };
        let dst_mask = if index == 3 {
            DMA_ADDR_ANY
        } else {
            DMA_ADDR_INTERNAL
        };
        let source = self.dma_address32(base) & src_mask & !step.wrapping_sub(1);
        let destination = self.dma_address32(base + 4) & dst_mask & !step.wrapping_sub(1);
        let actif = (control >> DMA_TIMING_SHIFT) & 3 == 0;
        if let Some(etat) = self.dma.get_mut(index) {
            *etat = DmaState {
                actif,
                restant: count,
                count,
                source,
                destination,
                destination_base: destination,
                control,
                premier: true,
                fin: None,
                token: None,
            };
        }
        if actif {
            self.dma_programme_service(index, now.saturating_add(3));
        }
    }

    /// Déclenchement VBlank/HBlank (mGBA `GBADMARunVblank` L163 /
    /// `GBADMARunHblank` L183) : `when = at + 3`, et `nextCount` n'est
    /// rechargé depuis `count` que s'il est nul. Les pointeurs ne sont **pas**
    /// réinitialisés : un transfert `repeat` continue depuis la fin du
    /// précédent (contrat `dmaCountLatch` de `misc-edge.c`).
    ///
    /// S2-19d : **tout** déclenchement appelle `GBADMAUpdate`, qui déschedule
    /// puis reschedule l'unique service — donc toute `fin` précédemment datée
    /// est supersédée, y compris quand le canal est encore actif. Quand le
    /// dernier mot a déjà été servi (`restant == 0`), la finalisation est
    /// dorénavant datée au nouveau `when` : le coût du mot final a déjà été
    /// payé, la pénalité `+2` de l'ancienne `fin` disparaît et aucun mot
    /// supplémentaire n'est servi (`nextCount` déjà à zéro). Le compte figé
    /// `CNT_L`, les pointeurs et le bit `repeat` restent inchangés.
    fn dma_declenche(&mut self, index: usize, at: CycleCount) {
        let when = at.saturating_add(3);
        if let Some(etat) = self.dma.get_mut(index) {
            if !etat.actif {
                etat.restant = etat.count;
                etat.premier = true;
            }
            etat.fin = if etat.restant == 0 { Some(when) } else { None };
        }
        self.dma_programme_service(index, when);
        if let Some(etat) = self.dma.get_mut(index) {
            etat.actif = true;
        }
    }

    /// Service d'**un mot** (`GBADMAService`) à l'échéance `at`. Le mot est
    /// servi **à** `at` (T1), puis l'échéance suivante est `at + 2 +
    /// waitstates[src] + waitstates[dst]` ; au dernier mot s'ajoute la
    /// pénalité finale avant l'effacement de l'enable one-shot et la levée
    /// IRQ (datée à l'échéance finale, `cyclesLate` inclus — T6).
    fn dma_service(&mut self, index: usize, at: CycleCount) {
        let Some(etat) = self.dma.get(index).copied() else {
            return;
        };
        if !etat.actif {
            return;
        }
        // L'événement qui vient d'être consommé n'est plus programmé : son
        // jeton est périmé (mGBA `_triggerIRQ` retire l'événement de `mTiming`).
        if let Some(etat) = self.dma.get_mut(index) {
            etat.token = None;
        }
        // Finalisation (le mot final a déjà été servi) : IRQ datée à la fin
        // du transfert, effacement de l'enable et rechargement éventuel du
        // compte (mGBA `_dmaEvent` L317-351).
        if etat.restant == 0 {
            let control = etat.control;
            let timing = (control >> DMA_TIMING_SHIFT) & 3;
            // mGBA : `noRepeat |= timing == NOW` — un DMA immédiat ne se
            // réarme jamais, même avec le bit repeat posé.
            let no_repeat = control & DMA_REPEAT == 0 || timing == 0;
            if no_repeat {
                let base = DMA_BASE + index * DMA_STRIDE;
                if let Some(slot) = self.io.get_mut(base + 11) {
                    *slot &= !DMA_ENABLE_HIGH;
                }
            }
            if let Some(fin) = etat.fin {
                if control & DMA_IRQ != 0 {
                    self.set_interrupt_flag_at(8 + u8::try_from(index).unwrap_or(0), fin);
                }
            }
            // `GBADMAReload` lit CNT_L (write-only) à la finalisation d'un
            // transfert repeat — calculé avant d'emprunter `self.dma` en
            // mutable (le registre n'est pas modifié par cette lecture).
            let compte_recharge = if no_repeat {
                None
            } else {
                Some(self.dma_count_latch(index))
            };
            if let Some(etat) = self.dma.get_mut(index) {
                etat.actif = false;
                etat.restant = 0;
                etat.fin = None;
                if (control >> DMA_DEST_SHIFT) & 3 == 3 {
                    // « increment + reload » : la destination repart de la
                    // valeur latched au front d'enable (mGBA `_dmaEvent`).
                    etat.destination = etat.destination_base;
                }
                if let Some(count) = compte_recharge {
                    etat.count = count;
                }
            }
            // Un transfert `repeat` VBlank/HBlank n'est PAS ré-armé ici :
            // mGBA attend le prochain événement PPU (`GBADMARunVblank`). C'est
            // la différence avec l'ancien `+1` qui empilait des services
            // concurrents et faisait tourner la machine en boucle.
            return;
        }

        let word = etat.control & DMA_WORD32 != 0;
        let source = etat.source;
        let destination = etat.destination;
        let etat_premier = etat.premier;
        let cout = self.dma_cout_mot(source, destination, word, etat_premier);
        let src_adjust = (etat.control >> DMA_SRC_SHIFT) & 3;
        let dst_adjust = (etat.control >> DMA_DEST_SHIFT) & 3;
        let step = if word { 4_u32 } else { 2 };

        // Les accès DMA ne sont **pas** facturés au compteur de waitstates
        // de l'instruction CPU en cours : le temps est porté par les
        // échéances du scheduler (fenêtre spéculative locale).
        let era_speculatif = self.speculative;
        self.speculative = true;
        let valeur = self.dma_read(source, word);
        if word {
            self.write32(destination, valeur);
        } else {
            self.write16(destination, u16::try_from(valeur & 0xFFFF).unwrap_or(0));
        }
        self.speculative = era_speculatif;

        // `GBALoadBad` (mGBA `memory.c` L447) : la valeur laissée sur le bus
        // par la DMA est visible à l'instruction suivante (`PC − dmaPC == 4`
        // en ARM). On horodate le service et son PC d'exécution.
        self.dma_service = Some((at, self.exec_pc));

        let source_suivant = if (ROM_BASE..SRAM_BASE).contains(&source) {
            source.wrapping_add(step)
        } else {
            match src_adjust {
                0 => source.wrapping_add(step),
                1 => source.wrapping_sub(step),
                _ => source,
            }
        };
        let destination_suivante = match dst_adjust {
            0 | 3 => destination.wrapping_add(step),
            1 => destination.wrapping_sub(step),
            _ => destination,
        };

        if let Some(etat) = self.dma.get_mut(index) {
            etat.premier = false;
            etat.restant = etat.restant.saturating_sub(1);
            etat.source = source_suivant;
            etat.destination = destination_suivante;
        }

        let suivant = at.saturating_add(cout);
        if self
            .dma
            .get(index)
            .map(|etat| etat.restant == 0)
            .unwrap_or(false)
        {
            let fin = suivant.saturating_add(Self::dma_penalite(source, destination));
            if let Some(etat) = self.dma.get_mut(index) {
                etat.fin = Some(fin);
            }
            self.dma_programme_service(index, fin);
        } else {
            self.dma_programme_service(index, suivant);
        }
    }

    /// Lecture DMA — GBATEK « Unpredictable Things » : les régions **BIOS**
    /// (`00000000h-00003FFFh`) et **inutilisées** (`00004000h-01FFFFFFh`,
    /// `10000000h+`) rendent les « traces » de l'opération précédente ayant
    /// utilisé le bus de données — pour une DMA, la dernière unité
    /// **réellement lue** : le *latch* matériel (mGBA `GBADMA.info->latch`,
    /// modélisé par [`MemoryMap::dma_bus`] — lire les traces ne les
    /// modifie pas, seule une lecture réelle pilote le bus). `suite.gba`
    /// attend ainsi `0xFEEDFACE` (transfert de purge depuis `r2`) sur les
    /// quatre canaux, en 16 comme en 32 bits.
    ///
    /// **R2 (S2-19a)** — fidélité à mGBA `GBADMAService` :
    /// - source `< 02000000h` (BIOS/inutilisée) : le latch **n'est pas
    ///   rafraîchi** (`if (source >= GBA_BASE_EWRAM)`) — la valeur
    ///   précédente est réutilisée telle quelle en lecture 32 bits ;
    /// - un rafraîchissement **16 bits duplique le demi-mot haut**
    ///   (`latch = load16(..); latch |= latch << 16`) : `0000BABE` est
    ///   mémorisé `BABEBABE`, d'où la destination `BABEBABE` attendue par
    ///   la contrat C1.
    ///
    /// Le prédicat « inutilisé » (`source < 02000000h` ou région non
    /// mappée) est équivalent à la condition de rafraîchissement de mGBA :
    /// les masques SAD/DAD (27/28 bits, GBATEK) rendent les régions
    /// `>= 10000000h` inaccessibles en source DMA.
    fn dma_read(&mut self, source: u32, word: bool) -> u32 {
        let unused = matches!(source >> 24, 0x00 | 0x01) || Self::locate(source).is_none();
        if unused {
            // Latch non rafraîchi (mGBA) : on restitue la valeur
            // précédente — mi-mot haut dupliqué si la dernière lecture
            // réelle était 16 bits (voir ci-dessus).
            return if word {
                self.dma_bus
            } else {
                self.dma_bus & 0xFFFF
            };
        }
        if word {
            let value = self.read32(source);
            self.dma_bus = value;
            value
        } else {
            // mGBA : `latch = load16(..); latch |= latch << 16` — le
            // demi-mot lu est dupliqué dans le latch 32 bits.
            let demi = u32::from(self.read16(source));
            self.dma_bus = demi | (demi << 16);
            demi
        }
    }

    /// Déclenchement par événement (VBlank = 1, HBlank = 2) — ordre croissant
    /// des canaux (priorité DMA0 > DMA1 > DMA2 > DMA3, invariant du projet).
    /// mGBA `GBADMARunHblank`/`RunVblank` : le transfert est **daté** à
    /// `at + 3 + cyclesLate` (T1/T4a), l'enable one-shot n'est effacé qu'à
    /// l'échéance finale (T3).
    fn trigger_dma_for_event(&mut self, timing: u8, at: CycleCount) {
        for index in 0..4 {
            let base = DMA_BASE + index * DMA_STRIDE;
            let control = self.dma_control16(base + 10);
            if control & DMA_ENABLE == 0 {
                continue;
            }
            if (control >> DMA_TIMING_SHIFT) & 3 != u16::from(timing) {
                continue;
            }
            self.dma_declenche(index, at);
        }
    }

    /// Écriture du registre de contrôle DMA (par octet).
    ///
    /// Le front 0→1 de l'enable latche SAD/DAD/CNT_L/CNT_H (T4) et programme
    /// le premier service à `now + 3` pour un DMA immédiat (T1) — le
    /// transfert n'est **jamais** synchrone à l'écriture. Un DMA
    /// VBlank/HBlank reste armé ; son service sera daté au déclenchement.
    fn write_dma_control(&mut self, offset: usize, value: u8) {
        let base = DMA_BASE + (offset - DMA_BASE) / DMA_STRIDE * DMA_STRIDE;
        let old_high = self.io.get(base + 11).copied().unwrap_or(0);
        if let Some(slot) = self.io.get_mut(offset) {
            *slot = value;
        }
        if offset != base + 11 {
            return;
        }
        let index = (base - DMA_BASE) / DMA_STRIDE;
        // mGBA `GBADMAWriteCNT_HI` : `reg` est écrit à CHAQUE écriture, même
        // sans front d'enable ; les bits de timing/repeat peuvent donc être
        // modifiés en cours de transfert.
        let control = self.dma_control16(base + 10);
        if let Some(etat) = self.dma.get_mut(index) {
            etat.control = control;
        }
        let was_enabled = old_high & DMA_ENABLE_HIGH != 0;
        let enabled = value & DMA_ENABLE_HIGH != 0;
        if !enabled {
            // `REG_DMA3CNT = 0` (misc-edge.c) : mGBA `GBADMAUpdate` retire
            // l'événement et le canal n'est plus actif immédiatement — le
            // transfert en cours ne doit pas survivre à la désactivation.
            if was_enabled {
                self.dma_annule(index);
            }
            return;
        }
        if was_enabled {
            return; // pas de front 0→1
        }
        self.dma_latch_enable(index, self.scheduler.now());
    }

    /// Prochain événement si son cycle d'échéance est atteint.
    fn next_event(&self) -> Option<(CycleCount, Event)> {
        let now = self.scheduler.now();
        let frame_len = u64::from(SCANLINES_PER_FRAME) * CYCLES_PER_SCANLINE;

        let mut best: Option<(CycleCount, Event)> = None;
        if self.hblank_index < u64::from(SCANLINES_PER_FRAME) {
            let at = self.frame_base
                + self.hblank_index * CYCLES_PER_SCANLINE
                + (CYCLES_PER_SCANLINE - CYCLES_PER_HBLANK);
            best = Some((at, Event::HBlankStart));
        }
        if !self.vblank_emitted {
            let at = self.frame_base + u64::from(VISIBLE_SCANLINES) * CYCLES_PER_SCANLINE;
            if best.map(|(cycle, _)| at < cycle).unwrap_or(true) {
                best = Some((at, Event::VBlankStart));
            }
        }
        let frame_end = self.frame_base + frame_len;
        if best.map(|(cycle, _)| frame_end <= cycle).unwrap_or(true) {
            best = Some((frame_end, Event::FrameComplete));
        }
        best.filter(|(cycle, _)| *cycle <= now)
    }

    /// Comptabilise un événement émis et fait avancer l'état du séquenceur,
    /// **au cycle exact `at`** de l'événement (S2-16b, ADR-004 §3).
    ///
    /// Tous les effets de bord sont rejoués au même `at` : `trigger_dma_for_event`
    /// (dont l'IRQ de fin de transfert arme `at + 7`), `frame_base`,
    /// `hblank_index`/`vblank_emitted`, et la levée `IF` HBlank/VBlank.
    fn record_at(&mut self, event: Event, at: CycleCount) {
        match event {
            Event::HBlankStart => {
                self.hblank_index = self.hblank_index.saturating_add(1);
                self.trigger_dma_for_event(2, at);
                // Le bit d'enregistrement DISPSTAT conditionne la requête (S2-04).
                if self.io.get(DISPSTAT_OFFSET).copied().unwrap_or(0) & DISPSTAT_HBLANK_IRQ != 0 {
                    self.set_interrupt_flag_at(1, at);
                }
            }
            Event::VBlankStart => {
                self.vblank_emitted = true;
                self.trigger_dma_for_event(1, at);
                if self.io.get(DISPSTAT_OFFSET).copied().unwrap_or(0) & DISPSTAT_VBLANK_IRQ != 0 {
                    self.set_interrupt_flag_at(0, at);
                }
            }
            Event::FrameComplete => {
                self.frame_base = self
                    .frame_base
                    .saturating_add(u64::from(SCANLINES_PER_FRAME) * CYCLES_PER_SCANLINE);
                self.hblank_index = 0;
                self.vblank_emitted = false;
            }
            _ => {}
        }
    }

    /// Région + offset (miroirs appliqués) ; `None` = non mappé.
    fn locate(addr: u32) -> Option<(Region, usize)> {
        match addr >> 24 {
            0x00 => Some((Region::Bios, masked(addr, 0x3FFF))),
            0x02 => Some((Region::Ewram, masked(addr, 0x3_FFFF))),
            0x03 => Some((Region::Iwram, masked(addr, 0x7FFF))),
            // Fenêtre I/O : GBATEK limite les registres à 0x04000000-0x040003FE —
            // `04000400h-0FFFFFFFh` est inutilisé : PAS de miroir, l'offset
            // complet est conservé pour que la lecture y renvoie l'open bus
            // (ADR-004 §2 — suite io-read, attente `INVALID (100C)`).
            0x04 => Some((Region::Io, masked(addr, 0xFF_FFFF))),
            0x05 => Some((Region::Palette, masked(addr, 0x3FF))),
            0x06 => Some((Region::Vram, vram_offset(masked(addr, 0x1_FFFF)))),
            0x07 => Some((Region::Oam, masked(addr, 0x3FF))),
            // GamePak : miroirs des fenêtres 0x08 / 0x0A / 0x0C (32 Mo chacune).
            0x08..=0x0D => Some((Region::Rom, rom_offset(addr))),
            // SRAM + miroir 0F000000h (mGBA GBA_REGION_SRAM_MIRROR,
            // suite.gba « SRAM mirror ») : 64 Ko masqués.
            0x0E..=0x0F => Some((Region::Sram, masked(addr, 0xFFFF))),
            _ => None,
        }
    }

    fn slice_of(&mut self, region: Region) -> &mut [u8] {
        match region {
            Region::Bios => &mut self.bios,
            Region::Ewram => &mut self.ewram,
            Region::Iwram => &mut self.iwram,
            Region::Io => &mut self.io,
            Region::Palette => &mut self.palette,
            Region::Vram => &mut self.vram,
            Region::Oam => &mut self.oam,
            Region::Rom => &mut self.rom,
            Region::Sram => &mut self.sram,
        }
    }

    /// Lecture d'un octet I/O classé (S2-10, revue *open bus*) :
    /// - zone `>= 0x400` (GBATEK « inutilisé ») et registres *write-only* :
    ///   **open bus** ([`MemoryMap::open_bus_byte`]) ;
    /// - registres masqués : valeur stockée `& masque` (octet de poids
    ///   faible ou fort selon la parité) ;
    /// - autres : octet brut (registres hors revue, comportement inchangé).
    fn io_read8(&self, offset: usize) -> u8 {
        if offset >= IO_SIZE {
            return self.open_bus_byte(offset);
        }
        // W11 / S2-27 — lecture **pure** d'un compteur pendant une
        // instruction (ADR-010) : la valeur est projetée depuis l'état courant
        // du timer avec les cycles déjà écoulés, sans avancer le Scheduler,
        // sans écrire dans `io`/`IF`/échéances et sans toucher `pre_ticked`.
        // Les `1N + 1I` de l'accès restent facturés une seule fois, à la
        // frontière, par `take_access_cycles`. `read8`/`read16`/`read32` passent
        // tous par ici, la projection est donc idempotente sur l'assemblage.
        if Self::est_offset_compteur_timer(offset) && self.in_instruction && !self.speculative {
            let addr = 0x0400_0000_u32 | u32::try_from(offset).unwrap_or(0);
            let ecoules = self.cycles_lecture_compteur(addr);
            let index = offset.saturating_sub(TIMER_BASE) / 4;
            let compteur = self.counter_projected(index, ecoules);
            return if offset & 1 == 0 {
                u8::try_from(compteur & 0xFF).unwrap_or(0)
            } else {
                u8::try_from(compteur >> 8).unwrap_or(0)
            };
        }
        let slot = u16::try_from(offset & !1).unwrap_or(0);
        if matches!(offset & !1, SIOCNT_OFFSET | RCNT_OFFSET) {
            let half = self.sio_read_half(offset & !1);
            return if offset & 1 == 0 {
                u8::try_from(half & 0xFF).unwrap_or(0)
            } else {
                u8::try_from(half >> 8).unwrap_or(0)
            };
        }
        if io_is_write_only(slot) {
            return self.open_bus_byte(offset);
        }
        let raw = self.io.get(offset).copied().unwrap_or(0);
        match io_read_mask(slot) {
            Some(mask) => {
                let mask_byte = if offset & 1 == 0 {
                    u8::try_from(mask & 0xFF).unwrap_or(0)
                } else {
                    u8::try_from(mask >> 8).unwrap_or(0)
                };
                raw & mask_byte
            }
            None => raw,
        }
    }

    /// Octet de la valeur *open bus* pour l'octet `offset` (parité de
    /// l'adresse — mêmes lanes que GBATEK/mGBA, ADR-004 §2).
    fn open_bus_byte(&self, offset: usize) -> u8 {
        if offset & 1 == 0 {
            u8::try_from(self.open_bus & 0xFF).unwrap_or(0)
        } else {
            u8::try_from(self.open_bus >> 8).unwrap_or(0)
        }
    }

    /// Écrit un **demi-mot brut** dans une région 16 bits (palette/VRAM/
    /// OAM) — ces régions écrivent en 16/32 bits ; la sémantique propre
    /// aux écritures octet vit dans `write8` (GBATEK « Bus-Width »).
    fn write_half_raw(&mut self, region: Region, offset: usize, value: u16) {
        let bytes = value.to_le_bytes();
        let slice = self.slice_of(region);
        for (index, byte) in bytes.iter().enumerate() {
            if let Some(slot) = slice.get_mut(offset + index) {
                *slot = *byte;
            }
        }
    }

    /// Écrit un octet **dupliqué** sur les deux lanes du demi-mot (palette
    /// et VRAM BG : bus 16 bits, l'octet est écrit deux fois — GBATEK,
    /// suite.gba « VRAM store » attend `0xD8D8` après `strb 0xD8`).
    fn write_byte_duplicated(&mut self, region: Region, offset: usize, value: u8) {
        let base = offset & !1;
        let slice = self.slice_of(region);
        if let Some(slot) = slice.get_mut(base) {
            *slot = value;
        }
        if let Some(slot) = slice.get_mut(base + 1) {
            *slot = value;
        }
    }
}

/// Masque d'adresse (miroirs matériels), conversion sans panic.
fn masked(addr: u32, mask: u32) -> usize {
    usize::try_from(addr & mask).unwrap_or(0)
}

/// Offset dans la fenêtre VRAM (fenêtre matérielle de 128 Ko) : au-delà
/// de `18000h`, l'offset est **masqué par `17FFFh`** — les 32 Ko
/// supérieures de la fenêtre miroïtent **l'OBJ VRAM** (`06018000h` →
/// `06010000h`, `0601FFE0h` → `06017FE0h`). Règle verrouillée par
/// `suite.gba` (« VRAM OBJ mirror ») et mGBA ; le retranchement ancien
/// (`- 18000h`) donnait `06007FE0h` (faux).
fn vram_offset(raw: usize) -> usize {
    if raw >= VRAM_SIZE {
        raw & 0x1_7FFF
    } else {
        raw
    }
}

/// Offset GamePak dans la fenêtre de 32 Mo.
fn rom_offset(addr: u32) -> usize {
    usize::try_from(addr.wrapping_sub(0x0800_0000) % ROM_WINDOW).unwrap_or(0)
}

/// Octet lu **hors bornes** dans une fenêtre GamePak : le bus cartouche
/// renvoie `(adresse >> 1)` découpé en octets little-endian — soit le
/// demi-mot `(adresse >> 1) & 0xFFFF` (comportement relevé par `suite.gba`
/// « ROM out-of-bounds load » sur `0x092468AC` et par mGBA `LOAD_CART`),
/// et non 0.
fn oob_rom_byte(addr: u32) -> u8 {
    u8::try_from((addr >> 1) >> ((addr & 1) << 3) & 0xFF).unwrap_or(0)
}

/// Masque de lecture d'un registre I/O (offset 16 bits pair depuis
/// `0x0400_0000`).
///
/// `Some(mask)` : registre **lisible** — la lecture renvoie la valeur
/// stockée `& mask` ; `Some(0)` : adresse inutilisée documentée (GBATEK),
/// toujours à `0`. Source : suite `mgba-emu/suite` (`io-read.c` : écriture
/// de `0xFFFF` puis relecture) + tables GBATEK. `None` : registre hors
/// revue (comportement inchangé).
const fn io_read_mask(offset: u16) -> Option<u16> {
    match offset {
        // BGxCNT : bit 13 (Display Area Overflow) inutilisé sur BG0/BG1.
        0x0008 | 0x000A => Some(0xDFFF),
        0x000C | 0x000E => Some(0xFFFF),
        // Fenêtres (WININ/WINOUT) + alpha blending.
        0x0048 | 0x004A => Some(0x3F3F),
        0x0050 => Some(0x3FFF),
        0x0052 => Some(0x1F1F),
        // Son PSG : masques d'écriture GBATEK.
        0x0060 => Some(0x007F),
        0x0062 | 0x0068 => Some(0xFFC0),
        0x0064 | 0x006C | 0x0074 => Some(0x4000),
        0x0070 => Some(0x00E0),
        0x0072 => Some(0xE000),
        0x0078 => Some(0xFF00),
        0x007C => Some(0x40FF),
        0x0080 => Some(0xFF77),
        0x0082 => Some(0x770F),
        0x0084 => Some(0x0080),
        // Wave RAM : pleinement lisible.
        0x0090 | 0x0092 | 0x0094 | 0x0096 | 0x0098 | 0x009A | 0x009C | 0x009E => Some(0xFFFF),
        // DMA CNT_L : count interne non exposé → lit 0 ; CNT_H masqué.
        0x00B8 | 0x00C4 | 0x00D0 | 0x00DC => Some(0x0000),
        0x00BA | 0x00C6 | 0x00D2 => Some(0xF7E0),
        0x00DE => Some(0xFFE0),
        // Adresses inutilisées documentées (réserves son, SIO, internes).
        0x0066 | 0x006A | 0x006E | 0x0076 | 0x007A | 0x007E | 0x0086 | 0x008A | 0x0136 | 0x0142
        | 0x015A | 0x0206 | 0x020A | 0x0302 => Some(0x0000),
        _ => None,
    }
}

/// Registres I/O **write-only** (GBATEK) : la lecture renvoie l'*open bus*
/// (ADR-004 §2). Source : suite `mgba-emu/suite` (`io-read.c`, 79 attentes
/// `0xDEAD`, dont `0400100Ch` au-delà de la fenêtre) + GBATEK.
const fn io_is_write_only(offset: u16) -> bool {
    matches!(
        offset,
        // Scroll BG0..3.
        0x0010 | 0x0012 | 0x0014 | 0x0016
        | 0x0018 | 0x001A | 0x001C | 0x001E
        // Référence affine BG2/BG3 : PA..PD + X/Y.
        | 0x0020 | 0x0022 | 0x0024 | 0x0026
        | 0x0028 | 0x002A | 0x002C | 0x002E
        | 0x0030 | 0x0032 | 0x0034 | 0x0036
        | 0x0038 | 0x003A | 0x003C | 0x003E
        // Fenêtres (WIN0/1 H/V).
        | 0x0040 | 0x0042 | 0x0044 | 0x0046
        // MOSAIC + réserve 4E + BLDY + réserves 56..5E.
        | 0x004C | 0x004E | 0x0054
        | 0x0056 | 0x0058 | 0x005A | 0x005C | 0x005E
        // Réserves 8C/8E.
        | 0x008C | 0x008E
        // FIFO A/B + réserves A8..AE.
        | 0x00A0 | 0x00A2 | 0x00A4 | 0x00A6
        | 0x00A8 | 0x00AA | 0x00AC | 0x00AE
        // DMA SAD/DAD (4 canaux).
        | 0x00B0 | 0x00B2 | 0x00B4 | 0x00B6
        | 0x00BC | 0x00BE | 0x00C0 | 0x00C2
        | 0x00C8 | 0x00CA | 0x00CC | 0x00CE
        | 0x00D4 | 0x00D6 | 0x00D8 | 0x00DA
        // Zone inutilisée E0..FE.
        | 0x00E0 | 0x00E2 | 0x00E4 | 0x00E6
        | 0x00E8 | 0x00EA | 0x00EC | 0x00EE
        | 0x00F0 | 0x00F2 | 0x00F4 | 0x00F6
        | 0x00F8 | 0x00FA | 0x00FC | 0x00FE
    )
}

impl Bus for MemoryMap {
    fn read8(&mut self, addr: u32) -> u8 {
        // Accès de données comptabilisés au niveau le plus externe :
        // l'assemblage interne (32 -> 16 -> 8) n'ajoute pas de coût
        // (mGBA : charge `N + 2`, écriture `N + 1` — ADR-004 §3).
        self.access_depth = self.access_depth.saturating_add(1);
        if self.access_depth == 1 && !self.speculative {
            self.note_access(addr, 1, false);
        }
        let value = self.read8_body(addr);
        self.access_depth = self.access_depth.saturating_sub(1);
        value
    }

    fn read16(&mut self, addr: u32) -> u16 {
        // Accès de données comptabilisés au niveau le plus externe :
        // l'assemblage interne (32 -> 16 -> 8) n'ajoute pas de coût
        // (mGBA : charge `N + 2`, écriture `N + 1` — ADR-004 §3).
        self.access_depth = self.access_depth.saturating_add(1);
        if self.access_depth == 1 && !self.speculative {
            self.note_access(addr, 2, false);
        }
        let value = self.read16_body(addr);
        self.access_depth = self.access_depth.saturating_sub(1);
        value
    }

    fn read32(&mut self, addr: u32) -> u32 {
        // Accès de données comptabilisés au niveau le plus externe :
        // l'assemblage interne (32 -> 16 -> 8) n'ajoute pas de coût
        // (mGBA : charge `N + 2`, écriture `N + 1` — ADR-004 §3).
        self.access_depth = self.access_depth.saturating_add(1);
        if self.access_depth == 1 && !self.speculative {
            self.note_access(addr, 4, false);
        }
        let value = self.read32_body(addr);
        self.access_depth = self.access_depth.saturating_sub(1);
        value
    }

    /// **Observation pure** (ADR-011) : demi-mot aligné directement lu dans
    /// les régions partagées — palette (`05000000h`), VRAM (`06000000h`,
    /// miroirs inclus), OAM (`07000000h`) et fenêtre I/O (`04000000h`,
    /// `DISPCNT`/`BGxCNT`/défilements...). Le bit 0 est ignoré (bus 16 bits,
    /// GBATEK « Bus-Width ») et les miroirs sont ceux de [`Self::locate`].
    ///
    /// Aucun effet de bord : ni `Bus::read16`, ni `Scheduler`, ni `tick`, ni
    /// `take_access_cycles`, ni IRQ/DMA/timers/open bus/prefetch. La valeur
    /// est dérivée de l'état sérialisable du bus, donc rejouable (ADR-001) ;
    /// les masques, acquittements et *open bus* des lectures CPU restent dans
    /// [`Bus::read16`]. Hors régions partagées, le défaut neutre `0` est
    /// conservé.
    fn raw_read16(&self, addr: u32) -> u16 {
        let Some((region, offset)) = Self::locate(addr) else {
            return 0;
        };
        let octets: &[u8] = match region {
            Region::Io => &self.io,
            Region::Palette => &self.palette,
            Region::Vram => &self.vram,
            Region::Oam => &self.oam,
            _ => return 0,
        };
        let base = offset & !1;
        let low = u16::from(octets.get(base).copied().unwrap_or(0));
        let high = u16::from(octets.get(base + 1).copied().unwrap_or(0));
        low | (high << 8)
    }

    /// **Échantillonnage pur** d'un `TMxCNT_L` (W11 / S5-04, ADR-010) :
    /// cycles déjà écoulés dans l'instruction courante au point de lecture.
    /// Surcharge de l'accesseur fourni par `gba-core` (défaut `0` pour les bus
    /// sans timers) : même dérivation que la valeur projetée par le chemin de
    /// lecture, mais **sans mutation** — aucun `advance_time`, aucun
    /// `take_access_cycles`, aucune écriture de registre ou d'échéance.
    fn timer_read_elapsed_cycles(&self, addr: u32) -> u64 {
        self.cycles_lecture_compteur(addr)
    }

    fn write8(&mut self, addr: u32, value: u8) {
        // Accès de données comptabilisés au niveau le plus externe :
        // l'assemblage interne (32 -> 16 -> 8) n'ajoute pas de coût
        // (mGBA : charge `N + 2`, écriture `N + 1` — ADR-004 §3).
        let externe = self.access_depth == 0;
        self.access_depth = self.access_depth.saturating_add(1);
        if externe && !self.speculative {
            self.note_access(addr, 1, true);
        }
        self.write8_body(addr, value);
        self.access_depth = self.access_depth.saturating_sub(1);
        // Latence de dispatch IRQ (S2-18 lot A) : toute écriture qui touche
        // `IE`/`IF`/`IME` ré-arme à +6 (mGBA `GBATestIRQ(gba, 1)`).
        self.arm_irq_on_io_write(addr, 1);
        // Pont APU (S4-08) : seul l'accès le plus externe émet — l'assemblage
        // 16/32 bits passe par ces mêmes `write8` et ne doit pas dupliquer
        // la notification. Les deux octets d'un demi-mot sont ainsi vus
        // comme une seule écriture canonique (coalescence).
        if externe {
            self.note_audio_io_write(addr & !1, true);
        }
    }

    fn write16(&mut self, addr: u32, value: u16) {
        // Accès de données comptabilisés au niveau le plus externe :
        // l'assemblage interne (32 -> 16 -> 8) n'ajoute pas de coût
        // (mGBA : charge `N + 2`, écriture `N + 1` — ADR-004 §3).
        let externe = self.access_depth == 0;
        self.access_depth = self.access_depth.saturating_add(1);
        if externe && !self.speculative {
            self.note_access(addr, 2, true);
        }
        self.write16_body(addr, value);
        self.access_depth = self.access_depth.saturating_sub(1);
        // Latence de dispatch IRQ (S2-18 lot A) : écriture `IE`/`IF`/`IME`
        // (demi-mot forcé aligné par `write16_body`) → échéance à +6.
        self.arm_irq_on_io_write(addr & !1, 2);
        // Pont APU (S4-08) : un STRH = un miroir, même si le corps est
        // assemblé en deux écritures octet (voir `write8`).
        if externe {
            self.note_audio_io_write(addr & !1, false);
        }
    }

    fn tick(&mut self, cycles: u64) {
        // Appel explicite à la méthode inhérente (éviter l'auto-récursion).
        MemoryMap::tick(self, cycles);
    }

    /// Fast-forward S2-07 : la surcharge est **obligatoire** sur un bus à
    /// fenêtre S2-16 — le défaut (« appel `tick` ») cloîtrait la fenêtre
    /// (`in_instruction` faux, `pre_ticked` à zéro) et le `tick` de fin
    /// recompterait l'attente. Ici les cycles s'accumulent dans
    /// `pre_ticked` sans clore la fenêtre (voir la méthode inhérente).
    fn tick_during_instruction(&mut self, cycles: u64) {
        // Appel explicite à la méthode inhérente (éviter l'auto-récursion).
        MemoryMap::tick_during_instruction(self, cycles);
    }

    /// **Blocage CPU par DMA** (S2-19c) : mGBA ne pose `gba->cpuBlocked =
    /// true` que dans `GBADMAService` (`src/gba/dma.c` L270), au **premier
    /// service réel** — ni à l'écriture de `CNT_H` (`GBADMAWriteCNT_HI` ne
    /// fait que dater `when = now + 3`), ni au déclenchement PPU
    /// (`GBADMARunHblank`/`RunVblank`). Le drapeau est dérivé de l'état réel
    /// des canaux : `premier` reste vrai jusqu'au service du premier mot,
    /// `actif` reste vrai jusqu'à la finalisation **datée** `fin` (pénalité
    /// `+2` incluse). Aucun drapeau dupliqué : `dma` est déjà
    /// `Serialize`/`Deserialize` (Time-Travel), donc l'état reste cohérent à
    /// la restauration d'un instantané.
    fn cpu_blocked(&self) -> bool {
        self.dma.iter().any(|etat| etat.actif && !etat.premier)
    }

    /// Avance le `Scheduler` **elle-même** jusqu'à la levée du blocage CPU
    /// (S2-19c, mGBA `GBAProcessEvents` L331-359) et retourne les cycles
    /// ainsi avancés. Ces cycles sont **déjà portés par le bus** : le CPU ne
    /// doit pas les repasser à [`Bus::tick`], seulement les ajouter à son
    /// total — d'où l'appel à [`MemoryMap::advance_time`] (et non à
    /// [`MemoryMap::tick`], qui cloîtrait la fenêtre S2-16).
    ///
    /// Un saut vise la finalisation `fin` dès qu'elle est connue ; sinon il
    /// vise le service suivant — `advance_time` y consomme les événements
    /// dus, y compris les PPU, dans l'ordre chronologique. La garde
    /// [`PAS_MAX_BLOCAGE_CPU`] borne la boucle de façon déterministe (jamais
    /// d'attente sans échéance).
    fn tick_until_cpu_ready(&mut self) -> u64 {
        if !self.cpu_blocked() {
            return 0;
        }
        let debut = self.scheduler.now();
        for _ in 0..PAS_MAX_BLOCAGE_CPU {
            if !self.cpu_blocked() {
                break;
            }
            let Some(echeance) = self.dma_echeance_attente() else {
                break; // aucune échéance : repli sans boucle ni panique
            };
            let maintenant = self.scheduler.now();
            // `saturating_sub` : une échéance déjà passée est consommée par
            // `advance_time(0)`, qui vide la file des événements dus.
            self.advance_time(echeance.saturating_sub(maintenant));
        }
        self.scheduler.now().saturating_sub(debut)
    }

    /// **Fenêtre d'exécution imbriquée** (ticket count-up, contrat PR #41,
    /// ADR-004 §3) : sauvegarde LIFO de l'état de l'instruction externe dans
    /// [`MemoryMap::fenetres`], puis remise de la fenêtre de travail à
    /// l'état d'une instruction **fraîche** — les instructions imbriquées
    /// (entrée IRQ + stub BIOS + handler) font leur propre cycle sans
    /// détruire la comptabilité de l'externe.
    ///
    /// L'instantané couvre l'inventaire complet de [`FenetreImbree`] (audit
    /// PR #40 §3) ; le temps, les contenus mémoire, les Timers, le DMA et
    /// `open_bus` **fluxent** (les effets du handler doivent persister).
    /// Ni l'entrée ni la sortie n'avancent le scheduler (contrat) : pendant
    /// la fenêtre, le temps ne passe que par les `tick` des instructions
    /// imbriquées.
    ///
    /// Réentrable en **LIFO** (un handler peut lui-même déclencher un SWI) ;
    /// zéro panique — voir le contrat du trait pour l'imbalance.
    fn enter_nested_execution(&mut self) {
        let entree = self.scheduler.now();
        self.fenetres.push(FenetreImbree {
            entree,
            in_instruction: self.in_instruction,
            pre_ticked: self.pre_ticked,
            access_cycles: self.access_cycles,
            access_depth: self.access_depth,
            access_stall: self.access_stall,
            access_stall_lecture: self.access_stall_lecture,
            speculative: self.speculative,
            exec_pc: self.exec_pc,
            exec_thumb: self.exec_thumb,
            last_exec: self.last_exec,
            last_prefetched_pc: self.last_prefetched_pc,
            bios_exec: self.bios_exec,
            bios_prefetch: self.bios_prefetch,
        });
        // Fenêtre de travail = instruction fraîche (le premier
        // `reset_access_cycles`/`set_exec_context` d'une instruction
        // imbriquée trouvera cet état, pas celui de l'externe).
        self.in_instruction = false;
        self.pre_ticked = 0;
        self.access_cycles = 0;
        self.access_depth = 0;
        self.access_stall = false;
        self.access_stall_lecture = false;
        self.speculative = false;
    }

    /// Ferme la fenêtre ouverte par [`Bus::enter_nested_execution`] :
    /// restaure l'instantané au sommet de la pile (LIFO) — voir le contrat
    /// du trait. Sans fenêtre ouverte : **no-op** (zéro panique).
    ///
    /// # Pré-billing du temps imbriqué (comptabilité ADR-004 §3)
    ///
    /// La restauration n'est pas strictement « à l'identique » pour
    /// `pre_ticked` : le temps **réellement écoulé** pendant la fenêtre
    /// (`now − entree`, avancé par les `tick` des instructions imbriquées)
    /// est **ajouté** au pré-tick restauré. C'est la sémantique même de
    /// `pre_ticked` (« cycles déjà avancés pendant l'instruction en
    /// cours ») : le `tick` de fin d'instruction externe décompte alors
    /// `total − pre_ticked` et **ne re-bille pas** la fenêtre, tandis que
    /// son total la facture une seule fois (via `attente` de `exec_swi`).
    /// Sans cet ajout, `t1 − t0` dépasserait `cycles` du temps de la
    /// fenêtre (contrat 2 de `tests/cpu_swi_nested.rs`) ; avec un total
    /// externe qui l'exclurait, le `saturating_sub` du `tick` s'écrêterait
    /// et le temps de la fenêtre serait perdu. Les deux invariants
    /// (« aucun cycle perdu, aucun double comptage ») tiennent ainsi :
    ///
    /// ```text
    /// t1 − t0 = réveil (pre_ticked) + fenêtre (ticks imbriqués)
    ///         + (total − pre_ticked restauré+fenêtre) = total = cycles
    /// ```
    fn exit_nested_execution(&mut self) {
        let Some(snap) = self.fenetres.pop() else {
            return; // sans fenêtre ouverte : no-op (contrat)
        };
        let ecoule = self.scheduler.now().saturating_sub(snap.entree);
        self.in_instruction = snap.in_instruction;
        self.pre_ticked = snap.pre_ticked.saturating_add(ecoule);
        self.access_cycles = snap.access_cycles;
        self.access_depth = snap.access_depth;
        self.access_stall = snap.access_stall;
        self.access_stall_lecture = snap.access_stall_lecture;
        self.speculative = snap.speculative;
        self.exec_pc = snap.exec_pc;
        self.exec_thumb = snap.exec_thumb;
        self.last_exec = snap.last_exec;
        self.last_prefetched_pc = snap.last_prefetched_pc;
        self.bios_exec = snap.bios_exec;
        self.bios_prefetch = snap.bios_prefetch;
    }

    /// `IME && (IE & IF)` — ticket S2-04.
    fn irq_pending(&self) -> bool {
        let enabled = self
            .io
            .get(IME_OFFSET)
            .map(|value| value & 1 == 1)
            .unwrap_or(false);
        if !enabled {
            return false;
        }
        self.read_io16(IE_OFFSET) & self.read_io16(IF_OFFSET) != 0
    }

    /// **Réveil des attentes** `Halt` / `IntrWait` / `VBlankIntrWait`
    /// (S2-07) : `IE & IF ≠ 0` avec **`IME` indifférent** (GBATEK HALTCNT
    /// « until IE AND IF becomes nonzero, **IME don't care** ») — distinct
    /// de [`Bus::irq_pending`], qui exige `IME` : le réveil a donc lieu
    /// même avec `IME = 0`, sans que le SWI n'entre en IRQ (`irq_pending`
    /// reste faux au retour).
    fn wake_pending(&self) -> bool {
        self.read_io16(IE_OFFSET) & self.read_io16(IF_OFFSET) != 0
    }

    /// **Dispatch d'IRQ dû** (S2-18 lot A) : la ligne `IME && (IE & IF)`
    /// **et** l'échéance de l'événement IRQ dues (mGBA `_triggerIRQ` re-teste
    /// `IE & IF` et n'entre en IRQ qu'à l'échéance). Avant l'échéance, le
    /// dispatch est faux même si `IF` est déjà posé ; à l'échéance,
    /// `advance_time` a consommé `irq_deadline` et la garde temporelle
    /// `is_none()` est alors satisfaite — elle reste en **ceinture-bretelles**
    /// pour tout appelant qui interrogerait le prédicat sans avoir avancé le
    /// temps jusqu'à l'échéance. Sans échéance armée, le prédicat retombe sur
    /// la ligne (comportement du défaut du trait : bus de test, ligne déjà
    /// haute).
    fn irq_dispatchable(&self) -> bool {
        self.irq_pending() && self.irq_deadline.is_none()
    }

    /// **Réveil d'attente dû** (S2-18 lot A) : mGBA `_triggerIRQ`
    /// (`src/gba/gba.c` L1035-1047) réveille (`halted = 0`) **à l'échéance**,
    /// **avant** de re-tester `IE & IF` — le réveil dépend donc de l'échéance,
    /// pas de l'état de la ligne à cet instant. `irq_wake` est le témoin de
    /// cette échéance consommée (posé dans `advance_time`, remis à `false`
    /// au début de chaque instruction) ; sans échéance en cours et sans
    /// réveil dû, le prédicat retombe sur la ligne
    /// ([`Bus::wake_pending`], `IME` indifférent).
    fn wake_dispatchable(&self) -> bool {
        self.irq_wake || (self.irq_deadline.is_none() && self.wake_pending())
    }

    /// **Open bus** (ADR-004 §2) : valeur poussée par le CPU avant chaque
    /// instruction (dernière instruction pré-fetchée) — restituée par les
    /// lectures I/O *write-only* et la zone `04000400h-0FFFFFFFh`.
    fn set_open_bus(&mut self, value: u16) {
        self.open_bus = value;
    }

    /// Chargement d'image : remplacement **direct** de la fenêtre ROM —
    /// les écritures `write8` applicatives vers GamePak sont ignorées
    /// (GBATEK Write « - »), le contrat fournit donc ce chemin dédié
    /// (`arch/bus-load-rom`).
    fn load_rom(&mut self, image: &[u8]) {
        self.rom.clear();
        self.rom.extend_from_slice(image);
    }

    /// Chargement d'image BIOS (16 Ko, placement manuel — ADR-003) :
    /// remplacement **direct** de la région `bios` (le stub de dispatch
    /// IRQ S2-10 est octet-identique au vrai BIOS à `18h`/`128h-13Ch`, le
    /// reste de l'image apporte notamment la séquence de retour SWI
    /// `188h-190h`). Au-delà de 16 Ko, l'image est tronquée.
    fn load_bios(&mut self, image: &[u8]) {
        let len = image.len().min(BIOS_SIZE);
        if let (Some(slot), Some(bytes)) = (self.bios.get_mut(0..len), image.get(0..len)) {
            slot.copy_from_slice(bytes);
        }
    }

    /// **Waitstates** (ADR-004 §3) : remise à zéro du compteur d'accès
    /// avant chaque instruction (`Cpu::step_instruction`).
    ///
    /// **Latence de dispatch IRQ** (S2-18 lot A) : c'est aussi la
    /// **frontière d'instruction** qui remet [`MemoryMap::irq_wake`] à
    /// `false`. Un réveil dû ne doit pas survivre d'une instruction à
    /// l'autre (sinon toute `swi Halt` ultérieure rendrait la main
    /// immédiatement, même après acquittement) : il n'est consommé que
    /// **pendant** une boucle d'attente ([`Bus::wake_dispatchable`] entre
    /// deux `tick_during_instruction`) ou avant l'instruction par le repli
    /// de ligne ([`MemoryMap::wake_pending`]). L'**échéance**
    /// ([`MemoryMap::irq_deadline`]) n'est en revanche pas touchée : elle
    /// est absolue et se consomme dans `advance_time`.
    fn reset_access_cycles(&mut self) {
        self.access_cycles = 0;
        self.access_stall = false;
        self.access_stall_lecture = false;
        // S2-16 : aucune instruction en cours (par défaut) — le tick de fin
        // d'instruction a déjà consommé les cycles pré-comptés.
        self.in_instruction = false;
        self.pre_ticked = 0;
        // S2-18 lot A : le réveil IRQ ne franchit pas la frontière
        // d'instruction (voir la doc ci-dessus).
        self.irq_wake = false;
    }

    /// Consomme et retourne les cycles d'accès de l'instruction en cours.
    ///
    /// Contribution **mémoire complète** (S2-15) : l'attente des accès,
    /// éventuellement ajustée par le buffer de prefetch quand la cible est
    /// sous la cartouche (mGBA `GBAMemoryStall`), **plus** la pénalité
    /// `N − S` de la région d'exécution ajoutée une seule fois par
    /// instruction (mGBA `*_POST_BODY`). Le CPU ajoute cette valeur telle
    /// quelle — il ne ré-applique plus la pénalité.
    ///
    /// Depuis S2-15b, [`Self::prefetch_stall`] ne rend le cycle de
    /// contribution bus manquant qu'à un **chargement Thumb** à `S = 1`
    /// (ROM + prefetch actif) : les écritures et le mode ARM conservent la
    /// compensation mGBA intégrale, sans cycle supplémentaire.
    ///
    /// Le résultat est toujours **positif** : `GBAMemoryStall` ne peut pas
    /// compenser plus que la pénalité qu'il précède (borne à zéro par
    /// sécurité, règle zéro panic).
    fn take_access_cycles(&mut self) -> u64 {
        let raw = self.access_cycles;
        let stall = self.access_stall;
        self.access_cycles = 0;
        self.access_stall = false;
        if raw == 0 {
            return 0;
        }
        let mut wait = i64::try_from(raw).unwrap_or(i64::MAX);
        if stall {
            wait = self.prefetch_stall(wait);
        }
        let penalty = self.access_penalty_cycles(self.exec_pc, self.exec_thumb);
        wait = wait.saturating_add(i64::try_from(penalty).unwrap_or(i64::MAX));
        u64::try_from(wait.max(0)).unwrap_or(0)
    }

    /// Coût de pré-fetch (mGBA `ARM/THUMB_PREFETCH_CYCLES` hors le `1`) :
    /// **S** de la région pour le mode courant.
    fn fetch_cycles(&mut self, addr: u32, thumb: bool) -> u64 {
        let (_, s16, _, s32) = self.region_waits(addr);
        if thumb { s16 } else { s32 }
    }

    /// Rechargement de pipeline après branchement (mGBA
    /// `ARM/ThumbWritePC`) : `2 + N + S` de la région cible.
    fn branch_refill_cycles(&mut self, addr: u32, thumb: bool) -> u64 {
        let (n16, s16, n32, s32) = self.region_waits(addr);
        let inner = if thumb { n16 + s16 } else { n32 + s32 };
        2 + inner
    }

    /// Pénalité load/store (mGBA `*_LOAD/STORE_POST_BODY`) : `N − S` de
    /// la région d'exécution (le fetch reste séquentiel).
    fn access_penalty_cycles(&mut self, addr: u32, thumb: bool) -> u64 {
        let (n16, s16, n32, s32) = self.region_waits(addr);
        if thumb {
            n16.saturating_sub(s16)
        } else {
            n32.saturating_sub(s32)
        }
    }

    /// Pré-fetch spéculatif (open bus ADR-004 §2) : les accès pendant la
    /// fenêtre ne sont pas comptabilisés.
    fn set_speculative(&mut self, speculative: bool) {
        self.speculative = speculative;
    }

    /// Contexte d'exécution (S2-15) : mémorise le fetch et le mode, et
    /// remet le fil d'eau de prefetch à zéro sur **discontinuité** du PC —
    /// mGBA `GBASetActiveRegion` fait de même à chaque `ARMWritePC`
    /// (branche, `BX`, `LDR pc`, entrée d'exception).
    ///
    /// S2-16 : ouvre aussi la fenêtre « instruction en cours » — les
    /// lectures de compteur `TMxCNT_L` qui suivent projettent l'avancement
    /// intra-instruction ([`MemoryMap::cycles_lecture_compteur`], sans
    /// mutation) et les écritures d'`enable` arment la recharge différée
    /// ([`MemoryMap::timer_recharge_pending`]).
    fn set_exec_context(&mut self, pc: u32, thumb: bool) {
        self.in_instruction = true;
        let sequential = self.last_exec.is_some_and(|(prev, prev_thumb)| {
            prev_thumb == thumb && prev.wrapping_add(if thumb { 2 } else { 4 }) == pc
        });
        if !sequential {
            self.last_prefetched_pc = 0;
        }
        self.last_exec = Some((pc, thumb));
        self.exec_pc = pc;
        self.exec_thumb = thumb;
    }

    /// Buffer de prefetch Game Pak — mGBA `GBAMemoryStall` (S2-15).
    ///
    /// Le CPU exécute en ROM et le bit 14 de WAITCNT est posé : les temps
    /// morts remplissent le buffer (8 demi-mots) et **compensent l'accès
    /// courant**. Le calcul compte les lectures séquentielles absorbables
    /// (`s + 1`, `s` = S16 de la région d'exécution), borne le nombre
    /// d'entrées par la distance au fil d'eau (`dist < 16`), convertit le
    /// cycle `N` de l'accès en `S`, puis retire les attentes ainsi payées.
    ///
    /// Retourne `wait` inchangé dès que l'une des deux conditions de
    /// GBATEK manque (prefetch désactivé, ou opcodes hors cartouche).
    ///
    /// **Correctif S2-15b (dérivé de GBATEK + `timing.c`)** : en Thumb à
    /// `S = 1`, une instruction ne prélève qu'**un** demi-mot
    /// (`fetch = 1 + S16`), tandis que `GBAMemoryStall` retranche `s + 1`,
    /// soit deux cycles morts : il manque un cycle de contribution bus.
    /// En ARM, `S32 = 2·S16 + 1` fournit deux demi-mots et deux cycles
    /// morts — `N32 − S32 = N16 − S16`, la compensation est déjà intégrale.
    /// La table distingue aussi la nature de l'accès : `ldrh` vaut
    /// `3 − 0 − 2 = 1` (table − calibration − base mGBA), `strh` vaut
    /// `2 − 0 − 2 = 0`. Le cycle n'est donc ajouté qu'aux **chargements
    /// Thumb à `S = 1`**, dans la valeur retournée — jamais dans `stall`,
    /// dont le fil d'eau du buffer reste inchangé.
    fn prefetch_stall(&mut self, mut wait: i64) -> i64 {
        if !self.prefetch_enabled() || self.exec_pc >> 24 < ROM_REGION {
            return wait;
        }
        let (n16, s16, _, _) = self.region_waits(self.exec_pc);
        let n = i64::try_from(n16).unwrap_or(0);
        let s = i64::try_from(s16).unwrap_or(0);

        // Demis-mots déjà remplis par les instructions précédentes.
        let dist = self.last_prefetched_pc.wrapping_sub(self.exec_pc);
        let mut previous_loads = 0_i64;
        let mut max_loads = 8_i64;
        if dist < 16 {
            previous_loads = i64::from(dist >> 1);
            max_loads -= previous_loads;
        }

        // Combien de lectures séquentielles le buffer peut-il encaisser ?
        let mut stall = s + 1;
        let mut loads = 1_i64;
        while stall < wait && loads < max_loads {
            stall += s;
            loads += 1;
        }
        self.last_prefetched_pc = self
            .exec_pc
            .wrapping_add(u32::try_from(2 * (loads + previous_loads - 1)).unwrap_or(0));

        if stall > wait {
            wait = stall;
        }
        // L'accès perd son cycle `N` (converti en `S`) et les attentes
        // séquentielles qu'il vient de payer disparaissent à leur tour.
        // Le cycle manquant d'un chargement Thumb à `S = 1` est ajouté
        // APRÈS la compensation : il est dû par le bus de données, pas par
        // le remplissage du buffer (le fil d'eau est déjà à jour ci-dessus).
        let cycle_lecture_thumb_s1 =
            i64::from(self.exec_thumb && self.access_stall_lecture && s == 1);
        wait - (n - s) - stall + cycle_lecture_thumb_s1
    }

    /// Région d'exécution du CPU (mGBA `GBASetActiveRegion`) : à la
    /// **sortie** de la région BIOS, `prefetch` (mot à `PC+8` de la
    /// dernière instruction exécutée en BIOS) devient le *dernier opcode
    /// fetché* — valeur restituée ensuite par les lectures de données.
    fn set_bios_exec(&mut self, in_bios: bool, prefetch: u32) {
        if self.bios_exec && !in_bios {
            self.bios_prefetch = prefetch;
        }
        self.bios_exec = in_bios;
    }

    /// Fin d'un SWI HLE : le BIOS matériel serait revenu par `movs pc, lr`
    /// (`188h`) — le pipeline pré-fetche `[18Ch, 190h]`, donc le *dernier
    /// opcode fetché* est le mot à `190h` de l'image (`E3A02004`, identique
    /// image officielle / HLE-BIOS mGBA — suite « BIOS load »).
    fn note_swi(&mut self) {
        if let Some(word) = self.bios.get(0x190..0x194) {
            self.bios_prefetch = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
        }
    }

    fn write32(&mut self, addr: u32, value: u32) {
        // Accès de données comptabilisés au niveau le plus externe :
        // l'assemblage interne (32 -> 16 -> 8) n'ajoute pas de coût
        // (mGBA : charge `N + 2`, écriture `N + 1` — ADR-004 §3).
        let externe = self.access_depth == 0;
        self.access_depth = self.access_depth.saturating_add(1);
        if externe && !self.speculative {
            self.note_access(addr, 4, true);
        }
        self.write32_body(addr, value);
        self.access_depth = self.access_depth.saturating_sub(1);
        // Latence de dispatch IRQ (S2-18 lot A) : écriture 32 bits à cheval
        // sur `IE`/`IF` (04000200h-04000203h) ou `IME` → échéance à +6
        // (mGBA `GBATestIRQ(gba, 1)`).
        self.arm_irq_on_io_write(addr & !3, 4);
        // Pont APU (S4-08) : un STR de 4 octets couvre deux demi-mots —
        // deux miroirs canoniques, dans l'ordre croissant des adresses.
        if externe {
            let base = addr & !3;
            self.note_audio_io_write(base, false);
            self.note_audio_io_write(base.wrapping_add(2), false);
        }
    }

    /// **Émetteur du pont APU** (S4-08, ADR-007) : conserve le miroir d'une
    /// écriture I/O déjà effectuée dans l'état sérialisable du bus. Surcharge
    /// le défaut no-op du trait : aucun bus de test n'est affecté, seul
    /// `MemoryMap` possède cette file.
    fn note_audio_write(&mut self, write: AudioRegisterWrite) {
        // Borne structurelle (ADR-007 §2) : la file est pré-allouée à la
        // construction ; avant chaque ajout on retire le miroir le plus
        // ancien si l'inventaire est complet. Aucune allocation, aucun cycle,
        // aucune adresse fabriquée — la borne ne trie pas les écritures.
        if self.audio_writes.len() >= CAPACITE_MIROIRS_AUDIO {
            let _ = self.audio_writes.pop_front();
        }
        self.audio_writes.push_back(write);
    }

    /// **Livraison FIFO** (S4-08, ADR-007) : chaque miroir est remis une
    /// seule fois, dans l'ordre d'émission, puis la file est vidée. Le drain
    /// ne touche ni au `Scheduler`, ni aux compteurs de timers, ni aux
    /// waitstates — c'est une simple consommation d'état.
    fn drain_audio_writes<S: AudioWriteSink>(&mut self, sink: &mut S) {
        // Le drain vide la file **en place** : le stockage pré-alloué survit
        // à chaque consommation (aucun `std::mem::take`, aucune réallocation)
        // et chaque miroir n'est livré qu'une fois, dans l'ordre d'émission.
        self.audio_byte_addr = None;
        while let Some(ecriture) = self.audio_writes.pop_front() {
            sink.accept_audio_write(ecriture);
        }
    }
}

#[cfg(test)]
mod tests {
    use gba_core::Bus;
    use gba_core::audio::{AudioRegisterWrite, AudioWriteSink};
    use std::collections::VecDeque;

    use super::{IF_OFFSET, MemoryMap};

    /// Contrat PR #41 : la fenêtre imbriquée sauve/restore l'état S2-16 et
    /// **pré-bille** le temps écoulé dans la fenêtre — invariant
    /// `t1 − t0 == cycles` (contrat 2 de `tests/cpu_swi_nested.rs`), zéro
    /// cycle perdu, zéro double comptage.
    #[test]
    fn fenetre_imbriquee_restaur_sans_perdre_le_temps() {
        let mut map = MemoryMap::new();
        // Instruction externe ouverte avec un pré-tick d'attente S2-07.
        map.set_exec_context(0x0800_0000, false);
        map.tick_during_instruction(7); // réveil fast-forward : pre_ticked = 7
        let avant = map.scheduler().now();

        map.enter_nested_execution();
        // Une instruction imbriquée facturée par son propre tick.
        map.tick_during_instruction(5);
        map.exit_nested_execution();

        assert_eq!(
            map.scheduler().now() - avant,
            5,
            "le temps de la fenêtre est avancé exactement une fois"
        );
        assert_eq!(
            map.pre_ticked, 12,
            "pré-tick restauré + temps réellement écoulé dans la fenêtre"
        );
        assert!(
            map.in_instruction,
            "l'instruction externe redevient active à la fermeture"
        );
    }

    /// LIFO (un handler peut lui-même déclencher un SWI) + **zéro panique**
    /// sur imbalance : `exit` sans fenêtre = no-op ; un `enter` non
    /// refermé laisse son instantané en pile (comportement documenté).
    #[test]
    fn fenetres_imbriquees_sont_lifo_sans_panique() {
        let mut map = MemoryMap::new();
        map.set_exec_context(0x0800_0000, false);
        map.tick_during_instruction(3);
        let avant = map.scheduler().now();

        map.enter_nested_execution();
        map.tick_during_instruction(2);
        map.enter_nested_execution(); // SWI pris dans le handler
        map.tick_during_instruction(4);
        map.exit_nested_execution();
        map.exit_nested_execution();

        assert_eq!(
            map.scheduler().now() - avant,
            6,
            "temps des deux fenêtres emboîtées"
        );
        assert_eq!(
            map.pre_ticked, 9,
            "pré-tick externe + temps des deux fenêtres (LIFO)"
        );
        assert!(
            map.in_instruction,
            "restauration depuis le plus ancien état"
        );

        // `exit` sans fenêtre ouverte : no-op (zéro panique).
        map.exit_nested_execution();
        assert_eq!(map.pre_ticked, 9);

        // `enter` non refermé : l'instantané reste en pile, les paires
        // suivantes continuent en LIFO au-dessus — état résiduel documenté,
        // aucune panique.
        map.enter_nested_execution();
        map.enter_nested_execution();
        map.exit_nested_execution();
        map.exit_nested_execution();
        assert_eq!(
            map.pre_ticked, 9,
            "la pile résiduelle ne casse pas les paires suivantes"
        );
        assert!(map.in_instruction);
    }

    /// Montage DMA1 NOW (`STRH` latché à `now`) : 32 bits, source IWRAM,
    /// destination IWRAM, `mots` unités. Aucune lecture n'avance l'horloge.
    fn dma1_iwram(map: &mut MemoryMap, mots: u16) {
        map.write16(0x0400_0204, 0x0014); // WAITCNT (N=3 / S=1)
        for index in 0..u32::from(mots) {
            map.write32(
                0x0300_1000_u32.wrapping_add(index.wrapping_mul(4)),
                0x1100_0000_u32.wrapping_add(index),
            );
        }
        map.write32(0x0400_00BC, 0x0300_1000); // SAD
        map.write32(0x0400_00C0, 0x0300_2000); // DAD
        map.write16(0x0400_00C4, mots); // CNT_L
        map.write16(0x0400_00C6, 0x8000 | 0x0400); // CNT_H : enable + 32 bits
    }

    /// Le blocage dérivé de `dma` suit le **premier service** (mGBA
    /// `GBADMAService` L270) puis la finalisation datée (pénalité `+2`
    /// comprise) — aucun état dupliqué.
    #[test]
    fn blocage_cpu_suit_premier_service_et_finalisation_dma() {
        let mut map = MemoryMap::new();
        assert!(!map.cpu_blocked());
        dma1_iwram(&mut map, 1);
        map.tick(2); // now = 2 ; le service est dû à 3
        assert!(
            !map.cpu_blocked(),
            "l'armement seul ne bloque pas le CPU (mGBA : `when = now + 3`)"
        );
        map.tick(1); // now = 3 : 1er mot servi
        assert!(map.cpu_blocked(), "le 1er service pose `cpuBlocked`");
        map.tick(4); // now = 7 = 3 + 2 + 2 (pénalité incluse)
        assert_eq!(map.scheduler().now(), 7);
        assert!(
            !map.cpu_blocked(),
            "plus aucun canal actif à la finalisation"
        );
    }

    /// Bus sans DMA : les défauts du trait sont préservés (aucune attente).
    #[test]
    fn attente_cpu_sans_dma_est_nulle() {
        let mut map = MemoryMap::new();
        assert!(!map.cpu_blocked());
        assert_eq!(map.tick_until_cpu_ready(), 0);
        assert_eq!(map.scheduler().now(), 0);
    }

    /// L'attente avance le scheduler jusqu'à la fin **datée** et ramène
    /// exactement les cycles déjà portés par le bus (pas de re-tick).
    #[test]
    fn attente_cpu_consomme_les_mots_une_seule_fois() {
        let mut map = MemoryMap::new();
        dma1_iwram(&mut map, 16);
        map.tick(3); // now = 3 : le 1er service a eu lieu, le CPU est bloqué
        assert!(map.cpu_blocked());
        let cycles = map.tick_until_cpu_ready();
        assert_eq!(cycles, 34, "3 + 2 + 15×2 + 2 − 3");
        assert_eq!(map.scheduler().now(), 37);
        assert!(!map.cpu_blocked());
        assert_eq!(map.read32(0x0300_2000), 0x1100_0000, "1er mot servi");
        assert_eq!(map.read32(0x0300_203C), 0x1100_000F, "dernier mot servi");
    }

    /// Consommateur local des miroirs : observable pur, sans effet matériel.
    #[derive(Debug, Default)]
    struct RecepteurAudio {
        ecritures: Vec<AudioRegisterWrite>,
    }

    impl AudioWriteSink for RecepteurAudio {
        fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
            self.ecritures.push(write);
        }
    }

    /// ADR-001 : la file fait partie de l'état sérialisable du bus — aucun
    /// `serde(skip)` n'est toléré sur les miroirs en attente.
    #[test]
    fn file_audio_est_serialisable_avec_la_carte() {
        fn est_serialisable<T: serde::Serialize + serde::de::DeserializeOwned>() {}
        est_serialisable::<AudioRegisterWrite>();
        est_serialisable::<VecDeque<AudioRegisterWrite>>();
        est_serialisable::<MemoryMap>();
    }

    /// Un STR de 4 octets couvre deux registres 16 bits : deux miroirs dans
    /// l'ordre des adresses, jamais un par octet assemblé en interne, et
    /// aucun cycle ajouté.
    #[test]
    fn ecriture_32_bits_emet_deux_miroirs_sans_duplicata() {
        let mut map = MemoryMap::new();
        let cycle = map.scheduler().now();
        map.write32(0x0400_0100, 0x0080_F000);
        let mut recepteur = RecepteurAudio::default();
        map.drain_audio_writes(&mut recepteur);
        assert_eq!(
            recepteur.ecritures,
            vec![
                AudioRegisterWrite::new(0x0400_0100, 0xF000),
                AudioRegisterWrite::new(0x0400_0102, 0x0080),
            ]
        );
        assert_eq!(map.scheduler().now(), cycle);
        map.drain_audio_writes(&mut recepteur);
        assert_eq!(recepteur.ecritures.len(), 2, "file vidée après le drain");
    }

    /// La coalescence octet→demi-mot ne doit pas « avaler » l'écriture
    /// demi-mot suivante : un STRH clôt la paire et garde son propre miroir.
    #[test]
    fn paire_d_octets_est_cloturee_par_le_demi_mot_suivant() {
        let mut map = MemoryMap::new();
        map.write8(0x0400_0100, 0x34);
        map.write8(0x0400_0101, 0x12);
        map.write16(0x0400_0100, 0xABCD);
        let mut recepteur = RecepteurAudio::default();
        map.drain_audio_writes(&mut recepteur);
        assert_eq!(
            recepteur.ecritures,
            vec![
                AudioRegisterWrite::new(0x0400_0100, 0x1234),
                AudioRegisterWrite::new(0x0400_0100, 0xABCD),
            ]
        );
    }

    /// W11 / S2-27 — la projection pure d'un compteur doit être **égale**
    /// au résultat d'un `advance_time` du même chunk (GBATEK « Timers » :
    /// préscaleur absolu, repli `0x1_0000` + recharge), pour tout préscaleur
    /// et toute longueur de chunk. Aucune valeur d'oracle : la référence est
    /// le moteur de timers existant, exécuté sur une copie de l'état.
    #[test]
    fn projection_compteur_egale_le_tick_reel_sans_muter_le_bus() {
        for controle in [0x80_u16, 0x81, 0x82, 0x83] {
            let mut base = MemoryMap::new();
            base.write16(0x0400_0100, 0xFF00);
            base.write16(0x0400_0102, controle | 0x0040);
            base.tick(5); // phase de préscaleur non nulle

            for cycles in [0_u64, 1, 5, 58, 64, 100, 1_000, 70_000] {
                let projetee = base.counter_projected(0, cycles);
                let maintenant = base.scheduler().now();
                let compteur_avant = base.timer_counter(0);
                let fraction_avant = base.timer_fraction[0];

                let mut reelle = base.clone();
                reelle.tick(cycles);

                assert_eq!(
                    projetee,
                    reelle.read16(0x0400_0100),
                    "préscaleur {controle:#04X}, chunk {cycles} : projection O(1)"
                );
                assert_eq!(base.scheduler().now(), maintenant, "aucun temps avancé");
                assert_eq!(base.timer_counter(0), compteur_avant, "compteur intact");
                assert_eq!(base.timer_fraction[0], fraction_avant, "phase intacte");
            }
        }
    }

    /// W11 / S2-27 — cascade `TM1` : la projection suit les débordements du
    /// parent et reste sans effet observable sur le bus appelant.
    #[test]
    fn projection_cascade_suit_le_parent_sans_effet_de_bord() {
        let mut base = MemoryMap::new();
        base.write16(0x0400_0100, 0xFF00);
        base.write16(0x0400_0102, 0x80 | 0x40); // TM0 /1 + IRQ
        base.write16(0x0400_0104, 0x0010);
        base.write16(0x0400_0106, 0x80 | 0x04); // TM1 cascade

        for cycles in [0_u64, 1, 255, 256, 257, 1_000, 70_000] {
            let projetees = [
                base.counter_projected(0, cycles),
                base.counter_projected(1, cycles),
            ];
            let if_avant = base.read16(0x0400_0202);
            let maintenant = base.scheduler().now();
            let prochaine = base.scheduler().next_cycle();

            let mut reelle = base.clone();
            reelle.tick(cycles);

            assert_eq!(
                projetees,
                [reelle.read16(0x0400_0100), reelle.read16(0x0400_0104)],
                "cascade, chunk {cycles} : projection des 2 compteurs"
            );
            assert_eq!(base.read16(0x0400_0202), if_avant, "IF intact");
            assert_eq!(base.scheduler().now(), maintenant, "temps intact");
            assert_eq!(base.scheduler().next_cycle(), prochaine, "échéance intacte");
        }
    }

    /// W13 — un désarmement écrit pendant l'instruction s'applique à
    /// l'horodatage de l'écriture (début de l'instruction, mGBA
    /// `GBATimerWriteTMCNT_HI`) : aucun cycle du chunk n'est compté avec
    /// l'ancien contrôle — compteur figé, ni IRQ ni cascade. La projection
    /// pure et `update_timers` lisent le même contrôle dans `io`.
    #[test]
    fn desarmement_pendant_instruction_fige_le_chunk_et_la_projection() {
        let mut map = MemoryMap::new();
        map.write16(0x0400_0100, 0x0100);
        map.write16(0x0400_0102, 0x80); // armé hors instruction, préscaleur /1
        map.set_exec_context(0x0800_0000, false);

        let avant = map.timer_counter(0);
        map.write16(0x0400_0102, 0); // TM0CNT_H = 0 au premier temps
        assert_eq!(
            map.counter_projected(0, 4),
            avant,
            "projection : le contrôle écrit gèle le compteur"
        );

        let if_avant = map.read16(0x0400_0202);
        map.tick(4);
        assert_eq!(map.read16(0x0400_0202), if_avant, "aucune IRQ levée");
        assert_eq!(
            map.timer_counter(0),
            avant,
            "aucun cycle du chunk n'est compté avec l'ancien contrôle"
        );

        let fige = map.timer_counter(0);
        map.tick(4);
        assert_eq!(map.timer_counter(0), fige, "timer éteint ensuite");
    }

    /// ADR-011 : l'observation des régions partagées est un demi-mot aligné,
    /// sans cycle, sans open bus, sans IRQ et sans effet sur le prefetch.
    #[test]
    fn lecture_brute_video_est_pure_et_alignee() {
        let mut map = MemoryMap::new();
        map.write16(0x0500_0000, 0x7FFF);
        map.write16(0x0601_0000, 0xFA95);
        map.write16(0x0700_0000, 0x1234);
        map.write16(0x0400_0000, 0x1000); // DISPCNT : bit 12 = objets

        let cycle = map.scheduler().now();
        let prochaine = map.scheduler().next_cycle();
        let acces = map.access_cycles;
        let profondeur = map.access_depth;
        let open_bus = map.open_bus;
        let if_avant = map.io[IF_OFFSET];

        assert_eq!(map.raw_read16(0x0500_0000), 0x7FFF);
        assert_eq!(
            map.raw_read16(0x0601_0001),
            0xFA95,
            "bit 0 ignoré (bus 16 bits)"
        );
        assert_eq!(map.raw_read16(0x0601_8000), 0xFA95, "miroir OBJ VRAM");
        assert_eq!(map.raw_read16(0x0700_0000), 0x1234);
        assert_eq!(map.raw_read16(0x0400_0000), 0x1000);
        assert_eq!(map.raw_read16(0x0300_0000), 0, "hors régions partagées");

        assert_eq!(map.scheduler().now(), cycle, "aucun temps avancé");
        assert_eq!(map.scheduler().next_cycle(), prochaine, "aucune échéance");
        assert_eq!(map.access_cycles, acces, "aucun waitstate");
        assert_eq!(map.access_depth, profondeur);
        assert_eq!(map.open_bus, open_bus, "open bus intact");
        assert_eq!(map.io[IF_OFFSET], if_avant, "IF intact");
    }

    /// Extension ADR-007 : Sound1 et FIFO A/B sont notifiés dans l'ordre
    /// GBATEK, avec coalescence des accès octet et sans cycle propre.
    #[test]
    fn pont_audio_son1_et_fifo_emettent_sans_cycle() {
        let mut map = MemoryMap::new();
        let cycle = map.scheduler().now();
        map.write16(0x0400_0060, 0x0012);
        map.write16(0x0400_0062, 0x0080);
        map.write16(0x0400_0064, 0x8000);
        map.write8(0x0400_00A0, 0x78);
        map.write8(0x0400_00A1, 0x56);
        map.write32(0x0400_00A4, 0x1234_5678);
        assert_eq!(map.scheduler().now(), cycle);

        let mut recepteur = RecepteurAudio::default();
        map.drain_audio_writes(&mut recepteur);
        assert_eq!(
            recepteur.ecritures,
            vec![
                AudioRegisterWrite::new(0x0400_0060, 0x0012),
                AudioRegisterWrite::new(0x0400_0062, 0x0080),
                AudioRegisterWrite::new(0x0400_0064, 0x8000),
                AudioRegisterWrite::new(0x0400_00A0, 0x5678),
                AudioRegisterWrite::new(0x0400_00A4, 0x5678),
                AudioRegisterWrite::new(0x0400_00A6, 0x1234),
            ]
        );
        assert_eq!(
            map.scheduler().now(),
            cycle,
            "le drain n'avance pas l'horloge"
        );
    }

    /// Les écritures DMA vers la FIFO passent par la fenêtre spéculative :
    /// le pont doit les notifier comme les écritures CPU, sans les facturer.
    #[test]
    fn ecritures_dma_vers_fifo_sont_notifiees() {
        let mut map = MemoryMap::new();
        map.set_speculative(true);
        map.write32(0x0400_00A0, 0x1234_5678);
        map.set_speculative(false);

        let mut recepteur = RecepteurAudio::default();
        map.drain_audio_writes(&mut recepteur);
        assert_eq!(
            recepteur.ecritures,
            vec![
                AudioRegisterWrite::new(0x0400_00A0, 0x5678),
                AudioRegisterWrite::new(0x0400_00A2, 0x1234),
            ]
        );
    }
}
