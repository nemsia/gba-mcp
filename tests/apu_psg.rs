//! Contrats TDD — PSG canal 1, onde carrée (S4-03, vague W3).
//!
//! Périmètre `@qa-reviewer`. Source de vérité : **GBATEK**. Registres
//! `SOUND1CNT_L/H/X` aux adresses `0x0400_0060/62/64` ; duty `SOUND1CNT_H`
//! bits 6-7 (12,5 / 25 / 50 / 75 %) ; `SOUND1CNT_X` bits 0-10 = fréquence,
//! bit 15 = redémarrage. Fréquence matérielle `f = 2^24 / (16 * (2048 - x))`
//! Hz, donc une demi-période dure `8 * (2048 - x)` cycles CPU.
//!
//! Contrats rédigés avant implémentation, `#[ignore = "WIP"]` jusqu'à la
//! branche `feat/apu-psg` ; seul le retrait de l'attribut est autorisé.

use gba_apu::Apu;

const SOUND1CNT_L: u32 = 0x0400_0060;
const SOUND1CNT_H: u32 = 0x0400_0062;
const SOUND1CNT_X: u32 = 0x0400_0064;

/// `x = 2048 - 128 = 1920` : différence de fréquence de 128, donc
/// `2048 - x = 128` et une demi-période de `8 * 128 = 1024` cycles.
const FREQUENCY: u16 = 2048 - 128;
/// `8 * (2048 - FREQUENCY)` cycles, soit `8 * 128 = 1024` cycles CPU.
const DEMI_PERIODE: u64 = 8 * 128;
/// Un seizième de période : `16 * 128 / 16 = 128` cycles.
const PAS: u64 = DEMI_PERIODE / 8;
const REDMARRAGE: u16 = 0x8000;

/// Programme le canal 1 : `duty` est la valeur des bits 6-7 de
/// `SOUND1CNT_H` (0 = 12,5 %, 1 = 25 %, 2 = 50 %, 3 = 75 %).
fn configurer(apu: &mut Apu, duty: u16, frequency: u16) {
    apu.write16(SOUND1CNT_L, 0x0000);
    apu.write16(SOUND1CNT_H, duty << 6);
    apu.write16(SOUND1CNT_X, frequency | REDMARRAGE);
}

/// Prélève un nombre fixe d'échantillons après des pas de cycles déterministes.
fn echantillons(apu: &mut Apu, pas: u64, nombre: usize) -> Vec<i16> {
    (0..nombre)
        .map(|_| {
            apu.step(pas);
            apu.sample()
        })
        .collect()
}

fn changements_de_sign(suite: &[i16]) -> usize {
    suite
        .windows(2)
        .filter(|voisins| voisins.first() != voisins.get(1))
        .count()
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
#[ignore = "WIP"]
fn ap1_registres_gbatek_pilotent_le_canal_1() {
    let mut apu = Apu::new();
    // Duty 2 = 50 % ; fréquence 1920, redémarrage au bit 15 de SOUND1CNT_X.
    configurer(&mut apu, 2, FREQUENCY);

    apu.step(DEMI_PERIODE);
    let avant = apu.sample();
    apu.step(DEMI_PERIODE);
    let apres = apu.sample();

    assert_eq!(
        u8::from(avant != 0),
        1,
        "SOUND1CNT_H (duty 50 %) et SOUND1CNT_X doivent produire un signal non nul"
    );
    assert_eq!(
        Some(apres),
        avant.checked_neg(),
        "apres une demi-periode de 8 * (2048 - 1920) cycles, le signal doit changer de signe"
    );
}

#[test]
#[ignore = "WIP"]
fn ap2_demi_periode_50_pourcent_determinee_par_la_frequence() {
    let mut apu = Apu::new();
    configurer(&mut apu, 2, FREQUENCY);

    let suite = echantillons(&mut apu, DEMI_PERIODE, 5);
    let premier = suite.first().copied().unwrap_or_default();
    assert_eq!(
        u8::from(premier != 0),
        1,
        "la suite d'echantillons doit etre non nulle (obtenu : {suite:?})"
    );
    for (index, voisins) in suite.windows(2).enumerate() {
        let courant = voisins.first().copied().unwrap_or_default();
        let suivant = voisins.get(1).copied().unwrap_or_default();
        assert_eq!(
            Some(suivant),
            courant.checked_neg(),
            "pas {index} : chaque pas d'une demi-periode doit inverser le signe (obtenu : {suite:?})"
        );
    }
    assert_eq!(
        suite.get(4).copied(),
        Some(premier),
        "apres deux periodes completes, la sequence doit se reproduire (obtenu : {suite:?})"
    );
}

#[test]
#[ignore = "WIP"]
fn ap3_bits_de_frequence_de_sound1cnt_x() {
    let mut lent = Apu::new();
    // x = 1920 -> 2048 - x = 128 -> demi-periode 1024 cycles.
    configurer(&mut lent, 2, 1920);
    let transitions_lentes = changements_de_sign(&echantillons(&mut lent, PAS, 32));

    let mut rapide = Apu::new();
    // x = 1984 -> 2048 - x = 64 -> demi-periode 512 cycles (deux fois plus courte).
    configurer(&mut rapide, 2, 1984);
    let transitions_rapides = changements_de_sign(&echantillons(&mut rapide, PAS, 32));

    assert_eq!(
        u8::from(transitions_lentes > 0),
        1,
        "les bits 0-10 de SOUND1CNT_X doivent piloter la periode (transitions : {transitions_lentes})"
    );
    assert_eq!(
        u8::from(transitions_rapides > transitions_lentes),
        1,
        "une frequence plus haute doit donner plus de transitions sur la meme fenetre : {transitions_rapides} contre {transitions_lentes}"
    );
}

#[test]
#[ignore = "WIP"]
fn ap4_duty_de_sound1cnt_h() {
    let mut formes: Vec<Vec<i16>> = Vec::new();
    for duty in 0..4_u16 {
        let mut apu = Apu::new();
        configurer(&mut apu, duty, FREQUENCY);
        formes.push(echantillons(&mut apu, PAS, 16));
    }

    let forme_50 = formes.get(2).cloned().unwrap_or_default();
    assert_eq!(
        u8::from(forme_50.iter().any(|&echantillon| echantillon != 0)),
        1,
        "le duty 50 % doit produire une onde carree non nulle"
    );
    assert_eq!(
        forme_50
            .iter()
            .filter(|&&echantillon| echantillon > 0)
            .count(),
        forme_50
            .iter()
            .filter(|&&echantillon| echantillon < 0)
            .count(),
        "a duty 50 %, une periode doit comporter autant d'echantillons hauts que bas"
    );

    for premier in 0..formes.len() {
        for second in (premier + 1)..formes.len() {
            let gauche = formes.get(premier).cloned().unwrap_or_default();
            let droite = formes.get(second).cloned().unwrap_or_default();
            assert_ne!(
                gauche, droite,
                "les duty {premier} et {second} de SOUND1CNT_H doivent donner des formes d'onde distinctes"
            );
        }
    }
}

#[test]
#[ignore = "WIP"]
fn ap5_garde_serde_et_chemin_d_echantillonnage_sans_allocation() {
    let mut apu = Apu::new();
    configurer(&mut apu, 2, FREQUENCY);
    let avant = echantillons(&mut apu, PAS, 8);
    assert_eq!(
        u8::from(avant.iter().any(|&echantillon| echantillon != 0)),
        1,
        "prealable : le signal doit etre observable avant l'aller-retour serde"
    );

    let serialisation = serde_json::to_string(&apu);
    assert!(
        serialisation.is_ok(),
        "l'etat de l'APU doit rester serialisable en JSON (Time-Travel)"
    );
    let Ok(json) = serialisation else {
        return;
    };
    let deserialisation = serde_json::from_str::<Apu>(&json);
    assert!(
        deserialisation.is_ok(),
        "l'etat de l'APU doit rester deserialisable"
    );
    let Ok(mut restaure) = deserialisation else {
        return;
    };
    // Time-Travel / GBATEK : l'onde carrée est antipériodique,
    // sample(phase + demi_periode) = -sample(phase). Exiger que le futur après
    // restauration reproduise les échantillons déjà consommés imposerait donc
    // sample(phase) = -sample(phase), impossible avec ±4096. Le champ sérialisé
    // `phase_abs` doit être conservé tel quel — aucun champ reconstruit, aucun
    // VOFS ici (registre de défilement du PPU, sans rapport avec le PSG) — :
    // on compare les futurs depuis le même état courant des deux APU.
    let futur_avant = echantillons(&mut apu, PAS, 8);
    let futur_restaure = echantillons(&mut restaure, PAS, 8);
    assert_eq!(
        futur_restaure, futur_avant,
        "l'aller-retour serde doit conserver registres et phase du generateur"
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
    ] {
        assert_eq!(
            u8::from(code.contains(interdit)),
            0,
            "gba-apu ne doit pas introduire {interdit}"
        );
    }
    assert_eq!(
        u8::from(code.contains("serde::Serialize") && code.contains("serde::Deserialize")),
        1,
        "l'etat de l'APU doit deriver Serialize et Deserialize"
    );

    for signature in ["pub fn sample", "pub fn step"] {
        let corps = corps_fonction(&code, signature);
        assert_eq!(
            u8::from(!corps.is_empty()),
            1,
            "le corps de {signature} doit etre present dans gba-apu"
        );
        for allocation in [
            "Vec::new",
            "vec!",
            "String::new",
            "format!",
            "Box::new",
            "to_vec(",
        ] {
            assert_eq!(
                u8::from(corps.contains(allocation)),
                0,
                "{signature} ne doit pas allouer ({allocation}) dans le chemin d'echantillonnage"
            );
        }
    }
}
