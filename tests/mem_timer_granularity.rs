//! Tests d'acceptation de la **granularité intra-instruction des Timers**
//! (ticket S2-16, ADR-004 §3 « granularité intra-instruction »).
//!
//! Périmètre `@qa-reviewer`. `Cpu::step_instruction` fait avancer le temps
//! matériel (`bus.tick`) **après** l'exécution de l'instruction — or
//! l'écriture d'activation est le dernier temps de l'instruction, et les
//! cycles écoulés *pendant* une instruction doivent être visibles par les
//! lectures de compteur et par la levée d'`IF`. Trois contrats, exprimés en
//! **comportement observable** (l'algorithme exact sera calibré à
//! l'implémentation ; le verdict des 14 suites `ref_mgba_suite.rs` reste
//! l'acceptation de bout en bout) :
//!
//! - **C1 — l'activation ne pré-compte pas** : juste après l'instruction qui
//!   pose le front montant d'`enable` (TMxCNT_H bit 7), `TMxCNT_L` lit la
//!   RECHARGE exacte — pas la recharge + le coût de l'instruction (RED
//!   garanti : le compteur affiche déjà ce coût).
//! - **C2 — la lecture reflète l'avancement de l'instruction en cours** :
//!   `TMxCNT_L` lu pendant une instruction inclut les cycles déjà écoulés de
//!   CETTE instruction (RED : 0 cycle → compteur en retard), sans jamais
//!   dépasser la frontière suivante (cumul exact, aucun cycle perdu).
//! - **C3 — latence de dispatch de 7 cycles** (S2-16b, ADR-004 §3
//!   « granularité exacte ») : aucun débordement avant que les cycles ne
//!   soient écoulés (IF encore vide juste après l'activation), et un
//!   débordement pendant une instruction pose IF bit 3 dès la fin de CETTE
//!   instruction (latch immédiat) — mais l'entrée en IRQ attend l'échéance
//!   **`levée + 7`** (cycle exact de la levée, et non fin de chunk) et
//!   survient à la **première frontière d'instruction dispatchable**, pas
//!   « l'instruction suivante » à l'octet près.
//!
//! Preuves sur `main` (total 5166/7002, 786 échecs) : suite `Calibration`
//! toutes les colonnes à **+2**, `Timer count-up` **676** échecs,
//! `Timer IRQ` **90** échecs. Les 4 tests étaient `#[ignore = "WIP"]` en
//! RED sur la branche de cadrage (PR #34) ; depuis l'implémentation S2-16
//! (PR #35) ils sont **actifs** — 4/4 GREEN, aucun n'est `#[ignore]`.

mod common;

use common::FlatBus;
use gba_core::{Bus, Machine};
use gba_cpu::{Cpu, CpuMode, FLAG_I};

const T0_L: u32 = 0x0400_0100;
const T0_H: u32 = 0x0400_0102;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const IME: u32 = 0x0400_0208;

/// Front montant d'`enable` (TMxCNT_H bit 7).
const ENABLE: u16 = 0x0080;
/// Demande d'interruption Timer0 (IF bit 3, GBATEK : IF bits 3..6).
const IF_TIMER0: u16 = 0x0008;

/// Machine ARM chargée avec `code` en tête de ROM (style `tests/cpu_swi.rs`).
fn machine(code: &[u32]) -> Cpu<FlatBus> {
    let mut rom = vec![0_u8; gba_core::GBA_HEADER_SIZE + code.len() * 4];
    for (index, word) in code.iter().enumerate() {
        let bytes = word.to_le_bytes();
        let start = index * 4;
        rom[start..start + 4].copy_from_slice(&bytes);
    }
    let mut cpu = Cpu::new(FlatBus::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu
}

/// **C1** — variant `STRH` : l'écriture de contrôle qui active le Timer est
/// le **dernier temps** de l'instruction ; les cycles de cette `STRH` ne
/// doivent pas être comptés dans le compteur rechargé.
#[test]
fn l_activation_par_strh_ne_pre_compte_pas_le_cout_de_l_instruction() {
    let mut cpu = machine(&[
        0xE3A0_0301, // mov r0, #0x04000000
        0xE280_0C01, // add r0, r0, #0x100    -> r0 = 0x04000100 (TM0CNT_L)
        0xE3A0_1040, // mov r1, #0x40
        0xE1C0_10B0, // strh r1, [r0]        -> recharge 0x0040 (éteint)
        0xE3A0_2080, // mov r2, #0x80
        0xE1C0_20B2, // strh r2, [r0, #2]    -> TMxCNT_H : front montant
        0xE1A0_5005, // mov r5, r5            -> instruction suivante
    ]);

    for _ in 0..5 {
        cpu.step_instruction(); // préambule : le Timer est encore éteint
    }
    cpu.step_instruction(); // l'instruction d'activation

    assert_eq!(
        cpu.bus_mut().read16(T0_L),
        0x0040,
        "C1 : juste après l'instruction d'activation, TMxCNT_L lit la \
         RECHARGE (0x0040) — le coût de la STRH d'activation ne compte pas \
         (l'écriture est le dernier temps de l'instruction)"
    );

    let cycles_suivante = cpu.step_instruction();
    assert_eq!(
        u64::from(cpu.bus_mut().read16(T0_L)),
        0x0040 + cycles_suivante,
        "C1 : instruction suivante -> recharge + SES cycles seuls (aucun \
         rattrapage du coût de l'activation)"
    );
}

/// **C1** — variante **motif `suite.gba`** : la suite « Timer count-up »
/// démarre ses Timers par un **MOT 32 bits** (`str rX, [r4]` : recharge +
/// contrôle d'un seul coup) — le contrat est identique.
#[test]
fn l_activation_par_ecriture_32_bits_ne_pre_compte_pas_le_cout() {
    let mut cpu = machine(&[
        0xE3A0_0301, // mov r0, #0x04000000
        0xE280_0C01, // add r0, r0, #0x100    -> r0 = 0x04000100 (TM0CNT_L)
        0xE3A0_3080, // mov r3, #0x80
        0xE1A0_3803, // mov r3, r3, lsl #16    -> 0x00800000
        0xE283_3040, // add r3, r3, #0x40      -> 0x00800040 (recharge | enable)
        0xE580_3000, // str r3, [r0]           -> activation en un mot
        0xE1A0_5005, // mov r5, r5             -> instruction suivante
    ]);

    for _ in 0..5 {
        cpu.step_instruction(); // préambule
    }
    cpu.step_instruction(); // l'instruction d'activation

    assert_eq!(
        cpu.bus_mut().read16(T0_L),
        0x0040,
        "C1 : écriture 32 bits (recharge 0x0040 + enable) -> compteur = \
         RECHARGE juste après l'instruction, coût de la STR exclu"
    );

    let cycles_suivante = cpu.step_instruction();
    assert_eq!(
        u64::from(cpu.bus_mut().read16(T0_L)),
        0x0040 + cycles_suivante,
        "C1 : la frontière suivante ne cumule que les cycles de \
         l'instruction suivante"
    );
}

/// **C2** — La lecture de `TMxCNT_L` **pendant** une instruction inclut les
/// cycles déjà écoulés de cette instruction (aujourd'hui : 0 → compteur en
/// retard d'une instruction entière), sans dépasser la frontière suivante.
#[test]
fn la_lecture_du_compteur_reflete_les_cycles_de_l_instruction_en_cours() {
    let mut cpu = machine(&[
        0xE1D0_40B0, // ldrh r4, [r0]  -> TM0CNT_L (0x04000100)
    ]);
    cpu.registers_mut().set(0, 0x0400_0100);
    // Timer armé en dehors de toute instruction : recharge 0x40,
    // préscaleur 1, puis 10 cycles de temps réellement écoulés.
    cpu.bus_mut().write16(T0_L, 0x0040);
    cpu.bus_mut().write16(T0_H, ENABLE);
    cpu.bus_mut().tick(10);
    let depart = cpu.bus_mut().read16(T0_L);
    assert_eq!(depart, 0x004A, "prérequis : 0x0040 + 10 cycles");

    let cycles = cpu.step_instruction();
    let lu = cpu.registers().get(4).expect("r4 renseigné par la LDRH");

    assert_ne!(
        lu,
        u32::from(depart),
        "C2 : la lecture pendant l'instruction renvoie l'état d'AVANT \
         l'instruction (aucun cycle de la LDRH écoulé) — le compteur doit \
         avancer d'au moins un cycle de l'instruction en cours"
    );
    let frontiere = u64::from(depart) + cycles;
    assert!(
        u64::from(lu) <= frontiere,
        "C2 : la lecture ne peut pas voir au-delà de la frontière \
         d'instruction (attendu <= {frontiere:#06X}, lu {lu:#06X})"
    );
    assert_eq!(
        u64::from(cpu.bus_mut().read16(T0_L)),
        frontiere,
        "C2 : à la frontière suivante, le compteur cumule exactement les \
         cycles de l'instruction (aucun cycle perdu ni compté deux fois)"
    );
}

/// **C3** — Latence de dispatch d'IRQ (S2-16b, ADR-004 §3 « granularité
/// exacte ») : latch immédiat, dispatch différé de 7 cycles **à partir du
/// cycle exact de la levée** (`at + 7`), et non de la fin de chunk.
///
/// - Avant : le débordement ne peut **pas** être levé pendant l'instruction
///   d'activation (sa propre écriture recharge en dernier temps : compteur
///   = 0xFFFF, il manque au moins 1 cycle) — `IF` et `irq_pending()` doivent
///   encore être vides juste après elle.
/// - Après : un débordement qui survient pendant une instruction pose IF bit
///   3 **dès la fin de cette instruction** — `irq_pending()` est immédiatement
///   vrai — mais `irq_dispatchable()` reste faux jusqu'à l'échéance
///   **`levée + 7`**. L'entrée en IRQ consomme la **première frontière
///   d'instruction où le prédicat est vrai**, jamais une frontière
///   antérieure, jamais sans prédicat.
///
/// ## Dérivation du plancher exact (mesurée à l'audit S2-16b)
///
/// Valeurs mesurées par `@qa-reviewer` à l'audit S2-16b : `t_activation =
/// 42`, levée `at = 43`, échéance `50` ; la frontière d'instruction suivante
/// tombe à **54** (instruction suivante = 6 cycles).
///
/// - la `STRH` d'activation se termine à `t_activation` ; sa recharge
///   `0xFFFF` est écrite au **dernier temps** de l'instruction (contrat C1),
///   donc le compteur lit `0xFFFF` à cette frontière ;
/// - préscaleur /1 et `fraction == 0` ⇒ le premier incrément tombe **1
///   cycle** après la frontière (`at = t_activation + 1`) — et
///   `0xFFFF + 1` déborde précisément là ;
/// - mGBA `GBATestIRQ` (`GBA_IRQ_DELAY = 7`) programme `at + 7`, soit
///   `échéance = t_activation + 1 + 7`.
///
/// Le plancher est **dérivé** de l'horloge observée (`scheduler.now()`) et
/// non écrit en dur : le coût absolu des instructions peut évoluer (S2-15b,
/// prefetch) sans que le contrat `latch immédiat + 7 cycles après la levée`
/// ne change. L'exactitude `+7` au niveau bus est par ailleurs verrouillée
/// par `mem_irq_delay::A1/A3` et `mem_irq_granularity::G1-G5`.
///
/// **Pourquoi ce test reste discriminant** : la fin de l'instruction du
/// débordement est `t_overflow = 48` ; l'ancien plancher « fin de chunk + 7 »
/// vaudrait donc **55**. La première frontière d'instruction après 48 est
/// **54** (instruction suivante = 6 cycles) : elle est ≥ échéance exacte
/// (50) et **< 55**. Une régression vers `fin de chunk + 7` laisserait donc
/// le prédicat faux à 54, ce que la branche `else` de la boucle refuse
/// (`!dispatchable ⇒ avant < échéance`). C'est cette borne qui matérialise
/// le RED constaté à la rédaction sur l'ancienne sémantique. Marge **1 cycle**
/// (54 vs 55) : la vérification a eu lieu et la marge est verrouillée, même
/// si le coût de l'instruction suivant le débordement évolue (S2-15b,
/// prefetch) — sans supposer la discrimination acquise par défaut.
#[test]
fn le_debordement_pendant_une_instruction_leve_if_sans_latence() {
    let mut cpu = machine(&[
        0xE3A0_0301, // mov r0, #0x04000000
        0xE280_0C01, // add r0, r0, #0x100    -> r0 = 0x04000100 (TM0CNT_L)
        0xE3E0_1000, // mvn r1, #0             -> 0xFFFFFFFF
        0xE1C0_10B0, // strh r1, [r0]          -> recharge 0xFFFF (éteint)
        0xE3A0_20C0, // mov r2, #0xC0          -> IRQ | enable
        0xE1C0_20B2, // strh r2, [r0, #2]      -> activation
        0xE1A0_5005, // mov r5, r5             -> instruction du débordement
    ]);
    cpu.bus_mut().write16(IE, 0x0008); // IE3 : Timer0
    cpu.bus_mut().write32(IME, 1);
    cpu.registers_mut().set_flag(FLAG_I, false); // entrées IRQ autorisées

    for _ in 0..5 {
        cpu.step_instruction(); // préambule : Timer encore éteint
    }

    cpu.step_instruction(); // activation : recharge 0xFFFF, 0 cycle après
    // Frontière d'activation : base du plancher exact (`at + 7`).
    let t_activation = cpu.bus().scheduler().now();
    assert_eq!(
        cpu.bus_mut().read16(IF) & IF_TIMER0,
        0,
        "C3 : IF bit 3 encore vide juste après l'activation — l'écriture \
         recharge en dernier temps, le compteur lit 0xFFFF et le \
         débordement exige encore au moins 1 cycle"
    );
    assert!(
        !cpu.bus_mut().irq_pending(),
        "C3 : irq_pending() faux immédiatement après l'activation \
         (IE3 et IME armés, IF vide)"
    );

    cpu.step_instruction(); // le débordement a lieu pendant CETTE instruction
    assert_ne!(
        cpu.registers().mode(),
        CpuMode::Irq,
        "C3 : l'instruction contenant le débordement doit encore \
         S'EXÉCUTER (aucune IRQ avant le débordement)"
    );
    assert_eq!(
        cpu.bus_mut().read16(IF) & IF_TIMER0,
        IF_TIMER0,
        "C3 : IF bit 3 posé dès la fin de l'instruction contenant le \
         débordement — latch immédiat, sans attendre l'instruction suivante"
    );
    assert!(
        cpu.bus_mut().irq_pending(),
        "C3 : irq_pending() vrai immédiatement après l'instruction du \
         débordement (IF + IE3 + IME)"
    );

    // **Dispatch différé de 7 cycles à partir du cycle exact de la levée**
    // (S2-16b, ADR-004 §3) : la levée est à `t_activation + 1` (premier
    // incrément, cf. dérivation ci-dessus), l'échéance vaut donc
    // `at + 7 = t_activation + 1 + 7`. Le prédicat de dispatch est faux
    // juste après l'instruction du débordement.
    let t_overflow = cpu.bus().scheduler().now();
    let echeance = t_activation + 1 + 7;
    assert!(
        t_overflow < echeance,
        "C3 : l'échéance doit rester à venir à la fin de l'instruction du \
         débordement (fin = {t_overflow}, échéance = {echeance}, \
         activation = {t_activation})"
    );
    assert!(
        !cpu.bus().irq_dispatchable(),
        "C3 : irq_dispatchable() faux immédiatement après le débordement — \
         échéance de dispatch {echeance} (levée {} + 7) pas encore due \
         (now = {t_overflow})",
        t_activation + 1
    );

    // L'entrée n'a lieu qu'à la **première frontière d'instruction** où le
    // prédicat devient vrai : jamais avant l'échéance, jamais sans prédicat.
    let mut entre = false;
    for _ in 0..16 {
        let avant = cpu.bus().scheduler().now();
        assert!(
            avant >= t_overflow,
            "C3 : le scheduler ne recule pas (avant = {avant}, \
             t_overflow = {t_overflow})"
        );
        let dispatchable = cpu.bus().irq_dispatchable();
        if dispatchable {
            // État de ligne **avant** l'entrée : le latch est toujours posé.
            assert_eq!(
                cpu.bus_mut().read16(IF) & IF_TIMER0,
                IF_TIMER0,
                "C3 : IF bit 3 toujours posé avant l'entrée en IRQ"
            );
            assert!(
                cpu.bus().irq_pending(),
                "C3 : irq_pending() vrai avant l'entrée en IRQ"
            );
            assert!(
                avant >= echeance,
                "C3 : prédicat vrai avant l'échéance exacte (avant = \
                 {avant}, échéance = {echeance} = levée {} + 7)",
                t_activation + 1
            );
        } else {
            // **Avant l'échéance, le prédicat est faux** : une échéance
            // consommée rend la ligne dispatchable, donc un `false` à une
            // frontière ≥ échéance serait un bug de consommation.
            assert!(
                avant < echeance,
                "C3 : irq_dispatchable() faux alors que l'échéance est due \
                 (avant = {avant}, échéance = {echeance})"
            );
        }

        cpu.step_instruction();

        if cpu.registers().mode() == CpuMode::Irq {
            assert!(
                dispatchable,
                "C3 : entrée en IRQ à une frontière où irq_dispatchable() \
                 était faux — entrée sans prédicat"
            );
            assert!(
                avant >= echeance,
                "C3 : entrée en IRQ avant l'échéance exacte de dispatch \
                 (avant = {avant}, échéance = {echeance} = levée {} + 7)",
                t_activation + 1
            );
            entre = true;
            break;
        }

        // Pas encore d'entrée : le prédicat n'était pas vrai à cette
        // frontière (pas d'entrée sans prédicat).
        assert!(
            !dispatchable,
            "C3 : irq_dispatchable() vrai mais aucune entrée en IRQ à la \
             frontière (instruction consommée à tort)"
        );
    }
    assert!(
        entre,
        "C3 : aucune entrée en IRQ dans la borne de 16 instructions \
         (échéance non atteinte ou dispatch bloqué)"
    );
}
