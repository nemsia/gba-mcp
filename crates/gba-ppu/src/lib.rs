//! `gba-ppu` — Unité de rendu (*Picture Processing Unit*).
//!
//! # Périmètre (`@dev-media`)
//!
//! - Rendu **par scanline** : à la fin des 960 cycles de dessin (`HDraw`),
//!   production d'un tampon de 240 pixels RGB555 puis déclenchement de
//!   l'événement `HBlank` sur le `Scheduler` ;
//! - Modes 0 à 2 (tuiles + affine/rotation-zoom), Modes 3 à 5 (bitmap) ;
//! - 128 sprites (OAM), fenêtres WIN0/WIN1 et *alpha blending* ;
//! - Registres `DISPCNT`, `BGxCNT`, `WININ`/`WINOUT`, `BLDCNT`/`BLDALPHA`.
//!
//! # Invariants techniques
//!
//! - **Zéro allocation** dans les fonctions appelées à chaque scanline :
//!   les tampons de travail sont pré-alloués dans la structure d'état ;
//! - Toute structure d'état dérive `Serialize` + `Deserialize` (mode Time-Travel).
//!
//! # État d'avancement
//!
//! Le rendu bitmap **mode 3** est implémenté (S3-01) : `render_scanline` lit
//! la VRAM en demi-mots RGB555 little-endian et alimente le framebuffer
//! pré-alloué. Le rendu **mode 0** est implémenté (S3-02) : carte textuelle
//! 32×32, tuiles 4bpp/8bpp et RAM de palette RGB555 (GBATEK). Les modes 1-2
//! (affine), 4-5 (bitmap), les sprites, les fenêtres et le blending restent à
//! implémenter.
//!
//! Amorce d'API, implémentation par le ticket S3-03 : la RAM OAM et le
//! registre `DISPCNT` sont conservés dans l'état (`oam`, `oam_mut`,
//! `set_dispcnt`, `dispcnt`) sans aucun compositing dans `render_scanline`.

use gba_core::constants::{SCREEN_HEIGHT, SCREEN_WIDTH};

/// Lit un octet de mémoire vidéo ; une adresse hors limites donne zéro afin
/// qu'aucune scanline ne puisse paniquer (accès toujours borné).
fn octet(memoire: &[u8], adresse: usize) -> u8 {
    match memoire.get(adresse) {
        Some(&valeur) => valeur,
        None => 0,
    }
}

/// Lit un demi-mot little-endian (octet faible puis octet fort) : format natif
/// de la VRAM et de la RAM de palette sur GBA (GBATEK, « Data Format »).
fn demi_mot(memoire: &[u8], adresse: usize) -> u16 {
    u16::from(octet(memoire, adresse)) | (u16::from(octet(memoire, adresse + 1)) << 8)
}

/// État du PPU : mémoire vidéo (96 Ko) et tampon de l'écran en RGB555.
///
/// Structure sérialisable pour le mode Time-Travel ; le framebuffer est
/// pré-alloué à la construction afin d'éviter toute allocation par scanline.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Ppu {
    vram: Vec<u8>,
    framebuffer: Vec<u16>,
    /// Mode de rendu issu de `DISPCNT` (bits 0-2, 3 au reset GBATEK).
    #[serde(default)]
    mode: u8,
    /// Registre `BG0CNT` (base de tuiles, base de carte, profondeur, taille).
    #[serde(default)]
    bg0_cnt: u16,
    /// Défilement horizontal `BG0HOFS` (bits 0-8, 0-511 dots).
    #[serde(default)]
    bg0_x: u16,
    /// Défilement vertical `BG0VOFS` (bits 0-8, 0-511 dots).
    #[serde(default)]
    bg0_y: u16,
    /// RAM de palette (1 Ko = 512 demi-mots RGB555, 256 BG + 256 OBJ).
    #[serde(default)]
    palette: Vec<u8>,
    /// Amorce d'API, implémentation par le ticket S3-03 : RAM OAM pré-allouée
    /// (1 Ko = 128 entrées × 8 octets), ignorée par le rendu actuel.
    #[serde(default)]
    oam: Vec<u8>,
    /// Amorce d'API, implémentation par le ticket S3-03 : registre `DISPCNT`
    /// conservé dans l'état (bit 12 = activation OAM), sans effet sur le rendu.
    #[serde(default)]
    dispcnt: u16,
}

impl Default for Ppu {
    fn default() -> Self {
        Self {
            vram: vec![0u8; 0x18000],
            framebuffer: vec![0u16; usize::from(SCREEN_WIDTH) * usize::from(SCREEN_HEIGHT)],
            mode: 3,
            bg0_cnt: 0,
            bg0_x: 0,
            bg0_y: 0,
            palette: vec![0u8; 1024],
            oam: vec![0u8; 128 * 8],
            dispcnt: 3,
        }
    }
}

impl Ppu {
    /// Mémoire vidéo complète (`[0x0600_0000, 0x0601_8000)`).
    pub fn vram(&self) -> &[u8] {
        &self.vram
    }

    /// Accès mutable à la mémoire vidéo (écriture des Registres et des tuiles).
    pub fn vram_mut(&mut self) -> &mut [u8] {
        &mut self.vram
    }

    /// Sélectionne le mode de rendu (registre `DISPCNT`, bits 0-2).
    ///
    /// La valeur est conservée dans l'état ; seul le rendu de la scanline
    /// suivante en tient compte, sans toucher au framebuffer (GBATEK).
    pub fn set_mode(&mut self, mode: u8) {
        self.mode = mode;
    }

    /// Restitue le mode issu de `DISPCNT` conservé dans l'état.
    pub fn mode(&self) -> u8 {
        self.mode
    }

    /// Stocke le registre `BG0CNT` : base de tuiles (bits 2-3, pas de 16 Ko),
    /// base de carte (bits 8-12, pas de 2 Ko), profondeur (bit 7) et taille
    /// (bits 14-15) — voir GBATEK, « LCD I/O BG Control ».
    pub fn set_bg0_control(&mut self, value: u16) {
        self.bg0_cnt = value;
    }

    /// Stocke le défilement `BG0HOFS` / `BG0VOFS` : coins haut-gauche de la
    /// couche BG0 en dots (bits 0-8, GBATEK « LCD I/O BG Scrolling »).
    pub fn set_bg0_offset(&mut self, x: u16, y: u16) {
        self.bg0_x = x;
        self.bg0_y = y;
    }

    /// RAM de palette (1 Ko = 512 demi-mots RGB555 little-endian).
    pub fn palette(&self) -> &[u8] {
        &self.palette
    }

    /// Accès mutable à la RAM de palette (1 Ko : 256 couleurs BG + 256 OBJ).
    pub fn palette_mut(&mut self) -> &mut [u8] {
        &mut self.palette
    }

    /// Amorce d'API, implémentation par le ticket S3-03 : RAM OAM complète
    /// (1 Ko = 128 entrées × 8 octets), pré-allouée à la construction.
    pub fn oam(&self) -> &[u8] {
        &self.oam
    }

    /// Amorce d'API, implémentation par le ticket S3-03 : accès mutable à la
    /// RAM OAM pour y écrire les attributs des sprites (aucun compositing).
    pub fn oam_mut(&mut self) -> &mut [u8] {
        &mut self.oam
    }

    /// Amorce d'API, implémentation par le ticket S3-03 : conserve le registre
    /// `DISPCNT` (bit 12 = activation OAM) sans modifier le rendu.
    pub fn set_dispcnt(&mut self, value: u16) {
        self.dispcnt = value;
    }

    /// Amorce d'API, implémentation par le ticket S3-03 : restitue le registre
    /// `DISPCNT` conservé dans l'état.
    pub fn dispcnt(&self) -> u16 {
        self.dispcnt
    }

    /// Rend la ligne `y` et renvoie ses `SCREEN_WIDTH` demi-mots RGB555.
    ///
    /// En mode 3, chaque pixel est lu en VRAM à l'octet
    /// `2 * (y * SCREEN_WIDTH + x)` sous forme little-endian, sans conversion
    /// de couleur. En mode 0, la couche BG0 est échantillonnée dans sa carte de
    /// tuiles puis indexée dans la RAM de palette (voir `rendre_mode0`).
    /// La ligne est ensuite écrite dans le framebuffer pré-alloué. Une ligne
    /// hors écran (`y >= SCREEN_HEIGHT`) renvoie des zéros sans y toucher.
    pub fn render_scanline(&mut self, y: u16) -> Vec<u16> {
        let width = usize::from(SCREEN_WIDTH);
        let mut line = vec![0u16; width];

        if y >= SCREEN_HEIGHT {
            return line;
        }

        let row_start = usize::from(y) * width;

        if self.mode == 0 {
            self.rendre_mode0(y, &mut line);
        } else {
            for (x, pixel) in line.iter_mut().enumerate() {
                let offset = 2 * (row_start + x);
                *pixel = demi_mot(&self.vram, offset);
            }
        }

        for (x, pixel) in line.iter().enumerate() {
            if let Some(slot) = self.framebuffer.get_mut(row_start + x) {
                *slot = *pixel;
            }
        }

        line
    }

    /// Échantillonne la couche BG0 en mode 0 (GBATEK, « LCD VRAM BG Screen
    /// Data Format ») dans le tampon `line` déjà alloué par `render_scanline`.
    ///
    /// `BG0CNT` donne la base des tuiles (pas de 16 Ko), la base de la carte
    /// (pas de 2 Ko), la profondeur (bit 7) et la taille (bits 14-15). Une
    /// entrée de carte little-endian porte le numéro de tuile (bits 0-9), les
    /// retournements (bits 10-11) et la banque de palette 16 couleurs (bits
    /// 12-15). En 4bpp, chaque octet de tuile porte deux dots : nibble bas à
    /// gauche, nibble haut à droite — l'ordre matériel GBATEK. L'index 0 est
    /// transparent et laisse voir la couleur de fond, entrée 0 de la palette.
    /// Aucune allocation : tous les accès sont bornés et les couleurs lues en
    /// place dans la RAM de palette (demi-mots little-endian).
    fn rendre_mode0(&self, y: u16, line: &mut [u16]) {
        let base_tuiles = usize::from((self.bg0_cnt >> 2) & 0x03) * 0x4000;
        let base_carte = usize::from((self.bg0_cnt >> 8) & 0x1F) * 0x0800;
        let palette_256 = (self.bg0_cnt & 0x0080) != 0;
        let (largeur, hauteur) = match (self.bg0_cnt >> 14) & 0x03 {
            0 => (32usize, 32usize),
            1 => (64, 32),
            2 => (32, 64),
            _ => (64, 64),
        };

        let x_depart = usize::from(self.bg0_x) & 0x01FF;
        let y_carte = (usize::from(y) + (usize::from(self.bg0_y) & 0x01FF)) % (hauteur * 8);
        let tuile_y = y_carte / 8;
        let rangee = y_carte % 8;
        let fond = demi_mot(&self.palette, 0);

        for (x, pixel) in line.iter_mut().enumerate() {
            let x_carte = (x + x_depart) % (largeur * 8);
            let tuile_x = x_carte / 8;
            let mut colonne = x_carte % 8;
            let mut ligne_tuile = rangee;

            // Blocs SC0-SC3 de la carte textuelle (GBATEK) : SC1 à +2 Ko,
            // SC2 à +4 Ko, SC3 à +6 Ko.
            let bloc = (tuile_y / 32) * 2 + tuile_x / 32;
            let entree = base_carte + bloc * 0x0800 + 2 * ((tuile_y % 32) * 32 + (tuile_x % 32));
            let attributs = demi_mot(&self.vram, entree);
            let numero_tuile = usize::from(attributs & 0x03FF);
            let banque = usize::from((attributs >> 12) & 0x0F);

            if (attributs & 0x0400) != 0 {
                colonne = 7 - colonne;
            }
            if (attributs & 0x0800) != 0 {
                ligne_tuile = 7 - ligne_tuile;
            }

            let index = if palette_256 {
                usize::from(octet(
                    &self.vram,
                    base_tuiles + numero_tuile * 64 + ligne_tuile * 8 + colonne,
                ))
            } else {
                let octet_tuile = octet(
                    &self.vram,
                    base_tuiles + numero_tuile * 32 + ligne_tuile * 4 + colonne / 2,
                );
                let nibble = if (colonne & 1) == 0 {
                    octet_tuile & 0x0F
                } else {
                    octet_tuile >> 4
                };
                usize::from(nibble)
            };

            *pixel = if index == 0 {
                fond
            } else if palette_256 {
                demi_mot(&self.palette, 2 * index)
            } else {
                demi_mot(&self.palette, 2 * (16 * banque + index))
            };
        }
    }

    /// Tampon de l'écran complet, `SCREEN_WIDTH * SCREEN_HEIGHT` demi-mots.
    pub fn framebuffer(&self) -> &[u16] {
        &self.framebuffer
    }
}
