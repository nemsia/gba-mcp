//! Tests d'acceptation de la **fenêtre d'exécution imbriquée** (ticket
//! S2-count-up — ADR-004 §3, paire `enter/exit_nested_execution` PR #41).
//!
//! Périmètre `@qa-reviewer`. Spec exécutable (étape 2 du pipeline, branche
//! `test/mem-timer-countup`) écrite **avant** le code. Fait constaté à la
//! rédaction : `exec_swi` (S2-07, PR #38-40) faisait le fast-forward de réveil
//! puis **répliquait seul** les effets réseau du dispatcher
//! (`simule_dispatch_irq`) — le handler utilisateur n'était jamais exécuté
//! **au sein** du SWI. La suite « Timer count-up » (265/936) était donc
//! bloquée : `IntrWait(1, 8)` réparait la barrière du drapeau mais `testIrq`
//! (qui **désarme** le timer) ne tournait pas. Ces contrats sont armés et
//! verts depuis la livraison ; ils verrouillent le comportement observable
//! de l'implémentation `feat/*` (fenêtre imbriquée ouverte après le réveil,
//! puis `exit_nested_execution` — V4a `note_swi` en fin d'`exec_swi` reste
//! non exigé, ADR-004 §3) :
//!
//! 1. **`intr_wait_execute_le_handler_utilisateur_au_sein_du_swi`** (RED) :
//!    scénario count-up — TM0 recharge `0xFFFE`, préscaleur 1024, IRQ — et
//!    `IntrWait(1, 8)` avec handler installé au vecteur `[03007FFCh]` :
//!    après **une seule** `step_instruction`, l'action du handler (marqueur
//!    IWRAM + désarmement de TM0) est faite.
//! 2. **`la_fenetre_imbriquee_conserve_les_cycles_exterieurs`** (déjà vert —
//!    garde) : sur le même scénario, `t1 − t0 == cycles` **et**
//!    `Cpu::cycle() == cycles` (ni cycle perdu, ni double comptage). Trivial
//!    sans boucle imbriquée aujourd'hui ; il devient discriminant dès que la
//!    fenêtre tourne (cycles imbriqués facturés exactement une fois).
//! 3. **`bios_prefetch_preserve_apres_le_handler`** (déjà vert — garde) :
//!    après le SWI imbriqué, l'état BIOS observable = valeur `note_swi` du
//!    retour à l'application (`0xE3A02004`) — ni l'image brute (`bios_exec`
//!    non restauré → marqueur `0xEA000018` du motif Reset) ni le pré-fetch
//!    du stub (`bios_prefetch` non restauré → sentinelle `0xDEADBEEF` posée
//!    au motif `144h`, motif jamais exécuté — seul pré-fetché par le
//!    `subs pc, lr, #4` du dispatch).
//! 4. **`vblank_intr_wait_execute_le_handler_utilisateur_au_sein_du_swi`**
//!    (RED) : même mécanique par la **seconde entrée HLE** (`0x05` ≡
//!    `IntrWait(1, 1)`, chemin distinct dans `exec_swi`) — contrat de
//!    substitution du volet « Misc. edge » du ticket (hypothèse ouverte
//!    ci-dessous).
//!
//! Exécution : `cargo test --test cpu_swi_nested` — **GREEN 4/4** après
//! livraison (`feat/cpu-swi-nested`) : le retrait des 4 `#[ignore = "WIP"]`
//! fut l'unique changement de test de la PR d'implémentation (aucun attribut
//! `-- --ignored` à passer : la suite est nue dès à présent).
//!
//! ## Contrat 5 de `cpu_swi_halt.rs` : configurations disjointes
//!
//! `swi_halt_avec_ime_et_cpsr_libre_replique_le_dispatch` porte sur le
//! **Halt (0x02)** avec **aucun handler installé** (`machine_swi` ne touche
//! pas `[03007FFCh]`, IWRAM zéro-initialisé — `map.rs`
//! `iwram: vec![0; 0x8000]`) : il verrouille le chemin 0x02 seul (réplication
//! du dispatch, « aucune entrée en mode IRQ »). Les présents contrats
//! portent sur `IntrWait (0x04)` / `VBlankIntrWait (0x05)` **avec** handler
//! installé : **configurations disjointes**, aucun test existant n'est
//! modifié. **Risque latent documenté (escalade, jamais une modification de
//! test)** : si l'implémentation étendait la fenêtre au Halt (0x02) —
//! fidélité matérielle ou sous-famille « Misc. edge » exigeant un handler
//! pendant la halte — le contrat 5 casserait, car avec `[03007FFCh] = 0` le
//! `ldr pc, [r0, #-4]` du stub sauterait à `00000000h` (mode/PC/CPSR faux).
//!
//! ## Hypothèses ouvertes
//!
//! - **`timers.c` L440-538 indisponible localement** (`roms/` ne versionne
//!   que `checksums.txt`, ADR-003 — la source `mgba-emu/suite` n'est pas
//!   clonée dans ce worktree) : le scénario reproduit le mécanisme décrit
//!   dans le ticket (recharge `0xFFFE`, préscaleur 1024, `IntrWait(1, 8)`,
//!   handler qui désarme le timer). La position exacte de l'écriture
//!   d'activation dans la source n'a pas pu être vérifiée — le verdict
//!   d'acceptation reste la suite « Timer count-up » (`ref_mgba_suite.rs`).
//! - **Sous-famille « Misc. edge » (1/12) non identifiable** sans
//!   `roms/suite.gba` ni sa source : le contrat 4 (variante
//!   `VBlankIntrWait (0x05)`) est le « contrat plus ciblé » de substitution
//!   autorisé par le ticket. Si l'audit identifie une sous-famille Halt de
//!   la suite Misc, elle ouvre une escalade vers le contrat 5 (cf. ci-dessus)
//!   — pas un nouveau test ici.
//! - **Comptabilité des cycles imbriqués** : le contrat pose les trois
//!   grandeurs égales (`t1 − t0 == Cpu::cycle() == step_instruction()`),
//!   conformément à ADR-004 §3 (« invariant `t1 − t0 == cycles` préservé »,
//!   `Cpu::cycles` « aligné sur le Scheduler partagé »). La formulation
//!   « `exec_swi` exclut les cycles imbriqués de son total » n'est
//!   compatible avec l'invariant que si `step_instruction` facture l'écart
//!   (les cycles imbriqués étant déjà avancés par la boucle) : si les trois
//!   grandeurs divergent après implémentation, c'est une contradiction de
//!   spécification à trancher par `@architect`/`@dev-core`, pas un test à
//!   assouplir.
//! - **`set_open_bus` n'est pas dans la liste d'état de la fenêtre**
//!   (ADR-004 §3 : fenêtre S2-16, compteur d'accès, contexte S2-15, état
//!   BIOS) : la valeur open-bus restituée après la fenêtre n'est pas
//!   spécifiée — non testée ici (documenté, non improvisé).

use gba_core::{Bus, CYCLES_PER_SCANLINE, Machine, VISIBLE_SCANLINES};
use gba_cpu::{Cpu, CpuMode, FLAG_I, ROM_BASE};
use gba_mem::MemoryMap;

// Registres I/O (même repère que tests/cpu_swi_halt.rs).
const DISPSTAT: u32 = 0x0400_0004;
const T0_L: u32 = 0x0400_0100;
const T0_H: u32 = 0x0400_0102;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;
/// *Interrupt Check Flag* du BIOS (GBATEK — miroir `03FFFFF8h`).
const DRAPEAU: u32 = 0x0300_7FF8;
/// Vecteur du handler utilisateur (GBATEK — miroir `03FFFFFCh`).
const VECTEUR_HANDLER: u32 = 0x0300_7FFC;
/// Adresse d'installation du handler de test en IWRAM.
const ADRESSE_HANDLER: u32 = 0x0300_0100;
/// Marqueur IWRAM écrit par le handler (action observable).
const MARQUEUR: u32 = 0x0300_0000;
/// Valeur du marqueur attendue après exécution du handler.
const MARQUEUR_ATTENDU: u32 = 0x42;

/// Enable IRQ VBlank (DISPSTAT bit 3).
const ENABLE_VBLANK: u16 = 0x0008;
/// Front montant d'`enable` (TMxCNT_H bit 7).
const ENABLE: u16 = 0x0080;
/// Contrôle TM0 : `enable` | IRQ | préscaleur 1024 (GBATEK bits 0-1 = 11).
const CONTROLE_TM0: u16 = 0x00C3;
/// Demande d'interruption Timer0 (IF/IE bit 3).
const IF_TIMER0: u16 = 0x0008;
/// Demande d'interruption VBlank (IF/IE bit 0).
const IF_VBLANK: u16 = 0x0001;
/// Masque `r1` d'`IntrWait` pour Timer0.
const MASQUE_TIMER0: u32 = 8;
/// Masque `r1` d'`IntrWait` pour VBlank.
const MASQUE_VBLANK: u32 = 1;

/// `SWI IntrWait` (0x04) en ARM — convention bits 16:23 (GBATEK).
const SWI_INTR_WAIT: u32 = 0xEF04_0000;
/// `SWI VBlankIntrWait` (0x05) en ARM.
const SWI_VBLANK_INTR_WAIT: u32 = 0xEF05_0000;

/// Réveil sur débordement TM0 : recharge `0xFFFE` (2 comptes) × préscaleur
/// 1024 = 2048 cycles après l'armement.
const DELAI_REVEIL_TIMER0: u64 = 2 * 1024;
/// Cycle du premier VBlank (ligne 160) sur une carte au repos : 197 120.
const DELAI_VBLANK: u64 = VISIBLE_SCANLINES as u64 * CYCLES_PER_SCANLINE;
/// Valeur `note_swi` du retour à l'application (mot à `190h`).
const PREFETCH_RETOUR: u32 = 0xE3A0_2004;

/// Vérifie un **plancher** de cycles. `cycles.max(plancher)` vaut `cycles`
/// si le plancher est atteint et `plancher` sinon : à l'échec, `left`/`right`
/// exposent les valeurs exactes (`left` = cycles réels).
fn assert_plancher(cycles: u64, plancher: u64, contexte: &str) {
    assert_eq!(cycles, cycles.max(plancher), "{contexte}");
}

/// Image BIOS factice 16 Ko (motif de `tests/mem_bios.rs`, aucun fichier
/// externe) : vecteur IRQ + dispatch réel + retour SWI `188h/190h`, **plus**
/// une sentinelle au motif `144h` (jamais exécuté, seulement pré-fetché par
/// le `subs pc, lr, #4` du dispatch) qui rend visible un `bios_prefetch` non
/// restauré par la sortie de fenêtre.
fn bios_synthe() -> Vec<u8> {
    let mut image = vec![0_u8; 0x4000];
    for (offset, word) in [
        (0x00_usize, 0xEA00_0018_u32), // b 0x068 (marqueur image brute)
        (0x18, 0xEA00_0042),           // b 0x128 (vecteur IRQ)
        (0x128, 0xE92D_500F),          // stmfd sp!, {r0-r3, r12, lr}
        (0x12C, 0xE3A0_0301),          // mov r0, #0x04000000
        (0x130, 0xE28F_E000),          // add lr, pc, #0 (LR = 0x138)
        (0x134, 0xE510_F004),          // ldr pc, [r0, #-4] -> [03007FFC]
        (0x138, 0xE8BD_500F),          // ldmfd sp!, {r0-r3, r12, lr}
        (0x13C, 0xE25E_F004),          // subs pc, lr, #4 (retour IRQ)
        (0x144, 0xDEAD_BEEF),          // sentinelle pré-fetch (non exécutée)
        (0x188, 0xE1B0_F00E),          // movs pc, lr (retour SWI)
        (0x190, 0xE3A0_2004),          // mov r2, #4 — dernier prefetch SWI
    ] {
        image[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    }
    image
}

/// Handler utilisateur de test (ARM, en IWRAM) — rôle de `testIrq` de
/// `timers.c` + de l'acquittement standard du handler libgba :
///
/// 1. **désarme TM0** (écrit `0` dans `TMxCNT_H`) — action observable ;
/// 2. **écrit le marqueur** `0x42` en `[03000000h]` — action observable ;
/// 3. `flag[03007FF8h] |= masque` — condition de fin d'`IntrWait`
///    (sans elle, la boucle du BIOS ne peut pas se terminer) ;
/// 4. acquitte `IF = masque` (écriture « 1 pour effacer », GBATEK) ;
/// 5. `bx lr` — retour par le stub du dispatch.
///
/// `r0..r3` sont restaurés par le `ldmfd` du stub ; `r4..r7` (non poussés)
/// ne sont lus par aucun contrat.
fn handler_utilisateur(masque: u32) -> Vec<u32> {
    vec![
        0xE3A0_0301,          // mov r0, #0x04000000
        0xE280_0C01,          // add r0, r0, #0x100 -> r0 = 0x04000100 (TM0CNT_L)
        0xE3A0_1000,          // mov r1, #0
        0xE1C0_10B2,          // strh r1, [r0, #2] -> TM0CNT_H = 0 (désarme TM0)
        0xE3A0_2403,          // mov r2, #0x03000000
        0xE3A0_3042,          // mov r3, #0x42
        0xE582_3000,          // str r3, [r2] -> marqueur [03000000h]
        0xE3A0_4403,          // mov r4, #0x03000000
        0xE284_4C7F,          // add r4, r4, #0x7F00
        0xE284_40F8,          // add r4, r4, #0xF8 -> r4 = 0x03007FF8
        0xE594_5000,          // ldr r5, [r4]
        0xE385_5000 | masque, // orr r5, r5, #<masque> -> flag |= masque
        0xE584_5000,          // str r5, [r4]
        0xE3A0_6301,          // mov r6, #0x04000000
        0xE286_6C02,          // add r6, r6, #0x200 -> r6 = 0x04000200 (IE)
        0xE3A0_7000 | masque, // mov r7, #<masque>
        0xE1C6_70B2,          // strh r7, [r6, #2] -> IF = masque (acquittement)
        0xE12F_FF1E,          // bx lr
    ]
}

/// Machine ARM : `swi` en tête de ROM, `mov r5, r5` à l'offset +4
/// (instruction **jamais exécutée** dans un scénario correct : l'entrée IRQ
/// imbriquée la consomme et le `subs pc, lr, #4` la rétablit), BIOS factice
/// et handler utilisateur installé au vecteur `[03007FFCh]`.
fn machine_swi_avec_handler(swi: u32, masque: u32) -> Cpu<MemoryMap> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + 8];
    rom[0..4].copy_from_slice(&swi.to_le_bytes());
    rom[4..8].copy_from_slice(&0xE1A0_5005u32.to_le_bytes()); // mov r5, r5
    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu.bus_mut().load_bios(&bios_synthe());
    for (index, mot) in handler_utilisateur(masque).iter().enumerate() {
        let decalage = u32::try_from(index).unwrap_or(0).wrapping_mul(4);
        cpu.bus_mut()
            .write32(ADRESSE_HANDLER.wrapping_add(decalage), *mot);
    }
    cpu.bus_mut().write32(VECTEUR_HANDLER, ADRESSE_HANDLER);
    cpu
}

/// Scénario **count-up** : `IntrWait(1, 8)` en attente du débordement de
/// TM0 (recharge `0xFFFE`, préscaleur 1024, IRQ armée), IRQ dispatchable
/// (`IME = 1`, `CPSR.I` libre).
fn configure_reveil_timer0(cpu: &mut Cpu<MemoryMap>) {
    cpu.bus_mut().write16(IE, IF_TIMER0); // IE3 : Timer0
    cpu.bus_mut().write32(IME, 1);
    cpu.registers_mut().set_flag(FLAG_I, false); // entrées IRQ autorisées
    cpu.registers_mut().set(0, 1); // r0 = 1 : discard des anciens bits
    cpu.registers_mut().set(1, MASQUE_TIMER0); // r1 = masque Timer0
    cpu.bus_mut().write16(T0_L, 0xFFFE); // recharge (timer éteint)
    cpu.bus_mut().write16(T0_H, CONTROLE_TM0); // armement : front montant
}

/// Scénario VBlank : `VBlankIntrWait` ≡ `IntrWait(1, 1)` en attente du
/// premier VBlank, IRQ dispatchable.
fn configure_reveil_vblank(cpu: &mut Cpu<MemoryMap>) {
    cpu.bus_mut().write16(DISPSTAT, ENABLE_VBLANK);
    cpu.bus_mut().write16(IE, IF_VBLANK); // IE0 : VBlank
    cpu.bus_mut().write32(IME, 1);
    cpu.registers_mut().set_flag(FLAG_I, false);
    cpu.registers_mut().set(0, 1); // r0 = 1 : discard
    cpu.registers_mut().set(1, MASQUE_VBLANK);
}

// ============================================================================
// Contrat 1 — IntrWait (0x04) : le handler tourne au sein du SWI
// ============================================================================

/// **Contrat 1 (RED)** — le cœur du ticket. Scénario « Timer count-up » :
/// TM0 recharge `0xFFFE` / préscaleur 1024 / IRQ, `IntrWait(1, 8)` avec un
/// handler utilisateur installé qui **désarme le timer** et écrit un
/// marqueur en IWRAM. Après **une seule** `step_instruction` (réveil au
/// débordement + fenêtre imbriquée : entrée IRQ + stub BIOS + handler + retour),
/// les actions du handler sont faites.
///
/// RED à l'écriture de la spec (avant `feat/cpu-swi-nested`) : `exec_swi`
/// ne faisait que répliquer les effets réseau du dispatcher
/// (`simule_dispatch_irq`) — le marqueur reste `0` et TM0 reste
/// armé (`left: 0x0080 / right: 0x0000` sur le contrôle).
#[test]
fn intr_wait_execute_le_handler_utilisateur_au_sein_du_swi() {
    let mut cpu = machine_swi_avec_handler(SWI_INTR_WAIT, MASQUE_TIMER0);
    configure_reveil_timer0(&mut cpu);

    // Prérequis : marqueur vierge, IF propre, timer armé.
    assert_eq!(
        cpu.bus_mut().read32(MARQUEUR),
        0,
        "prérequis : marqueur IWRAM vierge avant le SWI"
    );
    assert_eq!(
        cpu.bus_mut().read16(IF) & IF_TIMER0,
        0,
        "prérequis : IF3 propre avant le SWI"
    );
    assert_eq!(
        cpu.bus_mut().read16(T0_H) & ENABLE,
        ENABLE,
        "prérequis : TM0 armé avant le SWI"
    );

    let t0 = cpu.bus().scheduler().now();
    let cycles = cpu.step_instruction();
    let t1 = cpu.bus().scheduler().now();

    // 1. LE CŒUR : le handler utilisateur a tourné au sein du SWI.
    assert_eq!(
        cpu.bus_mut().read32(MARQUEUR),
        MARQUEUR_ATTENDU,
        "C1 : le handler installé au vecteur [03007FFCh] doit s'exécuter AU \
         SEIN du SWI IntrWait (action observable : marqueur IWRAM 0x42) — la \
         réplication seule du dispatcher ne l'exécute jamais"
    );
    // 2. Action observable 2 : le handler a désarmé TM0 (rôle de `testIrq`).
    assert_eq!(
        cpu.bus_mut().read16(T0_H) & ENABLE,
        0,
        "C1 : le handler a désarmé TM0 (écriture TMxCNT_H = 0) au sein du SWI"
    );
    // 3. Contexte GBATEK : acquittement IF puis consommation du drapeau.
    assert_eq!(
        cpu.bus_mut().read16(IF) & IF_TIMER0,
        0,
        "IF3 acquitté (écriture « 1 pour effacer »)"
    );
    assert_eq!(
        cpu.bus_mut().read32(DRAPEAU),
        0,
        "drapeau vidé : bits du masque consommés au retour d'IntrWait"
    );
    // 4. Retour à l'application au-delà du SWI, contexte d'origine.
    assert_eq!(
        cpu.registers().pc(),
        ROM_BASE + 4,
        "PC au-delà du SWI (l'instruction d'attente n'a pas été exécutée \
         dans la fenêtre)"
    );
    assert_eq!(
        cpu.registers().mode(),
        CpuMode::System,
        "retour au contexte d'origine (aucun mode IRQ résiduel)"
    );
    // 5. Un réveil réel a eu lieu (débordement TM0, pas un no-op ~8 cycles).
    assert_plancher(
        cycles,
        DELAI_REVEIL_TIMER0,
        "IntrWait a sauté jusqu'au débordement Timer0 (recharge 0xFFFE × \
         préscaleur 1024 = 2048 cycles)",
    );
    // 6. Comptabilité ADR-004 §3 (la fenêtre ne doit rien perdre ni doubler).
    assert_eq!(
        t1 - t0,
        cycles,
        "scheduler avancé exactement du total renvoyé par step_instruction"
    );
}

// ============================================================================
// Contrat 2 — la fenêtre conserve les cycles extérieurs (garde, déjà vert)
// ============================================================================

/// **Contrat 2 (déjà vert — garde de non-régression)** : sur le scénario à
/// fenêtre imbriquée (contrat 1), l'invariant de comptabilité ADR-004 §3
/// tient — `t1 − t0 == cycles` **et** `Cpu::cycle() == cycles` (compteur
/// aligné sur le Scheduler). Aucune boucle imbriquée aujourd'hui : les deux
/// égalités sont trivialement vraies. Il devient **discriminant** dès que
/// `feat/*` exécute la boucle imbriquée : un cycle perdu (la boucle n'est
/// pas facturée) ou un cycle compté deux fois (la boucle **et** le total
/// d'`exec_swi`) font échouer `left`/`right`.
#[test]
fn la_fenetre_imbriquee_conserve_les_cycles_exterieurs() {
    let mut cpu = machine_swi_avec_handler(SWI_INTR_WAIT, MASQUE_TIMER0);
    configure_reveil_timer0(&mut cpu);

    let cycle_avant = cpu.cycle();
    let t0 = cpu.bus().scheduler().now();
    let cycles = cpu.step_instruction();
    let t1 = cpu.bus().scheduler().now();

    // Un réveil réel a eu lieu (le no-op d'origine ne vaut que ~8 cycles).
    assert_plancher(
        cycles,
        DELAI_REVEIL_TIMER0,
        "le scénario inclut l'attente jusqu'au débordement Timer0",
    );
    // Invariant : la frontière `départ + total` est exacte.
    assert_eq!(
        t1 - t0,
        cycles,
        "scheduler avancé exactement du total renvoyé par step_instruction \
         (aucun cycle perdu ni compté deux fois par la fenêtre imbriquée)"
    );
    // Invariant : le compteur CPU est aligné sur le Scheduler.
    assert_eq!(
        cpu.cycle() - cycle_avant,
        cycles,
        "Cpu::cycle() == avancement matériel == total rendu (cycles \
         imbriqués comptés exactement une fois)"
    );
}

// ============================================================================
// Contrat 3 — l'état BIOS après la fenêtre = retour à l'application
// ============================================================================

/// **Contrat 3 (déjà vert — garde de non-régression)** : après le SWI à
/// fenêtre imbriquée, la protection BIOS (lecture hors exécution) restitue
/// la valeur `note_swi` du **retour à l'application** (`0xE3A02004`, mot à
/// `190h`), pas l'opcode du dispatcher. Le fetch BIOS du stub imbriqué ne
/// doit **pas** survivre à la sortie de fenêtre (`bios_exec` et
/// `bios_prefetch` restaurés par `exit_nested_execution`).
///
/// Déjà vert aujourd'hui (`note_swi` en 1ʳᵉ ligne d'`exec_swi`, aucune
/// boucle imbriquée pour perturber l'état) ; il devient discriminant contre
/// une fenêtre qui ne restaurerait pas l'état BIOS : `bios_exec` resté vrai
/// servirait l'image brute (`left: 0xEA000018`) et un `bios_prefetch` non
/// restauré la sentinelle du motif `144h` (`left: 0xDEADBEEF`).
#[test]
fn bios_prefetch_preserve_apres_le_handler() {
    let mut cpu = machine_swi_avec_handler(SWI_INTR_WAIT, MASQUE_TIMER0);
    configure_reveil_timer0(&mut cpu);

    cpu.step_instruction();

    assert_eq!(
        cpu.bus_mut().read32(0x0000_0000),
        PREFETCH_RETOUR,
        "C3 : après le SWI imbriqué, la protection BIOS lit la valeur \
         note_swi du retour à l'application (0xE3A02004) — ni l'image brute \
         du dispatch ni le pré-fetch du stub"
    );
    // Lanes (mGBA `GBALoad16`) : même valeur, contrôle croisé.
    assert_eq!(
        cpu.bus_mut().read16(0x0000_0000),
        0x2004,
        "lane demi-mot @0 : le prefetch restauré est bien 0xE3A02004"
    );
}

// ============================================================================
// Contrat 4 — VBlankIntrWait (0x05) : l'autre entrée HLE de la mécanique
// ============================================================================

/// **Contrat 4 (RED)** — le scénario 1 par la **seconde entrée** du HLE
/// (`0x05` ≡ `IntrWait(1, 1)`, chemin distinct de `0x04` dans `exec_swi`) :
/// réveil sur le premier VBlank (+197 120), fenêtre imbriquée, handler qui
/// acquitte `IF0`, alimente le drapeau et écrit le marqueur. Verrouille que
/// l'implémentation n'oublie aucune des deux portes `0x04`/`0x05` —
/// substitution ciblée au volet « Misc. edge » du ticket (hypothèse ouverte
/// : la sous-famille exacte de la suite Misc n'est pas identifiable sans
/// `suite.gba`).
///
/// RED à l'écriture de la spec (avant `feat/cpu-swi-nested`) : le marqueur
/// reste `0` (réplication seule, handler non
/// exécuté).
#[test]
fn vblank_intr_wait_execute_le_handler_utilisateur_au_sein_du_swi() {
    let mut cpu = machine_swi_avec_handler(SWI_VBLANK_INTR_WAIT, MASQUE_VBLANK);
    configure_reveil_vblank(&mut cpu);

    assert_eq!(
        cpu.bus_mut().read32(MARQUEUR),
        0,
        "prérequis : marqueur IWRAM vierge avant le SWI"
    );
    assert_eq!(
        cpu.bus_mut().read16(IF) & IF_VBLANK,
        0,
        "prérequis : IF0 propre avant le SWI"
    );

    let t0 = cpu.bus().scheduler().now();
    let cycles = cpu.step_instruction();
    let t1 = cpu.bus().scheduler().now();

    // 1. LE CŒUR : le handler a tourné au sein du VBlankIntrWait.
    assert_eq!(
        cpu.bus_mut().read32(MARQUEUR),
        MARQUEUR_ATTENDU,
        "C4 : le handler doit s'exécuter AU SEIN du SWI VBlankIntrWait \
         (marqueur IWRAM 0x42) — même mécanique que le contrat 1 par l'\
         entrée 0x05"
    );
    // 2. Contexte : acquittement IF0 + drapeau consommé (GBATEK).
    assert_eq!(
        cpu.bus_mut().read16(IF) & IF_VBLANK,
        0,
        "IF0 acquitté par le handler (écriture « 1 pour effacer »)"
    );
    assert_eq!(
        cpu.bus_mut().read32(DRAPEAU),
        0,
        "drapeau vidé : bits du masque consommés au retour"
    );
    // 3. Retour à l'application au-delà du SWI.
    assert_eq!(cpu.registers().pc(), ROM_BASE + 4, "PC au-delà du SWI");
    assert_eq!(
        cpu.registers().mode(),
        CpuMode::System,
        "retour au contexte d'origine (aucun mode IRQ résiduel)"
    );
    // 4. Réveil réel sur le premier VBlank (carte au repos : +197 120).
    assert_plancher(
        cycles,
        DELAI_VBLANK,
        "VBlankIntrWait a sauté jusqu'au prochain VBlank (+197 120 cycles)",
    );
    // 5. Comptabilité ADR-004 §3.
    assert_eq!(
        t1 - t0,
        cycles,
        "scheduler avancé exactement du total renvoyé par step_instruction"
    );
}
