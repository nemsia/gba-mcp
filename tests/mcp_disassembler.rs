//! Contrats TDD — désassembleur live ARM/Thumb (S4-02, vague W3).
//!
//! Périmètre `@qa-reviewer`. Les encodages retenus sont ceux déjà vérifiés
//! par `tests/cpu_decode_arm.rs` et `tests/cpu_decode_thumb.rs` contre le
//! décodeur pur de `gba-cpu` : `0xE3A00042`, `0xE7910002`, `0xE92D4FF0`,
//! `0x46C0` et `0x4770`. Le désassemblage doit rester une fonction pure et
//! totale, sans horloge système, sans état global et sans réseau.
//!
//! Contrats rédigés avant implémentation, ils sont restés `#[ignore = "WIP"]`
//! jusqu'à la branche `feat/mcp-disassembler` : seul le retrait de l'attribut
//! était alors autorisé.
//!
//! Depuis la livraison, les contrats sont armés et verts : l'attribut a déjà
//! été retiré, sans modifier la moindre vérification.

use gba_mcp::{disassemble_arm, disassemble_thumb};

/// Compare les mnémoniques indépendamment de la casse, des espaces et des
/// virgules : la forme exacte de la ponctuation n'est pas une spécification
/// matérielle, mais le mnémonique, les registres et les immédiats le sont.
fn compacte(texte: &str) -> String {
    texte
        .to_lowercase()
        .chars()
        .filter(|caractere| !caractere.is_whitespace() && *caractere != ',')
        .collect()
}

fn contient(texte: &str, motif: &str) -> bool {
    compacte(texte).contains(&compacte(motif))
}

fn premier_mot(texte: &str) -> String {
    texte
        .trim()
        .to_lowercase()
        .split(|caractere: char| caractere.is_whitespace() || caractere == ',')
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires : les interdits sont souvent cités en commentaire
/// pour être documentés, seuls les usages réels doivent être vérifiés.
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

#[test]
fn mcp_arm_mov_immediat() {
    let sortie = disassemble_arm(0xE3A0_0042);
    assert_eq!(
        u8::from(contient(&sortie, "mov r0, #0x42")),
        1,
        "0xE3A00042 doit donner mov r0, #0x42 (obtenu : {sortie})"
    );
}

#[test]
fn mcp_arm_ldr_offset_registre() {
    let sortie = disassemble_arm(0xE791_0002);
    assert_eq!(
        u8::from(contient(&sortie, "ldr r0, [r1, r2]")),
        1,
        "0xE7910002 doit donner ldr r0, [r1, r2] (obtenu : {sortie})"
    );
}

#[test]
fn mcp_arm_push() {
    let sortie = disassemble_arm(0xE92D_4FF0);
    assert_eq!(
        premier_mot(&sortie),
        "push",
        "0xE92D4FF0 (STMDB r13!, ...) doit donner le mnémonique push (obtenu : {sortie})"
    );
}

#[test]
fn mcp_thumb_mov_registre_haut() {
    let sortie = disassemble_thumb(0x46C0);
    assert_eq!(
        u8::from(contient(&sortie, "mov r8, r8")),
        1,
        "0x46C0 doit donner mov r8, r8 (obtenu : {sortie})"
    );
}

#[test]
fn mcp_thumb_branch_exchange() {
    let sortie = disassemble_thumb(0x4770);
    assert_eq!(
        u8::from(contient(&sortie, "bx lr")),
        1,
        "0x4770 doit donner bx lr (obtenu : {sortie})"
    );
}

#[test]
fn mcp_totalite_et_purete() {
    // 0xFFFF_FFFF (condition NV) et 0xFFFF (Thumb non décodé) sont des
    // encodages indéfinis : la désassemblage doit rester total et déterministe.
    for (arm, thumb) in [(0xFFFF_FFFF_u32, 0xFFFF_u16), (0x012F_FF30, 0xF800)] {
        let arm_1 = disassemble_arm(arm);
        let arm_2 = disassemble_arm(arm);
        let thumb_1 = disassemble_thumb(thumb);
        let thumb_2 = disassemble_thumb(thumb);

        assert_eq!(
            arm_1, arm_2,
            "deux appels ARM sur {arm:#010x} doivent donner la même chaîne"
        );
        assert_eq!(
            thumb_1, thumb_2,
            "deux appels Thumb sur {thumb:#06x} doivent donner la même chaîne"
        );
        assert_eq!(
            u8::from(!arm_1.is_empty() && !thumb_1.is_empty()),
            1,
            "un encodage indéfini doit renvoyer une chaîne non vide, sans panique"
        );
    }

    // Une fonction pure n'est pas une fonction constante : deux encodages
    // distincts doivent produire deux désassemblages distincts.
    assert_ne!(
        disassemble_arm(0xE3A0_0042),
        disassemble_arm(0xE3A0_0043),
        "le désassembleur ARM doit refléter l'immédiat de l'encodage"
    );
    assert_ne!(
        disassemble_thumb(0x46C0),
        disassemble_thumb(0x4770),
        "le désassembleur Thumb doit distinguer MOV et BX"
    );
}

#[test]
fn mcp_garde_purete_sans_etat_ni_reseau() {
    let code = sans_commentaires(&lire("crates/gba-mcp/src/lib.rs"));
    for interdit in [
        ".unwrap(",
        ".expect(",
        "panic!",
        "std::time::Instant",
        "Instant::now",
        "SystemTime",
        "rand::",
        "static mut",
        "thread_local!",
        "std::net",
        "TcpStream",
        "UdpSocket",
        "reqwest",
        "unsafe",
    ] {
        assert_eq!(
            u8::from(code.contains(interdit)),
            0,
            "gba-mcp ne doit pas introduire {interdit} dans le chemin de désassemblage"
        );
    }
    assert_eq!(
        u8::from(code.contains("decode_arm") && code.contains("decode_thumb")),
        1,
        "le désassembleur doit déléguer au décodeur pur de gba-cpu, source de vérité"
    );
}
