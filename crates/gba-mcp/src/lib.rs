//! `gba-mcp` — Observabilité de l'émulation : **Time-Travel**, désassembleur
//! live et serveur **MCP** (JSON-RPC).
//!
//! # Périmètre (`@dev-mcp`)
//!
//! - `RingBuffer` de *savalstates* sérialisés et compressés (capture complète
//!   de l'état toutes les `N` frames) permettant un rembobinage déterministe ;
//! - Désassembleur ARM/Thumb réutilisant le décodeur de `gba-cpu` ;
//! - Serveur MCP exposant des outils typés et documentés à un agent externe.
//!
//! # Outils MCP (spécification fonctionnelle)
//!
//! | Catégorie | Outils |
//! | :--- | :--- |
//! | Inspection d'état | `get_cpu_state`, `read_memory`, `disassemble_at` |
//! | Introspection graphique | `inspect_oam_sprites`, `get_video_state` |
//! | Contrôle temporel | `step_instruction`, `step_frame`, `step_frames`, `rewind_frames`, `save_snapshot`, `load_snapshot` |
//! | Contrôleur virtuel | `set_keypad_state(buttons, frames)`, `tap_keys(buttons, frames)` |
//! | Inspection des fonds | `read_bg_tile(bg_index, tx, ty)` |
//! | Debug (lot T2) | `write_memory`, `set_breakpoint`, `clear_breakpoint`, `list_breakpoints`, `continue` |
//! | Capture via `HoteVideo` (hôte `gba-app`) | `screenshot`, `capture_screen`, `dump_framebuffer` (alias) |
//! | Diagnostic matériel | `detect_panic` |
//! | Chargement (capacité hôte) | `load_rom(path)` — absent sans [`ChargeurRom`] |
//!
//! `read_memory` lit le **bus** de la machine attachée (EWRAM `02000000h`,
//! IWRAM `03000000h` inclus) avec un paramètre `width` en 8/16/32 bits, et
//! retombe sur le miroir de session de 64 Ko sans machine. La lecture pure
//! `Bus::raw_read16` est volontairement limitée aux régions partagées
//! IO/palette/VRAM/OAM (GBATEK) : elle renvoie **0** en EWRAM et IWRAM, où
//! seul un accès bus générique donne la valeur réellement stockée.
//!
//! `step_frames(frames, keys)` applique le masque KEYINPUT (actif à haut) au
//! début de **chaque** frame, exécute `CYCLES_PER_FRAME` cycles par frame via
//! `Cpu::step_instruction`, draine les écritures audio avant d'avancer
//! l'horloge audio, et borne le nombre de frames. Les événements déjà émis
//! par l'ordonnanceur sont drainés après chaque pas puis transmis au hook
//! [`HoteVideo`] avec le bus immuable. Le pipeline de rendu reste chez
//! l'hôte `gba-app` : `gba-mcp` n'instancie aucun PPU.
//!
//! `tap_keys(buttons, frames)` presse le masque fourni sur la machine attachée,
//! avance par le chemin officiel `step_frames`, puis relâche explicitement le
//! masque à zéro : l'hôte voit ainsi une transition relâché → pressé → relâché,
//! sans aucune touche fabriquée ni écriture directe de `KEYINPUT`.
//! `read_bg_tile(bg_index, tx, ty)` lit `BGxCNT` sur le bus de la machine
//! attachée et en dérive la base de tuiles, la base de carte et la taille
//! (GBATEK) pour renvoyer l'identifiant de tuile de l'entrée de carte ; aucune
//! adresse de carte n'est figée et aucune ROM n'est relue à l'exécution.
//!
//! # Invariants techniques
//!
//! 1. Les réponses JSON-RPC restent concises et structurées pour ne pas
//!    saturer la fenêtre de contexte de l'agent appelant.
//! 2. Toute structure d'état dérive `Serialize` + `Deserialize`.
//! 3. Dépendances : `gba-core` (contrats), `gba-cpu` (décodeur et CPU attaché)
//!    et `gba-mem` (machine attachée) — aucun cycle inter-crates.
//!
//! # Protocole MCP et transport stdio
//!
//! En plus des outils, `McpServer::handle` prend en charge `initialize`,
//! `ping`, `tools/list` et `tools/call`. La notification
//! `notifications/initialized` ne reçoit aucune réponse. Ces méthodes sont
//! pures : `initialize` annonce les capacités sans réinitialiser la session.
//! [`run_io`] est le point d'entrée testable : il lit l'entrée standard
//! (`stdin`) **un objet JSON par ligne**, réserve `sortie` aux réponses du
//! protocole et envoie ses diagnostics sur `err`. [`run_io_avec_video`] est
//! la même boucle avec un hook vidéo hôte ; `run_io` lui délègue avec un
//! hôte nul. Le binaire hôte n'est qu'une enveloppe autour de la bibliothèque.
//!
//! Les outils de capture (`capture_screen`, `screenshot` et leur alias
//! `dump_framebuffer`) deviennent exécutables quand le binaire stdio
//! `gba-mcp-server` fournit un [`HoteVideo`] issu de `gba-app` : `gba-app`
//! possède le PPU et l'encodeur PNG, `gba-mcp` ne fait que transmettre au hook
//! hôte les événements matériels et relayer le DTO [`CapturePng`]. Sans hôte
//! fourni (ex. `McpServer::handle` nu), `tools/call` répond `-32601` **sans
//! aucun effet de bord** : annoncer un outil ne le fait pas exécuter. La
//! capture reste hébergée par `gba-app` (framebuffer RGB555 240×160) : aucun
//! `gba-ppu`, aucun `png` et aucun PPU instancié ici.
//! `step_frames`, `get_video_state` et `detect_panic` sont exécutables ;
//! `detect_panic` est une observation pure de `DISPCNT` et des mots bruts de
//! la pile en EWRAM, sans symbole fabriqué ni oracle externe.
//! Les outils du lot T2 (`write_memory`, points d'arrêt et `continue`) le sont
//! également.
//! Le chargement d'une image ROM reste une affaire d'hôte : la bibliothèque ne
//! reçoit que des octets, par [`McpServer::charger_rom`], et n'effectue aucune
//! entrée/sortie fichier. L'outil `load_rom(path)` n'est annoncé et exécutable
//! que si l'hôte fournit un [`ChargeurRom`] : la lecture, la résolution du
//! chemin et le refus par défaut restent côté hôte. Un chargement réussi remet
//! à zéro session, machine, points d'arrêt, historiques et snapshots nommés
//! avant de demander à [`HoteVideo`] de réinitialiser sa présentation.
//!
//! # État d'avancement
//!
//! `RingBuffer` est opérationnel (vague W1) : historique borné par une
//! capacité, rembobinage non destructif et aller-retour `serde`. Le
//! désassembleur (S4-02, vague W3) délègue au décodeur pur de `gba-cpu` ;
//! le serveur MCP (S4-04, vague W4) traite les requêtes comme une fonction
//! pure, sans socket ni horloge. Le pas d'instruction (lot T2) cadence la
//! machine attachée avant de consigner la frontière déterministe ; le repli
//! sans machine conserve le `pc += 4` historique. L'exécution de frames
//! (volet outils jeu) cadence elle aussi la vraie `Cpu`, une frame entière
//! à la fois, avec masque clavier appliqué au début de chaque frame.

use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};

use gba_core::{AudioRegisterWrite, AudioWriteSink, Bus, Event, IrqWindow, Machine as _, RomError};
use gba_cpu::Operand as Op;
use gba_cpu::{
    AluOp, ArmKind, BlockMode, CYCLES_PER_FRAME, Condition, Cpu, HalfAccess, HalfOffset, HiOp,
    Instruction, InstructionObservation, Shift, ShiftOp, ThumbAluOp, ThumbKind, decode_arm,
    decode_thumb,
};
use gba_mem::MemoryMap;
use serde_json::{Map, Value, json};

/// Tampon circulaire de *savestates* sérialisés (vague W1).
///
/// Les états sont conservés du plus ancien au plus récent ; l'ajout d'un état
/// à capacité atteinte écarte l'état le plus ancien. Une capacité de zéro ne
/// conserve aucun état (aucune division n'est effectuée).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RingBuffer<T> {
    capacity: usize,
    states: VecDeque<T>,
}

impl<T> RingBuffer<T> {
    /// Crée un tampon de la capacité demandée, sans aucun état enregistré.
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            states: VecDeque::new(),
        }
    }

    /// Enregistre l'état le plus récent en écartant, si nécessaire, le plus
    /// ancien. Une capacité de zéro est un tampon inerte.
    pub fn push(&mut self, state: T) {
        if self.capacity == 0 {
            return;
        }
        if self.states.len() >= self.capacity {
            self.states.pop_front();
        }
        self.states.push_back(state);
    }

    /// Rembobine de `frames` frames sans modifier l'historique.
    ///
    /// Rend l'état daté de `frames` frames avant le plus récent (`rewind(1)`
    /// rend l'état immédiatement précédent), ou `None` si l'historique est
    /// trop court. Un rembobinage infructueux ne consomme aucun état.
    pub fn rewind(&mut self, frames: usize) -> Option<&T> {
        let recul = frames.checked_add(1)?;
        let index = self.states.len().checked_sub(recul)?;
        self.states.get(index)
    }

    /// Nombre d'états actuellement conservés.
    pub fn len(&self) -> usize {
        self.states.len()
    }

    /// Vrai si aucun état n'est conservé.
    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }
}

impl<T> Default for RingBuffer<T> {
    /// Historique apte à enregistrer, même lorsqu'il provient d'une session
    /// sérialisée avant l'ajout du champ : la capacité est celle des snapshots
    /// d'une session, pour que les prochaines frames soient bien consignées.
    fn default() -> Self {
        Self::new(CAPACITE_SNAPSHOTS)
    }
}

/// État d'exécution d'une fenêtre d'IRQ imbriquée (ADR-009).
///
/// Le descripteur matériel vient directement de `gba-core` ; la profondeur et
/// le miroir IF complètent le contrat de sérialisation consigné dans la
/// [`Session`]. Aucun de ces champs n'est exclu de la sérialisation.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct IrqWindowState {
    #[serde(flatten)]
    descriptor: IrqWindow,
    depth: u64,
    if_mirror: u16,
}

impl Default for IrqWindowState {
    fn default() -> Self {
        Self {
            descriptor: IrqWindow::GBATEK,
            depth: 0,
            if_mirror: 0,
        }
    }
}

/// Dernière observation d'une lecture brute vidéo (ADR-011) : adresse alignée
/// et demi-mot effectivement renvoyé par `Bus::raw_read16`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct VideoRawRead {
    address: u32,
    value: u16,
}

/// Dernière observation d'instruction, convertie en type possédé au point de
/// capture. `gba_cpu::InstructionObservation` porte un `&'static str` : il ne
/// peut pas être sérialisé dans un savestate, d'où cette copie explicite
/// (`String`) à la frontière machine → session uniquement.
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct InstructionObservationState {
    /// Adresse de fetch de l'instruction observée.
    pc: u32,
    /// Mnémonique issu du décodeur de `gba-cpu`.
    mnemonic: String,
    /// Cycles de l'instruction, tels que calculés par l'exécuteur.
    cycles: u64,
}

impl From<InstructionObservation> for InstructionObservationState {
    fn from(observation: InstructionObservation) -> Self {
        Self {
            pc: observation.pc,
            mnemonic: String::from(observation.mnemonic),
            cycles: observation.cycles,
        }
    }
}

/// État matériel du récepteur APU de l'hôte, en données pures (GBATEK).
///
/// Miroir **plat** de l'état sérialisable de l'APU : registres `SOUND1CNT_*`,
/// phase du canal 1, FIFO Direct Sound A/B et timers `TM0`..`TM3`. Aucun
/// pointeur, aucun trait objet, aucun `serde_json::Value` : uniquement des
/// registres et des compteurs matériels. Les champs sont plats (pas
/// d'enveloppe) pour que les savestates W16+ restent désérialisables.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EtatRecepteurApu {
    /// `SOUND1CNT_L` (NR10) — balayage, adresse GBATEK `0x0400_0060`.
    pub sound1cnt_l: u16,
    /// `SOUND1CNT_H` (NR11/NR12) — duty et enveloppe, `0x0400_0062`.
    pub sound1cnt_h: u16,
    /// `SOUND1CNT_X` (NR13/NR14) — fréquence et redémarrage, `0x0400_0064`.
    pub sound1cnt_x: u16,
    /// Cycles depuis le dernier redémarrage du canal 1, modulo la période.
    pub phase_abs: u64,
    /// Canal 1 actif (GBATEK NR14, bit 15 « Restart » écrit au moins une fois).
    pub sound1_actif: bool,
    /// FIFO Direct Sound A : 8 échantillons 16 bits au plus (GBATEK).
    pub fifo_a: Vec<i16>,
    /// FIFO Direct Sound B : 8 échantillons 16 bits au plus (GBATEK).
    pub fifo_b: Vec<i16>,
    /// Timers pilotant les FIFO A/B (valeurs `0..=3`), sérialisés tels quels.
    pub fifo_timers: [u8; 2],
    /// Recharges `TMnCNT_L` des quatre timers (`0x0400_0100 + 4n`).
    pub tm_cnt_l: [u16; 4],
    /// Contrôles `TMnCNT_H` (bit 7 = validation, bits 0-1 = préscaleur).
    pub tm_cnt_h: [u16; 4],
    /// Compteurs courants des quatre timers, tels que le bus les lit.
    pub tm_counter: [u16; 4],
    /// Cycles absolus déjà consommés par l'APU, origine de la phase.
    pub cycles_abs: u64,
    /// Phases partielles des préscaleurs des quatre timers.
    pub tm_partiel: [u64; 4],
    /// Dernier échantillon consommé par la FIFO A (`None` = repli PSG).
    pub courant_a: Option<i16>,
    /// Dernier échantillon consommé par la FIFO B (`None` = repli PSG).
    pub courant_b: Option<i16>,
}

/// Fournit l'état typé du récepteur APU de l'hôte (dispatch statique).
///
/// Implémenté côté hôte (`gba-app` / `RecepteurApuSilencieux`) et par le banc
/// (`RecepteurAudioBan`) : `gba-mcp` ne dépend d'aucun crate audio, aucun `dyn`
/// et aucun pointeur n'entre dans l'état sérialisable. La conversion lit
/// uniquement des registres et compteurs matériels déjà possédés par l'hôte,
/// sans cycle propre, sans horloge système et sans valeur d'oracle.
pub trait FournirEtatRecepteurApu {
    /// Expose l'état matériel courant du récepteur, en données pures.
    fn etat_recepteur_apu(&self) -> EtatRecepteurApu;
}

/// État matériel complet consigné dans le tampon de rembobinage.
///
/// Un snapshot est le miroir exact des champs de [`Session`] qui définissent
/// la machine (ADR-001), à l'exclusion des historiques : restaurer une frame
/// ne doit pas effacer le passé conservé dans le tampon circulaire. Il suit
/// la même règle que `save_snapshot`/`load_snapshot` — copie intégrale à la
/// consignation, réaffectation intégrale à la restauration — mais il ne porte
/// ni nom ni historique imbriqué, ce qui évite une structure récursive.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct Snapshot {
    /// Compteur de programme au point d'arrêt consigné.
    pc: u32,
    /// Mémoire adressable par octet (64 Ko).
    memory: Vec<u8>,
    /// Masque KEYINPUT au moment de la consignation.
    keypad: u16,
    /// Frames restantes de maintien du masque clavier.
    keypad_frames: u32,
    /// Compteur de frames au moment de la consignation.
    frames: u64,
    /// Compteur d'instructions au moment de la consignation.
    instructions: u64,
    /// Fenêtre d'IRQ imbriquée au moment de la consignation (ADR-009).
    #[serde(default)]
    irq_window: IrqWindowState,
    /// Observation vidéo `raw_read16` au moment de la consignation (ADR-011).
    #[serde(default)]
    video_raw_read: VideoRawRead,
    /// Écritures audio en attente de drain au moment de la consignation (ADR-007).
    #[serde(default)]
    pending_audio_writes: Vec<AudioRegisterWrite>,
    /// État typé du récepteur APU de l'hôte au moment de la consignation.
    #[serde(default)]
    etat_recepteur_apu: Option<EtatRecepteurApu>,
    /// Observation de la dernière instruction exécutée par la machine.
    #[serde(default)]
    derniere_observation: InstructionObservationState,
    /// Points d'arrêt actifs au point de consignation (Time-Travel).
    #[serde(default)]
    breakpoints: Vec<u32>,
    /// Cycle matériel courant (zéro pour le repli sans machine).
    #[serde(default)]
    cycles: u64,
}

impl Snapshot {
    /// Copie intégrale de l'état machine courant (aucun historique inclus).
    fn capturer(session: &Session) -> Self {
        Self {
            pc: session.pc,
            memory: session.memory.clone(),
            keypad: session.keypad,
            keypad_frames: session.keypad_frames,
            frames: session.frames,
            instructions: session.instructions,
            irq_window: session.irq_window.clone(),
            video_raw_read: session.video_raw_read,
            pending_audio_writes: session.pending_audio_writes.clone(),
            etat_recepteur_apu: session.etat_recepteur_apu.clone(),
            derniere_observation: session.derniere_observation.clone(),
            breakpoints: session.breakpoints.clone(),
            cycles: session.cycles,
        }
    }

    /// Restaure l'état machine, sans toucher aux historiques de la session.
    fn appliquer(&self, session: &mut Session) {
        session.pc = self.pc;
        session.memory.clone_from(&self.memory);
        session.keypad = self.keypad;
        session.keypad_frames = self.keypad_frames;
        session.frames = self.frames;
        session.instructions = self.instructions;
        session.irq_window = self.irq_window.clone();
        session.video_raw_read = self.video_raw_read;
        session
            .pending_audio_writes
            .clone_from(&self.pending_audio_writes);
        session.etat_recepteur_apu = self.etat_recepteur_apu.clone();
        session.derniere_observation = self.derniere_observation.clone();
        session.breakpoints.clone_from(&self.breakpoints);
        session.cycles = self.cycles;
    }
}

// ============================================================================
// Désassembleur live — formatage pur de l'`Instruction` décodée par gba-cpu
// ============================================================================
//
// Toute la chaîne de formatage est déterministe : aucun état global, aucune
// horloge, aucune allocation dépendante de l'environnement. Le décodage est
// délégué à `decode_arm` / `decode_thumb`, source de vérité partagée avec
// l'exécuteur : ce qui est affiché est exactement ce qui sera exécuté.

/// Nom lisible d'un registre, avec les alias conventionnels SP/LR/PC.
fn reg(numero: u8) -> String {
    match numero {
        13 => String::from("sp"),
        14 => String::from("lr"),
        15 => String::from("pc"),
        _ => format!("r{numero}"),
    }
}

/// Immédiat ARM au format hexadécimal minuscule.
fn immediat(valeur: u32) -> String {
    format!("#0x{valeur:x}")
}

/// Décalage signé de branchement (décimal, signe conservé).
fn branchement(offset: i32) -> String {
    format!("b #{offset}")
}

/// Suffixe de condition ARM (chaine vide pour AL, suffixe omis à l'affichage).
fn suffixe_condition(cond: Condition) -> &'static str {
    match cond {
        Condition::Eq => "eq",
        Condition::Ne => "ne",
        Condition::Cs => "cs",
        Condition::Cc => "cc",
        Condition::Mi => "mi",
        Condition::Pl => "pl",
        Condition::Vs => "vs",
        Condition::Vc => "vc",
        Condition::Hi => "hi",
        Condition::Ls => "ls",
        Condition::Ge => "ge",
        Condition::Lt => "lt",
        Condition::Gt => "gt",
        Condition::Le => "le",
        Condition::Al => "",
        Condition::Nv => "nv",
    }
}

/// Ajoute le suffixe de condition à un mnémonique (AL reste implicite).
fn mnemonic(cond: Condition, base: &str) -> String {
    let suffixe = suffixe_condition(cond);
    if suffixe.is_empty() {
        String::from(base)
    } else {
        format!("{base}{suffixe}")
    }
}

/// Mnémonique d'une opération ALU ARM.
fn nom_alu(op: AluOp) -> &'static str {
    match op {
        AluOp::And => "and",
        AluOp::Eor => "eor",
        AluOp::Sub => "sub",
        AluOp::Rsb => "rsb",
        AluOp::Add => "add",
        AluOp::Adc => "adc",
        AluOp::Sbc => "sbc",
        AluOp::Rsc => "rsc",
        AluOp::Tst => "tst",
        AluOp::Teq => "teq",
        AluOp::Cmp => "cmp",
        AluOp::Cmn => "cmn",
        AluOp::Orr => "orr",
        AluOp::Mov => "mov",
        AluOp::Bic => "bic",
        AluOp::Mvn => "mvn",
    }
}

/// Mnémonique d'une opération ALU registre Thumb.
fn nom_alu_thumb(op: ThumbAluOp) -> &'static str {
    match op {
        ThumbAluOp::And => "and",
        ThumbAluOp::Eor => "eor",
        ThumbAluOp::Lsl => "lsl",
        ThumbAluOp::Lsr => "lsr",
        ThumbAluOp::Asr => "asr",
        ThumbAluOp::Adc => "adc",
        ThumbAluOp::Sbc => "sbc",
        ThumbAluOp::Ror => "ror",
        ThumbAluOp::Tst => "tst",
        ThumbAluOp::Neg => "neg",
        ThumbAluOp::Cmp => "cmp",
        ThumbAluOp::Cmn => "cmn",
        ThumbAluOp::Orr => "orr",
        ThumbAluOp::Mul => "mul",
        ThumbAluOp::Bic => "bic",
        ThumbAluOp::Mvn => "mvn",
    }
}

/// Mnémonique d'une opération sur registres hauts Thumb.
fn nom_hi(op: HiOp) -> &'static str {
    match op {
        HiOp::Add => "add",
        HiOp::Cmp => "cmp",
        HiOp::Mov => "mov",
    }
}

/// Mnémonique d'un décalage Thumb.
fn nom_shift(op: ShiftOp) -> &'static str {
    match op {
        ShiftOp::Lsl => "lsl",
        ShiftOp::Lsr => "lsr",
        ShiftOp::Asr => "asr",
    }
}

/// Mnémonique d'un transfert demi-mot / signé.
fn nom_acces_demi(access: HalfAccess) -> &'static str {
    match access {
        HalfAccess::StoreHalf => "strh",
        HalfAccess::LoadHalf => "ldrh",
        HalfAccess::LoadSignedByte => "ldrsb",
        HalfAccess::LoadSignedHalf => "ldrsh",
    }
}

/// Suffixe de mode d'un transfert de bloc ARM.
fn nom_mode_bloc(mode: BlockMode) -> &'static str {
    match mode {
        BlockMode::Ia => "ia",
        BlockMode::Ib => "ib",
        BlockMode::Da => "da",
        BlockMode::Db => "db",
    }
}

/// Chaîne de décalage du *Barrel Shifter* ; vide pour LSL #0 (identité).
fn format_shift(shift: Shift) -> String {
    match shift {
        Shift::Lsl(0) => String::new(),
        Shift::Lsl(n) => format!("lsl #{n}"),
        Shift::Lsr(n) => format!("lsr #{n}"),
        Shift::Asr(n) => format!("asr #{n}"),
        Shift::Ror(0) => String::from("rrx"),
        Shift::Ror(n) => format!("ror #{n}"),
        Shift::LslByRegister(r) => format!("lsl {}", reg(r)),
        Shift::LsrByRegister(r) => format!("lsr {}", reg(r)),
        Shift::AsrByRegister(r) => format!("asr {}", reg(r)),
        Shift::RorByRegister(r) => format!("ror {}", reg(r)),
    }
}

/// Opérande ARM : immédiat rotaté ou registre éventuellement décalé.
fn format_operand(operand: Op) -> String {
    match operand {
        Op::Immediate(valeur) => immediat(valeur),
        Op::Register { rm, shift } => {
            let decalage = format_shift(shift);
            if decalage.is_empty() {
                reg(rm)
            } else {
                format!("{}, {decalage}", reg(rm))
            }
        }
    }
}

/// Liste de registres compactée en plages continues (`r4-r11, lr`).
fn format_liste(masque: u16) -> String {
    let mut morceaux: Vec<String> = Vec::new();
    let mut debut: Option<u8> = None;
    let mut index = 0u8;
    while index <= 16 {
        let present = index < 16 && (masque & (1u16 << index)) != 0;
        if let Some(d) = debut {
            if !present {
                if index == d + 1 {
                    morceaux.push(reg(d));
                } else {
                    morceaux.push(format!("{}-{}", reg(d), reg(index - 1)));
                }
                debut = None;
            }
        } else if present {
            debut = Some(index);
        }
        index += 1;
    }
    if morceaux.is_empty() {
        String::from("-")
    } else {
        morceaux.join(", ")
    }
}

/// Adresse ARM : indexation avant/après, sens de l'offset et write-back.
fn format_adresse(base: u8, offset: String, pre: bool, up: bool, write_back: bool) -> String {
    let valeur = if up { offset } else { format!("-{offset}") };
    if !pre {
        return format!("[{}], {valeur}", reg(base));
    }
    let suffixe = if write_back { "!" } else { "" };
    if valeur.is_empty() {
        format!("[{}{suffixe}]", reg(base))
    } else {
        format!("[{}, {valeur}]{suffixe}", reg(base))
    }
}

/// Adresse d'un transfert demi-mot (offset immédiat ou registre).
fn format_adresse_demi(
    base: u8,
    offset: HalfOffset,
    pre: bool,
    up: bool,
    write_back: bool,
) -> String {
    let valeur = match offset {
        HalfOffset::Immediate(v) => immediat(u32::from(v)),
        HalfOffset::Register(r) => reg(r),
    };
    format_adresse(base, valeur, pre, up, write_back)
}

/// Formatage d'une instruction ARM décodée.
fn format_arm(kind: ArmKind, cond: Condition) -> String {
    match kind {
        ArmKind::DataProcessing {
            op,
            set_flags,
            rn,
            rd,
            operand,
        } => {
            let nom = mnemonic(cond, nom_alu(op));
            let test = matches!(op, AluOp::Tst | AluOp::Teq | AluOp::Cmp | AluOp::Cmn);
            let suffixe = if set_flags && !test { "s" } else { "" };
            let m = format!("{nom}{suffixe}");
            let source = format_operand(operand);
            match op {
                AluOp::Tst | AluOp::Teq | AluOp::Cmp | AluOp::Cmn => {
                    format!("{m} {}, {source}", reg(rn))
                }
                AluOp::Mov | AluOp::Mvn => format!("{m} {}, {source}", reg(rd)),
                _ => format!("{m} {}, {}, {source}", reg(rd), reg(rn)),
            }
        }
        ArmKind::Multiply {
            accumulate,
            set_flags,
            rd,
            rn,
            rs,
            rm,
        } => {
            let base = if accumulate { "mla" } else { "mul" };
            let m = format!(
                "{}{}",
                mnemonic(cond, base),
                if set_flags { "s" } else { "" }
            );
            if accumulate {
                format!("{m} {}, {}, {}, {}", reg(rd), reg(rn), reg(rs), reg(rm))
            } else {
                format!("{m} {}, {}, {}", reg(rd), reg(rs), reg(rm))
            }
        }
        ArmKind::MultiplyLong {
            signed,
            accumulate,
            set_flags,
            rd_hi,
            rd_lo,
            rs,
            rm,
        } => {
            let base = match (signed, accumulate) {
                (false, false) => "umull",
                (false, true) => "umlal",
                (true, false) => "smull",
                (true, true) => "smlal",
            };
            let m = format!(
                "{}{}",
                mnemonic(cond, base),
                if set_flags { "s" } else { "" }
            );
            format!(
                "{m} {}, {}, {}, {}",
                reg(rd_lo),
                reg(rd_hi),
                reg(rs),
                reg(rm)
            )
        }
        ArmKind::SingleDataTransfer {
            load,
            byte,
            rd,
            rn,
            operand,
            pre_indexed,
            up,
            write_back,
        } => {
            let base = if load { "ldr" } else { "str" };
            let m = if byte {
                mnemonic(cond, &format!("{base}b"))
            } else {
                mnemonic(cond, base)
            };
            let adresse = format_adresse(rn, format_operand(operand), pre_indexed, up, write_back);
            format!("{m} {}, {adresse}", reg(rd))
        }
        ArmKind::HalfwordTransfer {
            access,
            rd,
            rn,
            offset,
            up,
            pre_indexed,
            write_back,
        } => {
            let m = mnemonic(cond, nom_acces_demi(access));
            let adresse = format_adresse_demi(rn, offset, pre_indexed, up, write_back);
            format!("{m} {}, {adresse}", reg(rd))
        }
        ArmKind::BlockTransfer {
            load,
            write_back,
            rn,
            registers,
            mode,
            user_bank,
        } => {
            let liste = format_liste(registers);
            // Pile conventionnelle : STMDB sp! = PUSH, LDMIA sp! = POP.
            if !load && rn == 13 && matches!(mode, BlockMode::Db) {
                return format!("push {{{liste}}}");
            }
            if load && rn == 13 && matches!(mode, BlockMode::Ia) {
                return format!("pop {{{liste}}}");
            }
            let base = if load { "ldm" } else { "stm" };
            let m = mnemonic(cond, base);
            let wb = if write_back { "!" } else { "" };
            let bank = if user_bank { "^" } else { "" };
            format!(
                "{m}{} {}{wb}, {{{liste}}}{bank}",
                nom_mode_bloc(mode),
                reg(rn)
            )
        }
        ArmKind::Branch { link, offset } => {
            let base = if link { "bl" } else { "b" };
            let m = mnemonic(cond, base);
            format!("{m} #{offset}")
        }
        ArmKind::BranchExchange { rm } => {
            format!("{} {}", mnemonic(cond, "bx"), reg(rm))
        }
        ArmKind::Swap { byte, rd, rn, rm } => {
            let base = if byte { "swpb" } else { "swp" };
            format!(
                "{} {}, {}, [{}]",
                mnemonic(cond, base),
                reg(rd),
                reg(rm),
                reg(rn)
            )
        }
        ArmKind::MoveFromStatus { to_spsr, rd } => {
            let statut = if to_spsr { "spsr" } else { "cpsr" };
            format!("{} {}, {statut}", mnemonic(cond, "mrs"), reg(rd))
        }
        ArmKind::MoveToStatus {
            from_spsr,
            operand,
            mask,
        } => {
            let statut = if from_spsr { "spsr" } else { "cpsr" };
            let m = mnemonic(cond, "msr");
            format!("{m} {statut}_{mask:x}, {}", format_operand(operand))
        }
        ArmKind::SoftwareInterrupt { comment } => {
            format!("{} {}", mnemonic(cond, "swi"), immediat(comment))
        }
    }
}

/// Formatage d'une instruction Thumb décodée.
fn format_thumb(kind: ThumbKind) -> String {
    match kind {
        ThumbKind::Shift { op, offset, rs, rd } => {
            format!("{} {}, {}, #{offset}", nom_shift(op), reg(rd), reg(rs))
        }
        ThumbKind::AddSubtract {
            subtract,
            immediate,
            rn_or_imm,
            rs,
            rd,
        } => {
            let m = if subtract { "sub" } else { "add" };
            let source = if immediate {
                immediat(u32::from(rn_or_imm))
            } else {
                reg(rn_or_imm)
            };
            format!("{m} {}, {}, {source}", reg(rd), reg(rs))
        }
        ThumbKind::MoveCompareAddSubtract { op, rd, imm } => {
            format!("{} {}, {}", nom_alu(op), reg(rd), immediat(u32::from(imm)))
        }
        ThumbKind::AluOperation { op, rs, rd } => {
            format!("{} {}, {}", nom_alu_thumb(op), reg(rd), reg(rs))
        }
        ThumbKind::HiRegisterOperation { op, rd, rs } => {
            format!("{} {}, {}", nom_hi(op), reg(rd), reg(rs))
        }
        ThumbKind::BranchExchange { rm } => format!("bx {}", reg(rm)),
        ThumbKind::PcRelativeLoad { rd, imm } => {
            format!("ldr {}, [pc, {}]", reg(rd), immediat(u32::from(imm)))
        }
        ThumbKind::LoadStoreRegisterOffset {
            load,
            byte,
            ro,
            rb,
            rd,
        } => {
            let base = if load { "ldr" } else { "str" };
            let m = if byte {
                format!("{base}b")
            } else {
                String::from(base)
            };
            format!("{m} {}, [{}, {}]", reg(rd), reg(rb), reg(ro))
        }
        ThumbKind::LoadStoreHalfwordReg { access, ro, rb, rd } => {
            format!(
                "{} {}, [{}, {}]",
                nom_acces_demi(access),
                reg(rd),
                reg(rb),
                reg(ro)
            )
        }
        ThumbKind::LoadStoreImmOffset {
            load,
            byte,
            imm5,
            rb,
            rd,
        } => {
            let base = if load { "ldr" } else { "str" };
            let m = if byte {
                format!("{base}b")
            } else {
                String::from(base)
            };
            let decalage = u32::from(imm5) * if byte { 1 } else { 4 };
            format!("{m} {}, [{}, {}]", reg(rd), reg(rb), immediat(decalage))
        }
        ThumbKind::LoadStoreHalfword {
            access,
            imm5,
            rb,
            rd,
        } => {
            let decalage = u32::from(imm5) * 2;
            format!(
                "{} {}, [{}, {}]",
                nom_acces_demi(access),
                reg(rd),
                reg(rb),
                immediat(decalage)
            )
        }
        ThumbKind::SpRelativeLoadStore { load, rd, imm } => {
            let m = if load { "ldr" } else { "str" };
            format!("{m} {}, [sp, {}]", reg(rd), immediat(u32::from(imm)))
        }
        ThumbKind::LoadAddress {
            sp_relative,
            rd,
            imm,
        } => {
            let base = if sp_relative { "sp" } else { "pc" };
            format!("adr {}, [{base}, {}]", reg(rd), immediat(u32::from(imm)))
        }
        ThumbKind::AddAdjustSp { subtract, imm } => {
            let m = if subtract { "sub" } else { "add" };
            format!("{m} sp, {}", immediat(u32::from(imm)))
        }
        ThumbKind::PushPop {
            pop,
            registers,
            extra,
        } => {
            let m = if pop { "pop" } else { "push" };
            let mut liste = format_liste(u16::from(registers));
            if extra {
                let sup = if pop { "pc" } else { "lr" };
                if liste == "-" {
                    liste = String::from(sup);
                } else {
                    liste = format!("{liste}, {sup}");
                }
            }
            format!("{m} {{{liste}}}")
        }
        ThumbKind::MultipleLoadStore {
            load,
            rb,
            registers,
        } => {
            let m = if load { "ldmia" } else { "stmia" };
            format!(
                "{m} {}!, {{{}}}",
                reg(rb),
                format_liste(u16::from(registers))
            )
        }
        ThumbKind::Branch { offset } => branchement(offset),
        ThumbKind::ConditionalBranch { cond, offset } => {
            let suffixe = suffixe_condition(cond);
            format!("b{suffixe} #{offset}")
        }
        ThumbKind::BranchLinkPrefix { offset } => {
            format!("bl-prefix #{offset}")
        }
        ThumbKind::BranchLinkSuffix { offset } => {
            format!("bl-suffix #{offset}")
        }
        ThumbKind::SoftwareInterrupt { comment } => {
            format!("swi {}", immediat(u32::from(comment)))
        }
    }
}

/// Désassemble un mot ARM 32-bit en chaîne lisible et déterministe.
///
/// Le décodage est délégué à `decode_arm` (gba-cpu) : le mnémonique affiché
/// est celui de l'instruction réellement exécutée. Un encodage indéfini
/// donne une directive `.word` stable, jamais une chaîne vide ni une panique.
#[must_use]
pub fn disassemble_arm(word: u32) -> String {
    match decode_arm(word) {
        Instruction::Arm { cond, kind } => format_arm(kind, cond),
        Instruction::Undecoded(_) | Instruction::Thumb(_) => format!(".word 0x{word:08x}"),
    }
}

/// Désassemble un demi-mot Thumb 16-bit en chaîne lisible et déterministe.
///
/// Le décodage est délégué à `decode_thumb` (gba-cpu), source de vérité
/// partagée avec l'exécuteur. Un encodage indéfini donne une directive
/// `.short` stable, jamais une chaîne vide ni une panique.
#[must_use]
pub fn disassemble_thumb(halfword: u16) -> String {
    match decode_thumb(halfword) {
        Instruction::Thumb(kind) => format_thumb(kind),
        Instruction::Undecoded(_) | Instruction::Arm { .. } => {
            format!(".short 0x{halfword:04x}")
        }
    }
}

// ============================================================================
// Serveur MCP — fonction pure JSON-RPC 2.0 sur une Session déterministe
// ============================================================================
//
// Le serveur ne possède ni socket, ni fichier, ni horloge système, ni générateur
// aléatoire : `handle` est une fonction de la requête et de l'état sérialisé
// qu'il possède. La machine éventuellement attachée est cadencée par l'hôte et
// exclue de la sérialisation. Chaque réponse est un objet JSON court portant `jsonrpc`, `id`,
// puis `result` ou `error` (jamais les deux), afin de ne pas saturer la fenêtre
// de contexte de l'agent appelant.

/// Capacité de l'historique de snapshots conservé par une [`Session`].
const CAPACITE_SNAPSHOTS: usize = 64;

/// Taille de la mémoire adressable exposée par une [`Session`] (64 Ko).
const TAILLE_MEMOIRE: usize = 64 * 1024;

/// Largeur d'une instruction ARM (GBATEK : mot aligné de 4 octets).
const LARGEUR_ARM: usize = 4;
/// Largeur d'une instruction Thumb (GBATEK : demi-mot de 2 octets).
const LARGEUR_THUMB: usize = 2;
/// Base de la zone OAM dans la carte mémoire (GBATEK : 0x0700_0000, 1 Ko).
const BASE_OAM: u32 = 0x0700_0000;
/// Nombre maximal d'entrées OAM décrites, pour rester concis.
const ENTREES_OAM_MAX: usize = 16;
/// Fenêtre VRAM observée par le chemin de rendu (GBATEK `06010000h`) : point
/// de lecture brute partagée, déjà utilisé par les contrats ADR-011.
const ADRESSE_RENDU_VRAM: u32 = 0x0601_0000;
/// Registre matériel `IF` (Interrupt Flags, GBATEK `04000202h`) : demi-mot I/O
/// prélevé directement sur le bus pour refléter les IRQ réellement actives.
/// Le miroir BIOS `03007FF8h` (`IrqWindow::flag`) n'appartient pas aux régions
/// couvertes par `Bus::raw_read16` et renverrait toujours `0` : le registre I/O
/// en est la source matérielle, sans valeur d'oracle ni écriture fabriquée.
const ADRESSE_REGISTRE_IF: u32 = 0x0400_0202;
/// Début de la fenêtre cartouche (GBATEK `08000000h`) : une écriture visant
/// cette fenêtre n'est pas persistante (GBATEK : écriture ROM « - »).
const ROM_START: u32 = 0x0800_0000;
/// Fin exclusive de la fenêtre cartouche (GBATEK `0E000000h`).
const ROM_END: u32 = 0x0E00_0000;
/// Borne de sécurité d'un `continue` : une commande d'agent ne peut jamais
/// demander un nombre illimité d'instructions.
const MAX_CONTINUE_INSTRUCTIONS: u64 = 100_000;

/// Borne de sécurité de `step_frames` : aucune commande d'agent ne peut
/// demander une exécution sans limite (au-delà, l'outil rapporte `limit_reached`).
const MAX_FRAMES: u32 = 600;

/// Taille maximale d'une lecture mémoire MCP : réponses concises, sans
/// saturation de la fenêtre de contexte de l'agent appelant.
const MAX_LECTURE_OCTETS: usize = 1024;

/// EWRAM (GBATEK `02000000h`-`0203FFFFh`, 256 Ko) : `raw_read16` y renvoie 0.
const EWRAM_START: u32 = 0x0200_0000;
/// IWRAM (GBATEK `03000000h`-`03007FFFh`, 32 Ko) : `raw_read16` y renvoie 0.
const IWRAM_START: u32 = 0x0300_0000;

/// Registre `BG0CNT` (GBATEK `04000008h`) ; BG1..BG3 suivent tous les 2 octets.
const BG0CNT: u32 = 0x0400_0008;
/// Registre `DISPCNT` (GBATEK `04000000h`).
const DISPCNT: u32 = 0x0400_0000;
/// Registre `BG0HOFS` (GBATEK `04000010h`) ; BG1..BG3 suivent tous les 2 octets.
const BG0HOFS: u32 = 0x0400_0010;
/// Registre `BG0VOFS` (GBATEK `04000012h`) ; BG1..BG3 suivent tous les 2 octets.
const BG0VOFS: u32 = 0x0400_0012;
/// Base de la palette (GBATEK `05000000h`, 1 Ko).
const PALETTE: u32 = 0x0500_0000;
/// Nombre de demi-mots de palette exposés (16 couleurs BG + 16 couleurs OBJ).
const ENTREES_PALETTE_MAX: usize = 32;

/// État d'une session d'émulation exposée au serveur MCP.
///
/// Toutes les données sont sérialisables : la session entière peut être
/// consignée puis restaurée sans perte (Time-Travel). Aucune information n'est
/// exclue de la sérialisation, y compris les états introduits par les ADR 009,
/// 011 et 007 (fenêtre d'IRQ, observation vidéo, écritures audio en attente).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Session {
    /// Compteur de programme (visible par `get_cpu_state`).
    pc: u32,
    /// Mémoire adressable par octet (64 Ko).
    memory: Vec<u8>,
    /// Historique borné des états de frame fournis par l'appelant (valeurs
    /// scalaires conservées telles quelles pour les sessions antérieures).
    snapshots: RingBuffer<u64>,
    /// PC capturé à chaque consignation, pour un rembobinage déterministe.
    /// Défaut pour les sessions antérieures à W4 (champ alors absent).
    #[serde(default)]
    pc_history: RingBuffer<u32>,
    /// Historique borné des états matériels complets, un par frame. C'est la
    /// source du rembobinage : contrairement aux deux historiques de PC, il
    /// restaure mémoire, clavier et compteurs avec le PC. Champ ajouté après
    /// W4 : `#[serde(default)]` garde les anciennes sessions désérialisables.
    #[serde(default)]
    states: RingBuffer<Snapshot>,
    /// État du dernier pas d'instruction, conservé pour que le snapshot d'une
    /// frame soit pris à une frontière d'instruction déterministe (les
    /// mutations intervenues entre deux pas ne sont pas rétroactives).
    #[serde(default)]
    derniere_instruction: Option<Snapshot>,
    /// Clavier virtuel : bits du registre KEYINPUT (1 = touche pressée).
    keypad: u16,
    /// Nombre de frames écoulées depuis la création de la session.
    /// Défaut pour les sessions antérieures à W4 (champ alors absent).
    #[serde(default)]
    frames: u64,
    /// Nombre d'instructions exécutées depuis la création de la session.
    /// Défaut pour les sessions antérieures à W4 (champ alors absent).
    #[serde(default)]
    instructions: u64,
    /// Frames restantes où le masque clavier doit être maintenu ; zéro signifie
    /// un maintien jusqu'à une nouvelle commande explicite.
    /// Défaut pour les sessions antérieures à W4 (champ alors absent).
    #[serde(default)]
    keypad_frames: u32,
    /// Fenêtre d'IRQ imbriquée courante (ADR-009) : descripteur de `gba-core`,
    /// profondeur et miroir IF. Défaut pour les sessions antérieures à W14.
    #[serde(default)]
    irq_window: IrqWindowState,
    /// Dernière observation d'une lecture vidéo brute (ADR-011).
    /// Défaut pour les sessions antérieures à W14.
    #[serde(default)]
    video_raw_read: VideoRawRead,
    /// File des écritures de registres audio en attente de drain (ADR-007).
    /// Défaut pour les sessions antérieures à W14.
    #[serde(default)]
    pending_audio_writes: Vec<AudioRegisterWrite>,
    /// État typé du récepteur APU de l'hôte, fourni par le point typé
    /// `consigner_audio_hote`. Défaut pour les sessions antérieures à W16.
    #[serde(default)]
    etat_recepteur_apu: Option<EtatRecepteurApu>,
    /// Observation de la dernière instruction réellement exécutée par la
    /// machine, produite par `consigner_machine`. Défaut pour les sessions
    /// antérieures à W16.
    #[serde(default)]
    derniere_observation: InstructionObservationState,
    /// Points d'arrêt auxquels l'exécution doit s'arrêter **avant**
    /// l'instruction. Sérialisés, jamais exclus : le rembobinage les restaure.
    /// Défaut pour les sessions antérieures au lot T2.
    #[serde(default)]
    breakpoints: Vec<u32>,
    /// Cycle matériel courant, aligné sur le `Scheduler` de la machine
    /// attachée. Zéro tant qu'aucune machine réelle n'est attachée : aucun
    /// cycle n'est fabriqué pour le repli. Défaut pour les sessions antérieures.
    #[serde(default)]
    cycles: u64,
}

impl Session {
    /// Crée une session vierge : PC nul, mémoire nulle, historique vide.
    #[must_use]
    pub fn new() -> Self {
        Self {
            pc: 0,
            memory: vec![0; TAILLE_MEMOIRE],
            snapshots: RingBuffer::new(CAPACITE_SNAPSHOTS),
            pc_history: RingBuffer::new(CAPACITE_SNAPSHOTS),
            states: RingBuffer::new(CAPACITE_SNAPSHOTS),
            derniere_instruction: None,
            keypad: 0,
            frames: 0,
            instructions: 0,
            keypad_frames: 0,
            irq_window: IrqWindowState::default(),
            video_raw_read: VideoRawRead::default(),
            pending_audio_writes: Vec::new(),
            etat_recepteur_apu: None,
            derniere_observation: InstructionObservationState::default(),
            breakpoints: Vec::new(),
            cycles: 0,
        }
    }

    /// Fixe le compteur de programme.
    pub fn set_pc(&mut self, pc: u32) {
        self.pc = pc;
    }

    /// Consigne le pas réellement exécuté par la machine attachée : PC, cycle
    /// matériel et compteur d'instructions viennent de l'exécuteur, jamais
    /// d'une largeur supposée ni d'une valeur injectée.
    fn note_instruction(&mut self, pc: u32, cycles: u64) {
        self.pc = pc;
        self.cycles = cycles;
        self.instructions = self.instructions.wrapping_add(1);
        self.derniere_instruction = Some(Snapshot::capturer(self));
    }

    /// Ajoute un point d'arrêt ; renvoie `false` s'il était déjà posé.
    fn ajouter_breakpoint(&mut self, adresse: u32) -> bool {
        if self.breakpoints.contains(&adresse) {
            return false;
        }
        self.breakpoints.push(adresse);
        true
    }

    /// Retire un point d'arrêt ; renvoie `false` s'il était absent.
    fn retirer_breakpoint(&mut self, adresse: u32) -> bool {
        let avant = self.breakpoints.len();
        self.breakpoints.retain(|pc| *pc != adresse);
        avant != self.breakpoints.len()
    }

    /// Vrai si le PC courant est un point d'arrêt actif.
    fn a_breakpoint(&self, pc: u32) -> bool {
        self.breakpoints.contains(&pc)
    }

    /// Liste triée des points d'arrêt : ordre déterministe, réponse concise.
    fn liste_breakpoints(&self) -> Vec<u32> {
        let mut liste = self.breakpoints.clone();
        liste.sort_unstable();
        liste
    }

    /// Écrit des octets en mémoire, avec repli circulaire au-delà de 64 Ko.
    ///
    /// Aucun accès ne peut paniquer, même pour une adresse hors de la plage
    /// adressable : l'index est toujours réduit modulo la taille de la mémoire.
    pub fn write_memory(&mut self, addr: u32, bytes: &[u8]) {
        let Ok(adresse) = usize::try_from(addr) else {
            return;
        };
        let taille = self.memory.len();
        if taille == 0 {
            return;
        }
        let debut = adresse % taille;
        for (decalage, octet) in bytes.iter().enumerate() {
            let index = debut.wrapping_add(decalage) % taille;
            self.memory[index] = *octet;
        }
    }

    /// Consigne une frame : l'état fourni et le PC courant sont mémorisés
    /// dans les historiques de compatibilité, tandis que l'état matériel
    /// complet est consigné dans `states` (source du rembobinage).
    pub fn note_frame(&mut self, state: u64) {
        let capture = Snapshot::capturer(self);
        self.snapshots.push(state);
        self.pc_history.push(self.pc);
        self.states.push(capture.clone());
        self.derniere_instruction = Some(capture);
    }

    /// Lit un mot little-endiant de `largeur` octets au plus (GBATEK).
    fn mot(&self, addr: u32, largeur: usize) -> u32 {
        let taille = self.memory.len();
        if taille == 0 {
            return 0;
        }
        let debut = usize::try_from(addr).unwrap_or_default() % taille;
        let mut mot = 0u32;
        for (index, decalage) in (0..32u32).step_by(8).take(largeur).enumerate() {
            let octet = self.memory[debut.wrapping_add(index) % taille];
            mot |= u32::from(octet) << decalage;
        }
        mot
    }

    /// Lit `longueur` octets consécutifs avec repli circulaire.
    fn octets(&self, addr: u32, longueur: usize) -> Vec<u8> {
        let taille = self.memory.len();
        if taille == 0 {
            return Vec::new();
        }
        let debut = usize::try_from(addr).unwrap_or_default() % taille;
        let borne = longueur.min(taille);
        (0..borne)
            .map(|index| self.memory[debut.wrapping_add(index) % taille])
            .collect()
    }

    /// Avance d'une instruction : largeur ARM fixe de 4 octets (GBATEK).
    ///
    /// L'état complet est mémorisé à chaque frontière d'instruction : c'est
    /// le quantum déterministe auquel une restauration peut fidèlement
    /// s'arrêter, exactement comme `save_snapshot` le ferait à la demande.
    fn step_instruction(&mut self) {
        let largeur = u32::try_from(LARGEUR_ARM).unwrap_or_default();
        self.pc = self.pc.wrapping_add(largeur);
        self.instructions = self.instructions.wrapping_add(1);
        self.derniere_instruction = Some(Snapshot::capturer(self));
    }

    /// Avance d'une frame : deux instructions ARM, snapshot de l'état complet
    /// tel qu'il était à la dernière frontière d'instruction.
    ///
    /// Les écritures et changements de clavier survenus entre deux pas ne
    /// peuvent pas être inclus rétroactivement dans un snapshot déjà pris :
    /// consigner l'état vivant ici ferait remonter une divergence postérieure
    /// au point d'arrêt restauré. Les historiques de PC conservent leur
    /// sémantique historique (PC courant en entrée de frame).
    fn step_frame(&mut self) {
        let capture = match self.derniere_instruction.as_ref() {
            Some(etat) => etat.clone(),
            None => Snapshot::capturer(self),
        };
        self.snapshots.push(u64::from(self.pc));
        self.pc_history.push(self.pc);
        self.states.push(capture);
        let largeur = u32::try_from(LARGEUR_ARM).unwrap_or_default();
        self.pc = self.pc.wrapping_add(largeur.wrapping_mul(2));
        self.frames = self.frames.wrapping_add(1);
        if self.keypad_frames > 0 {
            self.keypad_frames -= 1;
            if self.keypad_frames == 0 {
                self.keypad = 0;
            }
        }
    }

    /// Restaure l'état matériel complet capturé `frames` frames plus tôt,
    /// sans consommer l'historique (le rembobinage est non destructif).
    ///
    /// Retombe sur les historiques de PC des sessions antérieures à l'ajout
    /// de `states` : un snapshot ancien sans historique complet reste
    /// rembobinable, exactement comme avant W4.
    fn rewind(&mut self, frames: usize) -> bool {
        let complet = self.states.rewind(frames).cloned();
        if let Some(snapshot) = complet {
            snapshot.appliquer(self);
            // Le prochain snapshot de frame doit partir de l'état restauré,
            // pas d'une frontière d'instruction postérieure au rembobinage.
            self.derniere_instruction = Some(snapshot);
            return true;
        }
        let pc_historique = self.pc_history.rewind(frames).copied();
        if let Some(pc) = pc_historique {
            self.pc = pc;
            return true;
        }
        let pc_ancien = self.snapshots.rewind(frames).copied();
        if let Some(state) = pc_ancien {
            self.pc = u32::try_from(state).unwrap_or_default();
            return true;
        }
        false
    }

    /// Applique un masque KEYINPUT maintenu sur `frames` frames.
    fn set_keypad(&mut self, boutons: u16, frames: u32) {
        self.keypad = boutons;
        self.keypad_frames = frames;
    }

    /// Décrit quelques sprites OAM actifs (GBATEK : 128 entrées de 8 octets).
    fn sprites_oam(&self) -> Vec<Value> {
        let mut sprites: Vec<Value> = Vec::new();
        for index in 0..128usize {
            let decalage = u32::try_from(index).unwrap_or_default().wrapping_mul(8);
            let base = BASE_OAM.wrapping_add(decalage);
            let attr0 = u16::try_from(self.mot(base, LARGEUR_THUMB)).unwrap_or_default();
            // GBATEK : attribut 0, bits 9-8 à 10 -> sprite masquée.
            if (attr0 >> 8) & 0b11 == 0b10 {
                continue;
            }
            let attr1 =
                u16::try_from(self.mot(base.wrapping_add(2), LARGEUR_THUMB)).unwrap_or_default();
            let attr2 =
                u16::try_from(self.mot(base.wrapping_add(4), LARGEUR_THUMB)).unwrap_or_default();
            sprites.push(json!({"index": index, "attr0": attr0, "attr1": attr1, "attr2": attr2}));
            if sprites.len() >= ENTREES_OAM_MAX {
                break;
            }
        }
        sprites
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

/// Données renvoyées par un outil. L'identifiant de la réponse JSON-RPC est
/// toujours celui du transport, conduit par `handle` : aucun outil ne le
/// remplace par un paramètre applicatif (`params.id` reste dans `result`).
type SortieOutil = Result<Value, (i64, &'static str)>;

/// Extrait un paramètre entier non négatif.
fn entier(parametres: &Value, cle: &str) -> Option<u64> {
    parametres.get(cle).and_then(Value::as_u64)
}

/// Extrait un drapeau booléen ; absent, il est faux.
fn drapeau(parametres: &Value, cle: &str) -> bool {
    parametres
        .get(cle)
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Consigne dans la session les observations matérielles remontées par l'hôte.
///
/// Les clés sont exactement celles de la [`Session`] sérialisée : l'hôte relaie
/// ici ce que les contrats `gba-core` ont réellement observé —
/// `Bus::irq_window` et le miroir IF pour ADR-009, `Bus::raw_read16` pour
/// ADR-011, `Bus::drain_audio_writes` pour ADR-007. Le serveur MCP n'a pas de
/// bus et n'en appelle aucun : il enregistre une valeur **déjà produite** par
/// le chemin d'exécution (ADR-012 §2), avant la capture du snapshot de
/// `step_instruction`. Aucun cycle n'est ajouté, aucune lecture n'est
/// détournée, aucune valeur d'oracle n'est introduite.
///
/// Un paramètre absent ou mal typé est ignoré : le canal conserve sa valeur
/// courante, qui est neutre pour une session vierge. Ainsi les sessions
/// antérieures restent désérialisables et un hôte peut ne relayer qu'une
/// partie des observations sans effacer les autres.
fn consigner_observations(session: &mut Session, parametres: &Value) {
    if let Some(irq) = parametres.get("irq_window") {
        if let Ok(etat) = serde_json::from_value::<IrqWindowState>(irq.clone()) {
            session.irq_window = etat;
        }
    }
    if let Some(video) = parametres.get("video_raw_read") {
        if let Ok(observation) = serde_json::from_value::<VideoRawRead>(video.clone()) {
            session.video_raw_read = observation;
        }
    }
    if let Some(audio) = parametres.get("pending_audio_writes") {
        if let Ok(ecritures) = serde_json::from_value::<Vec<AudioRegisterWrite>>(audio.clone()) {
            session.pending_audio_writes = ecritures;
        }
    }
}

/// Consommateur MCP neutre : aucune écriture n'est fabriquée ni réémise.
///
/// L'outil MCP ne possède pas d'APU. Le drain ADR-007 a un consommateur unique :
/// quand l'hôte a déjà vidé la file, le drain ci-dessous ne reçoit rien. Le sink
/// relaie uniquement les écritures réellement présentes dans le bus.
#[derive(Debug, Default, Clone, Copy)]
struct SinkAudioNeutre;

impl AudioWriteSink for SinkAudioNeutre {}

/// Miroir de consignation : enregistre les écritures réellement drainées et
/// les relaie au consommateur de l'hôte. Dispatch statique, aucun `dyn`.
#[derive(Debug)]
struct SinkConsignation<'a, S> {
    ecritures: Vec<AudioRegisterWrite>,
    hote: &'a mut S,
}

impl<S: AudioWriteSink> AudioWriteSink for SinkConsignation<'_, S> {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        self.ecritures.push(write);
        self.hote.accept_audio_write(write);
    }
}

/// Consommateur MCP des miroirs d'écriture ADR-007 pendant `step_frames`.
///
/// Les écritures drainées sont conservées dans la session pour que l'hôte
/// (`gba-app`) puisse les relayer à son propre récepteur audio ; aucune
/// écriture n'est fabriquée et aucun `dyn` n'est stocké.
#[derive(Debug, Default)]
struct SinkCollecte {
    ecritures: Vec<AudioRegisterWrite>,
}

impl AudioWriteSink for SinkCollecte {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        self.ecritures.push(write);
    }
}

/// Horloge audio neutre de `step_frames` (ADR-007).
///
/// L'APU réel appartient à l'hôte (`gba-apu`, périmètre `@dev-media`) :
/// `gba-mcp` n'en dépend pas, n'instancie aucun périphérique sonore et ne
/// produit aucun échantillon. Ce récepteur comptabilise uniquement les cycles
/// retournés par `Cpu::step_instruction` et remis à l'hôte, exactement comme le
/// fait `gba-cli` : `drain_audio_writes` puis `apu.step(cycles)`, sans cycle
/// ajouté, sans horloge système et sans valeur d'oracle.
#[derive(Debug, Default, Clone, Copy)]
struct HorlogeAudioNeutre {
    cycles: u64,
}

impl HorlogeAudioNeutre {
    /// Consomme le budget d'une instruction déjà exécutée par la machine.
    fn step(&mut self, cycles: u64) {
        self.cycles = self.cycles.saturating_add(cycles);
    }
}

/// Décode les entrées OAM (GBATEK `07000000h` : 128 objets de 8 octets) en
/// objets structurés, au lieu d'un dump d'octets.
///
/// `raw_read16` est une observation pure : elle couvre IO/palette/VRAM/OAM mais
/// renvoie 0 en EWRAM/IWRAM (voir [`EWRAM_START`], [`IWRAM_START`]). Les
/// attributs GBATEK ATTR0/ATTR1/ATTR2 sont décodés en `x`, `y`, `tuile`,
/// `priorite` et `masque` ; aucun état global, aucune valeur figée.
fn oam_decodees<B: Bus>(bus: &B) -> Vec<Value> {
    let mut sprites: Vec<Value> = Vec::new();
    for index in 0..128usize {
        let decalage = u32::try_from(index).unwrap_or_default().wrapping_mul(8_u32);
        let base = BASE_OAM.wrapping_add(decalage);
        let attr0 = bus.raw_read16(base);
        let attr1 = bus.raw_read16(base.wrapping_add(2));
        let attr2 = bus.raw_read16(base.wrapping_add(4));
        // GBATEK ATTR0 bits 9-8 = 10 : objet masqué (toujours décodé, avec
        // son drapeau, pour que le diagnostic puisse le voir).
        let masque = (attr0 >> 8) & 0b11 == 0b10;
        let y = u32::from(attr0 & 0x00FF);
        let x = u32::from(attr1 & 0x01FF);
        let tuile = u32::from(attr2 & 0x03FF);
        let priorite = u32::from((attr2 >> 10) & 0b11);
        sprites.push(json!({
            "index": index,
            "x": x,
            "y": y,
            "tuile": tuile,
            "priorite": priorite,
            "masque": masque,
            "attr0": attr0,
            "attr1": attr1,
            "attr2": attr2,
        }));
        if sprites.len() >= ENTREES_OAM_MAX {
            break;
        }
    }
    sprites
}

/// Producteur machine → MCP : prélève les quatre signaux matériels sur une
/// machine réelle et les renseigne dans la session avant la capture du
/// snapshot de frontière d'instruction.
///
/// Aucune valeur n'est injectée par `params`, aucun cycle n'est ajouté :
/// `irq_window` et `raw_read16` sont des lectures pures, `drain_audio_writes`
/// consomme une file déjà produite par le bus cadencé. La profondeur d'IRQ vaut
/// zéro à la frontière d'instruction (aucune fenêtre imbriquée ouverte) ; le
/// miroir IF est lu au registre I/O `04000202h` (GBATEK), source matérielle
/// couverte par `raw_read16`, et non au miroir BIOS `03007FF8h` du descripteur
/// `gba-core` (hors régions couvertes, qui renverrait toujours zéro).
pub fn consigner_machine<S: AudioWriteSink>(
    session: &mut Session,
    machine: &mut Cpu<MemoryMap>,
    sink: &mut S,
) {
    let observation: InstructionObservation = machine.last_observation();
    let irq: IrqWindow = machine.bus().irq_window();
    let if_mirror = machine.bus().raw_read16(ADRESSE_REGISTRE_IF);
    let video = machine.bus().raw_read16(ADRESSE_RENDU_VRAM);
    let mut miroir = SinkConsignation {
        ecritures: Vec::new(),
        hote: sink,
    };
    machine.bus_mut().drain_audio_writes(&mut miroir);

    session.irq_window = IrqWindowState {
        descriptor: irq,
        depth: 0,
        if_mirror,
    };
    session.video_raw_read = VideoRawRead {
        address: ADRESSE_RENDU_VRAM,
        value: video,
    };
    session.pending_audio_writes = miroir.ecritures;
    session.derniere_observation = InstructionObservationState::from(observation);
}

/// Identifiant stable d'un snapshot, calculé depuis les paramètres seuls.
fn identifiant(parametres: &Value) -> String {
    match parametres.get("id") {
        Some(Value::String(texte)) => texte.clone(),
        Some(Value::Number(nombre)) => nombre.to_string(),
        _ => String::from("snapshot"),
    }
}

/// Version MCP annoncée par défaut, utilisée quand le client n'en propose pas.
const VERSION_PROTOCOLE: &str = "2024-11-05";

/// Rappel joint aux outils de capture (`screenshot`, `capture_screen` et
/// l'alias `dump_framebuffer`) : la capture est disponible via l'hôte vidéo
/// fourni au binaire stdio `gba-mcp-server`. `tools/call` renvoie `-32601`
/// uniquement quand aucun hôte n'est fourni (ex. `McpServer::handle` nu),
/// sans toucher à la session ni à la machine : une annonce dans `tools/list`
/// ne suffit pas à exécuter.
const CAPTURE_SANS_HOTE: &str = "Capture disponible via l'hôte vidéo fourni au binaire stdio gba-mcp-server ; tools/call répond -32601 uniquement quand aucun hôte n'est fourni (ex. McpServer::handle nu).";

/// Méthodes de protocole, distinctes des outils : `tools/call` ne les relaie
/// pas, ce qui interdit toute réentrance dans la boucle de délégation.
const METHODES_PROTOCOLE: [&str; 5] = [
    "initialize",
    "ping",
    "tools/list",
    "tools/call",
    "notifications/initialized",
];

/// Réponse de `initialize` : version, capacités et identification du serveur.
///
/// Fonction pure : aucune lecture ni écriture de session. Une seconde
/// initialisation laisse l'état observable par `get_cpu_state` inchangé.
fn protocole_initialise(parametres: &Value) -> Value {
    let version = parametres
        .get("protocolVersion")
        .and_then(Value::as_str)
        .filter(|texte| !texte.is_empty())
        .unwrap_or(VERSION_PROTOCOLE);
    json!({
        "protocolVersion": version,
        "capabilities": {"tools": {}},
        "serverInfo": {"name": "gba-mcp", "version": env!("CARGO_PKG_VERSION")},
    })
}

/// Construit l'`inputSchema` d'un outil : un objet avec ses seules propriétés
/// typées, sans contrainte annexe, pour rester concis dans la fenêtre du client.
fn entree_catalogue(nom: &str, description: &str, champs: &[(&str, &str)]) -> Value {
    let mut proprietes = Map::new();
    for (cle, type_champ) in champs {
        proprietes.insert(String::from(*cle), json!({"type": *type_champ}));
    }
    json!({
        "name": nom,
        "description": description,
        "inputSchema": {"type": "object", "properties": proprietes},
    })
}

/// Entrée d'un outil de capture (`screenshot`, `capture_screen` et l'alias
/// `dump_framebuffer`), exécutable avec l'hôte vidéo fourni au binaire stdio
/// (voir [`CAPTURE_SANS_HOTE`]).
fn outil_avec_hote(nom: &str, role: &str, champs: &[(&str, &str)]) -> Value {
    let description = format!("{role}. {CAPTURE_SANS_HOTE}");
    entree_catalogue(nom, &description, champs)
}

/// Catalogue complet publié par `tools/list` : les outils exécutables et les
/// outils cibles du poste de développement encore en attente. Chaque entrée
/// porte un nom, une description non vide et un `inputSchema` de type `object`.
fn catalogue_outils() -> Vec<Value> {
    vec![
        entree_catalogue(
            "get_cpu_state",
            "Lit le compteur de programme et le nombre d'instructions exécutées.",
            &[],
        ),
        entree_catalogue(
            "read_memory",
            "Lit des octets en mémoire à partir d'une adresse (repli circulaire au-delà de 64 Ko).",
            &[("address", "integer"), ("length", "integer")],
        ),
        entree_catalogue(
            "disassemble_at",
            "Désassemble une instruction au moyen du décodeur de gba-cpu.",
            &[("address", "integer"), ("thumb", "boolean")],
        ),
        entree_catalogue(
            "inspect_oam_sprites",
            "Inspecte les entrées OAM visibles (GBATEK 07000000h).",
            &[],
        ),
        entree_catalogue(
            "step_instruction",
            "Avance d'une instruction et consigne l'état à cette frontière déterministe.",
            &[],
        ),
        entree_catalogue(
            "step_frame",
            "Avance d'une frame et consigne l'état matériel complet.",
            &[],
        ),
        entree_catalogue(
            "rewind_frames",
            "Rembobine sans consommer l'historique des snapshots.",
            &[("frames", "integer")],
        ),
        entree_catalogue(
            "set_keypad_state",
            "Fixe le masque KEYINPUT et le nombre de frames de maintien.",
            &[("buttons", "integer"), ("frames", "integer")],
        ),
        entree_catalogue(
            "tap_keys",
            "Presse buttons sur frames frames puis relâche le masque à zéro : front relâché → pressé → relâché observable par l'hôte.",
            &[("buttons", "integer"), ("frames", "integer")],
        ),
        entree_catalogue(
            "read_bg_tile",
            "Lit l'identifiant de tuile de la carte de fond bg_index en (tx, ty), dérivé de BGxCNT sur le bus attaché.",
            &[
                ("bg_index", "integer"),
                ("tx", "integer"),
                ("ty", "integer"),
            ],
        ),
        entree_catalogue(
            "save_snapshot",
            "Enregistre la session courante sous un identifiant.",
            &[("id", "string"), ("label", "string")],
        ),
        entree_catalogue(
            "load_snapshot",
            "Restaure une session enregistrée sous un identifiant.",
            &[("id", "string")],
        ),
        entree_catalogue(
            "write_memory",
            "Écrit des octets sur le bus de la machine attachée (repli sur la session) ; la fenêtre ROM est refusée.",
            &[
                ("address", "integer"),
                ("bytes", "array"),
                ("width", "integer"),
            ],
        ),
        outil_avec_hote(
            "screenshot",
            "Capture de l'image vidéo native 240x160 (framebuffer RGB555 de l'hôte gba-app)",
            &[],
        ),
        outil_avec_hote(
            "capture_screen",
            "Capture de l'image vidéo native 240x160",
            &[],
        ),
        outil_avec_hote(
            "dump_framebuffer",
            "Alias de capture_screen : capture de l'image vidéo native 240x160",
            &[],
        ),
        entree_catalogue(
            "set_breakpoint",
            "Pose un point d'arrêt sur un PC ; l'exécution s'arrête avant l'instruction visée.",
            &[("address", "integer")],
        ),
        entree_catalogue(
            "clear_breakpoint",
            "Retire un point d'arrêt précédemment posé.",
            &[("address", "integer")],
        ),
        entree_catalogue(
            "list_breakpoints",
            "Liste les points d'arrêt de la session.",
            &[],
        ),
        entree_catalogue(
            "continue",
            "Exécute au plus max_instructions et s'arrête sur un point d'arrêt.",
            &[("max_instructions", "integer")],
        ),
        entree_catalogue(
            "step_frames",
            "Avance frames frames en appliquant keys au début de chaque frame (masque actif à haut) ; rapport {cycles, pc, cpsr}.",
            &[("frames", "integer"), ("keys", "integer")],
        ),
        entree_catalogue(
            "get_video_state",
            "Lit DISPCNT, BGxHOFS/BGxVOFS, la palette et l'OAM décodé (x, y, tuile, priorité, masqué).",
            &[],
        ),
        entree_catalogue(
            "detect_panic",
            "Détecte l'écran de crash agb (DISPCNT = 0x0403) et restitue les adresses brutes de la pile en EWRAM, sans symbole fabriqué.",
            &[],
        ),
    ]
}

/// Catalogue conditionné par la capacité de lecture fournie par l'hôte.
///
/// Sans chargeur, `load_rom` n'est pas annoncé : une annonce ne doit jamais
/// laisser croire à un outil exécutable. Le catalogue nu garde son contenu
/// historique et délègue ici avec `false`.
fn catalogue_outils_avec(chargeur_present: bool) -> Vec<Value> {
    let mut outils = catalogue_outils();
    if chargeur_present {
        outils.push(entree_catalogue(
            "load_rom",
            "Charge une image ROM lue par l'hôte, puis réinitialise la session et la vidéo.",
            &[("path", "string")],
        ));
    }
    outils
}

/// Construit une enveloppe JSON-RPC 2.0 : `result` ou `error`, jamais les deux.
fn enveloppe(id: Value, resultat: Option<Value>, erreur: Option<(i64, &str)>) -> String {
    let mut objet = Map::new();
    objet.insert(String::from("jsonrpc"), Value::from("2.0"));
    objet.insert(String::from("id"), id);
    match (resultat, erreur) {
        (Some(donnees), None) | (Some(donnees), Some(_)) => {
            objet.insert(String::from("result"), donnees);
        }
        (None, Some((code, message))) => {
            objet.insert(
                String::from("error"),
                json!({"code": code, "message": message}),
            );
        }
        (None, None) => {
            objet.insert(String::from("result"), Value::Null);
        }
    }
    serde_json::to_string(&Value::Object(objet)).unwrap_or_else(|_| {
        String::from(
            r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32603,"message":"Internal error"}}"#,
        )
    })
}

/// Résultat concis d'une capture PNG réalisée par l'hôte vidéo.
///
/// Simple DTO de retour : aucune image ne transite par `gba-mcp`, seul le
/// diagnostic (dimensions natives et taille du fichier) est renvoyé au client.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct CapturePng {
    /// Largeur de l'image capturée, en pixels.
    pub largeur: u32,
    /// Hauteur de l'image capturée, en pixels.
    pub hauteur: u32,
    /// Taille du fichier PNG produit, en octets.
    pub octets: u64,
}

/// Hook vidéo fourni par l'hôte (`gba-app`).
///
/// L'hôte possède le PPU et l'encodeur PNG : `gba-mcp` ne dépend ni de
/// `gba-ppu`, ni de `png`, et n'effectue aucune entrée/sortie fichier. Les
/// événements transmis sont ceux déjà émis par l'ordonnanceur du bus.
pub trait HoteVideo {
    /// Observe les événements matériels drainés, avec le bus en lecture seule.
    fn on_events(&mut self, evenements: &[Event], bus: &MemoryMap);

    /// Encode l'image courante en PNG et décrit le fichier produit.
    fn capture_png(&self, chemin: &str) -> Result<CapturePng, String>;

    /// Réinitialise la présentation vidéo de l'hôte après un chargement réussi.
    ///
    /// Implémentation par défaut vide : les hôtes existants restent valides.
    /// Seul le chemin `load_rom` l'appelle, après succès de `charger_rom`.
    fn reinitialiser(&mut self) {}
}

/// Repli vidéo : aucun hook fourni, donc aucune capture fantôme.
#[derive(Debug, Default, Clone, Copy)]
struct HoteVideoNul;

impl HoteVideo for HoteVideoNul {
    fn on_events(&mut self, _evenements: &[Event], _bus: &MemoryMap) {}

    fn capture_png(&self, _chemin: &str) -> Result<CapturePng, String> {
        Err(String::new())
    }
}

/// Capacité de lecture d'une image ROM, fournie par l'hôte.
///
/// Aucune résolution de chemin ni entrée/sortie ici : l'hôte seul décide de la
/// racine autorisée, de l'extension, de la borne de taille et du refus par
/// défaut. La bibliothèque ne reçoit que les octets déjà lus.
pub trait ChargeurRom {
    /// Lit les octets de l'image désignée par `chemin`.
    fn lire_rom(&self, chemin: &str) -> Result<Vec<u8>, String>;

    /// Capacité effective de lecture : `false` seulement pour le chargeur nul.
    /// Implémentation par défaut `true`, pour ne rien imposer aux hôtes réels.
    fn present(&self) -> bool {
        true
    }
}

/// Repli sans capacité : aucun chemin n'est résolu, aucune lecture tentée.
#[derive(Debug, Default, Clone, Copy)]
struct ChargeurRomNul;

impl ChargeurRom for ChargeurRomNul {
    fn lire_rom(&self, _chemin: &str) -> Result<Vec<u8>, String> {
        Err(String::new())
    }

    fn present(&self) -> bool {
        false
    }
}

/// Formate le résultat d'une capture hôte en réponse JSON-RPC concise.
///
/// Point de sortie commun à `screenshot`, `capture_screen` et
/// `dump_framebuffer` : les trois noms empruntent exactement le même chemin.
/// Le repli `-32601` (hook absent, erreur vide) est traité avant la validation
/// de `path` (`-32602`), comme dans le dispatch historique ; aucune E/S ni
/// PPU n'est ajouté côté `gba-mcp`.
fn repondre_capture(chemin: Option<&str>, capture: Result<CapturePng, String>) -> SortieOutil {
    let capture = match capture {
        Ok(capture) => Some(capture),
        Err(raison) if raison.is_empty() => return Err((-32601, "Method not found")),
        Err(_) => None,
    };
    let Some(chemin) = chemin else {
        return Err((-32602, "Invalid params"));
    };
    let capture = capture.ok_or((-32603, "capture PNG impossible"))?;
    Ok(json!({
        "path": chemin,
        "format": "png",
        "width": capture.largeur,
        "height": capture.hauteur,
        "bytes": capture.octets,
    }))
}

/// Serveur MCP : état sérialisable, traitement JSON-RPC sans effet de bord
/// extérieur. Ni socket, ni fichier, ni horloge système, ni aléa.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct McpServer {
    /// Session d'émulation associée au serveur.
    session: Session,
    /// Snapshots nommés conservés avec l'état du serveur (aucun `serde(skip)`).
    #[serde(default)]
    snapshots: BTreeMap<String, Session>,
    /// Machine réelle attachée par l'hôte. État transitoire non sérialisé :
    /// la ROM et le bus appartiennent à l'hôte, le serveur ne les transporte
    /// pas dans un savestate. C'est le **seul** champ exclu de la sérialisation.
    #[serde(skip)]
    machine: Option<Cpu<MemoryMap>>,
}

impl McpServer {
    /// Crée un serveur adossé à une session vierge.
    #[must_use]
    pub fn new() -> Self {
        Self {
            session: Session::new(),
            snapshots: BTreeMap::new(),
            machine: None,
        }
    }

    /// Attache une machine réelle, possédée jusqu'ici par l'hôte.
    pub fn attacher_machine(&mut self, machine: Cpu<MemoryMap>) {
        self.machine = Some(machine);
    }

    /// Machine attachée, en lecture seule (aucune observation injectée).
    #[must_use]
    pub fn machine(&self) -> Option<&Cpu<MemoryMap>> {
        self.machine.as_ref()
    }

    /// Machine attachée, en écriture : l'hôte la cadence, le serveur observe.
    pub fn machine_mut(&mut self) -> Option<&mut Cpu<MemoryMap>> {
        self.machine.as_mut()
    }

    /// PC courant : celui de la machine attachée lorsqu'elle existe, sinon le
    /// miroir de la session (repli historique). Aucune valeur n'est fabriquée.
    fn pc_courant(&self) -> u32 {
        self.machine
            .as_ref()
            .map_or(self.session.pc, |machine| machine.registers().pc())
    }

    /// Attache une machine reconstruite à partir d'une image ROM déjà lue par
    /// l'hôte. Aucune entrée/sortie ici : les octets sont le seul entrant.
    ///
    /// Une image invalide est refusée par l'erreur typée [`RomError`], sans
    /// panique et sans modifier le serveur. Un chargement réussi remet la
    /// session à neuf — points d'arrêt inclus — puis synchronise son PC et son
    /// cycle avec l'amorçage matériel de la machine.
    pub fn charger_rom(&mut self, rom: &[u8]) -> Result<(), RomError> {
        let mut machine = Cpu::new(MemoryMap::new());
        machine.load_rom(rom)?;
        let pc = machine.registers().pc();
        let cycle = machine.cycle();
        self.snapshots.clear();
        self.session = Session::new();
        self.session.set_pc(pc);
        self.session.cycles = cycle;
        self.machine = Some(machine);
        Ok(())
    }

    /// Charge une image lue par le chargeur injecté, puis réinitialise l'hôte.
    ///
    /// Séquence stricte : refus sans capacité, lecture, chargement serveur,
    /// reset hôte. Toute erreur intervient avant la première mutation : la
    /// session, les hooks et les snapshots nommés restent alors inchangés.
    fn charger_rom_depuis_hote(
        &mut self,
        parametres: &Value,
        hote: &mut impl HoteVideo,
        chargeur: &impl ChargeurRom,
    ) -> SortieOutil {
        if !chargeur.present() {
            return Err((-32601, "Method not found"));
        }
        let Some(chemin) = parametres.get("path").and_then(Value::as_str) else {
            return Err((-32602, "Invalid params"));
        };
        let octets = chargeur
            .lire_rom(chemin)
            .map_err(|_| (-32603, "ROM read failed"))?;
        self.charger_rom(&octets)
            .map_err(|_| (-32602, "Invalid ROM image"))?;
        hote.reinitialiser();
        Ok(json!({"loaded": true, "bytes": octets.len()}))
    }

    /// Consigne l'état typé du récepteur APU de l'hôte et les écritures audio
    /// réellement observées, sans conversion JSON, sans `params` et sans cycle
    /// ajouté.
    ///
    /// Le récepteur expose son état matériel par le trait
    /// [`FournirEtatRecepteurApu`], implémenté côté hôte : la valeur typée est
    /// affectée directement à la session consignable (ADR-001/ADR-007). Les
    /// écritures sont recopiées dans le vecteur pré-alloué de la session, sans
    /// nouvelle allocation. Ce point est complémentaire du drain MCP : quand
    /// l'hôte a déjà vidé la file, la tranche passée est vide.
    pub fn consigner_audio_hote<E: FournirEtatRecepteurApu>(
        &mut self,
        recepteur: &E,
        ecritures: &[AudioRegisterWrite],
    ) {
        self.session.etat_recepteur_apu = Some(recepteur.etat_recepteur_apu());
        self.session.pending_audio_writes.clear();
        self.session
            .pending_audio_writes
            .extend_from_slice(ecritures);
    }

    /// Exécute un outil sur la session et renvoie ses seules données.
    ///
    /// L'id de transport n'est pas traité ici : `handle` le reconduit dans
    /// l'enveloppe pour tous les outils, `save_snapshot` et `load_snapshot`
    /// inclus. Aucun identifiant applicatif ne peut le masquer (JSON-RPC §4.2).
    fn outil(
        &mut self,
        methode: &str,
        parametres: &Value,
        hote: &mut impl HoteVideo,
    ) -> SortieOutil {
        match methode {
            "get_cpu_state" => Ok(json!({"pc": u64::from(self.session.pc)})),
            "read_memory" => {
                let adresse = entier(parametres, "address").ok_or((-32602, "Invalid params"))?;
                let longueur = entier(parametres, "length").unwrap_or(16);
                let largeur = entier(parametres, "width").unwrap_or(8);
                let pas = match largeur {
                    8 => 1_usize,
                    16 => 2,
                    32 => 4,
                    _ => return Err((-32602, "Invalid params")),
                };
                let demande = usize::try_from(longueur).unwrap_or(usize::MAX);
                let borne = demande.min(MAX_LECTURE_OCTETS);
                let debut = u32::try_from(adresse).unwrap_or_default();
                let mut octets: Vec<u8> = Vec::with_capacity(borne);
                let mut source = "session";
                if let Some(machine) = self.machine.as_mut() {
                    // `raw_read16` est une observation pure mais ne couvre que
                    // IO/palette/VRAM/OAM : EWRAM (0x0200_0000) et IWRAM
                    // (0x0300_0000) y valent toujours 0 (GBATEK). La lecture
                    // bus générique couvre toutes les régions ; la fenêtre
                    // spéculative évite de facturer des waitstates à une
                    // simple inspection.
                    let bus = machine.bus_mut();
                    bus.set_speculative(true);
                    let mut cours = debut;
                    while octets.len() < borne {
                        match pas {
                            2 => {
                                let mot = bus.read16(cours);
                                octets.extend_from_slice(&mot.to_le_bytes());
                                cours = cours.wrapping_add(2);
                            }
                            4 => {
                                let mot = bus.read32(cours);
                                octets.extend_from_slice(&mot.to_le_bytes());
                                cours = cours.wrapping_add(4);
                            }
                            _ => {
                                octets.push(bus.read8(cours));
                                cours = cours.wrapping_add(1);
                            }
                        }
                    }
                    bus.set_speculative(false);
                    source = "bus";
                } else {
                    // Repli : serveur nu, sans machine attachée. Le miroir de
                    // session garde son repli circulaire historique sur 64 Ko.
                    octets = self.session.octets(debut, borne);
                }
                let region = if (EWRAM_START..IWRAM_START).contains(&debut) {
                    "ewram"
                } else if (IWRAM_START..BASE_OAM).contains(&debut) {
                    "iwram"
                } else {
                    source
                };
                Ok(json!({
                    "address": adresse,
                    "width": largeur,
                    "length": octets.len(),
                    "bytes": octets,
                    "region": region,
                    "source": source,
                    "truncated": demande > borne,
                }))
            }
            "disassemble_at" => {
                let adresse = entier(parametres, "address").ok_or((-32602, "Invalid params"))?;
                let thumb = drapeau(parametres, "thumb");
                let adresse_u32 = u32::try_from(adresse).unwrap_or_default();
                let mot = if thumb {
                    self.session.mot(adresse_u32, LARGEUR_THUMB)
                } else {
                    self.session.mot(adresse_u32, LARGEUR_ARM)
                };
                // Le désassembleur délègue au décodeur de gba-cpu : l'affiché
                // est exactement l'instruction exécutée.
                let mnemonic = if thumb {
                    disassemble_thumb(u16::try_from(mot).unwrap_or_default())
                } else {
                    disassemble_arm(mot)
                };
                Ok(json!({"address": adresse, "thumb": thumb, "mnemonic": mnemonic}))
            }
            "write_memory" => {
                let adresse = entier(parametres, "address").ok_or((-32602, "Invalid params"))?;
                let octets: Vec<u8> = parametres
                    .get("bytes")
                    .and_then(Value::as_array)
                    .map(|tableau| {
                        tableau
                            .iter()
                            .map(|valeur| {
                                u8::try_from(valeur.as_u64().unwrap_or(0)).unwrap_or(u8::MAX)
                            })
                            .collect()
                    })
                    .ok_or((-32602, "Invalid params"))?;
                let largeur = entier(parametres, "width").unwrap_or(8);
                let debut = u32::try_from(adresse).unwrap_or(u32::MAX);
                let fin = debut.saturating_add(u32::try_from(octets.len()).unwrap_or(u32::MAX));
                // GBATEK : la fenêtre cartouche est en lecture seule. Refus
                // explicite, sans effet de bord, même pour un relais de session.
                if debut < ROM_END && fin > ROM_START {
                    return Err((-32602, "ROM writes are not persistent"));
                }
                let pas = match largeur {
                    8 => 1_u32,
                    16 => 2,
                    32 => 4,
                    _ => return Err((-32602, "Invalid params")),
                };
                if let Some(machine) = self.machine.as_mut() {
                    let bus = machine.bus_mut();
                    let mut cible = debut;
                    match largeur {
                        8 => {
                            for octet in &octets {
                                bus.write8(cible, *octet);
                                cible = cible.wrapping_add(pas);
                            }
                        }
                        16 => {
                            for paire in octets.chunks(2) {
                                let faible = paire.first().copied().unwrap_or(0);
                                let fort = paire.get(1).copied().unwrap_or(0);
                                bus.write16(cible, u16::from_le_bytes([faible, fort]));
                                cible = cible.wrapping_add(pas);
                            }
                        }
                        32 => {
                            for groupe in octets.chunks(4) {
                                let mot = [
                                    groupe.first().copied().unwrap_or(0),
                                    groupe.get(1).copied().unwrap_or(0),
                                    groupe.get(2).copied().unwrap_or(0),
                                    groupe.get(3).copied().unwrap_or(0),
                                ];
                                bus.write32(cible, u32::from_le_bytes(mot));
                                cible = cible.wrapping_add(pas);
                            }
                        }
                        _ => return Err((-32602, "Invalid params")),
                    }
                } else {
                    self.session.write_memory(debut, &octets);
                }
                Ok(json!({
                    "address": adresse,
                    "width": largeur,
                    "bytes": octets.len(),
                    "persistent": true,
                }))
            }
            "step_instruction" => {
                let pc_avant = self.pc_courant();
                // Un point d'arrêt sur le PC courant interdit tout effet de
                // bord : on rapporte l'arrêt **avant** d'exécuter l'instruction.
                if self.session.a_breakpoint(pc_avant) {
                    return Ok(json!({
                        "halted": true,
                        "reason": "breakpoint",
                        "pc": u64::from(pc_avant),
                        "instructions": self.session.instructions,
                    }));
                }
                // ADR-012 : l'observation doit être renseignée **avant** la
                // capture de la frontière d'instruction, sinon le snapshot
                // consignerait l'état antérieur à la divergence.
                consigner_observations(&mut self.session, parametres);
                // Priorité : machine attachée > paramètres du relais W15.
                // `consigner_observations` applique d'abord les observations
                // relayées par l'hôte ; si une machine est attachée, le chemin
                // automatique les écrase ensuite avec l'état réellement lu sur
                // le bus — seule source matérielle admissible, sans oracle ni
                // injection par `params`. Le drain MCP porte sur une file déjà
                // vidée par l'hôte : aucune écriture ajoutée.
                if let Some(machine) = self.machine.as_mut() {
                    let mut sink = SinkAudioNeutre;
                    consigner_machine(&mut self.session, machine, &mut sink);
                    let _ = machine.step_instruction();
                    let pc = machine.registers().pc();
                    // L'observation post-pas vient du décodeur exécuté, pas
                    // d'une valeur fabriquée : cohérence disassembleur / exécution.
                    self.session.derniere_observation =
                        InstructionObservationState::from(machine.last_observation());
                    let cycles = machine.cycle();
                    self.session.note_instruction(pc, cycles);
                    Ok(json!({
                        "pc": u64::from(pc),
                        "instructions": self.session.instructions,
                        "cycles": cycles,
                        "halted": false,
                        "reason": "executed",
                    }))
                } else {
                    // Repli documenté : serveur nu, sans machine attachée. Le
                    // PC avance d'une largeur ARM et le compteur croît, sans
                    // cycle supposé ni panique.
                    self.session.step_instruction();
                    Ok(json!({
                        "pc": u64::from(self.session.pc),
                        "instructions": self.session.instructions,
                        "cycles": self.session.cycles,
                        "halted": false,
                        "reason": "executed",
                    }))
                }
            }
            "step_frame" => {
                self.session.step_frame();
                Ok(json!({"pc": u64::from(self.session.pc), "frame": self.session.frames}))
            }
            "step_frames" => {
                let demandees = entier(parametres, "frames").unwrap_or(1);
                let touches = entier(parametres, "keys").unwrap_or(0);
                let keys = u16::try_from(touches).unwrap_or(u16::MAX);
                let frames_demandees = u32::try_from(demandees).unwrap_or(MAX_FRAMES);
                // Borne explicite : aucune boucle sans limite côté agent.
                let frames = frames_demandees.min(MAX_FRAMES);
                let limite_atteinte = frames_demandees > frames;
                let mut cycles = 0_u64;
                let mut instructions = 0_u32;
                let mut executees = 0_u32;
                let mut raison = "complete";
                let mut sink = SinkCollecte::default();
                let mut apu = HorlogeAudioNeutre::default();
                // Même capacité que le tampon de l'hôte GUI
                // (`gba-app/src/gui.rs` : `CAPACITE_EVENEMENTS = 512`) : aucune
                // levée n'est perdue si une file dépasse un pas d'instruction.
                const CAPACITE_EVENEMENTS: usize = 512;
                // Tampon pré-alloué : aucun événement fabriqué, seules les
                // levées déjà émises par l'ordonnanceur du bus sont relayées.
                let mut lots = [Event::SioComplete; CAPACITE_EVENEMENTS];
                let mut compte = 0_usize;

                for _frame in 0..frames {
                    let pc_avant = self.pc_courant();
                    if self.session.a_breakpoint(pc_avant) {
                        raison = "breakpoint";
                        break;
                    }
                    if let Some(machine) = self.machine.as_mut() {
                        // Le masque `keys` est actif à haut côté `gba-mem` :
                        // il doit être réappliqué à chaque frame, pas une seule
                        // fois à l'initialisation.
                        machine.bus_mut().set_keys(keys);
                        let mut consomme = 0_u64;
                        // Budget GBATEK : exactement CYCLES_PER_FRAME cycles
                        // par frame, comme `gba-cli` (ADR-007).
                        while consomme < CYCLES_PER_FRAME {
                            let pas = machine.step_instruction();
                            if pas == 0 {
                                raison = "stalled";
                                break;
                            }
                            machine.bus_mut().drain_audio_writes(&mut sink);
                            apu.step(pas);
                            consomme = consomme.saturating_add(pas);
                            instructions = instructions.saturating_add(1);
                            machine.bus_mut().pour_chaque_evenement(|evenement| {
                                if compte < lots.len() {
                                    lots[compte] = evenement;
                                    compte = compte.saturating_add(1);
                                }
                            });
                            // Le bus est de nouveau immuable : l'hôte observe
                            // les levées réelles avec ses propres périphériques.
                            hote.on_events(&lots[..compte], machine.bus());
                            compte = 0;
                        }
                        cycles = cycles.saturating_add(consomme);
                        self.session.pc = machine.registers().pc();
                        self.session.cycles = machine.cycle();
                        self.session.keypad = keys;
                        executees = executees.saturating_add(1);
                        self.session.note_frame(u64::from(self.session.pc));
                    } else {
                        // Repli sans machine : le serveur nu conserve son PC
                        // historique, sans fabriquer de cycles matériels.
                        self.session.set_keypad(keys, frames);
                        self.session.step_frame();
                        executees = executees.saturating_add(1);
                    }
                }
                self.session.pending_audio_writes = sink.ecritures;
                self.session.frames = self.session.frames.wrapping_add(u64::from(executees));
                self.session.instructions = self
                    .session
                    .instructions
                    .wrapping_add(u64::from(instructions));
                Ok(json!({
                    "frames": u64::from(executees),
                    "keys": u64::from(keys),
                    "cycles": cycles,
                    "audio_cycles": apu.cycles,
                    "pc": u64::from(self.pc_courant()),
                    "cpsr": self.machine.as_ref().map(|m| u64::from(m.registers().cpsr())),
                    "halted": raison != "complete",
                    "reason": raison,
                    "limit_reached": limite_atteinte,
                }))
            }
            "get_video_state" => {
                let mut dispcnt = 0_u16;
                let mut hofs = Vec::new();
                let mut vofs = Vec::new();
                let mut palette = Vec::new();
                let mut sprites = Vec::new();
                let mut source = "unavailable";
                if let Some(machine) = self.machine.as_ref() {
                    let bus = machine.bus();
                    // Lecture pure (ADR-011) : aucun cycle, aucun effet I/O,
                    // contrairement à Bus::read16.
                    dispcnt = bus.raw_read16(DISPCNT);
                    for couche in 0..4_u32 {
                        let decalage = couche.wrapping_mul(2);
                        hofs.push(u64::from(bus.raw_read16(BG0HOFS.wrapping_add(decalage))));
                        vofs.push(u64::from(bus.raw_read16(BG0VOFS.wrapping_add(decalage))));
                    }
                    for index in 0..ENTREES_PALETTE_MAX {
                        let decalage = u32::try_from(index).unwrap_or_default().wrapping_mul(2);
                        palette.push(u64::from(bus.raw_read16(PALETTE.wrapping_add(decalage))));
                    }
                    sprites = oam_decodees(bus);
                    source = "bus";
                }
                Ok(json!({
                    "source": source,
                    "dispcnt": dispcnt,
                    "bg_hofs": hofs,
                    "bg_vofs": vofs,
                    "palette": palette,
                    "sprites": sprites,
                    "count": sprites.len(),
                }))
            }
            "read_bg_tile" => {
                let index = entier(parametres, "bg_index").ok_or((-32602, "Invalid params"))?;
                let colonne = entier(parametres, "tx").ok_or((-32602, "Invalid params"))?;
                let ligne = entier(parametres, "ty").ok_or((-32602, "Invalid params"))?;
                let bg_index = u32::try_from(index).unwrap_or(u32::MAX);
                // Refus explicite avant tout accès mémoire : quatre fonds seulement.
                if bg_index > 3 {
                    return Err((-32602, "Invalid params"));
                }
                let tx = u32::try_from(colonne).unwrap_or(u32::MAX);
                let ty = u32::try_from(ligne).unwrap_or(u32::MAX);
                let Some(machine) = self.machine.as_mut() else {
                    return Ok(json!({"tile": null, "tile_id": null, "source": "unavailable"}));
                };
                let bus = machine.bus_mut();
                // Lecture d'inspection : aucun cycle facturé, aucun effet de bord.
                bus.set_speculative(true);
                let registre = BG0CNT.wrapping_add(bg_index.wrapping_mul(2));
                let cnt = bus.read16(registre);
                // GBATEK : base de tuiles sur les bits 2-3, blocs de 16 Ko.
                let base_tuiles = u32::from((cnt >> 2) & 3).wrapping_mul(0x4000);
                // GBATEK : base de carte sur les bits 8-12, blocs de 2 Ko.
                let base_carte = u32::from((cnt >> 8) & 0x1F).wrapping_mul(0x800);
                // GBATEK : taille sur les bits 14-15 ; carte textuelle 32x32.
                let taille = (cnt >> 14) & 3;
                let colonnes = 32_u32;
                let position = ty.wrapping_mul(colonnes).wrapping_add(tx) & 0x03FF;
                // Une entrée de carte occupe deux octets.
                let decalage = 2 * position;
                let entree = bus.read16(base_carte.wrapping_add(decalage));
                bus.set_speculative(false);
                let couleurs256 = (cnt & 0x0080) != 0;
                let tile_id = u32::from(entree & 0x03FF);
                let octets_par_tuile = if couleurs256 { 64_u32 } else { 32_u32 };
                let adresse_tuile = 0x0600_0000_u32
                    .wrapping_add(base_tuiles)
                    .wrapping_add(tile_id.wrapping_mul(octets_par_tuile));
                Ok(json!({
                    "bg": bg_index,
                    "tx": tx,
                    "ty": ty,
                    "tile": tile_id,
                    "tile_id": tile_id,
                    "cnt": cnt,
                    "size": taille,
                    "colors256": couleurs256,
                    "tile_addr": adresse_tuile,
                    "source": "bus",
                }))
            }
            // Les trois noms de capture partagent `repondre_capture` : aucun
            // comportement spécifique à un alias, aucun chemin par défaut.
            "screenshot" => {
                let chemin = parametres.get("path").and_then(Value::as_str);
                repondre_capture(chemin, hote.capture_png(chemin.unwrap_or("")))
            }
            "capture_screen" | "dump_framebuffer" => {
                let chemin = parametres.get("path").and_then(Value::as_str);
                repondre_capture(chemin, hote.capture_png(chemin.unwrap_or("")))
            }
            "rewind_frames" => {
                let frames = entier(parametres, "frames").unwrap_or(1);
                let demande = usize::try_from(frames).unwrap_or(usize::MAX);
                let restitue = self.session.rewind(demande);
                Ok(json!({
                    "frames": frames,
                    "rewound": restitue,
                    "pc": u64::from(self.session.pc),
                }))
            }
            "set_keypad_state" => {
                let boutons = entier(parametres, "buttons").ok_or((-32602, "Invalid params"))?;
                let frames = entier(parametres, "frames").unwrap_or(0);
                let masque = u16::try_from(boutons).unwrap_or(u16::MAX);
                let maintien = u32::try_from(frames).unwrap_or(u32::MAX);
                self.session.set_keypad(masque, maintien);
                // Masque actif à haut, même convention que `step_frames` :
                // avec une machine attachée, KEYINPUT doit refléter l'injection.
                if let Some(machine) = self.machine.as_mut() {
                    machine.bus_mut().set_keys(masque);
                }
                Ok(json!({"buttons": u64::from(masque), "frames": u64::from(maintien)}))
            }
            "tap_keys" => {
                let boutons = entier(parametres, "buttons").ok_or((-32602, "Invalid params"))?;
                let demandees = entier(parametres, "frames").unwrap_or(1);
                let masque = u16::try_from(boutons).unwrap_or(u16::MAX);
                let frames_demandees = u32::try_from(demandees).unwrap_or(MAX_FRAMES);
                // Borne explicite : aucune boucle sans limite côté agent.
                let frames = frames_demandees.min(MAX_FRAMES);
                let limite_atteinte = frames_demandees > frames;
                let parametres_pas = json!({"frames": 1_u64, "keys": u64::from(masque)});
                let mut executees = 0_u32;
                if let Some(machine) = self.machine.as_mut() {
                    machine.bus_mut().set_keys(masque);
                } else {
                    self.session.set_keypad(masque, frames);
                }
                for _frame in 0..frames {
                    let _ = self.outil("step_frames", &parametres_pas, hote)?;
                    executees = executees.saturating_add(1);
                }
                // Relâchement postérieur à la boucle : l'hôte peut observer un
                // front montant sur la prochaine pressée du même masque.
                if let Some(machine) = self.machine.as_mut() {
                    machine.bus_mut().set_keys(0);
                }
                self.session.set_keypad(0, 0);
                Ok(json!({
                    "buttons": u64::from(masque),
                    "frames": u64::from(executees),
                    "requested": u64::from(frames),
                    "limit_reached": limite_atteinte,
                    "released": true,
                    "pc": u64::from(self.pc_courant()),
                }))
            }
            "save_snapshot" => {
                let cle = identifiant(parametres);
                let libelle = parametres
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or(cle.as_str())
                    .to_owned();
                let pc = u64::from(self.session.pc);
                let _ = self.snapshots.insert(cle.clone(), self.session.clone());
                // `params.id` reste un identifiant applicatif : il est rendu
                // dans `result` pour le déterminisme, tandis que l'enveloppe
                // JSON-RPC porte toujours l'id de transport (§4.2).
                Ok(json!({"id": cle, "label": libelle, "pc": pc}))
            }
            "load_snapshot" => {
                let cle = identifiant(parametres);
                let Some(etat) = self.snapshots.get(&cle).cloned() else {
                    return Err((-32602, "Unknown snapshot"));
                };
                self.session = etat;
                let pc = u64::from(self.session.pc);
                Ok(json!({"id": cle, "loaded": true, "pc": pc}))
            }
            "inspect_oam_sprites" => {
                let sprites = self.session.sprites_oam();
                Ok(json!({"count": sprites.len(), "sprites": sprites}))
            }
            "set_breakpoint" => {
                let adresse = entier(parametres, "address").ok_or((-32602, "Invalid params"))?;
                let pc = u32::try_from(adresse).unwrap_or(u32::MAX);
                let ajoute = self.session.ajouter_breakpoint(pc);
                Ok(json!({
                    "address": u64::from(pc),
                    "added": ajoute,
                    "breakpoints": self.session.liste_breakpoints(),
                }))
            }
            "clear_breakpoint" => {
                let adresse = entier(parametres, "address").ok_or((-32602, "Invalid params"))?;
                let pc = u32::try_from(adresse).unwrap_or(u32::MAX);
                let retire = self.session.retirer_breakpoint(pc);
                Ok(json!({
                    "address": u64::from(pc),
                    "removed": retire,
                    "breakpoints": self.session.liste_breakpoints(),
                }))
            }
            "list_breakpoints" => {
                let liste = self.session.liste_breakpoints();
                Ok(json!({"count": liste.len(), "breakpoints": liste}))
            }
            "continue" => {
                let max_instructions =
                    entier(parametres, "max_instructions").ok_or((-32602, "Invalid params"))?;
                let limite = usize::try_from(max_instructions.min(MAX_CONTINUE_INSTRUCTIONS))
                    .unwrap_or(usize::MAX);
                let mut executees = 0_usize;
                let mut raison = "limit";
                for _ in 0..limite {
                    if self.session.a_breakpoint(self.pc_courant()) {
                        raison = "breakpoint";
                        break;
                    }
                    let _ = self.outil("step_instruction", &Value::Object(Map::new()), hote)?;
                    executees = executees.saturating_add(1);
                }
                Ok(json!({
                    "halted": raison == "breakpoint",
                    "reason": raison,
                    "pc": u64::from(self.pc_courant()),
                    "instructions": executees,
                }))
            }
            "detect_panic" => {
                // GBATEK 04000000h : DISPCNT ; l'écran de crash `agb` pose le
                // mode bitmap 3 (`0x0403`) et stocke sa pile `Vec<u32>` en
                // EWRAM (`0x0200_0000`) via `ExternalAllocator`. ADR-011 :
                // aucune écriture bus/CPU, aucun pas, aucun oracle externe.
                const DISPCNT: u32 = 0x0400_0000;
                const EWRAM: u32 = 0x0200_0000;
                const MODE_PANIQUE: u16 = 0x0403;
                const MOTS_PILE: u32 = 16;
                let Some(machine) = self.machine.as_mut() else {
                    return Ok(json!({
                        "etat": "machine_non_attachee",
                        "source": "unavailable",
                        "provenance": "aucune machine attachée",
                        "adresses": [],
                        "symboles": null,
                        "dispcnt": null,
                        "mode_bitmap_3": false,
                    }));
                };
                // Observation pure (ADR-011) : `raw_read16` ne facture aucun
                // cycle et ne touche ni IRQ ni DMA ni open bus.
                let registre = machine.bus().raw_read16(DISPCNT);
                let mode_bitmap_3 = registre == MODE_PANIQUE;
                // `raw_read16` est limité aux régions partagées (IO/palette/
                // VRAM/OAM) : en EWRAM il rend 0. La lecture bus générique,
                // entourée du drapeau spéculatif, donne les mots réellement
                // stockés sans facturer de waitstate ni avancer le temps.
                let bus = machine.bus_mut();
                bus.set_speculative(true);
                let mut adresses: Vec<u32> = Vec::new();
                for index in 0..MOTS_PILE {
                    let decalage = index.wrapping_mul(4);
                    adresses.push(bus.read32(EWRAM.wrapping_add(decalage)));
                }
                bus.set_speculative(false);
                Ok(json!({
                    "etat": if mode_bitmap_3 { "panique" } else { "normal" },
                    "source": "bus",
                    "provenance": "ewram: mots u32 bruts lus au bus (GBATEK 02000000h)",
                    "base": u64::from(EWRAM),
                    "dispcnt": u64::from(registre),
                    "mode_bitmap_3": mode_bitmap_3,
                    "adresses": adresses,
                    "symboles": null,
                }))
            }
            _ => Err((-32601, "Method not found")),
        }
    }

    /// Traite un appel `tools/call` sans hook vidéo ni chargeur : `params.name`
    /// désigne l'outil et `params.arguments` lui est transmis. La donnée est
    /// enveloppée dans un unique bloc de contenu textuel MCP.
    pub fn appel_outil(&mut self, id: Value, parametres: &Value) -> String {
        let mut hote = HoteVideoNul;
        let chargeur = ChargeurRomNul;
        self.appel_outil_avec_video(id, parametres, &mut hote, &chargeur)
    }

    /// Même délégation avec hook vidéo et chargeur : le nom d'un outil n'est
    /// jamais une méthode de protocole, donc la requête interne ne peut pas
    /// boucler. Avec capacité, le chemin commun `handle_avec_chargement` porte
    /// l'outil ; sans capacité, le repli historique passe par `handle_avec_video`.
    fn appel_outil_avec_video(
        &mut self,
        id: Value,
        parametres: &Value,
        hote: &mut impl HoteVideo,
        chargeur: &impl ChargeurRom,
    ) -> String {
        let Some(nom) = parametres.get("name").and_then(Value::as_str) else {
            return enveloppe(id, None, Some((-32602, "Invalid params")));
        };
        if METHODES_PROTOCOLE.contains(&nom) {
            return enveloppe(id, None, Some((-32601, "Method not found")));
        }
        let arguments = match parametres.get("arguments") {
            None | Some(Value::Null) => Value::Object(Map::new()),
            Some(args @ Value::Object(_)) => args.clone(),
            Some(_) => return enveloppe(id, None, Some((-32602, "Invalid params"))),
        };

        // `load_rom` reste réservé au chargeur injecté : aucun `params` ne
        // déclenche d'E/S, seule la capacité hôte rend l'outil exécutable.
        if nom == "load_rom" && chargeur.present() {
            return match self.charger_rom_depuis_hote(&arguments, hote, chargeur) {
                Ok(donnees) => enveloppe(
                    id,
                    Some(json!({
                        "content": [{"type": "text", "text": donnees.to_string()}],
                    })),
                    None,
                ),
                Err((code, message)) => enveloppe(id, None, Some((code, message))),
            };
        }

        let demande = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": nom,
            "params": arguments,
        }))
        .unwrap_or_else(|_| String::from(r#"{"jsonrpc":"2.0"}"#));
        let brut = if chargeur.present() {
            self.handle_avec_chargement(&demande, hote, chargeur)
        } else {
            self.handle_avec_video(&demande, hote)
        };
        let Ok(reponse) = serde_json::from_str::<Value>(&brut) else {
            return enveloppe(id, None, Some((-32603, "Internal error")));
        };
        if let Some(erreur) = reponse.get("error") {
            let code = erreur.get("code").and_then(Value::as_i64).unwrap_or(-32603);
            let message = erreur
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Internal error");
            return enveloppe(id, None, Some((code, message)));
        }
        let donnees = reponse.get("result").cloned().unwrap_or(Value::Null);
        enveloppe(
            id,
            Some(json!({
                "content": [{"type": "text", "text": donnees.to_string()}],
            })),
            None,
        )
    }

    /// Traite une requête JSON-RPC 2.0 : le repli sans chargeur emprunte la
    /// chaîne historique `handle_avec_video`, qui délègue elle-même au point
    /// d'entrée commun avec un chargeur nul. `handle` renvoie `""` pour une
    /// notification.
    #[must_use]
    pub fn handle(&mut self, request: &str) -> String {
        let mut hote = HoteVideoNul;
        let chargeur = ChargeurRomNul;
        if chargeur.present() {
            self.handle_avec_chargement(request, &mut hote, &chargeur)
        } else {
            self.handle_avec_video(request, &mut hote)
        }
    }

    /// Dispatch JSON-RPC avec hook vidéo : les outils de capture atteignent
    /// l'hôte, tous les autres conservent leur comportement historique.
    /// `tools/call` reconstruit une requête d'outil (jamais une méthode de
    /// protocole) : la délégation ne peut pas s'auto-alimenter. Le chargement
    /// d'image, sans capacité ici, est confié au point d'entrée commun avec un
    /// chargeur nul : il répond `-32601` sans effet de bord.
    #[must_use]
    pub fn handle_avec_video(&mut self, request: &str, hote: &mut impl HoteVideo) -> String {
        let chargeur = ChargeurRomNul;
        let Ok(valeur) = serde_json::from_str::<Value>(request) else {
            return enveloppe(Value::Null, None, Some((-32700, "Parse error")));
        };
        let id = valeur.get("id").cloned().unwrap_or(Value::Null);
        let Some(methode) = valeur.get("method").and_then(Value::as_str) else {
            return enveloppe(id, None, Some((-32600, "Invalid Request")));
        };
        let parametres = valeur
            .get("params")
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));

        match methode {
            "notifications/initialized" => String::new(),
            "initialize" => enveloppe(id, Some(protocole_initialise(&parametres)), None),
            "ping" => enveloppe(id, Some(json!({})), None),
            "load_rom" => self.handle_avec_chargement(request, hote, &chargeur),
            "tools/list" => enveloppe(id, Some(json!({"tools": catalogue_outils()})), None),
            "tools/call" => self.appel_outil_avec_video(id, &parametres, hote, &chargeur),
            _ => match self.outil(methode, &parametres, hote) {
                Ok(donnees) => enveloppe(id, Some(donnees), None),
                Err((code, message)) => enveloppe(id, None, Some((code, message))),
            },
        }
    }

    /// Dispatch JSON-RPC avec hook vidéo et chargeur : `tools/list` publie le
    /// catalogue conditionné, `tools/call` reconstruit une requête d'outil
    /// (jamais une méthode de protocole) : la délégation ne peut pas s'auto-
    /// alimenter. Le chargeur nul interdit `load_rom` sans effet de bord.
    #[must_use]
    pub fn handle_avec_chargement(
        &mut self,
        requete: &str,
        hote: &mut impl HoteVideo,
        chargeur: &impl ChargeurRom,
    ) -> String {
        let Ok(valeur) = serde_json::from_str::<Value>(requete) else {
            return enveloppe(Value::Null, None, Some((-32700, "Parse error")));
        };
        let id = valeur.get("id").cloned().unwrap_or(Value::Null);
        let Some(methode) = valeur.get("method").and_then(Value::as_str) else {
            return enveloppe(id, None, Some((-32600, "Invalid Request")));
        };
        let parametres = valeur
            .get("params")
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));

        match methode {
            "notifications/initialized" => String::new(),
            "initialize" => enveloppe(id, Some(protocole_initialise(&parametres)), None),
            "ping" => enveloppe(id, Some(json!({})), None),
            "tools/list" => enveloppe(
                id,
                Some(json!({"tools": catalogue_outils_avec(chargeur.present())})),
                None,
            ),
            "tools/call" => self.appel_outil_avec_video(id, &parametres, hote, chargeur),
            _ => match self.outil(methode, &parametres, hote) {
                Ok(donnees) => enveloppe(id, Some(donnees), None),
                Err((code, message)) => enveloppe(id, None, Some((code, message))),
            },
        }
    }
}

impl Default for McpServer {
    fn default() -> Self {
        Self::new()
    }
}

/// Boucle MCP sur flux injectés : point d'entrée testable de l'hôte stdio.
///
/// L'entrée standard (`stdin`) est lue **une ligne JSON par requête** ; une
/// seule réponse JSON, terminée par `\n`, est écrite sur `sortie`. Les
/// notifications n'écrivent rien. Tous les diagnostics vont sur `err`, jamais
/// sur `sortie` : le protocole seul occupe la sortie standard. L'état du
/// serveur est créé une fois et conservé pour toute la durée du processus :
/// `initialize` ne le réinitialise pas.
///
/// Une ROM invalide est signalée sur `err` et donne un code de sortie non nul,
/// sans panique. Retourne `0` lorsque toutes les lignes ont été traitées.
pub fn run_io(
    entree: &mut dyn Read,
    sortie: &mut dyn Write,
    err: &mut dyn Write,
    rom: &[u8],
) -> i32 {
    let mut hote = HoteVideoNul;
    let chargeur = ChargeurRomNul;
    run_io_avec_chargement(entree, sortie, err, rom, &mut hote, &chargeur)
}

/// Boucle stdio avec hook vidéo hôte et sans chargeur : voir [`run_io`].
pub fn run_io_avec_video(
    entree: &mut dyn Read,
    sortie: &mut dyn Write,
    err: &mut dyn Write,
    rom: &[u8],
    hote: &mut impl HoteVideo,
) -> i32 {
    let chargeur = ChargeurRomNul;
    run_io_avec_chargement(entree, sortie, err, rom, hote, &chargeur)
}

/// Boucle stdio avec hook vidéo et chargeur : point d'entrée additionnel qui
/// rend `load_rom` exécutable. Le chargeur nul conserve le repli sans capacité.
pub fn run_io_avec_chargement(
    entree: &mut dyn Read,
    sortie: &mut dyn Write,
    err: &mut dyn Write,
    rom: &[u8],
    hote: &mut impl HoteVideo,
    chargeur: &impl ChargeurRom,
) -> i32 {
    let mut serveur = McpServer::new();
    if let Err(cause) = serveur.charger_rom(rom) {
        let _ = writeln!(err, "ERREUR : image ROM invalide : {cause}");
        return 1;
    }

    let lecteur = BufReader::new(entree);
    for ligne in lecteur.lines() {
        let texte = match ligne {
            Ok(texte) => texte,
            Err(cause) => {
                let _ = writeln!(err, "ERREUR : lecture de l'entrée standard : {cause}");
                let erreur = enveloppe(Value::Null, None, Some((-32700, "Parse error")));
                if writeln!(sortie, "{erreur}").is_err() {
                    return 1;
                }
                continue;
            }
        };
        let reponse = serveur.handle_avec_chargement(&texte, hote, chargeur);
        if reponse.is_empty() {
            continue;
        }
        if writeln!(sortie, "{reponse}").is_err() {
            let _ = writeln!(err, "ERREUR : écriture de la réponse impossible");
            return 1;
        }
    }
    0
}
