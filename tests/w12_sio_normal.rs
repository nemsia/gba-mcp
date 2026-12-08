//! Contrats TDD — table `1S+nI` du chemin Halt/SIO (W12 / S9-04, révision S9-06).
//!
//! Périmètre `@qa-reviewer`, branche `test/w12-contract-revision`. Révision QA
//! post-fusion (S9-06) : l'hypothèse d'une étape `IntrRet` manquante sur le
//! chemin Halt/SIO est **infirmée**. Dans la ROM épinglée, `no_handler`
//! retourne directement au stub via `mov pc,lr` et n'atteint jamais `IntrRet` ;
//! la garde verte `ecart_des_deux_chemins_egale_lecart_de_la_table` interdit
//! d'ajouter 22 cycles au chemin sans handler. Les deux contrats fondés sur
//! l'hypothèse (`chemin_sio_execute_chaque_etape_intrret_de_la_table_commitee`
//! et `fenetre_sio_facture_la_somme_derivee_de_intrret`) sont retirés par cette
//! révision ; aucune sonde de travail ne subsiste.
//!
//! La table `1S+nI` de `tests/cpu_halt_irq.rs` reste la source de vérité :
//! elle est immuable et défendue par la garde active ci-dessous. Aucune
//! valeur d'oracle, aucun offset plat et aucun calage sur la sonde SRAM ou la
//! colonne `expected` de `roms/mgba-suite/src/sio-timing.c` ne sont recopiés
//! ici. Aucune assertion de la garde n'est modifiée ; aucune sonde ignorée
//! n'est ajoutée.

// ============================================================================
// Lecture de la table COMMITTÉE — aucune valeur d'oracle, aucun calage
// ============================================================================

/// Une ligne de la table : sa source, son numéro de ligne, son mnémonique et
/// son coût (`1S + nI` / `2 + N + S`) en cycles horloge maître.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Etape {
    source: &'static str,
    ligne: u32,
    mnemonique: &'static str,
    cycles: u64,
}

/// Table extraite de `tests/cpu_halt_irq.rs`, immuable. Les durées sont lues
/// dans les `Etape` de la table committée ; jamais dans un journal de sonde
/// ni dans une colonne `expected`.
struct Table {
    entree: Vec<Etape>,
    stub: Vec<Etape>,
    prologue: Vec<Etape>,
    miss: Vec<Etape>,
    finale: Vec<Etape>,
    no_handler: Vec<Etape>,
    epilogue: Vec<Etape>,
}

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

/// Corps d'une constante entre ses crochets (`[` … `]`), sans panique.
fn corps_constante<'a>(source: &'a str, nom: &str) -> &'a str {
    let some = match source.find(&format!("const {nom}:")) {
        Some(position) => position,
        None => return "",
    };
    let debut = match source[some..].find("= [") {
        Some(position) => some + position + 3,
        None => return "",
    };
    let mut profondeur = 1_usize;
    for (decalage, caractere) in source[debut..].char_indices() {
        match caractere {
            '[' => profondeur += 1,
            ']' => {
                profondeur -= 1;
                if profondeur == 0 {
                    return &source[debut..debut + decalage];
                }
            }
            _ => {}
        }
    }
    &source[debut..]
}

fn champ_chaine(partie: &str, cle: &str) -> &'static str {
    let some = match partie.find(cle) {
        Some(position) => position,
        None => return "",
    };
    let reste = &partie[some + cle.len()..];
    let debut = match reste.find('"') {
        Some(position) => position + 1,
        None => return "",
    };
    match reste[debut..].find('"') {
        Some(fin) => match reste.get(debut..debut + fin) {
            Some(valeur) => Box::leak(valeur.to_string().into_boxed_str()),
            None => "",
        },
        None => "",
    }
}

fn champ_nombre(partie: &str, cle: &str) -> u64 {
    let some = match partie.find(cle) {
        Some(position) => position,
        None => return 0,
    };
    let reste = &partie[some + cle.len()..];
    let debut = match reste.find(|c: char| c.is_ascii_digit()) {
        Some(position) => position,
        None => return 0,
    };
    let chiffres: String = reste[debut..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    chiffres.parse::<u64>().unwrap_or(0)
}

fn extraire_etapes(source: &str, nom: &str) -> Vec<Etape> {
    let corps = corps_constante(source, nom);
    corps
        .split("Etape {")
        .skip(1)
        .map(|partie| Etape {
            source: champ_chaine(partie, "source:"),
            ligne: u32::try_from(champ_nombre(partie, "ligne:")).unwrap_or(0),
            mnemonique: champ_chaine(partie, "mnemonique:"),
            cycles: champ_nombre(partie, "cycles:"),
        })
        .filter(|etape| etape.ligne > 0 && etape.cycles > 0)
        .collect()
}

fn table_commitee() -> Table {
    let source = sans_commentaires(&lire("tests/cpu_halt_irq.rs"));
    Table {
        entree: extraire_etapes(&source, "ENTREE"),
        stub: extraire_etapes(&source, "IRQBASE"),
        prologue: extraire_etapes(&source, "INTR_MAIN_PROLOGUE"),
        miss: extraire_etapes(&source, "FIND_MISS"),
        finale: extraire_etapes(&source, "FIND_FINAL"),
        no_handler: extraire_etapes(&source, "NO_HANDLER"),
        epilogue: extraire_etapes(&source, "EPILOGUE"),
    }
}

// ============================================================================
// Garde (vert) — table 1S+nI immuable, aucun special-casing
// ============================================================================

/// La table `1S+nI` reste la source de vérité : ses 11 étapes d'épilogue
/// gardent leurs sources, numéros de ligne et mnémoniques `InterruptDispatcher.s`
/// L96-L110, et chaque coût est une étape élémentaire bornée — jamais une
/// valeur de score. Aucune implémentation ne doit special-caser le nom de
/// ROM, un PC relevé dans un journal ou une touche du menu.
#[test]
fn table_1s_ni_immuable_et_sans_special_casing() {
    let table = table_commitee();
    let lignes_attendues = [98_u32, 99, 100, 102, 103, 104, 105, 107, 108, 109, 110];
    let mnemonices_attendus = [
        "pop {lr}",
        "mov r3, #REG_BASE",
        "str r3, [r3, #0x208]",
        "mrs r3, cpsr",
        "bic r3, r3, #0xdf",
        "orr r3, r3, #0x92",
        "msr cpsr, r3",
        "ldmfd sp!, {r0-r1,r3,lr}",
        "str r1, [r3, #0x208]",
        "msr spsr, r0",
        "mov pc, lr",
    ];
    assert_eq!(table.epilogue.len(), lignes_attendues.len());
    for (etape, (ligne, mnemonique)) in table
        .epilogue
        .iter()
        .zip(lignes_attendues.iter().zip(mnemonices_attendus.iter()))
    {
        assert_eq!(etape.source, "InterruptDispatcher.s");
        assert_eq!(&etape.ligne, ligne, "numéro de ligne de la table");
        assert_eq!(etape.mnemonique, *mnemonique, "mnémonique de la table");
        assert!(
            etape.cycles > 0 && etape.cycles <= 8,
            "{} L{} : étape 1S+nI élémentaire, pas une valeur d'oracle",
            etape.source,
            etape.ligne
        );
    }
    for (nom, etapes) in [
        ("ENTREE", &table.entree),
        ("IRQBASE", &table.stub),
        ("INTR_MAIN_PROLOGUE", &table.prologue),
        ("FIND_MISS", &table.miss),
        ("FIND_FINAL", &table.finale),
        ("NO_HANDLER", &table.no_handler),
    ] {
        assert!(!etapes.is_empty(), "table {nom} absente");
        for etape in etapes.iter() {
            assert!(
                etape.ligne > 0 && etape.cycles > 0 && etape.cycles <= 8,
                "{nom} : {} L{} doit rester une étape 1S+nI",
                etape.source,
                etape.ligne
            );
        }
    }

    let source = lire("tests/cpu_halt_irq.rs");
    for nom in [
        "ENTREE",
        "IRQBASE",
        "INTR_MAIN_PROLOGUE",
        "FIND_MISS",
        "FIND_MATCH",
        "FIND_FINAL",
        "JUMP_HANDLER",
        "NO_HANDLER",
        "EPILOGUE",
    ] {
        assert!(
            source.contains(&format!("const {nom}:")),
            "la table committée doit conserver {nom}"
        );
    }

    let interdits_communs = ["suite.gba", "mgba-suite", "0x0800_2992", "0x08002992"];
    for fichier in [
        "crates/gba-cpu/src/exec.rs",
        "crates/gba-cpu/src/cpu.rs",
        "crates/gba-mem/src/map.rs",
    ] {
        let code = sans_commentaires(&lire(fichier));
        for ligne in code.lines() {
            for interdit in interdits_communs {
                assert_eq!(
                    u8::from(ligne.contains(interdit)),
                    0,
                    "special-casing {interdit} interdit dans {fichier}"
                );
            }
            if fichier.contains("gba-cpu") {
                for interdit in ["KEY_A", "KEY_B"] {
                    assert_eq!(
                        u8::from(ligne.contains(interdit)),
                        0,
                        "special-casing {interdit} interdit dans {fichier}"
                    );
                }
            }
        }
    }
}
