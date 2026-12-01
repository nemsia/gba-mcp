//! Tests d'acceptation du **HLE `Halt` / `IntrWait` / `VBlankIntrWait`**
//! (ticket S2-07, 2ᵉ volet).
//!
//! Périmètre `@qa-reviewer`. Spec exécutable (étape 2 du pipeline, branche
//! `test/mem-swi-halt`) : `exec_swi` ne gère aujourd'hui que `0x06…0x0C` —
//! `0x02` Halt, `0x04` IntrWait et `0x05` VBlankIntrWait tombent dans le
//! `_ => {}` (no-op à ~8 cycles). Sémantique verrouillée (GBATEK « BIOS
//! Functions » + HALTCNT) :
//!
//! - **Halt (02)** : attente jusqu'à `IE & IF ≠ 0`, « IME don't care » — le
//!   réveil passe avec `IME = 0` **sans** entrée IRQ (`irq_pending` exige
//!   `IME`) ; registres inchangés au retour.
//! - **IntrWait (04)** : `r0 = 0` → retour immédiat si un ancien drapeau est
//!   déjà posé dans `[03007FF8h]` (*Interrupt Check Flag*, GBATEK, miroir
//!   `03FFFFF8h`) ; `r0 = 1` → les anciens bits sont écartés (discard) puis
//!   l'attente saute le temps jusqu'à un **nouvel** événement matériel ;
//!   `IME` forcé à `1` au retour ; `IF` **non acquitté** (acquittement = rôle
//!   du handler libgba) ; bits du masque consommés au retour.
//! - **VBlankIntrWait (05)** ≡ `IntrWait(1, 1)`.
//!
//! L'attente est un **fast-forward en une instruction** (contrat PR #38 :
//! `Bus::tick_during_instruction` + `Bus::wake_pending`, ADR-004 §3). Les
//! tests ne verrouillent que du **comportement observable** : scheduler
//! avancé d'au moins le délai de l'événement, `step_instruction` renvoyant le
//! total exact (`t1 − t0 == cycles`, garantie S2-16 sans dépendre du détail
//! de la surcharge `MemoryMap` — livrée avec l'implémentation `feat/*`).
//!
//! Exécution : `cargo test --test cpu_swi_halt -- --ignored --nocapture`
//! — 6 contrats `#[ignore = "WIP"]` tant que `feat/cpu-swi-halt` n'est pas
//! livré (**RED 5/6** constaté sur cette branche ; le plafond anti-hang est
//! déjà vert par accident — garde de non-régression, voir son commentaire).

use gba_core::{Bus, CYCLES_PER_HBLANK, CYCLES_PER_SCANLINE, Machine, VISIBLE_SCANLINES};
use gba_cpu::{CYCLES_PER_FRAME, Cpu, CpuMode, FLAG_I, ROM_BASE};
use gba_mem::MemoryMap;

// Registres I/O (même repère que tests/mem_irq.rs).
const DISPSTAT: u32 = 0x0400_0004;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;
/// *Interrupt Check Flag* du BIOS (GBATEK — miroir `03FFFFF8h`).
const DRAPEAU_INTERRUPTION: u32 = 0x0300_7FF8;

/// Enable IRQ VBlank (DISPSTAT bit 3).
const ENABLE_VBLANK: u16 = 0x0008;
/// Enable IRQ HBlank (DISPSTAT bit 4).
const ENABLE_HBLANK: u16 = 0x0010;

/// `SWI Halt` (0x02) en ARM — convention bits 16:23 (GBATEK).
const SWI_HALT: u32 = 0xEF02_0000;
/// `SWI IntrWait` (0x04) en ARM.
const SWI_INTR_WAIT: u32 = 0xEF04_0000;
/// `SWI VBlankIntrWait` (0x05) en ARM.
const SWI_VBLANK_INTR_WAIT: u32 = 0xEF05_0000;

/// Cycle du premier VBlank (ligne 160) sur une carte au repos : 197 120.
const DELAI_VBLANK: u64 = VISIBLE_SCANLINES as u64 * CYCLES_PER_SCANLINE;
/// Cycle du premier HBlank (fin du dessin de la ligne 0) : 960.
const DELAI_HBLANK: u64 = CYCLES_PER_SCANLINE - CYCLES_PER_HBLANK;

/// Vérifie un **plancher** de cycles. `cycles.max(plancher)` vaut `cycles`
/// si le plancher est atteint et `plancher` sinon : à l'échec, `left`/`right`
/// exposent donc les valeurs exactes (`left` = cycles réels).
fn assert_plancher(cycles: u64, plancher: u64, contexte: &str) {
    assert_eq!(cycles, cycles.max(plancher), "{contexte}");
}

/// Vérifie un **plafond** de cycles (l'échec expose `left`/`right` de la
/// même façon : `left` = cycles réels, `right` = plafond).
fn assert_plafond(cycles: u64, plafond: u64, contexte: &str) {
    assert_eq!(cycles, cycles.min(plafond), "{contexte}");
}

/// Machine ARM exécutant un **unique** `SWI` posé en tête de ROM
/// (`ROM_BASE`), sur `MemoryMap` (réveil matériel — contrairement aux bus de
/// test dont `wake_pending` vaut `true` d'emblée).
fn machine_swi(swi: u32) -> Cpu<MemoryMap> {
    // Boucle explicite : depuis S2-10 une ROM qui déborde de son image lit
    // le bus cartouche (formule hors bornes) — plus de nop-slide de zéros.
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE];
    rom[0..4].copy_from_slice(&swi.to_le_bytes());
    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu
}

/// Configure la source d'interruption (`DISPSTAT`), `IE` et `IME` sur la
/// carte de la machine.
fn configure_source(cpu: &mut Cpu<MemoryMap>, source: u16, ie: u16, ime: u32) {
    cpu.bus_mut().write16(DISPSTAT, source);
    cpu.bus_mut().write16(IE, ie);
    cpu.bus_mut().write32(IME, ime);
}

// ============================================================================
// Prédicat de réveil (contrat PR #38, fondation des 4 contrats ci-dessous)
// ============================================================================

/// `Bus::wake_pending` sur `MemoryMap` doit refléter `IE & IF ≠ 0` avec
/// **`IME` indifférent** (GBATEK HALTCNT « until IE AND IF becomes nonzero,
/// IME don't care ») — distinct de `irq_pending`, qui exige `IME`. Le défaut
/// du trait vaut `true` : sans surcharge, la boucle d'attente ne se
/// suspendrait jamais.
#[test]
#[ignore = "WIP"]
fn wake_pending_reflete_ie_et_if_quel_que_soit_l_ime() {
    let mut map = MemoryMap::new();
    map.write16(DISPSTAT, ENABLE_VBLANK);
    map.write16(IE, 0x0001); // IE0 : VBlank
    map.write32(IME, 0); // IME = 0 : « don't care » pour le réveil

    // Les booléens sont convertis en 0/1 : l'échec expose `left`/`right`
    // (clippy interdit `assert_eq!` sur un littéral booléen).
    assert_eq!(
        u8::from(map.wake_pending()),
        0,
        "IE = 1 mais IF = 0 : rien à réveiller (IME = 0 ne doit pas bloquer \
         le prédicat, mais IF doit manquer)"
    );

    map.tick(DELAI_VBLANK);
    assert_eq!(
        map.read16(IF) & 0x0001,
        0x0001,
        "prérequis : IF0 posé par le VBlank"
    );
    assert_eq!(
        u8::from(map.wake_pending()),
        1,
        "IE & IF ≠ 0 avec IME = 0 (« IME don't care » GBATEK)"
    );

    map.write16(IE, 0);
    assert_eq!(
        u8::from(map.wake_pending()),
        0,
        "IE = 0 malgré IF0 posé : le masque entre en compte"
    );
}

// ============================================================================
// Contrat 1 — Halt (0x02) : réveil sur IE & IF, IME « don't care »
// ============================================================================

/// **Contrat 1** : `IME = 0`, `IE = 1`, source VBlank active, `CPSR.I` levé
/// — une exécution de `swi 0x02` doit sauter le temps jusqu'à l'événement
/// (scheduler ≥ +197 120), laisser `IF0` posé, **aucun registre inchangé**
/// et **aucune entrée IRQ** (GBATEK « IME don't care » : le réveil n'exige
/// ni `IME` ni `CPSR.I`, mais `irq_pending` reste faux → pas d'entrée).
#[test]
#[ignore = "WIP"]
fn swi_halt_se_reveille_sur_ie_et_if_sans_ime() {
    let mut cpu = machine_swi(SWI_HALT);
    configure_source(&mut cpu, ENABLE_VBLANK, 0x0001, 0);

    // Masque CPSR.I levé : si le réveil dépendait de `CPSR.I` (ou si une
    // entrée IRQ avait lieu), les assertions de mode ci-dessous le diraient.
    cpu.registers_mut().set_flag(FLAG_I, false);
    // Sentinelles sur tous les registres hors PC (GBATEK : inchangés).
    for index in 0..15_usize {
        let sentinelle = 0xA5A5_0000_u32.wrapping_add(u32::try_from(index).unwrap_or(0));
        cpu.registers_mut().set(index, sentinelle);
    }
    let registres_avant: Vec<u32> = (0..15)
        .map(|index| cpu.registers().get(index).unwrap_or(0))
        .collect();
    let cpsr_avant = cpu.registers().cpsr();

    assert_eq!(
        cpu.bus_mut().read16(IF) & 0x0001,
        0,
        "prérequis : IF propre avant le Halt"
    );

    let t0 = cpu.bus().scheduler().now();
    let cycles = cpu.step_instruction();
    let t1 = cpu.bus().scheduler().now();

    // 1. Le fast-forward doit atteindre l'événement de réveil (VBlank).
    assert_plancher(
        cycles,
        DELAI_VBLANK,
        "Halt doit consommer au moins le délai jusqu'au VBlank (réveil sur \
         IE & IF) — le no-op actuel ne vaut que ~8 cycles",
    );
    // 2. L'événement a eu lieu pendant l'instruction : IF0 posé.
    assert_eq!(
        cpu.bus_mut().read16(IF) & 0x0001,
        0x0001,
        "IF0 posé par le VBlank pendant l'attente"
    );
    // 3. Comptabilité ADR-004 §3 : le total de `step_instruction` est
    //    exactement l'avancement du scheduler (ni cycle perdu, ni doublon).
    assert_eq!(
        t1 - t0,
        cycles,
        "scheduler avancé exactement du total renvoyé par step_instruction"
    );
    assert_eq!(
        cpu.cycle(),
        cycles,
        "le compteur CPU inclut l'attente fast-forward"
    );
    // 4. GBATEK : les registres sont inchangés au retour du Halt.
    for (index, avant) in registres_avant.iter().enumerate() {
        assert_eq!(
            cpu.registers().get(index),
            Some(*avant),
            "r{index} inchangé par le Halt"
        );
    }
    assert_eq!(
        cpu.registers().cpsr(),
        cpsr_avant,
        "CPSR inchangé (dont CPSR.I toujours levé)"
    );
    // 5. Aucune entrée IRQ malgré IF0/IE1 : IME = 0 → irq_pending faux.
    assert_eq!(
        cpu.registers().mode(),
        CpuMode::System,
        "aucune entrée en mode IRQ (IME = 0, « don't care »)"
    );
    assert_eq!(cpu.registers().pc(), ROM_BASE + 4, "PC au-delà du SWI");
}

// ============================================================================
// Contrat 2 — IntrWait (0x04, r0 = 0) : ancien drapeau → retour immédiat
// ============================================================================

/// **Contrat 2** : l'ancien drapeau `[03007FF8h]` déjà posé et `r0 = 0` →
/// retour **immédiat** (budget bien en deçà d'une scanline) et bits du
/// masque **consommés**. La source matérielle est laissée *lointaine*
/// (VBlank à +197 120, `IF` propre) : une implémentation qui ignorerait
/// `r0 = 0` échouerait sur le plafond au lieu de boucler indéfiniment.
#[test]
#[ignore = "WIP"]
fn swi_intr_wait_ancien_drapeau_retourne_immediatement() {
    let mut cpu = machine_swi(SWI_INTR_WAIT);
    configure_source(&mut cpu, ENABLE_VBLANK, 0x0001, 0);
    cpu.bus_mut().write32(DRAPEAU_INTERRUPTION, 0x0001); // ancien drapeau VBlank
    cpu.registers_mut().set(0, 0); // r0 = 0 : retour immédiat
    cpu.registers_mut().set(1, 0x0001); // r1 = masque VBlank

    assert_eq!(
        cpu.bus_mut().read32(DRAPEAU_INTERRUPTION),
        0x0001,
        "prérequis : l'ancien drapeau est posé"
    );
    assert_eq!(
        cpu.bus_mut().read16(IF) & 0x0001,
        0,
        "prérequis : IF propre — la source matérielle est encore loin"
    );

    let cycles = cpu.step_instruction();

    // RED : le no-op ne consomme pas les bits du drapeau.
    assert_eq!(
        cpu.bus_mut().read32(DRAPEAU_INTERRUPTION),
        0,
        "les bits du masque sont consommés au retour (GBATEK IntrWait)"
    );
    // Retour immédiat : moins d'une scanline — une attente matérielle
    // coûterait ~197 120 cycles et échouerait ici.
    assert_plafond(
        cycles,
        CYCLES_PER_SCANLINE,
        "r0 = 0 + ancien drapeau : retour immédiat, aucune attente matérielle",
    );
    assert_eq!(cpu.registers().pc(), ROM_BASE + 4, "PC au-delà du SWI");
}

// ============================================================================
// Contrat 3 — IntrWait (0x04, r0 = 1) : discard, nouvel événement, IME = 1
// ============================================================================

/// **Contrat 3** : `IME = 0`, `IE = IF1` (HBlank), `IF` propre, ancien bit
/// déjà dans `[03007FF8h]` (écarté par le discard `r0 = 1`) → l'instruction
/// consomme au moins le délai du HBlank (+960), **force `IME = 1`** au
/// retour, laisse `IF` **intact** (acquittement = rôle du handler), vide le
/// drapeau et rend la main au-delà du SWI.
#[test]
#[ignore = "WIP"]
fn swi_intr_wait_nouveau_drapeau_bloque_et_force_ime() {
    let mut cpu = machine_swi(SWI_INTR_WAIT);
    configure_source(&mut cpu, ENABLE_HBLANK, 0x0002, 0);
    cpu.bus_mut().write32(DRAPEAU_INTERRUPTION, 0x0002); // ancien bit → écarté
    cpu.registers_mut().set(0, 1); // r0 = 1 : discard, attend un NOUVEAU drapeau
    cpu.registers_mut().set(1, 0x0002); // r1 = masque HBlank

    assert_eq!(
        cpu.bus_mut().read16(IF) & 0x0002,
        0,
        "prérequis : IF1 propre avant l'attente"
    );

    let t0 = cpu.bus().scheduler().now();
    let cycles = cpu.step_instruction();
    let t1 = cpu.bus().scheduler().now();

    // 1. Plancher : le premier HBlank est à +960 — l'attente doit
    //    l'atteindre (le discard ne retourne pas immédiatement).
    assert_plancher(
        cycles,
        DELAI_HBLANK,
        "IntrWait(r0 = 1) saute le temps jusqu'au prochain événement \
         matériel (HBlank à +960)",
    );
    // 2. GBATEK : IME forcé à 1 au retour.
    assert_eq!(
        cpu.bus_mut().read32(IME) & 0x0001,
        0x0001,
        "IME forcé à 1 au retour d'IntrWait"
    );
    // 3. GBATEK : IntrWait n'acquitte PAS IF (rôle du handler libgba).
    assert_eq!(
        cpu.bus_mut().read16(IF) & 0x0002,
        0x0002,
        "IF1 intact après le retour (aucun acquittement)"
    );
    // 4. Ancien bit écarté par le discard, bits consommés au retour.
    assert_eq!(
        cpu.bus_mut().read32(DRAPEAU_INTERRUPTION),
        0,
        "drapeau vidé : discard r0 = 1 + consommation au retour"
    );
    // 5. Comptabilité S2-16 + reprise au-delà du SWI.
    assert_eq!(
        t1 - t0,
        cycles,
        "scheduler avancé exactement du total renvoyé par step_instruction"
    );
    assert_eq!(cpu.registers().pc(), ROM_BASE + 4, "PC au-delà du SWI");
}

// ============================================================================
// Contrat 4a — VBlankIntrWait (0x05) : facture le restant de trame
// ============================================================================

/// **Contrat 4a** : `VBlankIntrWait` ≡ `IntrWait(1, 1)` — sur une carte au
/// repos, l'instruction facture **au moins** le temps jusqu'au prochain
/// VBlank (+197 120 cycles), pose `IF0`, force `IME = 1`, vide le drapeau et
/// rend la main au-delà du SWI.
#[test]
#[ignore = "WIP"]
fn swi_vblank_intr_wait_dure_au_moins_le_restant_de_trame() {
    let mut cpu = machine_swi(SWI_VBLANK_INTR_WAIT);
    configure_source(&mut cpu, ENABLE_VBLANK, 0x0001, 0);
    cpu.registers_mut().set(0, 1); // IntrWait(1, 1)
    cpu.registers_mut().set(1, 0x0001);

    let t0 = cpu.bus().scheduler().now();
    let cycles = cpu.step_instruction();
    let t1 = cpu.bus().scheduler().now();

    // 1. Le restant de trame jusqu'au VBlank doit être facturé.
    assert_plancher(
        cycles,
        DELAI_VBLANK,
        "VBlankIntrWait facture le temps jusqu'au prochain VBlank \
         (carte au repos : +197 120 cycles)",
    );
    // 2. L'événement a eu lieu pendant l'instruction.
    assert_eq!(
        cpu.bus_mut().read16(IF) & 0x0001,
        0x0001,
        "IF0 posé à la fin de l'attente"
    );
    // 3. ≡ IntrWait(1, 1) : IME forcé à 1, drapeau vidé.
    assert_eq!(
        cpu.bus_mut().read32(IME) & 0x0001,
        0x0001,
        "IME forcé à 1 au retour"
    );
    assert_eq!(
        cpu.bus_mut().read32(DRAPEAU_INTERRUPTION),
        0,
        "drapeau vidé au retour"
    );
    // 4. Comptabilité S2-16 : le total inclut l'attente, compté une fois.
    assert_eq!(
        t1 - t0,
        cycles,
        "scheduler avancé exactement du total renvoyé par step_instruction"
    );
    assert_eq!(cpu.registers().pc(), ROM_BASE + 4, "PC au-delà du SWI");
}

// ============================================================================
// Contrat 4b — garde anti-hang : aucune source de réveil (IE = 0)
// ============================================================================

/// **Contrat 4b** — garde « ne boucle pas indéfiniment » : GBATEK décrit un
/// Halt sans `IE & IF` comme un *lock-up*, mais le harnais compte des
/// instructions (budget 100 M) : l'attente **doit** être bornée pour que le
/// test (et la CI) finissent.
///
/// **Déjà vert aujourd'hui par accident** (le no-op retourne en ~8 cycles) :
/// ce test n'est pas une spécification RED mais une **garde de
/// non-régression** — il échouera (ou bloquera, d'où l'escalade) si
/// l'implémentation introduit une attente non bornée. Le plafond chiffré est
/// une **hypothèse ouverte** (4 trames, décision de conception du ticket —
/// valeur à trancher par `@architect`/Chef de Projet, voir le rapport).
#[test]
#[ignore = "WIP"]
fn swi_halt_sans_source_de_reveil_retourne_sous_un_plafond() {
    let mut cpu = machine_swi(SWI_HALT);
    // IE = 0, aucun enable DISPSTAT, IF propre : AUCUNE source de réveil.
    cpu.registers_mut().set(0, 0x1234_5678); // témoin de conservation

    let t0 = cpu.bus().scheduler().now();
    let cycles = cpu.step_instruction();
    let t1 = cpu.bus().scheduler().now();

    // L'instruction retourne : sinon le test ne finirait jamais (et un
    // retour à 0 cycles romprait l'invariant `run_frame`).
    assert_ne!(
        cycles, 0,
        "l'instruction doit rester comptée (≠ 0) pour ne pas rompre run_frame"
    );
    assert_eq!(
        cpu.registers().pc(),
        ROM_BASE + 4,
        "PC au-delà du SWI : l'attente bornée a rendu la main"
    );
    assert_eq!(
        cpu.registers().get(0),
        Some(0x1234_5678),
        "r0 inchangé par le Halt"
    );
    // Borne d'attente (hypothèse ouverte : 4 trames).
    assert_plafond(
        cycles,
        4 * CYCLES_PER_FRAME,
        "plafond anti-hang : un Halt sans source de réveil doit revenir sous \
         un budget borné (hypothèse ouverte : 4 trames)",
    );
    assert_eq!(
        t1 - t0,
        cycles,
        "scheduler avancé exactement du total renvoyé par step_instruction"
    );
}
