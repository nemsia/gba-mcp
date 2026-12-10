//! Contrats TDD — frontière d'échantillonnage des lectures `TMxCNT_L` (W11 / S9-03).
//!
//! Périmètre `@qa-reviewer`. Ce fichier a été ajouté **avant** l'implémentation
//! S2-27 : ses quatre contrats sont restés `#[ignore = "WIP"]` et devaient être
//! Rouges pour la raison matérielle attendue — le temps était avancé au point
//! de lecture, et l'état IRQ pouvait être modifié par la lecture — jamais pour
//! une erreur de compilation ou une fixture absente (état à la rédaction).
//!
//! Depuis la livraison, les contrats sont armés et verts : l'ancien attribut a
//! déjà été retiré, sans modifier la moindre vérification.
//!
//! Dérivation (aucune valeur d'oracle, aucune ancre de score, aucun offset
//! plat) :
//!
//! - GBATEK « Timers » : `TMxCNT_L` est le compteur en lecture
//!   (`0x0400_0100 + 4n`) ; `TMxCNT_H` bit 7 = enable, préscaleur /1 pour le
//!   garde.
//! - mGBA `src/gba/io.c` **L776-L788** : `GBAIORead` facture l'accès I/O
//!   (`1N + 1I`) puis appelle `GBATimerUpdateRegister(gba, n, 2, …)` — la
//!   valeur est échantillonnée à la **frontière de fin d'accès**, sans second
//!   `advance_time`.
//! - ADR-010 (S5-04) : `Bus::timer_read_elapsed_cycles(&self, addr) -> u64`
//!   est l'accesseur **pur** de ces cycles déjà écoulés, hors `1N + 1I`
//!   facturés une seule fois par `Bus::take_access_cycles`. La valeur lue doit
//!   rester exactement celle du contrat W10 déjà fusionné
//!   (`tests/mem_sio_timing.rs`, `w10_lecture_du_compteur_voit_les_deux_cycles_de_lacces_io`) :
//!   compteur initial + cycles déjà écoulés, **sans `+2`**.
//!
//! Les cycles déjà écoulés sont toujours obtenus via
//! `timer_read_elapsed_cycles(addr)` sur une machine témoin qui ne lit pas le
//! compteur : ils ne sont jamais recalculés ici depuis une constante calée.
//! `MemoryMap` est utilisé directement : la délégation par défaut de `TraceBus`
//! renverrait `0` et masquerait l'hypothèse.

use gba_core::{Bus, GBA_HEADER_SIZE, Machine};
use gba_cpu::Cpu;
use gba_mem::MemoryMap;

const TM0_L: u32 = 0x0400_0100;
const TM0_H: u32 = 0x0400_0102;
const TM1_L: u32 = 0x0400_0104;
const TM1_H: u32 = 0x0400_0106;
const TM2_L: u32 = 0x0400_0108;
const TM3_L: u32 = 0x0400_010C;
const IE: u32 = 0x0400_0200;
const IF: u32 = 0x0400_0202;
const BG0CNT: u32 = 0x0400_0008;

/// Recharge du garde, préscaleur /1 (GBATEK, `sio-timing.c` L69).
const RECHARGE: u16 = 0x0040;
/// `TMxCNT_H` bit 7 : enable (GBATEK « Timers »).
const ENABLE: u16 = 0x0080;
/// Temps écoulé **hors** fenêtre d'instruction avant d'ouvrir la fenêtre.
const AVANT_LECTURE: u64 = 10;

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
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

/// Machine ARM avec `code` en tête de ROM (même fixtures que W10, sans
/// `TraceBus` : l'accesseur ADR-010 doit être porté par `MemoryMap` lui-même).
fn w11_machine(code: &[u32]) -> Cpu<MemoryMap> {
    let mut rom = vec![0_u8; GBA_HEADER_SIZE + code.len() * 4];
    for (index, word) in code.iter().enumerate() {
        let debut = index * 4;
        if let Some(slot) = rom.get_mut(debut..debut + 4) {
            slot.copy_from_slice(&word.to_le_bytes());
        }
    }
    let mut cpu = Cpu::new(MemoryMap::new());
    assert_eq!(cpu.load_rom(&rom), Ok(()));
    cpu
}

/// Arme un timer hors de toute fenêtre d'instruction et avance le temps réel
/// de [`AVANT_LECTURE`]. Retourne la valeur de départ du compteur.
fn preparer_timer(map: &mut MemoryMap, adresse: u32, recharge: u16) -> u16 {
    map.write16(adresse, recharge);
    map.write16(adresse.wrapping_add(2), ENABLE);
    map.tick(AVANT_LECTURE);
    let depart = map.read16(adresse);
    assert_eq!(
        u64::from(depart),
        u64::from(recharge) + AVANT_LECTURE,
        "prérequis : recharge {recharge:#06X} + {AVANT_LECTURE} cycles hors fenêtre"
    );
    depart
}

/// **C1 — neutralité du défaut.** Sans timers armés, ou avec un timer armé
/// mais hors fenêtre d'instruction, l'accesseur ADR-010 vaut `0` et son appel
/// ne mute ni l'horloge, ni les événements, ni les registres. C'est le défaut
/// `&self` de `Bus` qui est vérifié ici, avant tout câblage S2-27.
#[test]
fn c1_defaut_neutre_sans_timer_ou_hors_fenetre() {
    let mut map = MemoryMap::new();
    for adresse in [TM0_L, TM1_L, TM2_L, TM3_L, IE, BG0CNT] {
        let maintenant = map.scheduler().now();
        let echeance = map.scheduler().next_cycle();
        let if_reg = map.read16(IF);

        let premier = map.timer_read_elapsed_cycles(adresse);
        let second = map.timer_read_elapsed_cycles(adresse);

        assert_eq!(
            premier, 0,
            "0x{adresse:04X} : bus sans timer, l'accesseur pur doit valoir 0"
        );
        assert_eq!(
            second, premier,
            "0x{adresse:04X} : l'accesseur est idempotent (aucune consommation)"
        );
        assert_eq!(
            map.scheduler().now(),
            maintenant,
            "0x{adresse:04X} : timer_read_elapsed_cycles ne doit pas avancer le Scheduler"
        );
        assert_eq!(
            map.scheduler().next_cycle(),
            echeance,
            "0x{adresse:04X} : aucune échéance ne doit être déplacée"
        );
        assert_eq!(
            map.read16(IF),
            if_reg,
            "0x{adresse:04X} : aucun drapeau IRQ ne doit être modifié"
        );
    }

    // Un timer réellement armé, mais hors fenêtre, reste neutre : la valeur
    // lue en dehors d'une instruction ne dépend d'aucun cycle intra-instruction.
    let mut map_armee = MemoryMap::new();
    let depart = preparer_timer(&mut map_armee, TM0_L, RECHARGE);
    let maintenant = map_armee.scheduler().now();
    assert_eq!(
        map_armee.timer_read_elapsed_cycles(TM0_L),
        0,
        "hors fenêtre d'instruction, aucun cycle déjà écoulé n'est à attribuer"
    );
    assert_eq!(
        map_armee.scheduler().now(),
        maintenant,
        "l'appel hors fenêtre ne doit pas avancer le temps"
    );
    assert_eq!(
        u64::from(map_armee.read16(TM0_L)),
        u64::from(depart),
        "lecture hors fenêtre : le compteur reste à sa valeur de départ"
    );
}

/// **C2 — pureté / non-double-comptage.** Dans une fenêtre d'exécution ROM,
/// lire `TMnCNT_L` doit retourner la valeur du contrat W10 (compteur initial +
/// cycles déjà écoulés, **sans `+2`**) sans avancer le `Scheduler` au point de
/// lecture, sans toucher aux échéances IRQ ni aux registres. La machine témoin
/// n'effectue **aucune lecture** et sert de référence pour chaque observable.
///
/// RED avec l'implémentation W10 : `advance_timer_read` appelle `advance_time`
/// pendant la lecture, donc la première assertion échoue sur le temps avancé
/// trop tôt — pas sur une valeur d'oracle ni sur une fixture.
#[test]
fn c2_lecture_du_compteur_ne_pretente_pas_le_temps_ni_l_irq() {
    for (adresse, controle) in [(TM0_L, TM0_H), (TM1_L, TM1_H)] {
        let mut map = MemoryMap::new();
        let mut temo = MemoryMap::new();
        let depart = preparer_timer(&mut map, adresse, RECHARGE);
        assert_eq!(
            preparer_timer(&mut temo, adresse, RECHARGE),
            depart,
            "les deux machines doivent partir du même état matériel"
        );

        // Même contexte d'exécution que la LDRH du contrat W10 : ROM, ARM.
        map.set_exec_context(gba_cpu::ROM_BASE, false);
        temo.set_exec_context(gba_cpu::ROM_BASE, false);

        // Cycles déjà écoulés : accesseur pur ADR-010 sur la machine témoin,
        // jamais une constante ni le re-calcul S(fetch)+(N−S) de W10.
        let ecoules = temo.timer_read_elapsed_cycles(adresse);
        let avant = map.scheduler().now();

        let lu = map.read16(adresse);

        // 1. Le temps ne s'avance PAS au point de lecture : les `1N + 1I`
        //    restent facturés une seule fois, à la frontière, par
        //    `take_access_cycles`.
        assert_eq!(
            map.scheduler().now(),
            avant,
            "0x{adresse:04X} : la lecture a avancé le Scheduler de {} cycles \
             au point de lecture — c'est la mutation à éliminer (ADR-010)",
            map.scheduler().now().saturating_sub(avant)
        );

        // 2. Aucun état observable ne diffère de la machine témoin.
        assert_eq!(
            map.scheduler().now(),
            temo.scheduler().now(),
            "0x{adresse:04X} : horloge modifiée par la lecture"
        );
        assert_eq!(
            map.scheduler().next_cycle(),
            temo.scheduler().next_cycle(),
            "0x{adresse:04X} : échéance IRQ modifiée par la lecture"
        );
        assert_eq!(
            map.read16(IF),
            temo.read16(IF),
            "0x{adresse:04X} : IF modifié par la lecture"
        );
        assert_eq!(
            map.read16(controle),
            temo.read16(controle),
            "0x{adresse:04X} : registre de contrôle modifié par la lecture"
        );
        assert_eq!(
            map.irq_pending(),
            temo.irq_pending(),
            "0x{adresse:04X} : ligne IRQ modifiée par la lecture"
        );
        assert_eq!(
            map.wake_dispatchable(),
            temo.wake_dispatchable(),
            "0x{adresse:04X} : réveil armé par la lecture"
        );
        assert_eq!(
            map.irq_dispatchable(),
            temo.irq_dispatchable(),
            "0x{adresse:04X} : dispatch IRQ avancé par la lecture"
        );

        // 3. La valeur reste celle du contrat W10 : SANS +2, sans décalage.
        assert_eq!(
            u64::from(lu),
            u64::from(depart) + ecoules,
            "0x{adresse:04X} : valeur = compteur initial + cycles déjà écoulés \
             ({ecoules}) sans +2 (mGBA io.c L776-L788, contrat W10)"
        );
        // Garde « sans +2 » sur l'accesseur lui-même : il ne doit pas
        // intégrer les 1N + 1I déjà facturés par `take_access_cycles`. La
        // référence est la dérivation GBATEK du contrat W10
        // (S(fetch) + (N − S)), jamais une constante ni une colonne d'oracle.
        let w10_ecoules = temo
            .fetch_cycles(gba_cpu::ROM_BASE, false)
            .saturating_add(temo.access_penalty_cycles(gba_cpu::ROM_BASE, false));
        assert_eq!(
            ecoules, w10_ecoules,
            "0x{adresse:04X} : timer_read_elapsed_cycles ne doit pas inclure \
             les 1N+1I de l'accès I/O (déjà facturés une seule fois)"
        );
    }
}

/// **C3 — frontière suivante.** Après `step_instruction()`, le compteur lu à
/// la frontière cumule exactement les cycles de l'instruction, comme le
/// contrat W10 existant. Si la lecture prélude ajoute des cycles à la valeur
/// sans les intégrer une seule fois au total, cette assertion échoue : ni
/// rattrapage, ni double comptage.
#[test]
fn c3_frontiere_suivante_cumule_une_seule_fois_les_cycles() {
    let code = [0xE1D0_40B0_u32]; // ldrh r4, [r0] -> TMnCNT_L
    for (adresse, _controle) in [(TM0_L, TM0_H), (TM1_L, TM1_H)] {
        let mut cpu = w11_machine(&code);
        cpu.registers_mut().set(0, adresse);
        let depart = preparer_timer(cpu.bus_mut(), adresse, RECHARGE);

        // Témoin : même état, même contexte ROM/ARM, aucune lecture du compteur.
        let mut temo = MemoryMap::new();
        let _ = preparer_timer(&mut temo, adresse, RECHARGE);
        temo.set_exec_context(gba_cpu::ROM_BASE, false);
        let ecoules = temo.timer_read_elapsed_cycles(adresse);
        let t0 = cpu.bus().scheduler().now();

        let cycles = cpu.step_instruction();
        let lu = u64::from(cpu.registers().get(4).unwrap_or(0));

        assert_eq!(
            lu,
            u64::from(depart) + ecoules,
            "0x{adresse:04X} : la lecture pendant l'instruction voit les \
             {ecoules} cycles déjà écoulés, sans +2 (parité avec W10)"
        );
        // Même garde que C2 : le nombre de cycles attribués par l'accesseur
        // est S(fetch)+(N−S) (dérivation W10), pas ce nombre augmenté des
        // 1N+1I de l'accès I/O.
        let w10_ecoules = temo
            .fetch_cycles(gba_cpu::ROM_BASE, false)
            .saturating_add(temo.access_penalty_cycles(gba_cpu::ROM_BASE, false));
        assert_eq!(
            ecoules, w10_ecoules,
            "0x{adresse:04X} : les cycles déjà écoulés ne doivent pas inclure \
             les 1N+1I de l'accès I/O (anti-double-facturation)"
        );
        assert_eq!(
            u64::from(cpu.bus_mut().read16(adresse)),
            u64::from(depart) + cycles,
            "0x{adresse:04X} : à la frontière suivante, le compteur cumule \
             exactement les cycles de l'instruction (anti-double-comptage)"
        );
        assert_eq!(
            cpu.bus().scheduler().now().saturating_sub(t0),
            cycles,
            "invariant : le temps avancé par l'instruction est compté une seule fois"
        );
    }
}

/// **C4 — garde anti-special-casing.** Le point de lecture ne doit pas
/// dépendre du nom de ROM, du PC ou d'une touche : vérification structurelle
/// sur le code du bus, sans ancre de score ni valeur d'oracle.
#[test]
fn c4_point_de_lecture_sans_special_casing_de_rom_pc_ou_touche() {
    let code = sans_commentaires(&lire("crates/gba-mem/src/map.rs"));
    const CIBLES: [&str; 5] = [
        "timer_read_elapsed_cycles",
        "advance_timer_read",
        "TM0CNT_L",
        "TM1CNT_L",
        "0x0400_0100",
    ];
    const INTERDITS: [&str; 5] = ["suite.gba", "mgba-suite", "KEY_A", ".pc", "pc("];

    let mut lignes_verifiees = 0_usize;
    for ligne in code
        .lines()
        .filter(|ligne| CIBLES.iter().any(|cible| ligne.contains(cible)))
    {
        lignes_verifiees = lignes_verifiees.saturating_add(1);
        for interdit in INTERDITS {
            assert_eq!(
                u8::from(ligne.contains(interdit)),
                0,
                "aucun special-casing {interdit} sur le point de lecture"
            );
        }
    }
    assert!(
        lignes_verifiees > 0,
        "aucune ligne du chemin de lecture des compteurs n'a pu être vérifiée"
    );
}
