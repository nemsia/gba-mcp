//! Contrat TDD W28 — chemin de retour BIOS de la fenêtre IRQ `Halt`/`IntrWait`.
//!
//! Périmètre `@qa-reviewer` : **ce seul fichier**. Aucune assertion existante
//! d'un autre test n'est modifiée, aucun `#[ignore]` existant n'est retiré. Une
//! sonde WIP est ajoutée (`#[ignore = "WIP"]`) : le décompte des sondes passe de
//! six à sept. Aucune sonde temporaire `zz_probe`, aucun `crates/*`, aucun
//! document, manifeste, script, ROM ni LEDGER n'est touché.
//!
//! # Cause structurée, non numérique
//!
//! GBATEK (« BIOS Interrupt handling », « BIOS Halt Functions », « ARM CPU
//! Exceptions ») : le stub restitue le `LR_irq` sauvegardé avant `subs pc, lr,
//! #4`, donc le retour vise l'instruction BIOS interrompue, pas l'appelant ROM
//! du SWI. La dérive `@dev-core` établit **deux** reprises selon la routine :
//! celle de `Halt` (SWI dédié) et celle de `IntrWait`/`VBlankIntrWait` (famille
//! à boucle BIOS), puis un épilogue BIOS avant le caller. Une adresse unique
//! ferait boucler vers le BIOS : le contrat exige donc un **chemin sourcé** —
//! PC de reprise explicite (constante ou paramètre nommé), transmis selon la
//! famille de SWI, utilisé par l'entrée IRQ, l'arrêt de fenêtre et le repli —
//! avec le PC appelant restauré à la fermeture et l'épilogue pris en charge par
//! la comptabilité dérivée existante.
//!
//! Aucune valeur de cycle, aucune colonne d'oracle, aucun décalage plat, aucun
//! verdict, score ni PC d'ancre n'est attendu ni recopié. Le contrat n'impose
//! ni chiffre, ni adresse précise, ni table : les deux reprises sont admises
//! sans être écrites ici. Si le rapport `@dev-core` infirme la piste,
//! l'orchestrateur ne fusionnera pas cette sonde.
//!
//! # Journal RED attendu
//!
//! `cargo test --test w28_halt_retour -- --ignored` : échec sur l'entrée IRQ
//! alimentée par le PC appelant ROM, compilation intacte.
//! `cargo test --test w28_halt_retour` : 0 passé / 1 ignoré.

const EXEC: &str = "crates/gba-cpu/src/exec.rs";
const CONTRAT: &str = "tests/w28_halt_retour.rs";
const FONCTION: &str = "fn execution_imbriquee";

/// Lecture sans panique : un fichier absent donne une chaîne vide, ce qui fait
/// échouer l'assertion concernée avec un diagnostic explicite (cause matérielle,
/// jamais une erreur de compilation).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust en préservant les chaînes et les sauts de
/// ligne : l'inspection ne teste que les instructions réelles, pas leur prose
/// (modèle de `tests/w19_no_cycle_lock.rs`).
fn sans_commentaires(source: &str) -> String {
    let mut sortie = String::with_capacity(source.len());
    let mut caracteres = source.chars().peekable();
    let mut en_bloc = false;
    let mut en_ligne = false;
    let mut en_chaine = false;
    let mut echappement = false;

    while let Some(caractere) = caracteres.next() {
        let suivant = caracteres.peek().copied();
        if en_ligne {
            if caractere == '\n' {
                en_ligne = false;
                sortie.push('\n');
            }
            continue;
        }
        if en_bloc {
            if caractere == '*' && suivant == Some('/') {
                caracteres.next();
                en_bloc = false;
            } else if caractere == '\n' {
                sortie.push('\n');
            }
            continue;
        }
        if en_chaine {
            sortie.push(caractere);
            if echappement {
                echappement = false;
            } else if caractere == '\\' {
                echappement = true;
            } else if caractere == '"' {
                en_chaine = false;
            }
            continue;
        }
        if caractere == '/' && suivant == Some('/') {
            en_ligne = true;
            caracteres.next();
            continue;
        }
        if caractere == '/' && suivant == Some('*') {
            en_bloc = true;
            caracteres.next();
            continue;
        }
        if caractere == '"' {
            en_chaine = true;
        }
        sortie.push(caractere);
    }
    sortie
}

/// Extrait une région entre deux marqueurs ; chaîne vide si un marqueur manque.
fn entre(source: &str, debut: &str, fin: &str) -> String {
    if let Some(index) = source.find(debut) {
        let reste = &source[index + debut.len()..];
        if let Some(fin_index) = reste.find(fin) {
            return reste[..fin_index].to_string();
        }
    }
    String::new()
}

/// Compare la structure du code, indépendamment du formatage ou des retours
/// à la ligne introduits par un correctif.
fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Premier argument d'un appel, sur du code compacté : s'arrête à la virgule
/// ou à la parenthèse fermante, sans panique si l'appel est absent.
fn premier_argument(code: &str, appel: &str) -> String {
    if let Some(index) = code.find(appel) {
        let apres = &code[index + appel.len()..];
        let fin = apres.find([',', ')']).unwrap_or(apres.len());
        return apres[..fin].trim().to_string();
    }
    String::new()
}

/// Identifiant nu d'une constante, d'un paramètre ou d'un champ, qu'il soit
/// local, associé (`Self::…`), membre (`self.…`) ou appelé comme une fonction
/// (`…()`).
fn nom_constante(argument: &str) -> String {
    let nu = argument.trim_end_matches(')');
    let apres_colonnes = nu.rsplit("::").next().unwrap_or(nu);
    apres_colonnes
        .rsplit('.')
        .next()
        .unwrap_or(apres_colonnes)
        .trim()
        .to_string()
}

/// Condition d'une structure `while`/`if`, jusqu'à l'accolade ouvrante :
/// accepte un prédicat enrichi, pas seulement une comparaison littérale.
fn condition_jusque_accolade(code: &str, marqueur: &str) -> String {
    if let Some(index) = code.find(marqueur) {
        let apres = &code[index + marqueur.len()..];
        let fin = apres.find('{').unwrap_or(apres.len());
        return apres[..fin].to_string();
    }
    String::new()
}

/// Liste des arguments de chaque occurrence d'un appel, bornage par
/// profondeur de parenthèses, sans panique si l'appel est absent.
fn arguments_appels(code: &str, appel: &str) -> Vec<String> {
    let mut resultat = Vec::new();
    let mut reste = code;
    while let Some(index) = reste.find(appel) {
        let apres = &reste[index + appel.len()..];
        let Some(ouverture) = apres.find('(') else {
            break;
        };
        let suite = &apres[ouverture + 1..];
        let mut profondeur = 1_usize;
        let mut fin = suite.len();
        for (decalage, caractere) in suite.char_indices() {
            if caractere == '(' {
                profondeur = profondeur.saturating_add(1);
            } else if caractere == ')' {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    fin = decalage;
                    break;
                }
            }
        }
        resultat.push(suite[..fin].to_string());
        if fin == suite.len() {
            break;
        }
        reste = &suite[fin.saturating_add(1)..];
    }
    resultat
}

/// Normalise un extrait de code en identifiants majuscules concaténés : la
/// famille de SWI et le nom du chemin sont reconnus sans recopier d'adresse.
fn normalise_identifiants(source: &str) -> String {
    source
        .chars()
        .filter(|caractere| caractere.is_ascii_alphanumeric())
        .flat_map(|caractere| caractere.to_uppercase())
        .collect()
}

/// Une reprise BIOS doit être **nommée** : constante, paramètre ou champ,
/// jamais un littéral, un chiffre de cycle ni une adresse d'ancre.
fn est_reprise_bios(nom: &str) -> bool {
    let haut = nom.to_ascii_uppercase();
    haut.contains("REPRISE")
        && haut.contains("BIOS")
        && nom
            .bytes()
            .all(|octet| octet.is_ascii_alphanumeric() || octet == b'_')
}

/// Sources Rust de `gba-cpu`, relatives à la racine, sans panique : le chemin
/// peut être déclaré dans `exec.rs` ou dans un module voisin.
fn fichiers_cpu(dossier: &std::path::Path, base: &std::path::Path, sortie: &mut Vec<String>) {
    let entrees = match std::fs::read_dir(dossier) {
        Ok(entrees) => entrees,
        Err(_) => return,
    };
    for entree in entrees.flatten() {
        let chemin = entree.path();
        if chemin.is_dir() {
            fichiers_cpu(&chemin, base, sortie);
        } else if chemin
            .extension()
            .is_some_and(|extension| extension == "rs")
        {
            if let Ok(relatif) = chemin.strip_prefix(base) {
                sortie.push(relatif.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

/// Assemble un motif interdit à partir de deux fragments : le motif complet
/// n'existe jamais dans le texte source, seulement en mémoire à l'exécution.
fn assembler(prefixe: &str, suffixe: &str) -> String {
    let mut motif = String::with_capacity(prefixe.len() + suffixe.len());
    motif.push_str(prefixe);
    motif.push_str(suffixe);
    motif
}

/// Garde de non-calage : ni ce contrat ni son évolution ne peuvent recopier
/// une colonne d'oracle, une ancre de score, un décalage plat, un ajustement
/// empirique ni la table de `sio-timing.c`. Les motifs sont assemblés à
/// l'exécution pour que l'auto-vérification s'applique à sa propre source.
fn motifs_interdits() -> Vec<String> {
    [
        assembler("expect", "ed"),
        assembler("ora", "cle"),
        assembler("sco", "re"),
        assembler("ver", "dict"),
        assembler("TOTA", "L"),
        assembler("PC fin", "al"),
        assembler("calibr", "er"),
        assembler("empir", "ique"),
        assembler("OFFSET", "_PLAT"),
        assembler("sio-timing", ".c"),
        assembler("5", "28"),
        assembler("59", "51"),
        assembler("59", "07"),
    ]
    .to_vec()
}

fn assert_sans_motifs(code: &str, motifs: &[String], contexte: &str) {
    let bas = code.to_ascii_lowercase();
    let presents: Vec<&str> = motifs
        .iter()
        .map(String::as_str)
        .filter(|motif| bas.contains(motif))
        .collect();
    assert!(
        presents.is_empty(),
        "{contexte} contient des motifs interdits : {presents:?}"
    );
}

/// Interdit toute adresse littérale longue dans le contrat, sans écrire ici
/// la moindre adresse : la garde détecte la forme, pas une valeur précise.
fn assert_sans_adresse_litterale(code: &str, contexte: &str) {
    let bas = code.to_ascii_lowercase();
    let mut curseur = 0_usize;
    while let Some(position) = bas[curseur..].find("0x") {
        let debut = curseur + position + 2;
        let chiffres = bas[debut..]
            .bytes()
            .take_while(|octet| octet.is_ascii_hexdigit())
            .count();
        assert!(
            chiffres < 4,
            "{contexte} recopie une adresse littérale : le contrat ne porte aucune \
             adresse de PC ni d'ancre"
        );
        curseur = debut;
    }
}

/// Sonde unique — inspection source du **chemin** de retour, puis garde de
/// non-calage. Rouge aujourd'hui sur `enter_irq(pc_retour, …)`.
#[test]
#[ignore = "WIP"]
fn retour_bios_explicite_dans_la_fenetre_irq_sans_calage() {
    let brut = lire(EXEC);
    let code_exec = sans_commentaires(&brut);
    let corps = entre(&code_exec, FONCTION, "\n    fn ");
    let corps_compact = compact(&corps);
    assert!(
        !corps_compact.is_empty(),
        "W28 : fonction {FONCTION} illisible dans {EXEC} — échec sur cause source, \
         compilation intacte"
    );

    // Garde de non-calage — jouée même sur le RED : le diff du contrat porte
    // uniquement la structure du chemin, jamais un chiffre de cycle, une
    // colonne d'oracle, un offset plat ni une ancre chiffrée.
    let source_contrat = sans_commentaires(&lire(CONTRAT));
    assert!(
        !source_contrat.trim().is_empty(),
        "contrat illisible : autovérification impossible"
    );
    assert_sans_motifs(
        &source_contrat,
        &motifs_interdits(),
        "le contrat W28 (chemin de retour BIOS)",
    );
    assert_sans_adresse_litterale(&source_contrat, "le contrat W28 (chemin de retour BIOS)");

    // 1. L'entrée IRQ ne doit plus recevoir le PC de l'appelant ROM.
    assert!(
        !corps_compact.contains("enter_irq(pc_retour"),
        "W28 : l'entrée IRQ reçoit encore le PC appelant ROM (`enter_irq(pc_retour, …)`) : \
         le `subs pc, lr, #4` du stub vise alors l'appelant au lieu de la routine BIOS \
         interrompue, pour les deux familles de SWI ; échec attendu sur ce chemin, \
         aucune valeur chiffrée n'est exigée"
    );

    let argument = premier_argument(&corps_compact, "enter_irq(");
    let identifiant = nom_constante(&argument);
    assert!(
        est_reprise_bios(&identifiant)
            && !argument.contains("pc_retour")
            && !argument.contains("pc_appelant"),
        "l'entrée IRQ doit recevoir un PC de reprise BIOS explicite — constante ou \
         paramètre nommé portant REPRISE et BIOS, distinct du PC appelant ; \
         obtenu : {argument:?}"
    );

    // 2. La condition d'arrêt de la fenêtre porte sur le même chemin BIOS.
    let arret = condition_jusque_accolade(&corps_compact, "while");
    assert!(
        arret.contains("self.registers.pc()")
            && arret.contains(&identifiant)
            && !arret.contains("pc_retour")
            && !arret.contains("pc_appelant"),
        "la condition d'arrêt de la fenêtre doit porter sur le même identifiant de \
         reprise BIOS ({identifiant}), jamais sur le PC appelant ROM"
    );

    // 3. Le repli et la sortie conservent le contrat du PC appelant.
    let repli = condition_jusque_accolade(&corps_compact, "ifself.registers.pc()!=");
    assert!(
        repli.contains(&identifiant) && !repli.contains("pc_retour"),
        "le repli déterministe doit comparer le PC au même identifiant de reprise \
         BIOS ({identifiant}), pas au PC appelant"
    );
    assert!(
        corps_compact.contains("self.set_pc(pc_retour)"),
        "le contrat de sortie de {FONCTION} est inchangé : le PC appelant reste restauré \
         à la fermeture de la fenêtre"
    );

    // 4. Le chemin est nommé et sourcé (GBATEK / hle-bios.s / BIOS officielle),
    //    que ce soit une constante, un paramètre ou une liaison locale.
    let racine = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut noms = Vec::new();
    fichiers_cpu(&racine.join("crates/gba-cpu/src"), &racine, &mut noms);
    let mut definition: Option<(String, String, usize)> = None;
    for nom in noms {
        let source = lire(&nom);
        let lignes: Vec<&str> = source.lines().collect();
        if let Some(index) = lignes.iter().position(|ligne| {
            let ligne_compacte = compact(ligne);
            (ligne_compacte.contains(&format!("{identifiant}:"))
                || ligne_compacte.contains(&format!("let{identifiant}="))
                || ligne_compacte.contains(&format!("letmut{identifiant}=")))
                && !ligne.trim().starts_with("//")
        }) {
            definition = Some((nom, source, index));
            break;
        }
    }
    assert!(
        definition.is_some(),
        "le chemin de reprise BIOS {identifiant} doit être nommé — constante, paramètre \
         ou liaison — dans `crates/gba-cpu/src/`, jamais encodé en dur à l'appel"
    );
    if let Some((nom, source, index)) = definition {
        let lignes: Vec<&str> = source.lines().collect();
        let debut = index.saturating_sub(8);
        let fin = (index + 9).min(lignes.len());
        let voisinage = lignes[debut..fin].join("\n");
        let commentaires: String = lignes
            .iter()
            .filter(|ligne| ligne.trim_start().starts_with("//"))
            .copied()
            .collect::<Vec<_>>()
            .join("\n")
            .to_ascii_lowercase();
        let source_citee = ["gbatek", "hle-bios.s", "bios officielle"]
            .iter()
            .any(|citationsource| commentaires.contains(citationsource));
        assert!(
            voisinage.contains("GBATEK")
                || voisinage.contains("hle-bios.s")
                || voisinage.contains("BIOS officielle")
                || (source_citee && commentaires.contains("reprise")),
            "la déclaration de {identifiant} dans {nom} doit être sourcée par un \
             commentaire GBATEK, hle-bios.s ou BIOS officielle — provenance du chemin, \
             jamais une valeur chiffrée"
        );
    }

    // 5. Site d'appel : deux familles de SWI distinguées, reprise transmise.
    let production = match code_exec.find("#[cfg(test)]") {
        Some(index) => &code_exec[..index],
        None => &code_exec[..],
    };
    let hors_fenetre = production.replace(&format!("{FONCTION}{corps}"), "");
    let sites = normalise_identifiants(&hors_fenetre);
    for famille in ["HALT", "INTRWAIT"] {
        assert!(
            sites.contains(famille),
            "le site d'appel doit distinguer explicitement la famille de SWI {famille} : \
             la reprise BIOS n'est pas la même pour toutes les routines"
        );
    }
    let appels = arguments_appels(&hors_fenetre, "execution_imbriquee");
    assert!(
        appels.iter().any(|arguments| {
            arguments
                .split(',')
                .any(|argument| est_reprise_bios(&nom_constante(argument.trim())))
        }),
        "le site d'appel doit transmettre à `execution_imbriquee` un PC de reprise \
         BIOS nommé, adapté à la famille de SWI, sans valeur chiffrée"
    );

    // 6. Épilogue BIOS pris en charge par la comptabilité dérivée existante.
    let mut sources = Vec::new();
    fichiers_cpu(&racine.join("crates/gba-cpu/src"), &racine, &mut sources);
    let épilogue_nommé = sources.iter().any(|nom| {
        let normalise = normalise_identifiants(&lire(nom));
        normalise.contains("EPILOGUEBIOS") || normalise.contains("BIOSEPILOGUE")
    });
    assert!(
        épilogue_nommé,
        "l'épilogue BIOS doit être pris en charge par un chemin nommé dans \
         `crates/gba-cpu/src/`, jamais laissé hors du HLE"
    );
    let corps_swi = entre(production, "fn exec_swi(", "\n    fn ");
    assert!(
        corps_swi.contains("note_swi(") && corps_swi.contains("refill_retour("),
        "la prise en charge de l'épilogue BIOS doit s'appuyer sur la comptabilité \
         dérivée existante de `exec_swi` (`note_swi`, `refill_retour`), sans valeur \
         de cycle fabriquée"
    );
}
