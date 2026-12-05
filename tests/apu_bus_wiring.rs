//! Contrats TDD — pont d'écritures audio bus → APU (S4-08 / F4, W7).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : **GBATEK** « Timers » —
//! `TMnCNT_L` = `04000100h + 4n` (recharge), `TMnCNT_H` = `04000102h + 4n`
//! (bit 7 = validation, bits 0-1 = préscaleur) — et **ADR-007** : `gba-core`
//! fournit une valeur sérialisable, `gba-mem` émet depuis son état I/O,
//! l'hôte draine avant `Apu::step`, `gba-apu` délègue à son `write16`.
//!
//! Ces contrats sont rédigés avant l'implémentation des tickets `feat/apu-bus`
//! et `feat/apu-sink` : ils portent `#[ignore = "WIP"]`. Aucun test n'ouvre de
//! fenêtre, aucun ne lance le verdict de référence, aucune valeur de verdict
//! n'est recopiée. Le miroir d'écriture ne doit ni avancer le `Scheduler`, ni
//! modifier les compteurs de timers ni les waitstates du bus.

use gba_apu::Apu;
use gba_core::Bus;
use gba_core::audio::{AudioRegisterWrite, AudioWriteSink};
use gba_core::constants::{
    MASTER_CLOCK_HZ, TIMER_ENABLE_MASK, TIMER_PRESCALER_MASK, TMNCNT_H_BASE, TMNCNT_L_BASE,
};
use gba_mem::MemoryMap;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Adresse ROM (GBATEK « Internal Memory Map ») pour sonder les waitstates.
const ROM_ADRESSE: u32 = 0x0800_0000;
/// `WAITCNT` (GBATEK `04000204h`) : N=3 / S=1 pour les fenêtres ROM.
const WAITCNT: u32 = 0x0400_0204;
const WAITCNT_VALEUR: u16 = 0x0014;

/// Vérification à la compilation de la contrainte Time-Travel (ADR-001).
fn est_serialisable<T: Serialize + DeserializeOwned>() {}

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust : les interdits sont cités en documentation,
/// seuls les usages réels sont vérifiés.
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

/// Bus factice qui **ne surcharge aucune** des méthodes audio du trait
/// (`note_audio_write`, `drain_audio_writes`) : les défauts doivent rester
/// neutres pour tous les bus de test existants.
#[derive(Debug, Default)]
struct BusFactice {
    memoire: Vec<u8>,
}

impl BusFactice {
    fn new() -> Self {
        Self {
            memoire: vec![0; 0x100],
        }
    }

    fn index(addr: u32) -> usize {
        usize::try_from(addr & 0xFF).unwrap_or_default()
    }
}

impl Bus for BusFactice {
    fn read8(&mut self, addr: u32) -> u8 {
        self.memoire
            .get(Self::index(addr))
            .copied()
            .unwrap_or_default()
    }

    fn read16(&mut self, addr: u32) -> u16 {
        let bas = u16::from(self.read8(addr));
        let haut = u16::from(self.read8(addr.wrapping_add(1)));
        bas | (haut << 8)
    }

    fn read32(&mut self, addr: u32) -> u32 {
        let bas = u32::from(self.read16(addr));
        let haut = u32::from(self.read16(addr.wrapping_add(2)));
        bas | (haut << 16)
    }

    fn write8(&mut self, addr: u32, value: u8) {
        if let Some(slot) = self.memoire.get_mut(Self::index(addr)) {
            *slot = value;
        }
    }

    fn write16(&mut self, addr: u32, value: u16) {
        let octets = value.to_le_bytes();
        self.write8(addr, octets[0]);
        self.write8(addr.wrapping_add(1), octets[1]);
    }

    fn write32(&mut self, addr: u32, value: u32) {
        self.write16(addr, u16::try_from(value).unwrap_or_default());
        self.write16(
            addr.wrapping_add(2),
            u16::try_from(value >> 16).unwrap_or_default(),
        );
    }
}

/// Consommateur d'enregistrement : observable des miroirs livrés, dans
/// l'ordre, sans effet matériel propre.
#[derive(Debug, Default)]
struct Enregistreur {
    ecritures: Vec<AudioRegisterWrite>,
}

impl AudioWriteSink for Enregistreur {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        self.ecritures.push(write);
    }
}

/// Consommateur **sans surcharge** : l'implémentation par défaut du trait
/// doit rester sans effet, y compris sur un vecteur déjà présent.
#[derive(Debug, Default)]
struct SinkNeutre {
    ecritures: Vec<AudioRegisterWrite>,
}

impl AudioWriteSink for SinkNeutre {}

/// Adaptateur local vers l'`Apu` réel : il materialise la délégation prévue
/// par ADR-007 sans exiger que le trait soit déjà implémenté (le contrat
/// structurel ci-dessous vérifie cette implémentation dans `gba-apu`).
struct PontApu<'a>(&'a mut Apu);

impl AudioWriteSink for PontApu<'_> {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        self.0.write16(write.addr, write.value);
    }
}

/// Aller-retour JSON sans `unwrap` : `None` si la sérialisation échoue.
fn aller_retour(write: AudioRegisterWrite) -> Option<AudioRegisterWrite> {
    let texte = serde_json::to_string(&write).ok()?;
    serde_json::from_str(&texte).ok()
}

#[test]
#[ignore = "WIP"]
fn audio_register_write_est_serialisable_sans_perte() {
    est_serialisable::<AudioRegisterWrite>();

    let ecritures = [
        AudioRegisterWrite::new(TMNCNT_L_BASE, 0xF000),
        AudioRegisterWrite::new(TMNCNT_H_BASE, TIMER_ENABLE_MASK),
        AudioRegisterWrite::new(0x0400_0062, 0x00C2),
        AudioRegisterWrite::new(0x0400_010F, 0xFFFF),
    ];
    for ecriture in ecritures {
        let restauree = aller_retour(ecriture);
        assert!(
            restauree.is_some(),
            "aller-retour serde impossible pour {ecriture:?} (Time-Travel ADR-001)"
        );
        if let Some(restauree) = restauree {
            assert_eq!(restauree, ecriture);
            assert_eq!(restauree.addr, ecriture.addr);
            assert_eq!(restauree.value, ecriture.value);
        }
    }
}

#[test]
#[ignore = "WIP"]
fn adresses_timer_gbatek_sont_celles_de_l_api() {
    assert_eq!(TMNCNT_L_BASE, 0x0400_0100);
    assert_eq!(TMNCNT_H_BASE, 0x0400_0102);
    assert_eq!(TIMER_ENABLE_MASK, 0x0080);
    assert_eq!(TIMER_PRESCALER_MASK, 0x0003);

    for timer in 0_u8..=3 {
        let decalage = 4_u32 * u32::from(timer);
        assert_eq!(
            AudioRegisterWrite::timer_reload_addr(timer),
            Some(TMNCNT_L_BASE + decalage),
            "TMnCNT_L = 04000100h + 4n (GBATEK)"
        );
        assert_eq!(
            AudioRegisterWrite::timer_control_addr(timer),
            Some(TMNCNT_H_BASE + decalage),
            "TMnCNT_H = 04000102h + 4n (GBATEK)"
        );
    }
    for timer in [4_u8, 5, 255] {
        assert_eq!(AudioRegisterWrite::timer_reload_addr(timer), None);
        assert_eq!(AudioRegisterWrite::timer_control_addr(timer), None);
    }
}

#[test]
#[ignore = "WIP"]
fn sink_sans_surcharge_reste_neutre() {
    let mut sink = SinkNeutre::default();
    let initial = sink.ecritures.clone();
    sink.accept_audio_write(AudioRegisterWrite::new(TMNCNT_H_BASE, TIMER_ENABLE_MASK));
    assert_eq!(
        sink.ecritures, initial,
        "le défaut de AudioWriteSink ne doit rien consommer"
    );
}

#[test]
#[ignore = "WIP"]
fn bus_factice_sans_surcharge_ne_notifie_rien() {
    let mut bus = BusFactice::new();
    bus.note_audio_write(AudioRegisterWrite::new(TMNCNT_L_BASE, 0xF000));
    bus.note_audio_write(AudioRegisterWrite::new(TMNCNT_H_BASE, TIMER_ENABLE_MASK));

    let mut sink = Enregistreur::default();
    bus.drain_audio_writes(&mut sink);
    assert!(
        sink.ecritures.is_empty(),
        "sans implémentation, aucune écriture ne doit être drainée"
    );

    // Les écritures mémoire ordinaires du bus factice restent intactes.
    bus.write16(TMNCNT_L_BASE, 0x1234);
    assert_eq!(bus.read16(TMNCNT_L_BASE), 0x1234);
    bus.drain_audio_writes(&mut sink);
    assert!(sink.ecritures.is_empty());
}

#[test]
#[ignore = "WIP"]
fn memory_map_emet_les_huit_registres_dans_l_ordre_fifo() {
    let mut bus = MemoryMap::new();
    let mut attendu: Vec<AudioRegisterWrite> = Vec::new();

    for timer in 0_u8..4 {
        let recharge = TMNCNT_L_BASE + 4 * u32::from(timer);
        let controle = TMNCNT_H_BASE + 4 * u32::from(timer);
        let valeur_recharge = 0xF000 + u16::from(timer);
        let valeur_controle = TIMER_ENABLE_MASK | (u16::from(timer) & TIMER_PRESCALER_MASK);

        let cycle_avant = bus.scheduler().now();
        bus.write16(recharge, valeur_recharge);
        bus.write16(controle, valeur_controle);
        assert_eq!(
            bus.scheduler().now(),
            cycle_avant,
            "le miroir n'avance pas l'horloge matérielle (ADR-007)"
        );
        attendu.push(AudioRegisterWrite::new(recharge, valeur_recharge));
        attendu.push(AudioRegisterWrite::new(controle, valeur_controle));
    }

    let mut sink = Enregistreur::default();
    bus.drain_audio_writes(&mut sink);
    assert_eq!(
        sink.ecritures, attendu,
        "FIFO : ordre d'émission exact, une seule livraison par écriture"
    );

    bus.drain_audio_writes(&mut sink);
    assert_eq!(
        sink.ecritures, attendu,
        "la file est vidée : un second drain ne livre rien"
    );
}

#[test]
#[ignore = "WIP"]
fn ecritures_octet_par_octet_sont_coalescees_en_demi_mot() {
    // GBATEK : TMnCNT_L est un demi-mot ; deux écritures octet doivent
    // produire UNE notification canonique alignée sur 2 octets.
    let mut bus = MemoryMap::new();
    bus.write8(TMNCNT_L_BASE, 0x34);
    bus.write8(TMNCNT_L_BASE + 1, 0x12);

    let mut sink = Enregistreur::default();
    bus.drain_audio_writes(&mut sink);
    assert_eq!(
        sink.ecritures,
        vec![AudioRegisterWrite::new(TMNCNT_L_BASE, 0x1234)],
        "coalescence des deux octets de TM0CNT_L"
    );

    // Même règle pour TM1CNT_H (contrôle + octet inutilisé).
    let controle = TMNCNT_H_BASE + 4;
    bus.write8(
        controle,
        u8::try_from(TIMER_ENABLE_MASK).unwrap_or_default(),
    );
    bus.write8(controle + 1, 0x00);
    bus.drain_audio_writes(&mut sink);
    assert_eq!(
        sink.ecritures,
        vec![
            AudioRegisterWrite::new(TMNCNT_L_BASE, 0x1234),
            AudioRegisterWrite::new(controle, TIMER_ENABLE_MASK),
        ],
        "coalescence des deux octets de TM1CNT_H, FIFO conservée"
    );
}

#[test]
#[ignore = "WIP"]
fn drain_ne_change_ni_compteurs_de_timers_ni_waitstates() {
    let mut bus = MemoryMap::new();
    bus.write16(WAITCNT, WAITCNT_VALEUR);
    let cycle_avant_ecritures = bus.scheduler().now();
    let wait_avant = bus.fetch_cycles(ROM_ADRESSE, false);

    bus.write16(TMNCNT_L_BASE, 0xFF00);
    bus.write16(TMNCNT_H_BASE, TIMER_ENABLE_MASK);
    bus.tick(4);

    assert_eq!(
        bus.scheduler().now(),
        cycle_avant_ecritures + 4,
        "seul le tick explicite avance l'horloge : aucune échéance ajoutée par le pont"
    );
    assert_eq!(
        bus.fetch_cycles(ROM_ADRESSE, false),
        wait_avant,
        "les waitstates GBATEK ne changent pas à l'écriture d'un timer"
    );

    let compteur = bus.read16(TMNCNT_L_BASE);
    let controle = bus.read16(TMNCNT_H_BASE);
    let cycle = bus.scheduler().now();
    let penalite = bus.access_penalty_cycles(ROM_ADRESSE, false);

    let mut sink = Enregistreur::default();
    bus.drain_audio_writes(&mut sink);
    assert!(
        !sink.ecritures.is_empty(),
        "le scénario doit bien produire des miroirs à drainer"
    );
    assert_eq!(
        bus.read16(TMNCNT_L_BASE),
        compteur,
        "compteur du timer inchangé"
    );
    assert_eq!(
        bus.read16(TMNCNT_H_BASE),
        controle,
        "contrôle du timer inchangé"
    );
    assert_eq!(
        bus.scheduler().now(),
        cycle,
        "Scheduler inchangé par le drain"
    );
    assert_eq!(
        bus.access_penalty_cycles(ROM_ADRESSE, false),
        penalite,
        "waitstates inchangés par le drain"
    );
}

#[test]
#[ignore = "WIP"]
fn apu_delegue_le_miroir_a_son_write16() {
    // Contrôle de structure : l'implémentation du trait doit vivre dans
    // gba-apu et déléguer à `write16`, sans modéliser de cycle propre.
    let code = sans_commentaires(&lire("crates/gba-apu/src/lib.rs"));
    assert!(
        code.contains("impl AudioWriteSink for Apu"),
        "gba-apu doit implémenter AudioWriteSink (ADR-007 §3)"
    );
    if let Some(position) = code.find("impl AudioWriteSink for Apu") {
        let corps = &code[position..];
        assert!(
            corps.contains("self.write16("),
            "accept_audio_write doit déléguer à self.write16(write.addr, write.value)"
        );
    }

    // Comportement observable : la recharge TM0CNT_L = FE00h donne 512 cycles
    // (GBATEK), soit MASTER_CLOCK_HZ / 512 = 32768 Hz au préscaleur /1 et
    // MASTER_CLOCK_HZ / (512 * 64) = 512 Hz au préscaleur /64.
    let mut apu = Apu::new();
    apu.write16(TMNCNT_L_BASE, 0xFE00);
    let avant = apu.timer_cadence_hz(0);
    let _ = avant;

    let mut pont = PontApu(&mut apu);
    // GBATEK TMnCNT_H : bits 0-1 = 0x01 → préscaleur /64, 0x00 → /1.
    // TIMER_PRESCALER_MASK (0x03) est le MASQUE du préscaleur, pas une valeur.
    pont.accept_audio_write(AudioRegisterWrite::new(
        TMNCNT_H_BASE,
        TIMER_ENABLE_MASK | 0x0001,
    ));
    let avec_prescalier = pont.0.timer_cadence_hz(0);
    pont.accept_audio_write(AudioRegisterWrite::new(TMNCNT_H_BASE, TIMER_ENABLE_MASK));
    let avec_enable = pont.0.timer_cadence_hz(0);

    assert_eq!(
        avec_prescalier,
        MASTER_CLOCK_HZ / (512 * 64),
        "TM0CNT_H : bit 7 = validation, bits 0-1 = 0x01, préscaleur /64 (pas le masque 0x03)"
    );
    assert_eq!(
        avec_enable,
        MASTER_CLOCK_HZ / 512,
        "une écriture TM0CNT_H valide le timer et change sa cadence"
    );
    assert_ne!(
        avec_prescalier, avec_enable,
        "le changement de préscaleur modifie la cadence observable"
    );

    // Équivalence avec l'appel direct : la délégation n'ajoute aucune logique.
    let mut reference = Apu::new();
    reference.write16(TMNCNT_L_BASE, 0xFE00);
    reference.write16(TMNCNT_H_BASE, TIMER_ENABLE_MASK | TIMER_PRESCALER_MASK);
    reference.write16(TMNCNT_H_BASE, TIMER_ENABLE_MASK);
    for timer in 0..4 {
        assert_eq!(
            pont.0.timer_cadence_hz(timer),
            reference.timer_cadence_hz(timer)
        );
    }
}
