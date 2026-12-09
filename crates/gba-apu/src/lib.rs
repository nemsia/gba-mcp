//! `gba-apu` — Unité audio (*Audio Processing Unit*).
//!
//! # Périmètre (`@dev-media`)
//!
//! - 4 canaux legacy **PSG** hérités de la DMG (2 sons, 1 onde, 1 bruit) ;
//! - 2 canaux **Direct Sound** (FIFO A / B) pilotés par les Timers 0/1 et le DMA ;
//! - Mixage, registres `SOUNDCNT_x`, `SOUNDBIAS` et séquenceur de canaux.
//!
//! # Invariants techniques
//!
//! - **Zéro allocation** par échantillon : tampons pré-alloués dans l'état.
//! - **Déterminisme strict** : la génération d'échantillons est cadencée par
//!   les cycles du `Scheduler` (pas de `std::time::Instant`).
//! - Toute structure d'état dérive `Serialize` + `Deserialize` (mode Time-Travel).
//!
//! # État d'avancement
//!
//! Canal 1 PSG (onde carrée, ticket S4-03) opérationnel : les registres
//! `SOUND1CNT_*` pilotent le duty, la fréquence et le redémarrage de phase.
//! Conformément à GBATEK (NR14, bit 15 « Restart »), le canal reste au silence
//! tant que ce bit n'a pas été écrit ; l'échantillonnage est ensuite une
//! fonction pure de la **phase absolue** sérialisée, sans allocation. La
//! position dans la demi-période et la polarité en sont dérivées, si bien qu'un
//! aller-retour `serde` conserve exactement la suite d'échantillons à venir,
//! sans champ reconstruit.
//!
//! Direct Sound A/B (S4-05) opérationnel : chaque timer GBATEK actif consomme
//! un échantillon par débordement, soit toutes les `65536 - n` cycles CPU avec
//! un préscaleur à 1. Avec `TM0CNT_L = FE00h`, la période vaut 512 cycles et
//! `MASTER_CLOCK_HZ / 512 = 32768 Hz`. Le niveau maintenu par un canal est le
//! dernier échantillon prélevé à son échéance ; une échéance sur file vide
//! rétablit le PSG. Les cycles sont ceux déjà fournis par le Scheduler : aucun
//! modèle de cycles n'est modifié.
//!
//! # Pont ADR-007 (consommation des miroirs)
//!
//! `Apu` implémente [`AudioWriteSink`] en déléguant chaque miroir à
//! [`Apu::write16`] : celle-ci route les registres de données
//! `040000A0h`/`040000A2h` (FIFO A) et `040000A4h`/`040000A6h` (FIFO B) vers
//! [`Apu::write_fifo`], et les registres `SOUND1CNT_*` / `TMnCNT_*` vers les
//! miroirs d'état. Un accès 32 bits du bus émet deux miroirs canoniques (bas
//! puis haut) : l'ordre d'émission est donc préservé tel quel dans la FIFO.
//! L'hôte possède le bus et l'APU et draine **avant** de consommer les cycles :
//!
//! ```text
//! bus.drain_audio_writes(&mut apu);
//! apu.step(cycles);
//! ```
//!
//! Le pont ne génère aucun cycle, n'avance pas le `Scheduler` du bus et ne
//! modifie aucun compteur de timer du bus (ADR-007 §3). Aucun appel à
//! `write_fifo` n'est nécessaire côté hôte : c'est le miroir qui le déclenche.
//!
//! # Timers miroir : recharge et phase (GBATEK / mGBA)
//!
//! `TMnCNT_L` est une valeur de **recharge** : l'écriture ne modifie ni le
//! compteur courant ni la phase du préscaleur ; la nouvelle valeur ne prend
//! effet qu'au débordement suivant. Le front montant du bit 7 de `TMnCNT_H`
//! recharge le compteur et aligne la phase du préscaleur sur les frontières
//! absolues du diviseur (`cycles_abs % préscaleur`, mGBA
//! `GBATimerUpdateRegister`), comme le fait le bus.
//!
//! **Dettes documentées** (hors contrats S4-03/S4-05) : l'enveloppe
//! (`SOUND1CNT_H` bits 8-15), le balayage (`SOUND1CNT_L`), la longueur, les
//! canaux 2 à 4 et le mixage matériel complet (volumes, PWM) ne sont pas encore
//! modélisés ; l'amplitude PSG reste normalisée.

use gba_core::audio::{AudioRegisterWrite, AudioWriteSink};
use gba_core::constants::MASTER_CLOCK_HZ;

/// Amplitude normalisée du signal PSG, en attendant le mixage final.
const AMPLITUDE: i16 = 4096;

/// Profondeur d'une FIFO Direct Sound (GBATEK) : 8 échantillons de 16 bits.
const FIFO_CAPACITE: usize = 8;

/// Registres de données Direct Sound (GBATEK « Sound ») : FIFO A en
/// `040000A0h`, FIFO B en `040000A4h`. Le demi-mot haut d'un accès 32 bits est
/// notifié par le pont ADR-007 à `+2` (canonisation en écritures 16 bits).
const FIFO_A_ADDR: u32 = 0x0400_00A0;
const FIFO_A_HI_ADDR: u32 = 0x0400_00A2;
const FIFO_B_ADDR: u32 = 0x0400_00A4;
const FIFO_B_HI_ADDR: u32 = 0x0400_00A6;

/// Nombre de timers GBATEK (`TM0`..`TM3`) susceptibles de piloter une FIFO.
const N_TIMERS: usize = 4;

/// Bit 7 de `TMnCNT_H` : validation du timer (GBATEK).
const TIMER_ENABLE: u16 = 0x0080;

/// Bits 0-1 de `TMnCNT_H` : préscaleur (0 = 1, 1 = 64, 2 = 256, 3 = 1024).
const TIMER_PRESCALER_MASK: u16 = 0x0003;

/// Valeur de recharge maximale d'un timer : le compteur déborde à `10000h`.
const TIMER_RECHARGE_MAX: u64 = 0x1_0000;

/// État de l'APU : registres, phase PSG et FIFO Direct Sound.
///
/// Adresses GBATEK : `SOUND1CNT_L` = `0x0400_0060`, `SOUND1CNT_H` =
/// `0x0400_0062`, `SOUND1CNT_X` = `0x0400_0064`, `TMnCNT_L` = `0x0400_0100 + 4n`,
/// `TMnCNT_H` = `0x0400_0102 + 4n`.
///
/// `phase_abs` compte les cycles écoulés depuis le dernier redémarrage, bornés
/// modulo la période complète `2 * 8 * (2048 - x)`. Tout état matériel est
/// sérialisé : aucun champ n'est exclu ni reconstruit à la désérialisation.
/// De `phase_abs` on dérive en lecture seule :
///
/// - la position dans la demi-période : `phase_abs % demi_periode` ;
/// - la polarité (alternance des demi-périodes) : `(phase_abs / demi_periode) % 2`.
///
/// Le compteur courant de chaque timer, la phase absolue du préscaleur et le
/// dernier échantillon consommé par chaque FIFO sont eux aussi des champs
/// d'état à part entière : l'aller-retour `serde` préserve donc la totalité du
/// générateur et la suite d'échantillons à venir (Time-Travel).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Apu {
    /// `SOUND1CNT_L` (NR10) — balayage, adresse `0x0400_0060`.
    /// Conservé tel quel ; le balayage est une dette documentée.
    sound1cnt_l: u16,
    /// `SOUND1CNT_H` (NR11/NR12) — duty (bits 6-7), adresse `0x0400_0062`.
    /// L'enveloppe (bits 8-15) est une dette documentée.
    sound1cnt_h: u16,
    /// `SOUND1CNT_X` (NR13/NR14) — fréquence (bits 0-10) et redémarrage
    /// (bit 15), adresse `0x0400_0064`.
    sound1cnt_x: u16,
    /// Cycles depuis le dernier redémarrage, modulo la période complète.
    /// Sérialisé comme n'importe quel autre champ d'état matériel.
    phase_abs: u64,
    /// Canal 1 actif : GBATEK NR14 bit 15 (« Restart ») écrit au moins une
    /// fois. Tant qu'il est à `false`, le PSG est au silence.
    sound1_actif: bool,
    /// FIFO Direct Sound A — GBATEK : 8 échantillons de 16 bits au maximum.
    /// Pré-allouée : `write_fifo` / `clear_fifo` n'allouent rien.
    fifo_a: Vec<i16>,
    /// FIFO Direct Sound B — GBATEK : 8 échantillons de 16 bits au maximum.
    fifo_b: Vec<i16>,
    /// Timers GBATEK associés aux FIFO : index 0 = Timer 0 pour A,
    /// index 1 = Timer 1 pour B. Valeurs 0..=3, sérialisées telles quelles.
    fifo_timers: [u8; 2],
    /// Recharges `TMnCNT_L` des quatre timers (`0x0400_0100 + 4n`).
    tm_cnt_l: [u16; N_TIMERS],
    /// Contrôles `TMnCNT_H` : bit 7 = validation, bits 0-1 = préscaleur.
    tm_cnt_h: [u16; N_TIMERS],
    /// Compteur courant `TMnCNT_L` de chaque timer, tel que le bus le lit.
    /// Une écriture de la recharge ne le modifie pas : la nouvelle valeur ne
    /// s'applique qu'au débordement (GBATEK / mGBA).
    tm_counter: [u16; N_TIMERS],
    /// Cycles totaux déjà consommés via `step`, origine de la phase absolue
    /// du préscaleur (mGBA aligne sur `now % prescaler` à l'activation).
    cycles_abs: u64,
    /// Cycles écoulés depuis le dernier front du préscaleur, maintenus dans
    /// `0..prescalier` (préscaleur 1/64/256/1024).
    tm_partiel: [u64; N_TIMERS],
    /// Dernier échantillon consommé par la FIFO A ; `None` = repli PSG.
    courant_a: Option<i16>,
    /// Dernier échantillon consommé par la FIFO B ; `None` = repli PSG.
    courant_b: Option<i16>,
}

impl Default for Apu {
    fn default() -> Self {
        Self {
            sound1cnt_l: 0,
            sound1cnt_h: 0,
            sound1cnt_x: 0,
            phase_abs: 0,
            sound1_actif: false,
            // Pré-allocation : `write_fifo` / `clear_fifo` n'appellent aucun
            // allocateur une fois l'état construit.
            fifo_a: Vec::with_capacity(FIFO_CAPACITE),
            fifo_b: Vec::with_capacity(FIFO_CAPACITE),
            fifo_timers: [0; 2],
            tm_cnt_l: [0; N_TIMERS],
            tm_cnt_h: [0; N_TIMERS],
            tm_counter: [0; N_TIMERS],
            cycles_abs: 0,
            tm_partiel: [0; N_TIMERS],
            courant_a: None,
            courant_b: None,
        }
    }
}

/// Miroir **plat** de l'état matériel de l'APU, destiné au pont typé vers
/// l'hôte (consignation `gba-mcp`, sans blob JSON).
///
/// Chaque champ est une donnée pure déjà possédée par [`Apu`] : registres
/// `SOUND1CNT_*`, phase du canal 1, FIFO Direct Sound A/B et timers
/// `TM0`..`TM3`. Aucun pointeur, aucun trait objet, aucun `serde_json::Value` :
/// uniquement des registres et des compteurs matériels. Les champs sont
/// publics et plats pour un mappage champ par champ vers l'état du récepteur
/// consigné par l'hôte, sans conversion intermédiaire.
///
/// Comme tout état matériel, cette structure dérive `Serialize`/`Deserialize`
/// (ADR-001/ADR-012). Les FIFO sont copiées une seule fois à la construction
/// du miroir, à la frontière de trame : jamais par échantillon ni par cycle.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EtatApuPlat {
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
    pub tm_cnt_l: [u16; N_TIMERS],
    /// Contrôles `TMnCNT_H` (bit 7 = validation, bits 0-1 = préscaleur).
    pub tm_cnt_h: [u16; N_TIMERS],
    /// Compteurs courants des quatre timers, tels que le bus les lit.
    pub tm_counter: [u16; N_TIMERS],
    /// Cycles absolus déjà consommés par l'APU, origine de la phase.
    pub cycles_abs: u64,
    /// Phases partielles des préscaleurs des quatre timers.
    pub tm_partiel: [u64; N_TIMERS],
    /// Dernier échantillon consommé par la FIFO A (`None` = repli PSG).
    pub courant_a: Option<i16>,
    /// Dernier échantillon consommé par la FIFO B (`None` = repli PSG).
    pub courant_b: Option<i16>,
}

impl Apu {
    /// Construit un APU neutre (tous les registres et la phase à zéro).
    pub fn new() -> Self {
        Self::default()
    }

    /// Stocke une écriture 16 bits dans le registre GBATEK correspondant.
    ///
    /// C'est l'unique cible du pont ADR-007 : [`AudioWriteSink`] délègue
    /// directement ses miroirs ici. Les registres de données Direct Sound
    /// `040000A0h`/`040000A2h` (FIFO A) et `040000A4h`/`040000A6h` (FIFO B)
    /// poussent un échantillon signé 16 bits dans la file correspondante via
    /// [`Apu::write_fifo`] — y compris lorsque le miroir provient d'une DMA
    /// immédiate vers ces mêmes adresses (GBATEK).
    ///
    /// Outre `SOUND1CNT_*`, les registres des quatre timers sont reconnus :
    /// `TMnCNT_L` (`0x0400_0100 + 4n`) fixe la recharge et `TMnCNT_H`
    /// (`0x0400_0102 + 4n`) le préscaleur et la validation (bit 7). Écrire la
    /// recharge ne touche pas au compteur courant (la valeur ne s'applique
    /// qu'au débordement suivant) ; activer un timer recharge le compteur et
    /// aligne la phase du préscaleur sur les cycles absolus déjà écoulés.
    /// Une écriture de `SOUND1CNT_X` avec le bit 15 à 1 redémarre la phase
    /// absolue du canal 1 et l'active (GBATEK NR14 « Restart »).
    /// Toute adresse inconnue est ignorée. Aucune allocation.
    pub fn write16(&mut self, addr: u32, value: u16) {
        match addr {
            FIFO_A_ADDR | FIFO_A_HI_ADDR => {
                self.write_fifo(0, i16::from_ne_bytes(value.to_ne_bytes()))
            }
            FIFO_B_ADDR | FIFO_B_HI_ADDR => {
                self.write_fifo(1, i16::from_ne_bytes(value.to_ne_bytes()))
            }
            0x0400_0060 => self.sound1cnt_l = value,
            0x0400_0062 => self.sound1cnt_h = value,
            0x0400_0064 => {
                self.sound1cnt_x = value;
                if value & 0x8000 != 0 {
                    self.phase_abs = 0;
                    self.sound1_actif = true;
                }
            }
            0x0400_0100 => self.ecrire_timer(0, true, value),
            0x0400_0102 => self.ecrire_timer(0, false, value),
            0x0400_0104 => self.ecrire_timer(1, true, value),
            0x0400_0106 => self.ecrire_timer(1, false, value),
            0x0400_0108 => self.ecrire_timer(2, true, value),
            0x0400_010A => self.ecrire_timer(2, false, value),
            0x0400_010C => self.ecrire_timer(3, true, value),
            0x0400_010E => self.ecrire_timer(3, false, value),
            _ => {}
        }
    }

    /// Applique une écriture dans `TMnCNT_L` (`charge = true`) ou `TMnCNT_H`.
    ///
    /// GBATEK / mGBA : `TMnCNT_L` est la valeur de **recharge** ; l'écriture ne
    /// modifie ni le compteur courant ni la phase du préscaleur (contrairement
    /// au miroir historique). La nouvelle recharge est appliquée au
    /// débordement. Le front montant du bit 7 de `TMnCNT_H` recharge le
    /// compteur et pose la phase absolue du préscaleur, exactement comme le bus
    /// (`GBATimerUpdateRegister` aligne sur `now % prescaler`).
    fn ecrire_timer(&mut self, index: usize, charge: bool, value: u16) {
        if charge {
            self.tm_cnt_l[index] = value;
            return;
        }
        let etait_actif = self.tm_cnt_h[index] & TIMER_ENABLE != 0;
        self.tm_cnt_h[index] = value;
        if !etait_actif && value & TIMER_ENABLE != 0 {
            self.tm_counter[index] = self.tm_cnt_l[index];
            self.tm_partiel[index] = self.cycles_abs % self.prescalier(index);
        }
    }

    /// Diviseur de préscaleur GBATEK (bits 0-1 de `TMnCNT_H`).
    /// Les contrats W4 utilisent la valeur 0 : un tick par cycle CPU.
    fn prescalier(&self, index: usize) -> u64 {
        match self.tm_cnt_h[index] & TIMER_PRESCALER_MASK {
            1 => 64,
            2 => 256,
            3 => 1024,
            _ => 1,
        }
    }

    /// Durée d'une demi-période de l'onde carrée, en cycles CPU.
    ///
    /// GBATEK donne `f = 2^24 / (16 * (2048 - x))` Hz pour une horloge de
    /// 2^24 Hz : la période complète dure `16 * (2048 - x)` cycles, donc la
    /// demi-période `8 * (2048 - x)` cycles. Le masque 11 bits borne `x` et
    /// le plancher évite toute valeur nulle.
    fn demi_periode_cycles(&self) -> u64 {
        let x = u64::from(self.sound1cnt_x & 0x07FF);
        8 * 2048_u64.saturating_sub(x).max(1)
    }

    /// Durée de la partie haute sur une demi-période.
    ///
    /// `SOUND1CNT_H` bits 6-7 : 0 = 12,5 %, 1 = 25 %, 2 = 50 %, 3 = 75 %.
    fn cycles_haut(&self, demi_periode: u64) -> u64 {
        let pas = demi_periode / 8;
        match (self.sound1cnt_h >> 6) & 0x03 {
            0 => pas,
            1 => 2 * pas,
            2 => 4 * pas,
            _ => 6 * pas,
        }
    }

    /// Avance l'APU de `cycles` cycles de l'horloge maître (`MASTER_CLOCK_HZ`).
    ///
    /// La phase PSG garde son cadencement d'origine. En parallèle, chaque timer
    /// actif avance d'autant de ticks que le préscaleur le permet ; un
    /// débordement du compteur consomme un échantillon de la FIFO associée.
    /// Le compteur courant suit le bus : la recharge ne s'applique qu'au
    /// débordement, et la phase du préscaleur reste absolue depuis l'activation
    /// (GBATEK / mGBA). Aucune échéance n'est créée ni déplacée : la FIFO se
    /// contente d'épuiser les cycles déjà fournis par le Scheduler.
    pub fn step(&mut self, cycles: u64) {
        // Origine de la phase absolue du préscaleur : aucuns cycles propres,
        // uniquement ceux que l'hôte a déjà consommés.
        self.cycles_abs = self.cycles_abs.wrapping_add(cycles);

        // PSG : modulo sur la période complète, comme avant S4-05.
        let periode = 2 * self.demi_periode_cycles();
        self.phase_abs = self.phase_abs.wrapping_add(cycles % periode) % periode;

        // Timers : le reste préscalé conserve les cycles entre deux pas (par
        // exemple deux pas de 32 cycles font un tick avec un préscaleur 64).
        for index in 0..N_TIMERS {
            if self.tm_cnt_h[index] & TIMER_ENABLE == 0 {
                continue;
            }
            let prescalier = self.prescalier(index);
            let total = self.tm_partiel[index].wrapping_add(cycles);
            self.tm_partiel[index] = total % prescalier;
            let ticks = total / prescalier;
            if ticks == 0 {
                continue;
            }

            // GBATEK : le compteur va de la recharge jusqu'à FFFFh, puis
            // recharge. Avant ce premier débordement, changer `TMnCNT_L` ne
            // modifie pas le compteur courant (contrairement au miroir
            // historique) : on dérive donc l'échéance du compteur conservé.
            let compteur = u64::from(self.tm_counter[index]);
            let jusqu_a_debordement = TIMER_RECHARGE_MAX - compteur; // >= 1
            let (debordements, nouveau_compteur) = if ticks < jusqu_a_debordement {
                (0_u64, compteur + ticks)
            } else {
                let restants = ticks - jusqu_a_debordement;
                let recharge = u64::from(self.tm_cnt_l[index]);
                let periode_recharge = TIMER_RECHARGE_MAX - recharge; // >= 1
                (
                    1_u64 + restants / periode_recharge,
                    recharge + restants % periode_recharge,
                )
            };
            // Les deux branches sont dans 0..=FFFFh par construction ; le
            // repli n'est qu'un garde-fou sans panique.
            self.tm_counter[index] = u16::try_from(nouveau_compteur).unwrap_or(0);
            if debordements == 0 {
                continue;
            }

            // Ordre déterministe : FIFO A (canal 0) puis FIFO B (canal 1).
            for canal in 0..2 {
                if usize::from(self.fifo_timers[canal]) == index {
                    self.consommer(canal, debordements);
                }
            }
        }
    }

    /// Consomme `debordements` échantillons de la FIFO `canal`, un par
    /// débordement. Si une échéance trouve une file vide, le niveau courant est
    /// effacé : `sample()` retombe alors sur le PSG (décision QA S4-05).
    fn consommer(&mut self, canal: usize, debordements: u64) {
        let fifo = match canal {
            0 => &mut self.fifo_a,
            1 => &mut self.fifo_b,
            _ => return,
        };
        let disponible = u64::try_from(fifo.len()).unwrap_or(0);
        if debordements > disponible {
            fifo.clear();
            match canal {
                0 => self.courant_a = None,
                1 => self.courant_b = None,
                _ => {}
            }
            return;
        }
        let consommes = usize::try_from(debordements).unwrap_or(0);
        if consommes == 0 {
            return;
        }
        // GBATEK : le niveau maintenu est le dernier échantillon prélevé, et
        // non la tête de la file encore en attente.
        if let Some(&dernier) = fifo.get(consommes - 1) {
            match canal {
                0 => self.courant_a = Some(dernier),
                1 => self.courant_b = Some(dernier),
                _ => {}
            }
        }
        for _ in 0..consommes {
            fifo.remove(0);
        }
    }

    /// Échantillon audio courant.
    ///
    /// Un canal Direct Sound maintient le dernier échantillon consommé à son
    /// échéance de Timer (niveau maintenu entre débordements, GBATEK) ; avant
    /// toute échéance, ou après une échéance sur file vide, on retombe sur le
    /// PSG. Priorité déterministe : FIFO A, puis FIFO B, puis PSG.
    /// Le PSG reste au silence tant que le bit 15 de `SOUND1CNT_X` n'a pas
    /// redémarré le canal 1 (GBATEK NR14).
    /// Fonction pure : aucun état modifié, aucune allocation.
    pub fn sample(&self) -> i16 {
        match self.courant_a.or(self.courant_b) {
            Some(echantillon) => echantillon,
            None if !self.sound1_actif => 0,
            None => {
                let demi_periode = self.demi_periode_cycles();
                let position = self.phase_abs % demi_periode;
                let polarite = (self.phase_abs / demi_periode) % 2 == 1;
                let haut = position < self.cycles_haut(demi_periode);
                if haut != polarite {
                    AMPLITUDE
                } else {
                    -AMPLITUDE
                }
            }
        }
    }

    /// Cadence d'un timer en Hz d'après GBATEK : horloge maître
    /// `MASTER_CLOCK_HZ` divisée par `préscaleur * (65536 - n)`. Avec
    /// `n = FE00h` et un préscaleur à 1 : `16_777_216 / 512 = 32768 Hz`.
    /// Renvoie 0 pour un index de timer hors de `0..4`.
    pub fn timer_cadence_hz(&self, timer: usize) -> u64 {
        let charge = match self.tm_cnt_l.get(timer) {
            Some(valeur) => *valeur,
            None => return 0,
        };
        let periode = (TIMER_RECHARGE_MAX - u64::from(charge)) * self.prescalier(timer);
        MASTER_CLOCK_HZ / periode
    }

    /// GBATEK : FIFO A/B = 8 × 16 bits. Un seizième échantillon écarte le plus
    /// ancien. Les canaux valides sont 0 (A) et 1 (B) ; tout autre canal est
    /// ignoré, sans panique. Aucune allocation après la construction de l'état.
    pub fn write_fifo(&mut self, channel: usize, sample: i16) {
        let fifo = match channel {
            0 => &mut self.fifo_a,
            1 => &mut self.fifo_b,
            _ => return,
        };
        // Bornage aussi après une restauration serde contenant plus de 8 valeurs.
        while fifo.len() >= FIFO_CAPACITE {
            fifo.remove(0);
        }
        fifo.push(sample);
    }

    /// Associe le Timer fourni au canal 0 (A) ou 1 (B) ; tout autre canal est
    /// ignoré, sans panique. GBATEK : FIFO A par Timer 0, FIFO B par Timer 1.
    /// L'association fait partie de l'état sérialisé.
    pub fn set_fifo_timer(&mut self, channel: usize, timer: u8) {
        match channel {
            0 => self.fifo_timers[0] = timer,
            1 => self.fifo_timers[1] = timer,
            _ => {}
        }
    }

    /// Renvoie le nombre d'échantillons en attente (0 pour un canal invalide).
    pub fn fifo_len(&self, channel: usize) -> usize {
        match channel {
            0 => self.fifo_a.len(),
            1 => self.fifo_b.len(),
            _ => 0,
        }
    }

    /// Vide la file en conservant sa capacité pré-allouée ; un canal invalide
    /// est ignoré, sans panique. Le niveau maintenu est également réinitialisé :
    /// `sample()` retombe immédiatement sur le PSG.
    pub fn clear_fifo(&mut self, channel: usize) {
        match channel {
            0 => {
                self.fifo_a.clear();
                self.courant_a = None;
            }
            1 => {
                self.fifo_b.clear();
                self.courant_b = None;
            }
            _ => {}
        }
    }

    /// Expose l'état matériel courant sous forme de données pures (`EtatApuPlat`).
    ///
    /// Pont typé vers l'hôte : les 15 champs sont recopiés tels quels, sans
    /// conversion JSON, sans `dyn`, sans cycle propre et sans horloge système.
    /// Seules les deux FIFO sont dupliquées, une fois par appel : l'hôte
    /// n'appelle cet accesseur qu'à la frontière de trame, jamais par
    /// échantillon. Le pré-allouage de l'APU reste intact (`step`, `sample`,
    /// `write_fifo` et `clear_fifo` n'allouent toujours rien).
    pub fn etat_plat(&self) -> EtatApuPlat {
        EtatApuPlat {
            sound1cnt_l: self.sound1cnt_l,
            sound1cnt_h: self.sound1cnt_h,
            sound1cnt_x: self.sound1cnt_x,
            phase_abs: self.phase_abs,
            sound1_actif: self.sound1_actif,
            fifo_a: self.fifo_a.clone(),
            fifo_b: self.fifo_b.clone(),
            fifo_timers: self.fifo_timers,
            tm_cnt_l: self.tm_cnt_l,
            tm_cnt_h: self.tm_cnt_h,
            tm_counter: self.tm_counter,
            cycles_abs: self.cycles_abs,
            tm_partiel: self.tm_partiel,
            courant_a: self.courant_a,
            courant_b: self.courant_b,
        }
    }
}

/// Pont ADR-007 : consume un miroir d'écriture audio émis par le bus.
///
/// La délégation à `write16` est la seule logique du trait : c'est `write16`
/// qui aiguille les données FIFO A/B vers `write_fifo` et les registres
/// `SOUND1CNT_*` / `TMnCNT_*` vers les miroirs d'état. Aucune échéance de
/// cycle, aucune modification des compteurs du bus, aucune allocation. Les
/// adresses inconnues sont ignorées par `write16`.
///
/// Séquence attendue côté hôte (ADR-007 §3) : drainer les miroirs **avant**
/// de faire consommer les cycles par l'APU :
///
/// ```text
/// bus.drain_audio_writes(&mut apu);
/// apu.step(cycles);
/// ```
impl AudioWriteSink for Apu {
    fn accept_audio_write(&mut self, write: AudioRegisterWrite) {
        self.write16(write.addr, write.value);
    }
}
