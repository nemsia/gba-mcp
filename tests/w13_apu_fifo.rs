//! Contrats TDD — alimentation des FIFO Direct Sound par le pont ADR-007 (W13).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : **GBATEK** « Sound » / « DMA »
//! et **ADR-007** (pont d'écritures audio bus → APU).
//!
//! GBATEK : `SOUND1CNT_L/H/X` occupent `04000060h/62h/64h`. Les registres de
//! données FIFO A/B sont `040000A0h` et `040000A4h` : une écriture 16 bits
//! pousse un échantillon signé, une écriture 32 bits pousse deux échantillons
//! (demi-mot bas puis demi-mot haut). FIFO A est cadencée par Timer 0, FIFO B
//! par Timer 1 ; avec `TM0CNT_L = FE00h` un débordement survient toutes les
//! `10000h − FE00h = 512` cycles CPU. Une DMA immédiate (timing 0) vers A0/A4
//! écrit ces mêmes registres : le pont doit donc voir ses écritures-là aussi.
//!
//! ADR-007 : `gba-mem` notifie les écritures I/O par des `AudioRegisterWrite`
//! sérialisables, l'hôte les draine dans l'APU avant `Apu::step(cycles)`, et
//! `gba-apu` consomme le miroir. Audit W12 : **seul le pont timer était notifié**
//! (`04000100h..0400010Fh`) ; `Apu::write_fifo` n'avait aucun appelant de
//! production. Ces contrats verrouillaient le chaînage manquant :
//!
//! - `SOUND1CNT_*` → miroir → `Apu::write16` (phase PSG) ;
//! - `040000A0h`/`040000A4h`, y compris par DMA → miroir → `Apu::write_fifo`
//!   (échantillons), sans cycle ajouté ni valeur d'oracle.
//!
//! Aucun scénario n'appelait `Apu::write_fifo` directement : c'était précisément
//! l'appel de production absent que ces contrats devaient rendre observable
//! (état à la rédaction). Les tests sont restés `#[ignore = "WIP"]` jusqu'à la
//! branche `feat/*` qui livrait le pont étendu.
//!
//! Depuis la livraison, cette étape est franchie : l'appel de production est
//! câblé et les contrats sont armés et verts : l'attribut a déjà été retiré,
//! sans modifier la moindre vérification.

use gba_apu::Apu;
use gba_core::Bus;
use gba_core::audio::{AudioRegisterWrite, AudioWriteSink};
use gba_mem::MemoryMap;

/// `SOUND1CNT_L/H/X` (GBATEK).
const SOUND1CNT_L: u32 = 0x0400_0060;
const SOUND1CNT_H: u32 = 0x0400_0062;
const SOUND1CNT_X: u32 = 0x0400_0064;

/// Données Direct Sound (GBATEK) : FIFO A en `040000A0h`, FIFO B en
/// `040000A4h`. Le demi-mot haut d'un accès 32 bits est à `+2`.
const FIFO_A: u32 = 0x0400_00A0;
const FIFO_A_HI: u32 = 0x0400_00A2;
const FIFO_B: u32 = 0x0400_00A4;

/// `TM0CNT_L/H` (GBATEK) : recharge et validation du Timer 0.
const TM0CNT_L: u32 = 0x0400_0100;
const TM0CNT_H: u32 = 0x0400_0102;
const TIMER_ENABLE: u16 = 0x0080;
/// Recharge du Timer 0 : `FE00h` (GBATEK).
const RECHARGE_TM0: u16 = 0xFE00;
/// `65536 − FE00h = 512` cycles par débordement du Timer 0 (GBATEK).
const PERIODE_TM0: u64 = 512;

/// DMA1 (GBATEK) : `SAD`, `DAD`, `CNT_L`, `CNT_H`.
const DMA1_SAD: u32 = 0x0400_00BC;
const DMA1_DAD: u32 = 0x0400_00C0;
const DMA1_CNT_L: u32 = 0x0400_00C4;
const DMA1_CNT_H: u32 = 0x0400_00C6;
/// `CNT_H` bit 15 = validation ; bits 5-6 = 2 (`0x0040`) = destination fixe.
const DMA_ENABLE: u16 = 0x8000;
const DMA_DEST_FIXE: u16 = 0x0040;
/// Source EWRAM d'un transfert DMA immédiat 16 bits.
const SOURCE_DMA: u32 = 0x0200_0000;

/// Consommateur témoin : enregistre les miroirs livrés, dans l'ordre, sans
/// effet matériel propre.
#[derive(Debug, Default)]
struct Enregistreur {
    ecritures: Vec<AudioRegisterWrite>,
}

impl AudioWriteSink for Enregistreur {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        self.ecritures.push(write);
    }
}

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust : seuls les usages réels sont vérifiés.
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

/// Arme le Timer 0 **par le bus** : le miroir de recharge/validation doit
/// arriver à l'APU par le même pont que les données FIFO.
fn armer_timer0(bus: &mut MemoryMap) {
    bus.write16(TM0CNT_L, RECHARGE_TM0);
    bus.write16(TM0CNT_H, TIMER_ENABLE);
}

/// Programme une DMA1 immédiate (timing 0, 16 bits, destination fixe) de
/// `SOURCE_DMA` vers `FIFO_A`, puis consomme les échéances du Scheduler
/// jusqu'à la fin du transfert. Aucun cycle n'est injecté à la main.
fn dma_immediate_vers_fifo_a() -> MemoryMap {
    let mut bus = MemoryMap::new();
    // Deux mots EWRAM : quatre demi-mots poussés dans l'ordre bas puis haut.
    bus.write32(SOURCE_DMA, 0x3333_4444);
    bus.write32(SOURCE_DMA + 4, 0x1111_2222);
    bus.write32(DMA1_SAD, SOURCE_DMA);
    bus.write32(DMA1_DAD, FIFO_A);
    bus.write16(DMA1_CNT_L, 4);
    bus.write16(DMA1_CNT_H, DMA_ENABLE | DMA_DEST_FIXE);

    // Le service est daté (un mot par échéance, plus la finalisation) : on
    // avance d'une échéance à la fois, sans supposer de nombre de cycles.
    let limite = bus.scheduler().now().saturating_add(4096);
    for _ in 0..64 {
        if bus.read16(DMA1_CNT_H) & DMA_ENABLE == 0 {
            break;
        }
        let Some(at) = bus.scheduler().next_cycle() else {
            break;
        };
        if at > limite {
            break;
        }
        let maintenant = bus.scheduler().now();
        bus.tick(at.saturating_sub(maintenant));
    }
    bus
}

#[test]
fn sound1cnt_est_notifie_au_pont_audio_dans_l_ordre_gbatek() {
    let mut bus = MemoryMap::new();
    let cycle = bus.scheduler().now();

    bus.write16(SOUND1CNT_L, 0x0012);
    bus.write16(SOUND1CNT_H, 2 << 6); // duty 50 % (bits 6-7)
    bus.write16(SOUND1CNT_X, 0x8000 | (2048 - 1024)); // bit 15 = redémarrage

    assert_eq!(
        bus.scheduler().now(),
        cycle,
        "le miroir audio ne doit pas avancer l'horloge matérielle (ADR-007 §3)"
    );

    let mut sink = Enregistreur::default();
    bus.drain_audio_writes(&mut sink);
    assert_eq!(
        sink.ecritures,
        vec![
            AudioRegisterWrite::new(SOUND1CNT_L, 0x0012),
            AudioRegisterWrite::new(SOUND1CNT_H, 2 << 6),
            AudioRegisterWrite::new(SOUND1CNT_X, 0x8000 | (2048 - 1024)),
        ],
        "GBATEK : SOUND1CNT_L/H/X sont des écritures I/O audio ; le pont ne doit pas les ignorer"
    );

    bus.drain_audio_writes(&mut sink);
    assert_eq!(
        sink.ecritures.len(),
        3,
        "chaque miroir n'est livré qu'une fois (file vidée par le drain)"
    );
}

#[test]
fn fifo_a_et_b_emettent_des_miroirs_demi_mot_canoniques() {
    let mut bus = MemoryMap::new();
    bus.write16(FIFO_A, 0x5678);
    bus.write16(FIFO_B, 0x1234);

    let mut sink = Enregistreur::default();
    bus.drain_audio_writes(&mut sink);
    assert_eq!(
        sink.ecritures,
        vec![
            AudioRegisterWrite::new(FIFO_A, 0x5678),
            AudioRegisterWrite::new(FIFO_B, 0x1234),
        ],
        "une écriture 16 bits dans FIFO A/B doit produire un miroir canonique aligné sur 2"
    );
}

#[test]
fn ecritures_octet_dans_fifo_a_sont_coalescees_en_un_demi_mot() {
    let mut bus = MemoryMap::new();
    bus.write8(FIFO_A, 0x78);
    bus.write8(FIFO_A + 1, 0x56);

    let mut sink = Enregistreur::default();
    bus.drain_audio_writes(&mut sink);
    assert_eq!(
        sink.ecritures,
        vec![AudioRegisterWrite::new(FIFO_A, 0x5678)],
        "ADR-007 §2 : les deux octets d'un même registre sont coalescés en un demi-mot"
    );
}

#[test]
fn mot_32_bits_vers_fifo_pousse_deux_echantillons_bas_puis_haut() {
    let mut bus_notifications = MemoryMap::new();
    bus_notifications.write32(FIFO_A, 0x1234_5678);
    let mut sink = Enregistreur::default();
    bus_notifications.drain_audio_writes(&mut sink);
    assert_eq!(
        sink.ecritures,
        vec![
            AudioRegisterWrite::new(FIFO_A, 0x5678),
            AudioRegisterWrite::new(FIFO_A_HI, 0x1234),
        ],
        "GBATEK : un accès 32 bits couvre deux demi-mots canoniques, bas puis haut"
    );

    // Comportement observable : les deux échantillons doivent alimenter
    // l'APU sans appel direct à `write_fifo` dans ce scénario.
    let mut bus = MemoryMap::new();
    let mut apu = Apu::new();
    bus.write32(FIFO_A, 0x1234_5678);
    armer_timer0(&mut bus);
    bus.drain_audio_writes(&mut apu);

    assert_eq!(
        apu.fifo_len(0),
        2,
        "les deux demi-mots du mot 32 bits doivent remplir la FIFO A via le pont"
    );
    apu.step(PERIODE_TM0);
    assert_eq!(
        apu.sample(),
        0x5678,
        "le demi-mot bas est le premier échantillon prélevé à l'échéance du Timer 0"
    );
    apu.step(PERIODE_TM0);
    assert_eq!(
        apu.sample(),
        0x1234,
        "le demi-mot haut suit, dans l'ordre d'écriture GBATEK"
    );
}

#[test]
fn miroirs_fifo_alimentent_write_fifo_sans_cycle_ajoute() {
    assert_eq!(
        PERIODE_TM0,
        0x1_0000 - u64::from(RECHARGE_TM0),
        "la période du Timer 0 doit être dérivée de la recharge GBATEK"
    );
    let mut bus = MemoryMap::new();
    let mut apu = Apu::new();

    bus.write16(FIFO_A, 0x5678);
    bus.write16(FIFO_A, 0x1234);
    bus.write16(FIFO_B, 0x2222);
    let cycle = bus.scheduler().now();

    bus.drain_audio_writes(&mut apu);
    assert_eq!(
        bus.scheduler().now(),
        cycle,
        "le drain des données FIFO ne cadence ni le Scheduler ni les timers du bus"
    );
    assert_eq!(
        apu.fifo_len(0),
        2,
        "FIFO A : deux écritures 16 bits du bus doivent deux échantillons dans l'APU"
    );
    assert_eq!(
        apu.fifo_len(1),
        1,
        "FIFO B : adresse 040000A4h, canal indépendant"
    );

    armer_timer0(&mut bus);
    bus.drain_audio_writes(&mut apu);
    apu.step(PERIODE_TM0);
    assert_eq!(apu.sample(), 0x5678, "premier échantillon reçu par le pont");
    apu.step(PERIODE_TM0);
    assert_eq!(
        apu.sample(),
        0x1234,
        "deuxième échantillon reçu par le pont"
    );
}

#[test]
fn dma_immediate_vers_fifo_a_alimente_aussi_le_pont_audio() {
    let mut bus_notifications = dma_immediate_vers_fifo_a();
    let mut sink = Enregistreur::default();
    bus_notifications.drain_audio_writes(&mut sink);
    assert_eq!(
        sink.ecritures,
        vec![
            AudioRegisterWrite::new(FIFO_A, 0x4444),
            AudioRegisterWrite::new(FIFO_A, 0x3333),
            AudioRegisterWrite::new(FIFO_A, 0x2222),
            AudioRegisterWrite::new(FIFO_A, 0x1111),
        ],
        "les écritures DMA dans 040000A0h doivent être notifiées comme les écritures CPU"
    );

    let mut bus = dma_immediate_vers_fifo_a();
    let mut apu = Apu::new();
    armer_timer0(&mut bus);
    bus.drain_audio_writes(&mut apu);
    assert_eq!(
        apu.fifo_len(0),
        4,
        "quatre demi-mots transférés par DMA doivent quatre échantillons dans la FIFO A"
    );
    for &attendu in &[0x4444_i16, 0x3333, 0x2222, 0x1111] {
        apu.step(PERIODE_TM0);
        assert_eq!(
            apu.sample(),
            attendu,
            "la suite ramenée par DMA doit être prélevée dans l'ordre GBATEK"
        );
    }
}

#[test]
fn sound1cnt_via_le_pont_pilote_la_phase_psg() {
    // GBATEK : f = 2^24 / (16 * (2048 − x)) ; x = 1024 donne 1024 Hz, donc
    // une demi-période de 8 * (2048 − x) = 8192 cycles CPU. Aucune mesure
    // murale, aucune valeur recopiée d'une suite de référence.
    const X: u16 = 1024;
    const DEMI_PERIODE: u64 = 8192;
    assert_eq!(
        DEMI_PERIODE,
        8 * (2048 - u64::from(X)),
        "la demi-période doit être dérivée de GBATEK, pas d'une mesure"
    );

    let mut bus = MemoryMap::new();
    let mut apu = Apu::new();
    let mut reference = Apu::new();

    bus.write16(SOUND1CNT_H, 2 << 6); // duty 50 %
    bus.write16(SOUND1CNT_X, 0x8000 | (2048 - X)); // fréquence + redémarrage
    bus.drain_audio_writes(&mut apu);

    let depart = apu.sample();
    apu.step(DEMI_PERIODE);
    reference.step(DEMI_PERIODE);
    assert_ne!(
        apu.sample(),
        reference.sample(),
        "SOUND1CNT_X reçu via le pont change la période PSG : l'APU sans drain reste à la valeur par défaut"
    );
    assert_ne!(
        apu.sample(),
        depart,
        "après une demi-période GBATEK la polarité de l'onde doit avoir basculé"
    );

    // Le bit 15 de SOUND1CNT_X redémarre la phase absolue (GBATEK).
    bus.write16(SOUND1CNT_X, 0x8000 | (2048 - X));
    bus.drain_audio_writes(&mut apu);
    assert_eq!(
        apu.sample(),
        depart,
        "une seconde écriture avec bit 15 doit ramener la phase au départ"
    );
}

#[test]
fn write_fifo_a_un_appelant_de_production_dans_le_pont_audio() {
    let code = sans_commentaires(&lire("crates/gba-apu/src/lib.rs"));
    // La définition `pub fn write_fifo(` ne compte pas : on exige un appel
    // réel, hors documentation, depuis une voie de production (ADR-007 §3).
    let appels = code
        .match_indices("write_fifo(")
        .filter(|(position, _)| !code[..*position].ends_with("fn "))
        .count();
    assert!(
        appels >= 1,
        "audit W12 : `Apu::write_fifo` n'a aucun appelant de production ; le consommateur ADR-007 doit l'appeler"
    );
}
