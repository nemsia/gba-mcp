//! Contrat TDD WIP — structure sourcée de l'épilogue BIOS après la fenêtre IRQ.
//!
//! Périmètre `@qa-reviewer` : ce seul fichier, nouveau. Aucune assertion
//! existante n'est modifiée, aucun marqueur d'ignoration existant n'est retiré :
//! la sonde ci-dessous porte le seul marqueur ajouté.
//!
//! Le contrat verrouille des noms et leur provenance (GBATEK, hle-bios.s,
//! BIOS épinglée), ainsi que la place d'un terme distinct dans la comptabilité
//! du SWI. Il ne porte aucune valeur chiffrée : ni durée dérivée, ni somme
//! attendue, ni décompte d'instructions, ni ancrage de résultat, ni nom de
//! suite de référence. Les motifs de la garde sont assemblés à l'exécution
//! pour que l'auto-vérification s'applique à sa propre source.
//!
//! Journal attendu : la cible dédiée échoue sur l'absence des identifiants
//! d'épilogue ; sans l'option des sondes, elle rend zéro réussi et une sonde
//! ignorée.

const EXEC: &str = "crates/gba-cpu/src/exec.rs";
const SWI: &str = "fn exec_swi";
const IMBRIQUEE: &str = "fn execution_imbriquee";
const REPLI: &str = "fn refill_retour";

/// Lecture sans panique : un fichier absent donne une chaîne vide, ce qui fait
/// échouer l'assertion concernée avec un diagnostic explicite (cause matérielle,
/// jamais une erreur de compilation).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust en préservant les chaînes et les sauts de
/// ligne : l'inspection ne teste que les instructions réelles, pas leur prose.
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

/// Compare la structure du code, indépendamment du formatage ou des retours
/// à la ligne introduits par un correctif.
fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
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

/// Identifiants nus d'un extrait : la famille et le rôle sont reconnus sans
/// recopier d'adresse ni de durée.
fn identifiants(source: &str) -> Vec<String> {
    let mut resultat = Vec::new();
    let mut courant = String::new();
    for caractere in source.chars() {
        if caractere.is_ascii_alphanumeric() || caractere == '_' {
            courant.push(caractere);
        } else if !courant.is_empty() {
            resultat.push(std::mem::take(&mut courant));
        }
    }
    if !courant.is_empty() {
        resultat.push(courant);
    }
    resultat
}

/// Un terme d'épilogue BIOS doit être **nommé** : identifiant portant les deux
/// marqueurs, jamais un littéral ni une valeur chiffrée à l'appel.
fn est_epilogue_bios(nom: &str) -> bool {
    let haut = nom.to_ascii_uppercase();
    haut.contains("EPILOGUE")
        && haut.contains("BIOS")
        && nom
            .bytes()
            .all(|octet| octet.is_ascii_alphanumeric() || octet == b'_')
}

/// Un identifiant porte-t-il le seul marqueur d'épilogue ?
fn est_epilogue(nom: &str) -> bool {
    nom.to_ascii_uppercase().contains("EPILOGUE")
}

/// Un voisinage de déclaration cite-t-il une provenance matérielle ? Le
/// contrat n'impose aucun chiffre, seulement la chaîne de source.
fn declaration_soursee(brut: &str, identifiant: &str) -> bool {
    let lignes: Vec<&str> = brut.lines().collect();
    let Some(index) = lignes.iter().position(|ligne| {
        ligne.contains(identifiant)
            && (ligne.contains("const ") || ligne.contains("let ") || ligne.contains("fn "))
    }) else {
        return false;
    };
    let commentaires: String = lignes[..index]
        .iter()
        .rev()
        .take_while(|ligne| ligne.trim().is_empty() || ligne.trim_start().starts_with("//"))
        .copied()
        .collect::<Vec<_>>()
        .join("\n")
        .to_ascii_lowercase();
    [
        "gbatek",
        "hle-bios.s",
        "bios officielle",
        "bios épinglée",
        "bios epinglee",
    ]
    .iter()
    .any(|marqueur| commentaires.contains(marqueur))
}

/// Assemble un motif interdit à partir de deux fragments : le motif complet
/// n'existe jamais dans la source, seulement en mémoire à l'exécution.
fn assembler(prefixe: &str, suffixe: &str) -> String {
    let mut motif = String::with_capacity(prefixe.len() + suffixe.len());
    motif.push_str(prefixe);
    motif.push_str(suffixe);
    motif
}

/// Vocabulaire proscrit : colonne d'oracle, ancrage de résultat, décalage
/// plat, ajustement empirique, nom de suite. Aucune valeur dérivée n'est
/// saisie ici, pas même découpée en fragments.
fn motifs_interdits() -> Vec<String> {
    [
        assembler("expect", "ed"),
        assembler("ora", "cle"),
        assembler("sco", "re"),
        assembler("ver", "dict"),
        assembler("TOTA", "L"),
        assembler("off", "set"),
        assembler("calibr", "er"),
        assembler("empir", "ique"),
        assembler("anc", "re"),
        assembler("comp", "teur"),
        assembler("armwres", "tler"),
        assembler("ref_", "mgba"),
        assembler("GBA_REF_", "ROMS"),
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
    println!("motifs_interdits_presents = {presents:?}");
    assert!(
        presents.is_empty(),
        "{contexte} contient des motifs interdits : {presents:?}"
    );
}

/// Interdit tout chiffre dans le contrat : aucune durée, somme, adresse,
/// ancrage ou décompte ne peut y être recopié, même déguisé.
fn assert_sans_chiffres(code: &str, contexte: &str) {
    let presents: Vec<char> = code.chars().filter(|c| c.is_ascii_digit()).collect();
    assert!(
        presents.is_empty(),
        "{contexte} contient des chiffres : {presents:?}"
    );
}

/// Vérifie une famille nommée : un identifiant portant les deux marqueurs,
/// déclaré dans la source et sourcé par une provenance matérielle.
fn verifie_famille(famille: &str, predicat: impl Fn(&str) -> bool, noms: &[String], brut: &str) {
    let trouve = noms
        .iter()
        .any(|nom| est_epilogue_bios(nom) && predicat(nom) && declaration_soursee(brut, nom));
    assert!(
        trouve,
        "WIP : la famille {famille} doit fournir un identifiant portant EPILOGUE et \
         BIOS, déclaré dans {EXEC} et sourcé par un commentaire GBATEK, hle-bios.s \
         ou BIOS épinglée ; aucun identifiant de cette famille n'est déclaré"
    );
}

/// Arguments des ajouts à la somme du SWI, bornés sans panique.
fn arguments_addition(somme: &str) -> Vec<String> {
    let marqueur = ".saturating_add(";
    let mut resultat = Vec::new();
    let mut reste = somme;
    while let Some(index) = reste.find(marqueur) {
        let apres = &reste[index + marqueur.len()..];
        let fin = apres.find(')').unwrap_or(apres.len());
        resultat.push(apres[..fin].to_string());
        reste = &apres[fin.min(apres.len())..];
    }
    resultat
}

/// Aucune affectation de la quantité ne doit faire référence à un terme
/// d'épilogue : c'est la borne de non-double-comptage.
fn affectation_sans_epilogue(identifiant: &str, code: &str, contexte: &str) {
    let motif = format!("{identifiant}=");
    let mut reste = code;
    while let Some(index) = reste.find(&motif) {
        let avant = reste[..index].chars().last();
        let apres = reste[index + motif.len()..].chars().next();
        let est_affectation =
            !matches!(avant, Some('=') | Some('!') | Some('<') | Some('>')) && apres != Some('=');
        if est_affectation {
            let fin = reste[index..].find(';').unwrap_or(reste.len() - index);
            let instruction = &reste[index..index + fin];
            assert!(
                !identifiants(instruction)
                    .iter()
                    .any(|nom| est_epilogue(nom)),
                "WIP : l'affectation de {contexte} ne doit recevoir aucun terme \
                 d'épilogue ; sinon le retour serait compté deux fois"
            );
        }
        reste = &reste[index + motif.len()..];
    }
}

/// Aucune instruction nommant la quantité ne doit faire référence à un terme
/// d'épilogue (cas des effets de bord sans affectation).
fn instruction_sans_epilogue(marqueur: &str, code: &str, contexte: &str) {
    let mut reste = code;
    while let Some(index) = reste.find(marqueur) {
        let fin = reste[index..].find(';').unwrap_or(reste.len() - index);
        let instruction = &reste[index..index + fin];
        assert!(
            !identifiants(instruction)
                .iter()
                .any(|nom| est_epilogue(nom)),
            "WIP : l'instruction {contexte} ne doit recevoir aucun terme d'épilogue"
        );
        reste = &reste[index + marqueur.len()..];
    }
}

/// Sonde unique — inspection de la structure de l'épilogue BIOS. Rouge sur le
/// code livré : aucun identifiant d'épilogue n'y est déclaré.
#[test]
#[ignore = "WIP"]
fn structure_epilogue_bios_sans_valeur_chiffree() {
    // Garde de non-calage — jouée en premier, y compris sur le RED.
    let source_contrat = sans_commentaires(&lire(file!()));
    assert!(
        !source_contrat.trim().is_empty(),
        "contrat illisible : autovérification impossible"
    );
    assert_sans_motifs(
        &source_contrat,
        &motifs_interdits(),
        "le contrat d'épilogue BIOS",
    );
    assert_sans_chiffres(&source_contrat, "le contrat d'épilogue BIOS");

    let brut = lire(EXEC);
    let code_exec = sans_commentaires(&brut);
    let noms = identifiants(&code_exec);

    // 1. Les trois familles sont nommées, déclarées et sourcées.
    verifie_famille(
        "file commune",
        |nom| nom.to_ascii_uppercase().contains("COMMUNE"),
        &noms,
        &brut,
    );
    verifie_famille(
        "Halt",
        |nom| nom.to_ascii_uppercase().contains("HALT"),
        &noms,
        &brut,
    );
    verifie_famille(
        "IntrWait",
        |nom| {
            let haut = nom.to_ascii_uppercase();
            haut.contains("INTR") && haut.contains("WAIT")
        },
        &noms,
        &brut,
    );

    // 2. La fermeture de fenêtre reste explicite ; un terme distinct
    //    d'épilogue alimente la somme du SWI après cette clôture (dont
    //    `note_swi` constate l'ordre dans la source livrée).
    let corps_imbriquee = entre(&code_exec, IMBRIQUEE, "\n    fn ");
    assert!(
        corps_imbriquee.contains("exit_nested_execution()"),
        "WIP : la fermeture de la fenêtre IRQ doit rester explicite dans \
         `execution_imbriquee` (`exit_nested_execution`)"
    );
    let corps_swi = entre(&code_exec, SWI, "\n    fn ");
    assert!(!corps_swi.is_empty(), "WIP : {SWI} illisible dans {EXEC}");
    let apres_cloture = match corps_swi.find("note_swi(") {
        Some(index) => &corps_swi[index..],
        None => "",
    };
    assert!(
        !apres_cloture.is_empty(),
        "WIP : `note_swi` doit rester en fin de corps, après la fermeture de la fenêtre"
    );
    let somme = match apres_cloture.find("CYCLES_PER_INSTRUCTION") {
        Some(index) => &apres_cloture[index..],
        None => "",
    };
    assert!(
        !somme.is_empty(),
        "WIP : la somme retournée par {SWI} est illisible"
    );
    let somme_compacte = compact(somme);
    assert!(
        arguments_addition(&somme_compacte)
            .iter()
            .any(|argument| identifiants(argument).iter().any(|nom| est_epilogue(nom))),
        "WIP : un terme distinct d'épilogue doit être ajouté à la somme du SWI \
         après la fermeture de la fenêtre IRQ, jamais confondu avec les termes \
         d'entrée ou de retour déjà dérivés"
    );

    // 3. Les quantités déjà portées ne reçoivent pas l'épilogue.
    let compact_exec = compact(&code_exec);
    affectation_sans_epilogue("fixe", &compact_exec, "`fixe`");
    affectation_sans_epilogue("refill_retour", &compact_exec, "`refill_retour`");
    let corps_repli = entre(&code_exec, REPLI, "\n    fn ");
    assert!(
        !corps_repli.is_empty()
            && !identifiants(&corps_repli)
                .iter()
                .any(|nom| est_epilogue(nom)),
        "WIP : le calcul de `refill_retour` ne doit pas recevoir l'épilogue"
    );
    instruction_sans_epilogue("note_swi(", &compact_exec, "`note_swi`");
}
