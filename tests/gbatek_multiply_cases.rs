//! Contrat nominatif GBATEK — Multiply long (W15-04) — périmètre `@qa-reviewer`.
//!
//! Ce fichier est le **verrou nommé** exigé par
//! `tests/w15_multiply_lock.rs::cas_gbatek_multiply_long_est_verrouille_par_un_contrat_nomme` :
//! il porte explicitement les cas `Rs=0`, `Rs=1` et `Rs=0xFFFF_FFFF` avec les
//! deux signes (`signed` / `unsigned`), et dérive la règle GBATEK
//! « Execution Time: 1S+mI » en lecture seule de `crates/gba-cpu/src/exec.rs`.
//!
//! Aucune valeur de score, aucun ratio, aucun PC, aucune ROM de test et aucune
//! touche : la table `1S+mI` n'est calée sur aucun verdict. Aucun cycle n'est
//! modifié — `crates/*` et `tests/cpu_halt_irq.rs` restent intacts.
//!
//! Source de vérité : GBATEK § ARM7TDMI, « Multiply » — `m` dépend des bits de
//! poids fort de **Rs** (31:8 → 1, 31:16 → 2, 31:24 → 3, sinon 4), avec le
//! pendant « tous à uns » pour une opération **signée** ; `+1I` pour
//! MULL/SMULL et `+2I` pour UMLAL/SMLAL.

const EXEC: &str = include_str!("../crates/gba-cpu/src/exec.rs");

/// Retire les commentaires Rust en conservant les sauts de ligne : seuls les
/// usages réels du code sont vérifiés (modèle `tests/w12_sio_rederive.rs`).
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

/// Corps d'une fonction (`fn nom(…)` … accolade fermante), sans panique.
/// Une fonction introuvable donne une chaîne vide : l'assertion échoue alors
/// sur une cause explicite, pas sur une erreur d'indexation.
fn corps_fonction<'a>(source: &'a str, nom: &str) -> &'a str {
    let marqueur = format!("fn {nom}(");
    let debut = match source.find(&marqueur) {
        Some(position) => position,
        None => return "",
    };
    let reste = &source[debut..];
    let accolade = match reste.find('{') {
        Some(position) => position,
        None => return "",
    };
    let debut_corps = accolade + 1;
    let mut profondeur = 1_usize;
    for (decalage, caractere) in reste[debut_corps..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return &reste[debut_corps..debut_corps + decalage];
                }
            }
            _ => {}
        }
    }
    &reste[debut_corps..]
}

/// Littéraux hexadécimaux d'un corps, dans leur ordre d'apparition, sans
/// panique : un littéral illisible est ignoré et l'assertion sur la table
/// échoue alors avec un diagnostic explicite.
fn hexa_literaux(source: &str) -> Vec<u32> {
    let mut resultats = Vec::new();
    let mut reste = source;
    while let Some(position) = reste.find("0x") {
        reste = &reste[position + 2..];
        let chiffres: String = reste
            .chars()
            .take_while(|caractere| caractere.is_ascii_hexdigit() || *caractere == '_')
            .filter(|caractere| *caractere != '_')
            .collect();
        if let Ok(valeur) = u32::from_str_radix(&chiffres, 16) {
            resultats.push(valeur);
        }
    }
    resultats
}

/// `m` évalué sur la table **lue dans la source** : `index + 1` au premier
/// masque satisfait, `4` par défaut — la règle GBATEK, sans valeur de score.
fn m_depuis_table(paires: &[(u32, u32)], rs: u32, signed: bool) -> usize {
    for (index, &(masque, uns)) in paires.iter().enumerate() {
        let haut = rs & masque;
        if haut == 0 || (signed && haut == uns) {
            return index + 1;
        }
    }
    4
}

/// Aucune ancre de verdict, de special-casing ROM/touche/PC ni de panique brute.
fn assert_sans_ancrage(corps: &str, nom: &str) {
    let interdits = [
        "suite.gba",
        "KEY_A",
        "KEY_B",
        "KEY_DOWN",
        "gprs[15]",
        "if fetch",
        "match fetch",
        "score",
        "verdict",
        "calibr",
        "empir",
        "unwrap()",
        "expect(",
        "panic!",
    ];
    let presents: Vec<&str> = interdits
        .iter()
        .copied()
        .filter(|motif| corps.contains(motif))
        .collect();
    assert!(
        presents.is_empty(),
        "{nom} contient des ancrages interdits : {presents:?}"
    );
}

#[test]
fn gbatek_multiply_long_cas_nommes() {
    let source = sans_commentaires(EXEC);

    // Table GBATEK lue en lecture seule : (masque, « tous à uns ») sur
    // 31:8, 31:16, 31:24. Toute dérive d'un masque casse le verrou.
    let wait = corps_fonction(&source, "multiply_wait");
    assert!(!wait.is_empty(), "multiply_wait absent de exec.rs");
    let table = hexa_literaux(wait);
    assert_eq!(
        table,
        vec![
            0xFFFF_FF00,
            0xFFFF_FF00, // 31:8
            0xFFFF_0000,
            0xFFFF_0000, // 31:16
            0xFF00_0000,
            0xFF00_0000, // 31:24
        ],
        "la table 1S+mI doit rester (masque, uns) sur 31:8/31:16/31:24"
    );
    assert!(
        wait.contains("high == 0 || (signed && high == ones)"),
        "m porte le signe de l'opération : tous à uns pour signed, zéro sinon"
    );
    assert!(
        wait.contains("map_or(4, |index| index + 1)"),
        "rang du masque → m = index + 1, défaut 4"
    );
    assert!(
        wait.contains("base + m as u64"),
        "base ne porte que les cycles propres à l'instruction"
    );

    // Cas nommés. Les `m` attendus sont dérivés de GBATEK, jamais d'un score :
    // Rs=0 et Rs=1 ont 31:8 à zéro ; Rs=0xFFFFFFFF l'a à uns (signed → 1,
    // unsigned → aucun des trois masques ne satisfait → 4).
    let cas: &[(&str, u32, bool, usize)] = &[
        ("Rs=0 (unsigned)", 0x0000_0000, false, 1),
        ("Rs=1 (unsigned)", 0x0000_0001, false, 1),
        ("Rs=0xFFFF_FFFF (signed)", 0xFFFF_FFFF, true, 1),
        ("Rs=0xFFFF_FFFF (unsigned)", 0xFFFF_FFFF, false, 4),
    ];
    let paires: Vec<(u32, u32)> = table
        .chunks_exact(2)
        .map(|deux| match deux {
            [masque, uns] => (*masque, *uns),
            _ => (0, 0),
        })
        .collect();
    for &(nom, rs, signed, m_attendu) in cas {
        assert_eq!(
            m_depuis_table(&paires, rs, signed),
            m_attendu,
            "{nom} : la règle GBATEK 1S+mI doit donner m={m_attendu}"
        );
    }

    // +1I pour MULL/SMULL, +2I pour UMLAL/SMLAL ; `m` suit Rs et le signe.
    let long = corps_fonction(&source, "exec_multiply_long");
    assert!(!long.is_empty(), "exec_multiply_long absent de exec.rs");
    assert!(
        long.contains("let base = u64::from(accumulate) + 1;"),
        "MULL/SMULL = +1I, UMLAL/SMLAL = +2I"
    );
    assert!(
        long.contains("self.multiply_cycles(right, signed, base, fetch)"),
        "m est dérivé de Rs avec le signe de l'opération, jamais du PC"
    );
    let court = corps_fonction(&source, "exec_multiply");
    assert!(!court.is_empty(), "exec_multiply absent de exec.rs");
    assert!(
        court.contains("self.multiply_cycles(multiplier, true, u64::from(accumulate), fetch)"),
        "MUL = +0I, MLA = +1I"
    );

    for (nom, corps) in [
        ("multiply_wait", wait),
        ("exec_multiply_long", long),
        ("exec_multiply", court),
    ] {
        assert_sans_ancrage(corps, nom);
    }
}
