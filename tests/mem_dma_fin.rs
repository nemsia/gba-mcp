//! Contrats de **non-péremption de la fin DMA sur ré-déclenchement PPU**
//! (ticket S2-19d, finding F1 de l'audit PR #80).
//!
//! Périmètre `@qa-reviewer` — spec exécutable (étape 2 du pipeline) rédigée
//! **avant** tout code d'émulation, sur la branche `test/mem-dma-fin-perimee`
//! (base `origin/main = 9d36302`, S2-19c livrée). Les cinq contrats portent
//! sous attribut `WIP` à la rédaction : retirés par la PR d'implémentation
//! `feat/*`. Les contrats sont armés et verts depuis la livraison.
//! Aucun fichier de `crates/` n'est modifié, aucune assertion d'une autre
//! suite n'est touchée.
//!
//! # Oracle (source de vérité : GBATEK, mesures : mGBA)
//!
//! - mGBA `src/gba/dma.c` `GBADMARunHblank` (appel à `GBADMAUpdate` L163) et
//!   `GBADMARunVblank` (L183) : à chaque événement PPU le canal éligible voit
//!   `dma->when = mTimingCurrentTime() + 3 + cycles` ; `nextCount` n'est
//!   rechargé depuis `count` **que s'il est nul** (L156-158 / L176-178). Le
//!   ré-déclenchement **remplace** l'échéance en cours.
//! - mGBA `GBADMAUpdate` (L233-256) déschedule puis reschedule l'unique
//!   `dmaEvent` (`mTimingDeschedule` L252 / `mTimingSchedule` L253). Il
//!   n'existe **aucune « fin » séparée** : la finalisation est le service où
//!   `nextCount` atteint zéro (`_dmaEvent` L199-229, `nextCount = 0` L211,
//!   IRQ L226-228). Toute `fin` prédite par notre implémentation est donc
//!   **supersédée** par un nouveau déclenchement.
//! - mGBA `GBADMAService` (L259+) facture `2 + waitstates[src] + waitstates[dst]`
//!   au premier mot (L268/L274-284), `2 + seq[src] + seq[dst]` ensuite
//!   (L285-287) ; `_dmaEvent` (L351-355) ajoute `+2` dès qu'une extrémité est
//!   sous `ROM0`. IWRAM→IWRAM : N32 = S32 = 0, donc **2 cycles par mot**,
//!   pénalité finale **+2** (source IWRAM < `08000000h`).
//! - mGBA `GBATestIRQ` : latence de dispatch `GBA_IRQ_DELAY = 7` cycles à
//!   partir du cycle exact de la levée (déjà verrouillée par
//!   `mem_irq_delay.rs` / `mem_irq_granularity.rs`).
//!
//! # Dérivation du montage (aucune valeur inventée)
//!
//! DMA3 `repeat` HBlank, 32 bits, IWRAM→IWRAM, `WAITCNT = 0`, `CNT_L = 614`
//! mots, IRQ DMA3 activée. HBlank `n` à `n × 1232 + 960` : `H1 = 960`,
//! `H2 = 2192` (`CYCLES_PER_SCANLINE = 1232`, `CYCLES_PER_HBLANK = 272`).
//!
//! | Événement | Cycle | Formule |
//! | :--- | -: | :--- |
//! | 1ᵉʳ service du 1ᵉʳ burst | **963** | `H1 + 3` (`GBADMARunHblank` L155) |
//! | dernier mot du 1ᵉʳ burst | **2189** | `963 + 2 × (614 − 1)` (613 mots suivants) |
//! | ancienne `fin` (pénalité incluse) | **2193** | `2189 + 2 + 2` (coût du mot + `_dmaEvent`) |
//! | nouveau `when` au 2ᵉ HBlank | **2195** | `H2 + 3` = `2192 + 3` |
//! | IRQ de finalisation (nouvelle) | **2202** | `2195 + 7` (`GBA_IRQ_DELAY`) |
//! | IRQ de finalisation (RED) | **2200** | `2193 + 7` (ancienne `fin` conservée) |
//!
//! `H2 = 2192` tombe bien dans la fenêtre `]2189 ; 2193]` : le dernier mot
//! est servi, la finalisation datée n'est pas encore consommée. mGBA pose
//! `when = 2195` et rejoue la finalisation à `2195` (pas de mot supplémentaire
//! : `nextCount` vaut `0x80000000` après le dernier mot, donc le `if (!nextCount)`
//! de `GBADMARunHblank` ne recharge pas). Le décalage RED est de **2 cycles**
//! sur l'horloge de finalisation — soit exactement `2195 − 2193`.
//!
//! Un VBlank ne peut pas jouer ce rôle ici : la trame fait `228 × 1232` cycles
//! et `CNT_L` plafonne à `65536` (DMA3), donc un burst IWRAM 32 bits ne
//! s'étend jamais jusqu'au VBlank suivant. Le montage HBlank suffit à prouver
//! le contrat ; le correctif est commun aux deux timings
//! (`GBADMARunHblank` / `GBADMARunVblank`).
//!
//! # Journal RED historique (non rejoué) — vérifié à la rédaction
//! (base `9d36302`, `tick` d'un cycle à la fois)
//!
//! `cargo test --test mem_dma_fin -- --ignored --nocapture` : **4 échecs**,
//! R5 (garde de non-régression) vert. Valeurs relevées :
//!
//! - **R1** `left: 1 / right: 3` (`tick_until_cpu_ready()` depuis `H2`) ;
//!   `left: 2193 / right: 2195` (horloge), le drapeau reste bloqué.
//! - **R2** `left: 0 / right: 2` (`tick_until_cpu_ready()` depuis l'ancienne
//!   `fin`, garde `PAS_MAX_BLOCAGE_CPU = 0x1_0000 + 16` épuisée).
//! - **R3** `left: true / right: false` : `irq_dispatchable()` est déjà vrai
//!   à `2201` (= `2193 + 7`) au lieu de ne l'être qu'à `2202` (= `2195 + 7`).
//! - **R4** `left: (1, 0) / right: (3, 1)` (les deux premiers
//!   `Cpu::step_instruction()`) — `run_frame` s'arrête sur le `0`.
//!
//! Les gardes de valeur (enable, compte latched, dernier mot servi, jeton
//! reprogrammé à `H2 + 3`, pointeurs) passent **avant** chaque assertion
//! visée : le RED ne peut pas venir d'un montage invalide.
//!
//! # Notes de harnais
//!
//! Le temps avance **un cycle à la fois** : `dma_programme_service` calcule
//! son délai relativement à `scheduler.now()` (fin du chunk courant), donc un
//! `tick` large déplacerait les services et détruirait la fenêtre de 4 cycles
//! étudiée. Ce n'est pas un ajustement matériel : l'horloge reste GBATEK.
//! Aucun `#[ignore]` n'est ajouté ailleurs ni retiré ici.

use gba_core::{Bus, CYCLES_PER_HBLANK, CYCLES_PER_SCANLINE};
use gba_cpu::{Cpu, FLAG_I};
use gba_mem::MemoryMap;

// Registres DMA3 (GBATEK `040000D4h`..`040000DEh`).
const DMA3_SAD: u32 = 0x0400_00D4;
const DMA3_DAD: u32 = 0x0400_00D8;
const DMA3_CNT_L: u32 = 0x0400_00DC;
const DMA3_CNT_H: u32 = 0x0400_00DE;

// Contrôleur d'interruptions (GBATEK `04000200h` / `04000202h` / `04000208h`).
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;
/// `IE`/`IF` bit 11 = IRQ DMA3 (bits 8..11, GBATEK).
const IE_DMA3: u16 = 1 << 11;

/// Sources et destination IWRAM, disjointes du code et l'une de l'autre.
const SRC: u32 = 0x0300_4000;
const DST: u32 = 0x0300_6000;
/// Code ARM exécuté depuis l'IWRAM (`MOV r0, r0`, 1 cycle, aucun prefetch).
const CODE: u32 = 0x0300_0100;
const OP_NOP: u32 = 0xE1A0_0000;

// `CNT_H` : enable 15, IRQ 14, timing HBlank 12-13 (valeur 2), repeat 9,
// type 32 bits 10.
const ENABLE: u16 = 0x8000;
const IRQ_DMA: u16 = 0x4000;
const TIMING_HBLANK: u16 = 0x2000;
const REPEAT: u16 = 0x0200;
const WORD32: u16 = 0x0400;
/// `CNT_H` armé pour le scénario : repeat HBlank + 32 bits + enable.
const CNT_BASE: u16 = ENABLE | REPEAT | WORD32 | TIMING_HBLANK;

/// Nombre de mots du 1ᵉʳ burst : le dernier mot tombe à `2189`, la fin à
/// `2193`, juste après le HBlank `2192` (fenêtre de 4 cycles).
const MOTS: u16 = 614;
/// HBlank de la ligne 0 puis de la ligne 1.
const H1: u64 = CYCLES_PER_SCANLINE - CYCLES_PER_HBLANK;
const H2: u64 = H1 + CYCLES_PER_SCANLINE;
/// Latence de dispatch IRQ (mGBA `GBA_IRQ_DELAY`, ADR-004 §3).
const IRQ_DELAY: u64 = 7;

/// Mot de sonde (distinct de zéro, non encodeur d'instruction).
fn motif(index: u32) -> u32 {
    0x1000_0000_u32.wrapping_add(index)
}

/// Adresse du dernier mot du 1ᵉʳ burst.
fn cycle_dernier_mot(mots: u16) -> u64 {
    H1 + 3 + 2 * (u64::from(mots) - 1)
}

/// Ancienne fin datée au dernier mot : `+2` coût du mot, `+2` pénalité
/// `_dmaEvent` (extrémité sous `ROM0`).
fn cycle_fin_ancienne(mots: u16) -> u64 {
    cycle_dernier_mot(mots) + 2 + 2
}

/// Nouvelle finalisation après ré-déclenchement : `H2 + 3`, aucun mot
/// supplémentaire servi dans la fenêtre (`nextCount` déjà à `0x80000000`).
fn cycle_fin_nouvelle() -> u64 {
    H2 + 3
}

/// Avance d'un cycle à la fois jusqu'à `cible` (voir note de harnais).
fn tick_a(map: &mut MemoryMap, cible: u64) {
    while map.scheduler().now() < cible {
        map.tick(1);
    }
}

/// Machine DMA3 repeat HBlank IWRAM→IWRAM, `CNT_L = MOTS`, IRQ DMA3
/// optionnelle. Aucune instruction CPU : seul le bus est piloté.
fn machine(avec_irq: bool) -> MemoryMap {
    let mut map = MemoryMap::new();
    for index in 0..u32::from(MOTS) {
        map.write32(SRC.wrapping_add(index.wrapping_mul(4)), motif(index));
    }
    map.write32(DMA3_SAD, SRC);
    map.write32(DMA3_DAD, DST);
    map.write16(DMA3_CNT_L, MOTS);
    if avec_irq {
        map.write16(IE, IE_DMA3);
        map.write16(IME, 1);
        map.write16(DMA3_CNT_H, CNT_BASE | IRQ_DMA);
    } else {
        map.write16(DMA3_CNT_H, CNT_BASE);
    }
    map
}

// ============================================================================
// R1 — ré-déclenchement : ancienne `fin` annulée, service à `at + 3`
// ============================================================================

/// **R1** : au 2ᵉ HBlank, l'ancienne `fin` (2193) doit être annulée au profit
/// du nouveau service (2195). Tant que le CPU est bloqué,
/// `tick_until_cpu_ready()` doit aller jusqu'à `2195` et lever le drapeau —
/// pas s'arrêter à l'ancienne `fin` puis tourner sur `advance_time(0)`.
#[test]
fn r1_re_declenchement_annule_la_fin_et_reprogramme_le_service() {
    let mut map = machine(false);

    // Gardes de valeur : montage réellement armé, dernier mot bien servi.
    assert_ne!(
        map.read16(DMA3_CNT_H) & ENABLE,
        0,
        "R1 : DMA3 doit être armé au montage"
    );
    assert_eq!(map.read32(SRC), motif(0), "R1 : source intacte");
    assert_eq!(map.read32(DST), 0, "R1 : destination initiale");

    tick_a(&mut map, cycle_dernier_mot(MOTS));
    assert_eq!(
        (
            map.read32(DST.wrapping_add((u32::from(MOTS) - 1) * 4)),
            map.cpu_blocked(),
            map.scheduler().next_cycle()
        ),
        (
            motif(u32::from(MOTS) - 1),
            true,
            Some(cycle_fin_ancienne(MOTS))
        ),
        "R1 : dernier mot servi, fin datée, CPU bloqué avant le 2ᵉ HBlank"
    );

    tick_a(&mut map, H2);
    assert_eq!(
        (map.cpu_blocked(), map.scheduler().next_cycle()),
        (true, Some(cycle_fin_nouvelle())),
        "R1 : le HBlank reprogramme le service à H2+3 et le drapeau reste cohérent"
    );

    let cycles = map.tick_until_cpu_ready();
    assert_eq!(
        cycles,
        cycle_fin_nouvelle() - H2,
        "R1 : l'attente doit viser le nouveau when, pas l'ancienne fin"
    );
    assert_eq!(
        (map.scheduler().now(), map.cpu_blocked()),
        (cycle_fin_nouvelle(), false),
        "R1 : reprise à la nouvelle finalisation, drapeau levé"
    );
}

// ============================================================================
// R2 — `dma_echeance_attente()` ignore une `fin <= now`
// ============================================================================

/// **R2** : à l'ancienne `fin` (`2193 == now`), aucune `fin` passée ne doit
/// être rendue comme échéance : le repli sur `scheduler.next_cycle()` (2195)
/// avance de 2 cycles. Le RED épuise `PAS_MAX_BLOCAGE_CPU = 0x1_0000 + 16`
/// en appelant `advance_time(0)` sur une `fin` déjà atteinte, puis rend `0`.
#[test]
fn r2_une_fin_perimee_ne_doit_pas_bloquer_la_boucle_d_attente() {
    let mut map = machine(false);
    tick_a(&mut map, cycle_dernier_mot(MOTS));

    // Gardes : le mot final est servi et le jeton reprogrammé au nouveau when.
    assert_eq!(
        map.read32(DST.wrapping_add((u32::from(MOTS) - 1) * 4)),
        motif(u32::from(MOTS) - 1),
        "R2 : dernier mot servi"
    );
    tick_a(&mut map, H2);
    assert_eq!(
        map.scheduler().next_cycle(),
        Some(cycle_fin_nouvelle()),
        "R2 : service reprogrammé à H2+3"
    );
    tick_a(&mut map, cycle_fin_ancienne(MOTS));
    assert_eq!(
        (map.scheduler().now(), map.cpu_blocked()),
        (cycle_fin_ancienne(MOTS), true),
        "R2 : ancienne fin atteinte, CPU toujours bloqué avant la nouvelle"
    );

    let cycles = map.tick_until_cpu_ready();
    assert_eq!(
        cycles,
        cycle_fin_nouvelle() - cycle_fin_ancienne(MOTS),
        "R2 : l'attente ne doit jamais rendre 0 sur une fin périmée"
    );
    assert!(
        cycles > 0 && cycles < 0x1_0000 + 16,
        "R2 : valeur finie et non nulle, loin de la garde PAS_MAX_BLOCAGE_CPU"
    );
    assert_eq!(
        (map.scheduler().now(), map.cpu_blocked()),
        (cycle_fin_nouvelle(), false),
        "R2 : reprise à la nouvelle finalisation"
    );
}

// ============================================================================
// R3 — horloge de finalisation dérivée du nouveau `when`
// ============================================================================

/// **R3** : l'IRQ de fin DMA3 est levée à la finalisation datée. Après le
/// ré-déclenchement cette horloge vaut `H2 + 3 = 2195` (nouveau `when`, aucun
/// mot servi dans la fenêtre de 4 cycles, la pénalité `+2` de l'ancienne fin
/// étant supersédée) ; le dispatch est dû à `2195 + 7 = 2202`. Le RED date
/// l'IRQ de l'ancienne fin (`2193 + 7 = 2200`) : le drapeau est déjà
/// dispatchable à `2201`.
#[test]
fn r3_l_irq_de_finalisation_suit_le_nouveau_when() {
    let mut map = machine(true);
    tick_a(&mut map, H2);

    // Gardes : enable, IRQ, dernier mot et service reprogrammé.
    assert_ne!(
        map.read16(DMA3_CNT_H) & ENABLE,
        0,
        "R3 : enable conservé sur un DMA repeat"
    );
    assert_ne!(
        map.read16(DMA3_CNT_H) & IRQ_DMA,
        0,
        "R3 : bit IRQ du canal posé"
    );
    assert_eq!(
        map.read32(DST.wrapping_add((u32::from(MOTS) - 1) * 4)),
        motif(u32::from(MOTS) - 1),
        "R3 : dernier mot servi avant le 2ᵉ HBlank"
    );
    assert_eq!(
        (
            map.cpu_blocked(),
            map.scheduler().next_cycle(),
            map.read16(IF) & IE_DMA3
        ),
        (true, Some(cycle_fin_nouvelle()), 0),
        "R3 : service à H2+3, IRQ DMA3 pas encore levée"
    );

    tick_a(&mut map, cycle_fin_nouvelle());
    assert_eq!(
        (
            map.cpu_blocked(),
            map.read16(IF) & IE_DMA3 != 0,
            map.scheduler().next_cycle()
        ),
        (false, true, None),
        "R3 : finalisation au nouveau when avec levée IF11"
    );

    // À `fin' + 6` la latence matérielle n'est pas encore écoulée.
    tick_a(&mut map, cycle_fin_nouvelle() + IRQ_DELAY - 1);
    assert_eq!(
        (map.irq_pending(), map.irq_dispatchable()),
        (true, false),
        "R3 : l'IRQ ne doit pas être dispatchable à 2195+6 (RED : fin 2193+7)"
    );
    tick_a(&mut map, cycle_fin_nouvelle() + IRQ_DELAY);
    assert!(
        map.irq_dispatchable(),
        "R3 : dispatch à 2195+7 (GBA_IRQ_DELAY)"
    );
}

// ============================================================================
// R4 — reprise CPU : jamais de `step_instruction()` à 0
// ============================================================================

/// **R4** : après le ré-déclenchement, `Cpu::step_instruction()` consomme
/// l'attente (3 cycles, bus déjà avancé) puis reprend le fetch — aucun arrêt
/// silencieux ne doit figer `run_frame`. Le RED rend `1` puis `0` et le PC
/// ne bouge pas : `run_frame` s'arrête dès le `0`.
#[test]
fn r4_la_reprise_cpu_continue_apres_re_declenchement() {
    let mut map = machine(true);
    for offset in [0_u32, 4, 8, 12] {
        map.write32(CODE.wrapping_add(offset), OP_NOP);
    }
    tick_a(&mut map, H2);

    let mut cpu = Cpu::new(map);
    let _ = cpu.registers_mut().set(15, CODE);
    cpu.registers_mut().set_flag(FLAG_I, false);

    // Gardes : CPU bloqué, PC au code, service reprogrammé à H2+3.
    assert!(cpu.bus().cpu_blocked(), "R4 : CPU bloqué à l'entrée");
    assert_eq!(
        cpu.registers().get(15).unwrap_or(0),
        CODE,
        "R4 : PC initial"
    );
    assert_eq!(
        cpu.bus().scheduler().next_cycle(),
        Some(cycle_fin_nouvelle()),
        "R4 : service à H2+3"
    );

    // Les deux étapes sont relevées AVANT la première assertion : le RED
    // montre ainsi d'un seul coup l'attente tronquée ET le `0` qui arrête
    // `run_frame` (`Cpu::run_frame` rompt sur un pas à zéro).
    let cycles_attente = cpu.step_instruction();
    let cycles_instruction = cpu.step_instruction();
    assert_eq!(
        (cycles_attente, cycles_instruction),
        (cycle_fin_nouvelle() - H2, 1),
        "R4 : attente jusqu'à la nouvelle fin puis MOV IWRAM, jamais 0"
    );
    assert_eq!(
        (
            cpu.bus().scheduler().now(),
            cpu.bus().cpu_blocked(),
            cpu.cycle()
        ),
        (
            cycle_fin_nouvelle() + 1,
            false,
            cycle_fin_nouvelle() - H2 + 1
        ),
        "R4 : horloge, drapeau et compteur CPU cohérents à la reprise"
    );
    assert_eq!(
        cpu.registers().get(15).unwrap_or(0),
        CODE.wrapping_add(4),
        "R4 : PC avancé après la reprise"
    );
}

// ============================================================================
// R5 — garde-fou de non-régression S2-19c (sans ré-déclenchement)
// ============================================================================

/// **R5** : un DMA3 repeat HBlank d'**un** mot n'a aucun HBlank dans sa
/// fenêtre (`H1 = 960`, fin `967`, prochain HBlank `2192`). L'horloge et les
/// cycles de `S2-19c` restent exactement `H1 + 3 + 2 + 2 = 967` et `4` cycles
/// d'attente depuis le 1ᵉʳ service (`963`) : `2` de mot, `2` de pénalité,
/// le setup de `3` cycles n'étant pas bloqué (`cpu_blocked() == false`).
#[test]
fn r5_sans_re_declenchement_le_comportement_s2_19c_est_inchange() {
    let mut map = MemoryMap::new();
    map.write32(DMA3_SAD, SRC);
    map.write32(DMA3_DAD, DST);
    map.write32(SRC, motif(0));
    map.write16(DMA3_CNT_L, 1);
    map.write16(DMA3_CNT_H, CNT_BASE);

    tick_a(&mut map, H1);
    assert_eq!(
        (
            map.cpu_blocked(),
            map.scheduler().next_cycle(),
            map.read32(DST)
        ),
        (false, Some(H1 + 3), 0),
        "R5 : armement sans blocage ni transfert synchrone"
    );

    // Le CPU n'est bloqué qu'au 1ᵉʳ service (`GBADMAService`, `dma.c` L270) :
    // l'écart de setup de 3 cycles s'exécute normalement (contrat B1).
    tick_a(&mut map, H1 + 3);
    assert_eq!(
        (map.cpu_blocked(), map.scheduler().next_cycle()),
        (true, Some(H1 + 7)),
        "R5 : 1er mot servi, fin datée à H1+7"
    );

    let cycles = map.tick_until_cpu_ready();
    assert_eq!(cycles, 4, "R5 : 2 cycles de mot + 2 de pénalité");
    assert_eq!(
        (
            map.scheduler().now(),
            map.cpu_blocked(),
            map.read32(DST),
            map.read16(DMA3_CNT_H) & ENABLE,
            map.scheduler().next_cycle()
        ),
        (H1 + 7, false, motif(0), ENABLE, None),
        "R5 : horloge, valeur et enable inchangés (repeat reste armé)"
    );
}
