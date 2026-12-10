//! Contrats TDD — câblage de l'hôte `gba-app` sur le bus vidéo partagé
//! (W14 #1, dette F1 de l'audit final W13).
//!
//! Périmètre `@qa-reviewer`, branche `test/w14-host-render-contracts`. Fichier
//! ajouté **avant** l'implémentation : ses contrats sont restés
//! `#[ignore = "WIP"]` et leur état Rouge a été journalisé dans
//! `/tmp/opencode/w14-host-render-red.log`. Ce journal est historique.
//!
//! Depuis la livraison, les contrats sont armés et verts : l'attribut a déjà
//! été retiré, sans modifier la moindre vérification.
//! Aucune assertion existante n'est modifiée, aucun `#[ignore]` n'est ajouté
//! ailleurs, aucune valeur de la suite de référence n'est recopiée.
//!
//! # Dérivation matérielle (GBATEK / ADR-011, aucune valeur d'oracle)
//!
//! GBATEK « Internal Memory Map » : il existe **une seule** VRAM
//! (`06000000h-06017FFFh`, 96 Ko utiles) et **un seul** `DISPCNT`
//! (`04000000h`). En mode 3 (bits 0-2 de `DISPCNT` = 3), la VRAM contient
//! directement un demi-mot RGB555 par pixel : l'écriture CPU à
//! `06000000h` doit donc devenir le pixel (0, 0) du framebuffer à la
//! frontière HBlank suivante (fin des 960 cycles de HDraw). GBATEK
//! « Bus-Width » : VRAM, palette, OAM et I/O sont des bus 16 bits, l'unité
//! d'observation est le demi-mot aligné sur 2.
//!
//! ADR-011 §2 fixe la séquence : le CPU écrit via `Bus::write*`, puis l'hôte,
//! qui possède simultanément le bus et le PPU, transmet le bus par référence
//! au PPU sur `Event::HBlankStart` (`App::on_event` → `App::on_hblank` →
//! `Ppu::render_scanline_from`), avec `Bus::raw_read16` en lecture pure —
//! sans cycle, sans IRQ, sans copie des régions.
//!
//! # Fait constaté (F1, audit W13 — dette depuis soldée)
//!
//! À l'audit W13, `App::on_event` / `App::on_hblank` existaient mais portaient
//! `#[allow(dead_code)]` et **n'avaient aucun appelant** : le chemin exécuté
//! restait `advance_cycles → rendre_ligne → Ppu::render_scanline` sur le bus
//! vidéo privé `BusVideoLocal`, avec allocation par scanline. Le framebuffer ne
//! reflétait donc jamais une écriture applicative sur le bus partagé. Les
//! contrats structurels ci-dessous mesuraient précisément cette dette ; le
//! contrat comportemental verrouille désormais la sémantique du hook câblé.
//!
//! Aucun code d'émulation n'est ajouté ici : le bus réel `MemoryMap` et le
//! noyau réel `App` (inclus depuis sa source, `gba-app` n'étant pas encore
//! dépendance de test du crate racine) sont les seuls objets manipulés.

#[allow(unreachable_pub, dead_code)]
#[path = "../crates/gba-app/src/lib.rs"]
mod app_stub;

use app_stub::App;
use gba_core::constants::SCREEN_WIDTH;
use gba_core::{Bus, Event};
use gba_mem::MemoryMap;

/// GBATEK `04000000h` — `DISPCNT`.
const DISPCNT: u32 = 0x0400_0000;
/// GBATEK `DISPCNT` bits 0-2 = 3 : mode 3, VRAM RGB555 directe.
const MODE3: u16 = 3;
/// GBATEK `06000000h` — premier demi-mot de VRAM, pixel (0, 0) en mode 3.
const VRAM_PIXEL0: u32 = 0x0600_0000;
/// Couleur RGB555 d'observation (rouge saturé), sans rapport avec un score.
const COULEUR: u16 = 0x7C00;

/// Lit un fichier du dépôt ; absent, il donne une chaîne vide (jamais de
/// panique dans un contrat).
fn lire(relatif: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif))
        .unwrap_or_default()
}

/// Retire les commentaires Rust : les interdits sont cités en documentation,
/// seuls les usages réels du code sont vérifiés.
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

/// Corps d'une définition (`fn x`), borné par les accolades, sans indexation
/// non bornée. Une définition absente donne une chaîne vide : le contrat
/// échoue alors par assertion, pas par panique.
fn corps<'a>(source: &'a str, entete: &str) -> &'a str {
    let Some(debut) = source.find(entete) else {
        return "";
    };
    let Some(accolade) = source[debut..].find('{') else {
        return "";
    };
    let debut_corps = debut + accolade + 1;
    let mut profondeur = 1_usize;
    for (decalage, caractere) in source[debut_corps..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    return &source[debut_corps..debut_corps + decalage];
                }
            }
            _ => {}
        }
    }
    &source[debut_corps..]
}

/// Supprime une définition entière (signature + corps), pour ne rechercher
/// ensuite que des **appelants** et non la déclaration du hook lui-même.
fn sans_definition(source: &str, entete: &str) -> String {
    let Some(debut) = source.find(entete) else {
        return source.to_string();
    };
    let debut_ligne = source[..debut].rfind('\n').map_or(0, |indice| indice + 1);
    let Some(relative_ouvrante) = source[debut..].find('{') else {
        return source.to_string();
    };
    let ouverture = debut + relative_ouvrante;
    let mut profondeur = 0_usize;
    for (decalage, caractere) in source[ouverture..].char_indices() {
        match caractere {
            '{' => profondeur = profondeur.saturating_add(1),
            '}' => {
                profondeur = profondeur.saturating_sub(1);
                if profondeur == 0 {
                    let fin = ouverture + decalage + 1;
                    let mut sortie = String::with_capacity(source.len());
                    sortie.push_str(&source[..debut_ligne]);
                    sortie.push_str(&source[fin..]);
                    return sortie;
                }
            }
            _ => {}
        }
    }
    source.to_string()
}

/// Un appel au chemin bus-backed, avec ou sans turbofish explicite.
fn appele_le_chemin_bus_backed(source: &str) -> bool {
    [
        "on_event(",
        "on_event::<",
        "on_hblank(",
        "on_hblank::<",
        "render_scanline_from(",
        "render_scanline_from::<",
    ]
    .iter()
    .any(|appel| source.contains(appel))
}

/// F1 — le hook d'hôte doit avoir un **appelant** en production. Le noyau et
/// l'adaptateur graphique sont examinés ; les définitions sont retirées pour
/// qu'une déclaration seule ne puisse pas satisfaire le contrat.
#[test]
fn hote_dispatche_hblank_vers_le_hook_bus_backed() {
    let noyau = sans_commentaires(&lire("crates/gba-app/src/lib.rs"));
    let graphique = sans_commentaires(&lire("crates/gba-app/src/gui.rs"));

    let hooks_existent = noyau.contains("fn on_event") && noyau.contains("fn on_hblank");
    assert!(
        hooks_existent,
        "ADR-011 : les hooks App::on_event / App::on_hblank sont le point de dispatch prévu"
    );

    let sans_hooks = sans_definition(&noyau, "fn on_event");
    let sans_hooks = sans_definition(&sans_hooks, "fn on_hblank");
    assert!(
        appele_le_chemin_bus_backed(&sans_hooks) || appele_le_chemin_bus_backed(&graphique),
        "F1 : App::on_event / App::on_hblank / Ppu::render_scanline_from n'ont aucun appelant \
         dans le chemin de production — sur Event::HBlankStart l'hôte doit transmettre le bus \
         partagé au PPU (ADR-011 §2)"
    );
}

/// Le chemin de rendu exécuté par l'hôte ne doit plus composer depuis le bus
/// vidéo privé du PPU, ni allouer une ligne par scanline. Il doit passer par
/// le hook bus-backed (ou directement par `render_scanline_from`).
#[test]
fn rendu_production_utilise_le_bus_partage_pas_le_bus_prive() {
    let noyau = sans_commentaires(&lire("crates/gba-app/src/lib.rs"));
    let avance = corps(&noyau, "fn advance_cycles");
    let ligne = corps(&noyau, "fn rendre_ligne");

    let chemin = format!("{avance}\n{ligne}");
    assert!(
        appele_le_chemin_bus_backed(&chemin) || chemin.contains("raw_read16("),
        "ADR-011 : la boucle de production (advance_cycles / rendre_ligne) doit rendre depuis \
         le bus partagé via le hook HBlank ou render_scanline_from"
    );
    assert!(
        !avance.contains("render_scanline(") && !ligne.contains("render_scanline("),
        "F1 : le rendu de production appelle encore Ppu::render_scanline sur le bus vidéo privé \
         (BusVideoLocal) — une écriture CPU sur le bus partagé reste invisible du framebuffer"
    );
}

/// Contrat comportemental du hook une fois câblé : une écriture CPU en VRAM
/// mode 3 est visible au pixel (0, 0) après `Event::HBlankStart`, et
/// l'observation par emprunt `&bus` reste pure (aucun cycle, aucun effet de
/// bord matériel). Les deux points sont dérivés de GBATEK / ADR-011.
#[test]
fn ecriture_cpu_sur_bus_est_visible_dans_le_framebuffer() {
    let mut bus = MemoryMap::new();
    bus.write16(DISPCNT, MODE3);
    bus.write16(VRAM_PIXEL0, COULEUR);

    let avant_dispcnt = bus.raw_read16(DISPCNT);
    let avant_pixel = bus.raw_read16(VRAM_PIXEL0);

    let mut app = App::new();
    assert_eq!(
        app.framebuffer().len(),
        usize::from(SCREEN_WIDTH) * 160,
        "GBATEK : framebuffer pré-alloué de 240 × 160 demi-mots RGB555"
    );

    app.on_event(Event::HBlankStart, &bus);

    assert_eq!(
        app.framebuffer().first().copied().unwrap_or_default(),
        COULEUR,
        "GBATEK mode 3 : DISPCNT=3 et VRAM[06000000h] écrits par le CPU doivent donner \
         le pixel (0, 0) du framebuffer à la frontière HBlank (ADR-011)"
    );
    assert_eq!(
        bus.raw_read16(DISPCNT),
        avant_dispcnt,
        "ADR-011 : le rendu par &bus ne modifie pas DISPCNT"
    );
    assert_eq!(
        bus.raw_read16(VRAM_PIXEL0),
        avant_pixel,
        "ADR-011 : l'observation du PPU n'avance ni le bus ni la VRAM"
    );
}
