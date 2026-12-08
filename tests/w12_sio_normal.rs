//! Contrats TDD — épilogue `IntrRet` du chemin `Halt`/SIO (W12 / S9-04).
//!
//! Périmètre `@qa-reviewer`, branche `test/w12-contracts`. Ces contrats sont
//! ajoutés AVANT l'implémentation S2-28 ; ils sont `#[ignore = "WIP"]` et
//! doivent être Rouges pour la raison matérielle attendue — l'étape
//! `IntrRet` de la fenêtre IRQ n'est ni exécutée ni facturée sur le chemin
//! SIO — jamais pour une erreur de compilation ou une fixture absente.
//!
//! # Trace instruite (S9-04), source : table COMMITTÉE
//!
//! La sonde SRAM (`/tmp/opencode/w11-sonde-sram.log`) donnait un écart
//! uniforme sur les quatre scénarios Normal ; cet écart est un diagnostic et
//! **aucune de ses valeurs n'est recopiée ici**. La trace instruite par
//! `Bus::set_exec_context` sur `suite.gba` + BIOS officiel
//! (`/tmp/opencode/w12-trace-brut.log`, fenêtres 198 et 202) donne :
//!
//! - réveil **SIO** (`IF` bit 7, aucune ligne FAIL de handler) : vecteur
//!   `0x18` → `irqBase` (`ENTREE` + `IRQBASE`, L116-L122) → `IntrMain`
//!   (`INTR_MAIN_PROLOGUE`, L37-L52) → `FIND_MISS` (L57-L63) →
//!   `FIND_FINAL` (L57-L59) → `NO_HANDLER` (L66-L71) → retour `subs pc,lr,#4`.
//!   **Aucune instruction de `EPILOGUE` (`IntrRet`, L96-L110) n'est visitée** ;
//! - réveil **Timer1** (timeout Multi) : même entrée, puis `FIND_MATCH`
//!   (L57-L61), `JUMP_HANDLER` (L76-L93), handler Thumb, et la séquence
//!   complète `pop {lr}` … `mov pc,lr` de `EPILOGUE` (L98-L110) **est**
//!   visitée avant le retour.
//!
//! L'hypothèse est donc confirmée : l'étape manquante du chemin Halt/SIO est
//! `IntrRet` (`InterruptDispatcher.s` L96-L110), dont le coût dérivé est
//! `C_EPILOGUE = somme(&EPILOGUE)` — une somme `1S + nI` de la table
//! committée `tests/cpu_halt_irq.rs`, **pas** un offset plat ni une valeur
//! de la colonne `expected` de `roms/mgba-suite/src/sio-timing.c`.
//!
//! Aucune assertion existante n'est modifiée ; la table `1S+nI` est immuable
//! (garde ci-dessous) ; aucun `#[ignore]` n'est ajouté hors WIP.

use gba_core::{Bus, GBA_HEADER_SIZE, Machine};
use gba_cpu::{Cpu, FLAG_I};
use gba_mem::MemoryMap;

const SIOCNT: u32 = 0x0400_0128;
const RCNT: u32 = 0x0400_0134;
const TM0_L: u32 = 0x0400_0100;
const TM1_L: u32 = 0x0400_0104;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;
const MARQUEUR: u32 = 0x0300_0000;
/// `IntrMain` de la ROM épinglée (`suite.elf.map` L2041, table committée).
const ADRESSE_INTR_MAIN: u32 = 0x0300_2D88;
/// `IntrTable` de libgba (mot de pool de `IntrMain`, table committée).
const INTR_TABLE: u32 = 0x0300_3358;
/// Pointeur du handler utilisateur (GBATEK `03007FFCh`).
const VECTEUR_HANDLER: u32 = 0x0300_7FFC;
/// Handler de test en IWRAM (rôle de `testIrq`, `sio-timing.c` L44-L49).
const ADRESSE_HANDLER: u32 = 0x0300_0200;
/// `SWI Halt` (0x02, GBATEK) en ARM.
const SWI_HALT: u32 = 0xEF02_0000;
/// Normal8/256k (`sio-timing.c` L30 : `SIOCNT = 0x4001`) ; le bit 7 est
/// ajouté par la ROM pour lancer le transfert (`sio-timing.c` L78).
const SIOCNT_NORMAL8: u16 = 0x4001;
const START: u16 = 1 << 7;
/// `IE` = Timer1 | Serial (`sio-timing.c` L58).
const IE_GARDE: u16 = 0x0090;
/// Recharge du garde Timer1 et contrôle enable | IRQ | count-up (L69).
const RECHARGE_GARDE: u16 = 0xFFFE;
const CONTROLE_GARDE: u16 = 0x00C4;
/// `testIrq` est enregistré sur `IRQ_TIMER1` (bit 4 = entrée 4 d'`IntrTable`).
const INDEX_TEST_IRQ: usize = 4;

// ============================================================================
// Lecture de la table COMMITTÉE — aucune valeur d'oracle, aucun calage
// ============================================================================

/// Une ligne de la table : sa source, son numéro de ligne, son mnémonique et
/// son coût (`1S + nI` / `2 + N + S`) en cycles horloge maître.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Etape {
    source: &'static str,
    ligne: u32,
    mnemonique: &'static str,
    cycles: u64,
}

/// Table extraite de `tests/cpu_halt_irq.rs`, immuable. Les durées sont lues
/// dans les `Etape` de la table committée ; jamais dans un journal de sonde
/// ni dans une colonne `expected`.
struct Table {
    intr_main: Vec<u32>,
    entree: Vec<Etape>,
    stub: Vec<Etape>,
    prologue: Vec<Etape>,
    miss: Vec<Etape>,
    finale: Vec<Etape>,
    no_handler: Vec<Etape>,
    epilogue: Vec<Etape>,
}

const fn somme(etapes: &[Etape]) -> u64 {
    let mut total = 0_u64;
    let mut index = 0_usize;
    while index < etapes.len() {
        total += etapes[index].cycles;
        index += 1;
    }
    total
}

fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust : seuls les usages réels du code sont vérifiés.
fn sans_commentaires(source: &str) -> String {
    let mut sortie = String::new();
    let mut en_bloc = false;
    for ligne in source.lines() {
        let mut code = String::new();
        let mut caracteres = ligne.chars().peekable();
        while let Some(caractere) = caracteres.next() {
            if en_bloc {
                if caractere == '*' && caracteres.peek() == Some(&'/') {
                    caracteres.next();
                    en_bloc = false;
                }
                continue;
            }
            if caractere == '/' && caracteres.peek() == Some(&'/') {
                break;
            }
            if caractere == '/' && caracteres.peek() == Some(&'*') {
                caracteres.next();
                en_bloc = true;
                continue;
            }
            code.push(caractere);
        }
        sortie.push_str(&code);
        sortie.push('\n');
    }
    sortie
}

/// Corps d'une constante entre ses crochets (`[` … `]`), sans panique.
fn corps_constante<'a>(source: &'a str, nom: &str) -> &'a str {
    let some = match source.find(&format!("const {nom}:")) {
        Some(position) => position,
        None => return "",
    };
    let debut = match source[some..].find("= [") {
        Some(position) => some + position + 3,
        None => return "",
    };
    let mut profondeur = 1_usize;
    for (decalage, caractere) in source[debut..].char_indices() {
        match caractere {
            '[' => profondeur += 1,
            ']' => {
                profondeur -= 1;
                if profondeur == 0 {
                    return &source[debut..debut + decalage];
                }
            }
            _ => {}
        }
    }
    &source[debut..]
}

fn champ_chaine(partie: &str, cle: &str) -> &'static str {
    let some = match partie.find(cle) {
        Some(position) => position,
        None => return "",
    };
    let reste = &partie[some + cle.len()..];
    let debut = match reste.find('"') {
        Some(position) => position + 1,
        None => return "",
    };
    match reste[debut..].find('"') {
        Some(fin) => match reste.get(debut..debut + fin) {
            Some(valeur) => Box::leak(valeur.to_string().into_boxed_str()),
            None => "",
        },
        None => "",
    }
}

fn champ_nombre(partie: &str, cle: &str) -> u64 {
    let some = match partie.find(cle) {
        Some(position) => position,
        None => return 0,
    };
    let reste = &partie[some + cle.len()..];
    let debut = match reste.find(|c: char| c.is_ascii_digit()) {
        Some(position) => position,
        None => return 0,
    };
    let chiffres: String = reste[debut..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    chiffres.parse::<u64>().unwrap_or(0)
}

fn extraire_etapes(source: &str, nom: &str) -> Vec<Etape> {
    let corps = corps_constante(source, nom);
    corps
        .split("Etape {")
        .skip(1)
        .map(|partie| Etape {
            source: champ_chaine(partie, "source:"),
            ligne: u32::try_from(champ_nombre(partie, "ligne:")).unwrap_or(0),
            mnemonique: champ_chaine(partie, "mnemonique:"),
            cycles: champ_nombre(partie, "cycles:"),
        })
        .filter(|etape| etape.ligne > 0 && etape.cycles > 0)
        .collect()
}

fn extraire_mots(source: &str, nom: &str) -> Vec<u32> {
    let corps = corps_constante(source, nom);
    let mut mots = Vec::new();
    let mut index = 0_usize;
    while let Some(position) = corps[index..].find("0x") {
        let depart = index + position + 2;
        let hex: String = corps[depart..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit() || *c == '_')
            .filter(|c| *c != '_')
            .collect();
        if !hex.is_empty() {
            mots.push(u32::from_str_radix(&hex, 16).unwrap_or(0));
        }
        index = depart.saturating_add(hex.len());
    }
    mots
}

fn table_commitee() -> Table {
    let source = sans_commentaires(&lire("tests/cpu_halt_irq.rs"));
    Table {
        intr_main: extraire_mots(&source, "INTR_MAIN"),
        entree: extraire_etapes(&source, "ENTREE"),
        stub: extraire_etapes(&source, "IRQBASE"),
        prologue: extraire_etapes(&source, "INTR_MAIN_PROLOGUE"),
        miss: extraire_etapes(&source, "FIND_MISS"),
        finale: extraire_etapes(&source, "FIND_FINAL"),
        no_handler: extraire_etapes(&source, "NO_HANDLER"),
        epilogue: extraire_etapes(&source, "EPILOGUE"),
    }
}

// ============================================================================
// Trace de la fenêtre IRQ — enveloppe de bus complète, aucun défaut court-circuité
// ============================================================================

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum Marqueur {
    Entree,
    Sortie,
    Exec,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy)]
struct EntreeTrace {
    marqueur: Marqueur,
    pc: u32,
    now: u64,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct TraceIrq {
    inner: MemoryMap,
    profondeur: u32,
    entrees: Vec<EntreeTrace>,
    if_writes: Vec<u16>,
}

impl TraceIrq {
    fn new(inner: MemoryMap) -> Self {
        Self {
            inner,
            profondeur: 0,
            entrees: Vec::new(),
            if_writes: Vec::new(),
        }
    }

    fn inner(&self) -> &MemoryMap {
        &self.inner
    }

    fn pousser(&mut self, marqueur: Marqueur, pc: u32) {
        let now = self.inner.scheduler().now();
        self.entrees.push(EntreeTrace { marqueur, pc, now });
    }
}

impl Bus for TraceIrq {
    fn read8(&mut self, addr: u32) -> u8 {
        self.inner.read8(addr)
    }
    fn read16(&mut self, addr: u32) -> u16 {
        self.inner.read16(addr)
    }
    fn read32(&mut self, addr: u32) -> u32 {
        self.inner.read32(addr)
    }
    fn write8(&mut self, addr: u32, value: u8) {
        self.inner.write8(addr, value);
    }
    fn write16(&mut self, addr: u32, value: u16) {
        if addr == IF {
            self.if_writes.push(value);
        }
        self.inner.write16(addr, value);
    }
    fn write32(&mut self, addr: u32, value: u32) {
        self.inner.write32(addr, value);
    }
    fn tick(&mut self, cycles: u64) {
        self.inner.tick(cycles);
    }
    fn tick_during_instruction(&mut self, cycles: u64) {
        self.inner.tick_during_instruction(cycles);
    }
    fn take_access_cycles(&mut self) -> u64 {
        self.inner.take_access_cycles()
    }
    fn reset_access_cycles(&mut self) {
        self.inner.reset_access_cycles();
    }
    fn timer_read_elapsed_cycles(&self, addr: u32) -> u64 {
        self.inner.timer_read_elapsed_cycles(addr)
    }
    fn enter_nested_execution(&mut self) {
        self.pousser(Marqueur::Entree, 0);
        self.profondeur = self.profondeur.saturating_add(1);
        self.inner.enter_nested_execution();
    }
    fn exit_nested_execution(&mut self) {
        self.pousser(Marqueur::Sortie, 0);
        self.profondeur = self.profondeur.saturating_sub(1);
        self.inner.exit_nested_execution();
    }
    fn irq_window(&self) -> gba_core::IrqWindow {
        self.inner.irq_window()
    }
    fn fetch_cycles(&mut self, addr: u32, thumb: bool) -> u64 {
        self.inner.fetch_cycles(addr, thumb)
    }
    fn branch_refill_cycles(&mut self, addr: u32, thumb: bool) -> u64 {
        self.inner.branch_refill_cycles(addr, thumb)
    }
    fn access_penalty_cycles(&mut self, addr: u32, thumb: bool) -> u64 {
        self.inner.access_penalty_cycles(addr, thumb)
    }
    fn set_exec_context(&mut self, pc: u32, thumb: bool) {
        if self.profondeur > 0 {
            self.pousser(Marqueur::Exec, pc);
        }
        self.inner.set_exec_context(pc, thumb);
    }
    fn prefetch_stall(&mut self, wait: i64) -> i64 {
        self.inner.prefetch_stall(wait)
    }
    fn set_speculative(&mut self, speculative: bool) {
        self.inner.set_speculative(speculative);
    }
    fn set_open_bus(&mut self, value: u16) {
        self.inner.set_open_bus(value);
    }
    fn load_rom(&mut self, image: &[u8]) {
        self.inner.load_rom(image);
    }
    fn load_bios(&mut self, image: &[u8]) {
        self.inner.load_bios(image);
    }
    fn set_bios_exec(&mut self, in_bios: bool, prefetch: u32) {
        self.inner.set_bios_exec(in_bios, prefetch);
    }
    fn note_swi(&mut self) {
        self.inner.note_swi();
    }
    fn irq_pending(&self) -> bool {
        self.inner.irq_pending()
    }
    fn wake_pending(&self) -> bool {
        self.inner.wake_pending()
    }
    fn irq_dispatchable(&self) -> bool {
        self.inner.irq_dispatchable()
    }
    fn wake_dispatchable(&self) -> bool {
        self.inner.wake_dispatchable()
    }
    fn cpu_blocked(&self) -> bool {
        self.inner.cpu_blocked()
    }
    fn tick_until_cpu_ready(&mut self) -> u64 {
        self.inner.tick_until_cpu_ready()
    }
    fn note_audio_write(&mut self, write: gba_core::AudioRegisterWrite) {
        self.inner.note_audio_write(write);
    }
}

/// BIOS factice minimal : vecteur `0x18` → `irqBase` (L116-L122) puis retour
/// `subs pc,lr,#4` — même fixture que la table committée.
fn bios_synthe() -> Vec<u8> {
    let mut image = vec![0_u8; 0x4000];
    for (offset, word) in [
        (0x18_usize, 0xEA00_0042_u32),
        (0x128, 0xE92D_500F),
        (0x12C, 0xE3A0_0301),
        (0x130, 0xE28F_E000),
        (0x134, 0xE510_F004),
        (0x138, 0xE8BD_500F),
        (0x13C, 0xE25E_F004),
        (0x188, 0xE1B0_F00E),
        (0x190, 0xE3A0_2004),
    ] {
        if let Some(slot) = image.get_mut(offset..offset + 4) {
            slot.copy_from_slice(&word.to_le_bytes());
        }
    }
    image
}

/// Machine Halt/SIO : `IntrMain` réel de la table, `IntrTable` à 16 masques
/// non nuls (chemin `no_handler` de `C_FENETRE_SANS_HANDLER`), Timer1 armé
/// comme garde et transfert Normal8 lancé avant le `SWI Halt`. Le `Halt`
/// réside en IWRAM, comme `runTest` de `sio-timing.c` (`IWRAM_CODE`) : le
/// retour `subs pc,lr,#4` y est facturé `1S + ARMWritePC`, sans refill ROM.
const ADRESSE_CODE_IWRAM: u32 = 0x0300_0100;

fn machine_sio(table: &Table) -> Cpu<TraceIrq> {
    // ROM : saut en IWRAM (même forme que le `bx r0` de `sio-timing.c` L73).
    let amorce = [
        0xE59F_0000_u32, // ldr r0, [pc] -> mot de pool à fetch+8 = 0x08
        0xE12F_FF10,     // bx r0
        ADRESSE_CODE_IWRAM,
    ];
    let code = [
        0xE3A0_0080_u32, // mov r0, #0x80
        0xE1C4_00B2,     // strh r0, [r4,#2]    -> TM0CNT_H = enable
        0xE1C4_12B8,     // strh r1, [r4,#0x28] -> SIOCNT Start
        SWI_HALT,        // swi 0x20000         -> Halt
        0xE1C4_50B2,     // strh r5, [r4,#2]    -> TM0CNT_H = 0
        0xE1A0_5005,     // mov r5, r5
    ];
    let mut rom = vec![0_u8; GBA_HEADER_SIZE + amorce.len() * 4];
    for (index, word) in amorce.iter().enumerate() {
        let debut = index.saturating_mul(4);
        if let Some(slot) = rom.get_mut(debut..debut.saturating_add(4)) {
            slot.copy_from_slice(&word.to_le_bytes());
        }
    }
    let mut cpu = Cpu::new(TraceIrq::new(MemoryMap::new()));
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.bus_mut().load_bios(&bios_synthe());
    for (index, word) in code.iter().enumerate() {
        let decalage = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
        cpu.bus_mut()
            .write32(ADRESSE_CODE_IWRAM.wrapping_add(decalage), *word);
    }
    cpu.bus_mut().write32(ADRESSE_HANDLER, 0xE12F_FF1E); // bx lr
    for (index, word) in table.intr_main.iter().enumerate() {
        let decalage = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
        cpu.bus_mut()
            .write32(ADRESSE_INTR_MAIN.wrapping_add(decalage), *word);
    }
    for index in 0..16_u32 {
        let entree = INTR_TABLE.wrapping_add(index.wrapping_mul(8));
        let handler = if usize::try_from(index).unwrap_or(16) == INDEX_TEST_IRQ {
            ADRESSE_HANDLER
        } else {
            0
        };
        cpu.bus_mut().write32(entree, handler);
        // Aucun masque ne sélectionne le bit SIO : `irqInit` n'installe
        // aucun handler pour IRQ_SERIAL (`sio-timing.c` L55-L59). Les 16
        // entrées sont visitées, puis la sonde finale bascule sur
        // `no_handler` — chemin `C_FENETRE_SANS_HANDLER` de la table.
        let masque = if index == 7 { 1_u32 } else { 1_u32 << index };
        cpu.bus_mut().write32(entree.wrapping_add(4), masque);
    }
    cpu.bus_mut().write32(VECTEUR_HANDLER, ADRESSE_INTR_MAIN);
    cpu.bus_mut().write16(IE, IE_GARDE);
    cpu.bus_mut().write32(IME, 1);
    cpu.bus_mut().write16(RCNT, 0);
    cpu.bus_mut().write16(SIOCNT, SIOCNT_NORMAL8);
    cpu.bus_mut().write16(TM0_L, 0);
    cpu.bus_mut().write32(
        TM1_L,
        u32::from(RECHARGE_GARDE) | (u32::from(CONTROLE_GARDE) << 16),
    );
    cpu.registers_mut().set(4, TM0_L);
    cpu.registers_mut()
        .set(1, u32::from(SIOCNT_NORMAL8) | u32::from(START));
    cpu.registers_mut().set(5, 0);
    cpu.registers_mut().set_flag(FLAG_I, false);
    cpu
}

/// PCs exécutés dans la fenêtre imbriquée et cycles facturés par cette
/// fenêtre (différence du `Scheduler` entre ouverture et fermeture).
fn trace_fenetre(cpu: &mut Cpu<TraceIrq>) -> (Vec<u32>, u64) {
    let entrees = std::mem::take(&mut cpu.bus_mut().entrees);
    if entrees.is_empty() {
        return (Vec::new(), 0);
    }
    let debut = entrees
        .iter()
        .position(|entree| entree.marqueur == Marqueur::Entree)
        .unwrap_or(0);
    let fin = entrees
        .iter()
        .enumerate()
        .skip(debut.saturating_add(1))
        .find(|(_, entree)| entree.marqueur == Marqueur::Sortie)
        .map(|(index, _)| index)
        .unwrap_or(entrees.len());
    let pcs = entrees[debut.saturating_add(1)..fin]
        .iter()
        .filter(|entree| entree.marqueur == Marqueur::Exec)
        .map(|entree| entree.pc)
        .collect();
    let cycles = entrees
        .get(fin)
        .map(|entree| entree.now)
        .unwrap_or(0)
        .saturating_sub(entrees.get(debut).map(|entree| entree.now).unwrap_or(0));
    (pcs, cycles)
}

// ============================================================================
// Contrat 1 (RED) — présence instruction par instruction de `IntrRet`
// ============================================================================

/// La trace du réveil SIO doit contenir **chaque** étape de `IntrRet`
/// (`InterruptDispatcher.s` L96-L110) : `pop {lr}` (L98), restauration IME
/// (L100/L108), retour en mode IRQ (L102-L105), `ldmfd` (L107),
/// `msr spsr` (L109) et `mov pc,lr` (L110). Sur la machine d'essai actuelle,
/// la fenêtre sort par `no_handler` (L66-L71) et aucune de ces étapes n'est
/// visitée : le contrat est Rouge avant S2-28.
#[test]
#[ignore = "WIP"]
fn chemin_sio_execute_chaque_etape_intrret_de_la_table_commitee() {
    let table = table_commitee();
    assert_eq!(
        table.intr_main.len(),
        46,
        "IntrMain + mot de pool immuables"
    );
    assert_eq!(table.epilogue.len(), 11, "IntrRet L96-L110 immuable");

    let mut cpu = machine_sio(&table);
    let t0 = cpu.bus().inner().scheduler().now();
    let mut cycles = 0_u64;
    for _ in 0..8 {
        cycles += cpu.step_instruction();
        if !cpu.bus_mut().if_writes.is_empty() {
            break;
        }
    }
    let t1 = cpu.bus().inner().scheduler().now();
    let (pcs, _) = trace_fenetre(&mut cpu);

    // Prérequis : le SWI Halt a bien revécu, le réveil SIO a acquitté `IF`
    // une fois, le garde Timer1 n'a pas déclenché le handler utilisateur.
    assert_eq!(t1 - t0, cycles, "invariant t1 - t0 == cycles");
    assert_eq!(
        cpu.bus_mut().read32(MARQUEUR),
        0,
        "prérequis : réveil SIO, pas de handler Timer1"
    );
    assert_eq!(
        cpu.bus_mut().if_writes.len(),
        1,
        "prérequis : `IntrMain` a acquitté IF une fois"
    );
    assert_eq!(
        cpu.registers().pc(),
        ADRESSE_CODE_IWRAM + 4 * 4,
        "prérequis : retour juste après le SWI Halt"
    );

    // Position de `IntrRet` dans le code machine : les 11 mots qui précèdent
    // le mot de pool de `IntrMain` — dérivée de la table, jamais d'un PC lu
    // dans un journal.
    let debut = table
        .intr_main
        .len()
        .saturating_sub(1)
        .saturating_sub(table.epilogue.len());
    for (pas, etape) in table.epilogue.iter().enumerate() {
        let pc = ADRESSE_INTR_MAIN.wrapping_add(
            u32::try_from(debut.saturating_add(pas))
                .unwrap_or(0)
                .wrapping_mul(4),
        );
        assert!(
            pcs.contains(&pc),
            "{} L{} « {} » absente de la fenêtre Halt/SIO : aucune instruction \
             de IntrRet n'est exécutée sur le chemin sans handler",
            etape.source,
            etape.ligne,
            etape.mnemonique
        );
    }
}

// ============================================================================
// Contrat 2 (RED) — coût dérivé de l'épilogue, somme de la table committée
// ============================================================================

/// Le budget de la fenêtre Halt/SIO est la somme de la table committée :
/// `ENTREE + IRQBASE + INTR_MAIN_PROLOGUE + 16 × FIND_MISS + FIND_FINAL + NO_HANDLER + EPILOGUE`.
/// Le dernier terme est `C_EPILOGUE`, somme des étapes L98-L110 — ni un
/// offset plat, ni une valeur d'oracle, ni un réétiquetage de l'écart brut
/// de la sonde SRAM.
#[test]
#[ignore = "WIP"]
fn fenetre_sio_facture_la_somme_derivee_de_intrret() {
    let table = table_commitee();
    let mut cpu = machine_sio(&table);
    for _ in 0..8 {
        cpu.step_instruction();
        if !cpu.bus_mut().if_writes.is_empty() {
            break;
        }
    }
    let (_, fenetre) = trace_fenetre(&mut cpu);

    let sans_epilogue = somme(&table.entree)
        + somme(&table.stub)
        + somme(&table.prologue)
        + 16_u64 * somme(&table.miss)
        + somme(&table.finale)
        + somme(&table.no_handler);
    let attendu = sans_epilogue + somme(&table.epilogue);
    assert_eq!(
        fenetre,
        attendu,
        "la fenêtre doit facturer {} (table sans épilogue) + {} \
         (C_EPILOGUE = somme de IntrRet L98-L110) = {} cycles",
        sans_epilogue,
        somme(&table.epilogue),
        attendu
    );
    assert!(
        fenetre > sans_epilogue,
        "sans l'épilogue, la fenêtre reste à {sans_epilogue} cycles : \
         c'est le déficit uniforme du chemin SIO Normal"
    );
}

// ============================================================================
// Garde (vert) — table 1S+nI immuable, aucun special-casing
// ============================================================================

/// La table `1S+nI` reste la source de vérité : ses 11 étapes d'épilogue
/// gardent leurs sources, numéros de ligne et mnémoniques `InterruptDispatcher.s`
/// L96-L110, et chaque coût est une étape élémentaire bornée — jamais une
/// valeur de score. Aucune implémentation ne doit special-caser le nom de
/// ROM, un PC relevé dans un journal ou une touche du menu.
#[test]
fn table_1s_ni_immuable_et_sans_special_casing() {
    let table = table_commitee();
    let lignes_attendues = [98_u32, 99, 100, 102, 103, 104, 105, 107, 108, 109, 110];
    let mnemonices_attendus = [
        "pop {lr}",
        "mov r3, #REG_BASE",
        "str r3, [r3, #0x208]",
        "mrs r3, cpsr",
        "bic r3, r3, #0xdf",
        "orr r3, r3, #0x92",
        "msr cpsr, r3",
        "ldmfd sp!, {r0-r1,r3,lr}",
        "str r1, [r3, #0x208]",
        "msr spsr, r0",
        "mov pc, lr",
    ];
    assert_eq!(table.epilogue.len(), lignes_attendues.len());
    for (etape, (ligne, mnemonique)) in table
        .epilogue
        .iter()
        .zip(lignes_attendues.iter().zip(mnemonices_attendus.iter()))
    {
        assert_eq!(etape.source, "InterruptDispatcher.s");
        assert_eq!(&etape.ligne, ligne, "numéro de ligne de la table");
        assert_eq!(etape.mnemonique, *mnemonique, "mnémonique de la table");
        assert!(
            etape.cycles > 0 && etape.cycles <= 8,
            "{} L{} : étape 1S+nI élémentaire, pas une valeur d'oracle",
            etape.source,
            etape.ligne
        );
    }
    for (nom, etapes) in [
        ("ENTREE", &table.entree),
        ("IRQBASE", &table.stub),
        ("INTR_MAIN_PROLOGUE", &table.prologue),
        ("FIND_MISS", &table.miss),
        ("FIND_FINAL", &table.finale),
        ("NO_HANDLER", &table.no_handler),
    ] {
        assert!(!etapes.is_empty(), "table {nom} absente");
        for etape in etapes.iter() {
            assert!(
                etape.ligne > 0 && etape.cycles > 0 && etape.cycles <= 8,
                "{nom} : {} L{} doit rester une étape 1S+nI",
                etape.source,
                etape.ligne
            );
        }
    }

    let source = lire("tests/cpu_halt_irq.rs");
    for nom in [
        "ENTREE",
        "IRQBASE",
        "INTR_MAIN_PROLOGUE",
        "FIND_MISS",
        "FIND_MATCH",
        "FIND_FINAL",
        "JUMP_HANDLER",
        "NO_HANDLER",
        "EPILOGUE",
    ] {
        assert!(
            source.contains(&format!("const {nom}:")),
            "la table committée doit conserver {nom}"
        );
    }

    let interdits_communs = ["suite.gba", "mgba-suite", "0x0800_2992", "0x08002992"];
    for fichier in [
        "crates/gba-cpu/src/exec.rs",
        "crates/gba-cpu/src/cpu.rs",
        "crates/gba-mem/src/map.rs",
    ] {
        let code = sans_commentaires(&lire(fichier));
        for ligne in code.lines() {
            for interdit in interdits_communs {
                assert_eq!(
                    u8::from(ligne.contains(interdit)),
                    0,
                    "special-casing {interdit} interdit dans {fichier}"
                );
            }
            if fichier.contains("gba-cpu") {
                for interdit in ["KEY_A", "KEY_B"] {
                    assert_eq!(
                        u8::from(ligne.contains(interdit)),
                        0,
                        "special-casing {interdit} interdit dans {fichier}"
                    );
                }
            }
        }
    }
}
