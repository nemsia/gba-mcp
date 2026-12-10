//! Contrats TDD — Direct Sound FIFO A/B (S4-05, vague W4).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : **GBATEK**. Chaque FIFO
//! Direct Sound contient au plus 8 échantillons signés 16 bits ; un
//! débordement du Timer associé (Timer 0 → FIFO A, Timer 1 → FIFO B) consomme
//! un échantillon. Le Timer compte depuis `n` jusqu'à `FFFFh` puis recharge :
//! une échéance toutes les `65536 − n` cycles CPU. Avec `n = FE00h`, la période
//! vaut 512 cycles et `MASTER_CLOCK_HZ / 512 = 32768 Hz`, cadence audio
//! habituelle de la GBA. Aucune mesure murale : tout est dérivé de
//! `MASTER_CLOCK_HZ` et de la recharge GBATEK.
//!
//! Rédigés avant toute implémentation, ces contrats sont restés sous attribut
//! `WIP` jusqu'à la branche `feat/apu-fifo` : seul le retrait
//! de l'attribut est alors autorisé, aucune assertion n'est à modifier.
//!
//! Depuis la livraison, les contrats sont armés et verts : l'attribut a été
//! retiré, sans modifier la moindre vérification.

use gba_apu::Apu;
use gba_core::constants::MASTER_CLOCK_HZ;

/// `TM0CNT_L` / `TM0CNT_H` et `TM1CNT_L` / `TM1CNT_H` (GBATEK).
const TM0CNT_L: u32 = 0x0400_0100;
const TM0CNT_H: u32 = 0x0400_0102;
const TM1CNT_L: u32 = 0x0400_0104;
const TM1CNT_H: u32 = 0x0400_0106;
const TIMER_ENABLE: u16 = 0x0080;
/// Recharge du Timer 0 : `65536 − 0xFE00 = 512` cycles, soit 32768 Hz.
const RECHARGE_TM0: u16 = 0xFE00;
/// Recharge du Timer 1 : 65536 cycles — aucune échéance dans la fenêtre testée.
const RECHARGE_TM1: u16 = 0x0000;
/// Registres du canal 1 PSG, déjà verrouillés par `tests/apu_psg.rs`.
const SOUND1CNT_L: u32 = 0x0400_0060;
const SOUND1CNT_H: u32 = 0x0400_0062;
const SOUND1CNT_X: u32 = 0x0400_0064;
const FREQUENCY: u16 = 2048 - 128;

/// `65536 − n` cycles entre deux débordements (GBATEK), sans conversion
/// tronquante ni mesure de temps réel.
fn periode(recharge: u16) -> u64 {
    0x1_0000_u64 - u64::from(recharge)
}

fn configurer_psg(apu: &mut Apu) {
    apu.write16(SOUND1CNT_L, 0x0000);
    apu.write16(SOUND1CNT_H, 2 << 6); // duty 50 %
    apu.write16(SOUND1CNT_X, FREQUENCY | 0x8000); // bit 15 = redémarrage
}

/// Active les Timers 0/1 (bit 7, préscaleur 1) et associe Timer 0 à la FIFO A,
/// Timer 1 à la FIFO B.
fn configurer_timers(apu: &mut Apu) {
    apu.write16(TM0CNT_L, RECHARGE_TM0);
    apu.write16(TM0CNT_H, TIMER_ENABLE);
    apu.write16(TM1CNT_L, RECHARGE_TM1);
    apu.write16(TM1CNT_H, TIMER_ENABLE);
    apu.set_fifo_timer(0, 0);
    apu.set_fifo_timer(1, 1);
}

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires : seuls les usages réels sont vérifiés.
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

/// Corps d'une fonction, accolades équilibrées ; chaîne vide si absent.
fn corps_fonction<'a>(source: &'a str, signature: &str) -> &'a str {
    let debut = match source.find(signature) {
        Some(position) => position,
        None => return "",
    };
    let ouverture = match source[debut..].find('{') {
        Some(decalage) => debut + decalage,
        None => return "",
    };
    let mut profondeur = 0_i32;
    for (decalage, caractere) in source[ouverture..].char_indices() {
        match caractere {
            '{' => profondeur += 1,
            '}' => {
                profondeur -= 1;
                if profondeur == 0 {
                    return &source[ouverture..=ouverture + decalage];
                }
            }
            _ => {}
        }
    }
    &source[ouverture..]
}

#[test]
fn f0_fifo_a_et_b_stockent_huit_echantillons_16_bits() {
    let mut apu = Apu::new();
    for rang in 0..10_usize {
        apu.write_fifo(0, i16::try_from(rang).unwrap_or_default());
    }
    assert_eq!(
        apu.fifo_len(0),
        8,
        "GBATEK : une FIFO Direct Sound contient au plus 8 échantillons"
    );
    apu.write_fifo(1, 1000);
    apu.write_fifo(1, -2000);
    assert_eq!(
        apu.fifo_len(1),
        2,
        "la FIFO B est indépendante de la FIFO A"
    );

    apu.clear_fifo(0);
    assert_eq!(apu.fifo_len(0), 0, "clear_fifo vide la FIFO A");
    assert_eq!(apu.fifo_len(1), 2, "clear_fifo(0) ne touche pas la FIFO B");
    apu.clear_fifo(2);
    assert_eq!(
        apu.fifo_len(1),
        2,
        "un canal invalide est ignoré sans panique"
    );
}

#[test]
fn f1_une_echeance_de_timer_consomme_un_seul_echantillon() {
    let mut apu = Apu::new();
    configurer_psg(&mut apu);
    configurer_timers(&mut apu);
    let mut reference = Apu::new();
    configurer_psg(&mut reference);
    let psg = reference.sample();

    assert_eq!(
        periode(RECHARGE_TM0),
        512,
        "GBATEK : 65536 − FE00h = 512 cycles par débordement du Timer 0"
    );
    assert_eq!(
        MASTER_CLOCK_HZ / periode(RECHARGE_TM0),
        32768,
        "la recharge FE00h cadence la FIFO à 32768 Hz"
    );

    apu.write_fifo(0, 1000);
    apu.write_fifo(0, 2000);
    apu.write_fifo(0, 3000);
    assert_eq!(
        apu.fifo_len(0),
        3,
        "préalable : trois échantillons en attente"
    );

    apu.step(periode(RECHARGE_TM0) - 1);
    assert_eq!(
        apu.sample(),
        psg,
        "avant l'échéance, aucun échantillon FIFO n'est encore sorti"
    );
    assert_eq!(apu.fifo_len(0), 3, "avant l'échéance, aucune consommation");

    apu.step(1);
    assert_eq!(
        apu.fifo_len(0),
        2,
        "une échéance du Timer consomme exactement un échantillon"
    );
    assert_eq!(
        apu.sample(),
        1000,
        "sample() doit refléter l'échantillon courant issu de la FIFO"
    );

    apu.step(periode(RECHARGE_TM0));
    assert_eq!(
        apu.fifo_len(0),
        1,
        "la deuxième échéance consomme l'échantillon suivant"
    );
    assert_eq!(
        apu.sample(),
        2000,
        "l'échantillon courant suit l'ordre d'écriture"
    );
}

#[test]
fn f2_file_vide_revient_au_signal_psg() {
    let mut apu = Apu::new();
    configurer_psg(&mut apu);
    configurer_timers(&mut apu);
    let mut reference = Apu::new();
    configurer_psg(&mut reference);
    let psg = reference.sample();

    apu.write_fifo(0, 1234);
    apu.step(periode(RECHARGE_TM0));
    assert_eq!(
        apu.sample(),
        1234,
        "préalable : l'échantillon FIFO est bien sorti"
    );
    assert_ne!(apu.sample(), psg, "préalable : la FIFO diffère du PSG seul");

    apu.step(periode(RECHARGE_TM0));
    assert_eq!(apu.fifo_len(0), 0, "la file est vide après épuisement");
    reference.step(2 * periode(RECHARGE_TM0));
    assert_eq!(
        apu.sample(),
        reference.sample(),
        "file vide : sample() doit revenir au signal PSG au même cycle"
    );
}

#[test]
fn f3_set_fifo_timer_associe_timer_0_a_a_et_timer_1_a_b() {
    let mut apu = Apu::new();
    configurer_timers(&mut apu);
    apu.write_fifo(0, 1000);
    apu.write_fifo(0, 2000);
    apu.write_fifo(1, 3000);
    apu.write_fifo(1, 4000);

    // Timer 0 déborde après 512 cycles ; Timer 1 (recharge 0) après 65536.
    apu.step(periode(RECHARGE_TM0));
    assert_eq!(
        apu.fifo_len(0),
        1,
        "la FIFO A est pilotée par le Timer 0 (recharge FE00h)"
    );
    assert_eq!(
        apu.fifo_len(1),
        2,
        "la FIFO B n'est pas pilotée par le Timer 0"
    );

    let etat = serde_json::to_value(&apu).unwrap_or_default();
    assert_eq!(
        etat.get("fifo_timers").cloned(),
        Some(serde_json::json!([0, 1])),
        "l'association Timer 0/1 doit faire partie de l'état sérialisé"
    );
}

#[test]
fn f4_garde_serde_complete_determinisme_et_sample_sans_allocation() {
    let mut a = Apu::new();
    let mut b = Apu::new();
    for apu in [&mut a, &mut b] {
        configurer_psg(apu);
        configurer_timers(apu);
        for &echantillon in &[1000_i16, -2000, 3000] {
            apu.write_fifo(0, echantillon);
        }
    }

    let mut suite_a = Vec::new();
    let mut suite_b = Vec::new();
    for _ in 0..3_usize {
        a.step(periode(RECHARGE_TM0));
        b.step(periode(RECHARGE_TM0));
        suite_a.push(a.sample());
        suite_b.push(b.sample());
    }
    assert_eq!(
        suite_a.first().copied(),
        Some(1000),
        "préalable : la FIFO est bien consommée dans l'ordre"
    );
    assert_eq!(
        suite_a, suite_b,
        "deux APU de même état produisent la même suite"
    );

    // Restauration en cours de lecture : la file et sa position doivent être
    // entièrement sérialisées (aucun champ exclu du Time-Travel).
    let serialisation = serde_json::to_string(&a);
    assert!(
        serialisation.is_ok(),
        "l'état complet de l'APU doit rester sérialisable en JSON"
    );
    let Ok(json) = serialisation else {
        return;
    };
    let restauration = serde_json::from_str::<Apu>(&json);
    assert!(
        restauration.is_ok(),
        "l'état complet de l'APU doit rester désérialisable"
    );
    let Ok(mut restauree) = restauration else {
        return;
    };
    assert_eq!(
        restauree.fifo_len(0),
        a.fifo_len(0),
        "l'aller-retour serde doit conserver les échantillons en attente"
    );
    let mut futur_a = Vec::new();
    let mut futur_restauree = Vec::new();
    for _ in 0..3_usize {
        a.step(periode(RECHARGE_TM0));
        restauree.step(periode(RECHARGE_TM0));
        futur_a.push(a.sample());
        futur_restauree.push(restauree.sample());
    }
    assert_eq!(
        futur_restauree, futur_a,
        "le futur après restauration doit être identique à celui de l'APU d'origine"
    );

    let code = sans_commentaires(&lire("crates/gba-apu/src/lib.rs"));
    for interdit in [
        ".unwrap(",
        ".expect(",
        "panic!",
        "std::time::Instant",
        "Instant::now",
        "SystemTime",
        "rand::",
        "unsafe",
        "#[serde(skip)]",
    ] {
        assert_eq!(
            u8::from(code.contains(interdit)),
            0,
            "gba-apu ne doit pas introduire {interdit} (état entièrement sérialisé)"
        );
    }
    assert_eq!(
        u8::from(code.contains("serde::Serialize") && code.contains("serde::Deserialize")),
        1,
        "l'état de l'APU doit dériver Serialize et Deserialize"
    );

    let corps = corps_fonction(&code, "pub fn sample");
    assert_eq!(
        u8::from(!corps.is_empty()),
        1,
        "le corps de sample() doit être présent dans gba-apu"
    );
    for allocation in [
        "Vec::new",
        "vec!",
        "String::new",
        "format!",
        "Box::new",
        "to_vec(",
        "push(",
        "insert(",
    ] {
        assert_eq!(
            u8::from(corps.contains(allocation)),
            0,
            "sample() ne doit pas allouer ({allocation}) sur le chemin audio"
        );
    }
}
