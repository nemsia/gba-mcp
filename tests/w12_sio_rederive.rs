//! Re-dérivation W12 — infirmation de l'hypothèse `IntrRet` sur le réveil SIO.
//!
//! Périmètre `@qa-reviewer`, fichier disjoint de `tests/w12_sio_normal.rs`.
//! **Aucun contrat d'ajustement** : le déficit uniforme des quatre scénarios
//! Normal n'est pas dérivable d'une étape omise sur le chemin `no_handler`.
//!
//! # Sources (dérivation, jamais d'oracle de score)
//!
//! - `InterruptDispatcher.s` **L66-L71** : `no_handler` acquitte `IF`,
//!   restaure `IME` puis `mov pc,lr` vers `irqBase+8`. `IntrRet` (**L96-L110**)
//!   n'est joignable que depuis `got_handler` (L81-L93), donc depuis un
//!   handler utilisateur — `irqInit` n'en installe aucun pour `IRQ_SERIAL`
//!   (`sio-timing.c` L55-L59).
//! - Trace instruite de la ROM épinglée (`/tmp/opencode/w12-trace-sio.log`,
//!   fenêtre 202, `IF=0x0080`) : vecteur `0x18` → `irqBase` → `IntrMain` →
//!   `findIRQ` → `no_handler` → `subs pc,lr,#4`, sans aucun PC de `IntrRet`.
//! - Table **committée** `tests/cpu_halt_irq.rs` : `NO_HANDLER` (L66-L71) et
//!   `EPILOGUE` (L96-L110) sont deux séquences disjointes ; l'écart des deux
//!   chemins est `C_FENETRE_SANS_HANDLER − C_FENETRE_HANDLER_INDEX0`.
//!
//! Ce fichier verrouille cette infirmation : il interdit qu'une étape de
//! `IntrRet` soit comptée dans le chemin sans handler. Aucune valeur de la
//! colonne `expected` de l'oracle, aucun offset plat et aucune ancre de score
//! ne sont introduits ; la table `1S+nI` reste immuable.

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

/// corps d'une constante entre crochets (`[` … `]`), sans panique.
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
            '[' => profondeur = profondeur.saturating_add(1),
            ']' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return &source[debut..debut + decalage];
                }
            }
            _ => {}
        }
    }
    &source[debut..]
}

/// expression d'une constante de cycle (`const X: u64 = … ;`), sans panique.
fn expression_constante<'a>(source: &'a str, nom: &str) -> &'a str {
    let some = match source.find(&format!("const {nom}:")) {
        Some(position) => position,
        None => return "",
    };
    let debut = match source[some..].find('=') {
        Some(position) => some + position + 1,
        None => return "",
    };
    let fin = match source[debut..].find(';') {
        Some(position) => debut + position,
        None => return "",
    };
    &source[debut..fin]
}

/// numéros de ligne sourcés d'une table d'étapes.
fn lignes(corps: &str) -> Vec<u32> {
    let mut resultat = Vec::new();
    let mut reste = corps;
    while let Some(position) = reste.find("ligne:") {
        reste = &reste[position + "ligne:".len()..];
        let chiffres: String = reste
            .chars()
            .skip_while(|caractere| !caractere.is_ascii_digit())
            .take_while(|caractere| caractere.is_ascii_digit())
            .collect();
        if let Ok(valeur) = chiffres.parse::<u32>() {
            resultat.push(valeur);
        }
    }
    resultat
}

/// La fin du chemin `no_handler` est `mov pc,lr` (L71) ; `IntrRet` (L96-L110)
/// n'apparaît pas dans cette table. C'est la source de l'infirmation : la
/// colonne d'oracle et l'écart brut ne sont pas des preuves de cycles.
#[test]
fn chemin_sans_handler_se_termine_par_mov_pc_lr_sans_intrret() {
    let source = sans_commentaires(&lire("tests/cpu_halt_irq.rs"));
    let no_handler = corps_constante(&source, "NO_HANDLER");
    let epilogue = corps_constante(&source, "EPILOGUE");

    assert!(!no_handler.is_empty(), "table NO_HANDLER absente");
    assert!(no_handler.contains("mov pc, lr"), "L71 : mov pc,lr");
    let lignes_no_handler = lignes(no_handler);
    assert_eq!(lignes_no_handler.len(), 4, "NO_HANDLER L68-L71 immuable");
    assert_eq!(lignes_no_handler.last().copied(), Some(71), "L71 terminale");

    let lignes_epilogue = lignes(epilogue);
    assert_eq!(lignes_epilogue.len(), 11, "IntrRet L96-L110 immuable");
    for ligne in &lignes_epilogue {
        assert!(
            !lignes_no_handler.contains(ligne),
            "L{ligne} de IntrRet ne peut pas appartenir au chemin no_handler"
        );
    }
}

/// L'écart des deux chemins reste une différence de sommes d'étapes : la
/// constante `C_EPILOGUE` n'entre **jamais** dans le chemin sans handler.
/// Verrouille l'interdiction d'ajouter l'ancien `+22` sous forme d'étape.
#[test]
fn ecart_des_chemins_reste_une_difference_de_sommes_sans_intrret() {
    let source = sans_commentaires(&lire("tests/cpu_halt_irq.rs"));
    let sans_handler = expression_constante(&source, "C_FENETRE_SANS_HANDLER");
    let avec_handler = expression_constante(&source, "C_FENETRE_HANDLER_INDEX0");

    assert!(
        sans_handler.contains("C_MISS") && sans_handler.contains("C_NO_HANDLER"),
        "chemin sans handler = ENTREE + STUB + PROLOGUE + misses + final + no_handler"
    );
    assert!(
        !sans_handler.contains("C_EPILOGUE"),
        "IntrRet n'appartient pas au chemin sans handler"
    );
    assert!(
        avec_handler.contains("C_EPILOGUE"),
        "IntrRet n'appartient qu'au chemin avec handler"
    );

    let contrat = source
        .split("fn ecart_des_deux_chemins_egale_lecart_de_la_table()")
        .nth(1)
        .unwrap_or("");
    assert!(
        contrat.contains("C_FENETRE_SANS_HANDLER - C_FENETRE_HANDLER_INDEX0"),
        "l'écart doit rester une différence de constantes dérivées"
    );
}
