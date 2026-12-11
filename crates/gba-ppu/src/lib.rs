//! `gba-ppu` — Unité de rendu (*Picture Processing Unit*).
//!
//! # Périmètre (`@dev-media`)
//!
//! - Rendu **par scanline** : à la fin des 960 cycles de dessin (`HDraw`),
//!   production d'un tampon de 240 pixels RGB555 puis déclenchement de
//!   l'événement `HBlank` sur le `Scheduler` (émission par le bus, ADR-004) ;
//! - Modes 0 à 2 (tuiles + affine/rotation-zoom), Modes 3 à 5 (bitmap) ;
//! - 128 sprites (OAM), fenêtres WIN0/WIN1 et *alpha blending* ;
//! - Registres `DISPCNT`, `BGxCNT`, `WININ`/`WINOUT`, `BLDCNT`/`BLDALPHA`.
//!
//! # Invariants techniques
//!
//! - **Zéro allocation** dans les fonctions appelées à chaque scanline :
//!   le framebuffer est pré-alloué dans la structure d'état et la ligne du
//!   chemin bus-backed est un tableau sur la pile ;
//! - Toute structure d'état dérive `Serialize` + `Deserialize` (mode Time-Travel) ;
//! - ADR-011 : la vidéo est **observée sur le bus** par
//!   [`PpuGenerique::render_scanline_from`] via `Bus::raw_read16`, jamais via
//!   `Bus::read16` (waitstates, IRQ, timers et open bus interdits).
//!
//! # État d'avancement
//!
//! Le rendu bitmap **mode 3** est implémenté (S3-01) : la VRAM est lue en
//! demi-mots RGB555 little-endian et alimente le framebuffer pré-alloué. Le
//! rendu **mode 0** est implémenté (S3-02) : carte textuelle 32×32, tuiles
//! 4bpp/8bpp et RAM de palette RGB555 (GBATEK). Le compositing des **sprites
//! OAM** est implémenté (S3-03) : entrées ATTR0/ATTR1/ATTR2, tuiles OBJ
//! 4bpp/8bpp, palettes OBJ, priorité 0 la plus haute et bit 12 de `DISPCNT`.
//! W13 (ADR-011) : [`PpuGenerique`] est générique sur `B: Bus` et les trois
//! chemins de rendu lisent VRAM, palette, OAM et registres sur un bus, à des
//! adresses GBATEK, sans conserver de copie privée de ces régions. L'alias
//! [`Ppu`] fixe le bus local historique pour l'API autonome (`vram_mut`,
//! `palette_mut`, `oam_mut`, `render_scanline`) : dans l'application, la source
//! de vérité est le bus partagé transmis par l'hôte à `render_scanline_from`.
//! Les modes 1-2 (affine), 4-5 (bitmap), les fenêtres et le blending restent
//! à implémenter.

use gba_core::Bus;
use gba_core::constants::{SCREEN_HEIGHT, SCREEN_WIDTH};

/// GBATEK « LCD I/O » : `DISPCNT` (`04000000h`), bits 0-2 = mode, bit 6 =
/// mapping 1D des tuiles OBJ, bit 12 = affichage des objets.
const REG_DISPCNT: u32 = 0x0400_0000;
/// GBATEK : `BG0CNT` (`04000008h`) — base des tuiles/de la carte, profondeur, taille.
const REG_BG0CNT: u32 = 0x0400_0008;
/// GBATEK : `BG0HOFS` (`04000010h`) — défilement horizontal (dots).
/// `BG1HOFS`..`BG3HOFS` suivent pas de 4 octets (`04000014h`..`0400001Ch`).
const REG_BG0HOFS: u32 = 0x0400_0010;
/// GBATEK : `BG0VOFS` (`04000012h`) — défilement vertical (dots).
/// `BG1VOFS`..`BG3VOFS` suivent pas de 4 octets (`04000016h`..`0400001Eh`).
const REG_BG0VOFS: u32 = 0x0400_0012;
/// GBATEK `DISPCNT` bit 8 : activation de BG0 (base du parcours des fonds).
const FOND_BG0: u16 = 0x0100;
/// GBATEK `DISPCNT` bits 8-11 : masque des fonds actifs à composer.
const FONDS_ACTIFS: u16 = 0x0F00;

/// GBATEK : base de la RAM de palette (`05000000h`, 1 Ko = 512 demi-mots).
const PALETTE_BASE: u32 = 0x0500_0000;
/// GBATEK : base de la VRAM (`06000000h`, 96 Ko utiles dans une fenêtre de 128 Ko).
const VRAM_BASE: u32 = 0x0600_0000;
/// GBATEK : base des tuiles OBJ (`06010000h` = VRAM + 64 Ko).
const VRAM_OBJ_BASE: u32 = VRAM_BASE + 0x0001_0000;
/// GBATEK : base de l'OAM (`07000000h`, 128 entrées × 8 octets).
const OAM_BASE: u32 = 0x0700_0000;

/// Largeur de la mémoire de travail (GBATEK : `SCREEN_WIDTH` = 240 dots).
/// `From` n'étant pas encore const, la conversion est faite une seule fois ici.
#[allow(clippy::cast_lossless)]
const LARGEUR: usize = SCREEN_WIDTH as usize;

/// Tailles GBATEK des régions vidéo (en octets).
const TAILLE_VRAM: usize = 0x0001_8000;
const TAILLE_PALETTE: usize = 0x0000_0400;
const TAILLE_OAM: usize = 0x0000_0400;

/// Index d'un octet dans une région vidéo, borné sans panique.
fn indice(addr: u32, base: u32) -> usize {
    usize::try_from(addr.wrapping_sub(base)).unwrap_or(usize::MAX)
}

/// Octet d'une mémoire locale, lu en little-endian (zéro hors limites).
fn octet(memoire: &[u8], adresse: usize) -> u8 {
    memoire.get(adresse).copied().unwrap_or_default()
}

/// Demi-mot little-endian d'une mémoire locale (octet faible puis octet fort).
fn demi_mot(memoire: &[u8], adresse: usize) -> u16 {
    u16::from(octet(memoire, adresse)) | (u16::from(octet(memoire, adresse + 1)) << 8)
}

/// Écrit un demi-mot little-endian dans une mémoire locale, sans panique.
fn ecrire_demi_mot(memoire: &mut [u8], adresse: usize, valeur: u16) {
    let faible = u8::try_from(valeur & 0x00FF).unwrap_or_default();
    let fort = u8::try_from(valeur >> 8).unwrap_or_default();
    if let Some(octet_faible) = memoire.get_mut(adresse) {
        *octet_faible = faible;
    }
    if let Some(octet_fort) = memoire.get_mut(adresse + 1) {
        *octet_fort = fort;
    }
}

/// Observe un octet sur un bus : `raw_read16` est l'unité canonique des bus
/// 16 bits GBATEK (palette, VRAM, OAM). L'adresse impair est extraite du
/// demi-mot aligné sur 2 qui la contient. Aucun cycle, aucun effet de bord.
fn octet_bus(bus: &impl Bus, addr: u32) -> u8 {
    let mot = bus.raw_read16(addr & !1u32);
    if (addr & 1) == 0 {
        u8::try_from(mot & 0x00FF).unwrap_or_default()
    } else {
        u8::try_from(mot >> 8).unwrap_or_default()
    }
}

/// Observe un demi-mot sur un bus, sans effet de bord ni cycle (ADR-011).
fn demi_bus(bus: &impl Bus, addr: u32) -> u16 {
    bus.raw_read16(addr & !1u32)
}

/// Bus vidéo local, implémentation autonome de [`Bus`] pour l'API historique
/// du PPU (`Ppu::default()`, `vram_mut()`, `palette_mut()`, `oam_mut()`,
/// `render_scanline()`).
///
/// Il détient les trois régions GBATEK (une seule RAM de palette, une seule
/// VRAM, une seule OAM) uniquement pour ces usages autonomes : le rendu réel
/// d'une ROM passe par [`PpuGenerique::render_scanline_from`], auquel l'hôte transmet
/// le bus partagé (`gba-mem::MemoryMap`). `raw_read16` y est une lecture pure
/// des régions aux adresses GBATEK, sans tick ni effet de bord I/O.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BusVideoLocal {
    #[serde(default = "vram_initiale")]
    vram: Vec<u8>,
    #[serde(default = "palette_initiale")]
    palette: Vec<u8>,
    #[serde(default = "oam_initiale")]
    oam: Vec<u8>,
    /// `DISPCNT`, `BG0CNT`..`BG3CNT`, `BG0HOFS`..`BG3HOFS`, `BG0VOFS`..`BG3VOFS`.
    #[serde(default)]
    io: [u16; 13],
}

fn vram_initiale() -> Vec<u8> {
    vec![0u8; TAILLE_VRAM]
}

fn palette_initiale() -> Vec<u8> {
    vec![0u8; TAILLE_PALETTE]
}

fn oam_initiale() -> Vec<u8> {
    vec![0u8; TAILLE_OAM]
}

impl Default for BusVideoLocal {
    fn default() -> Self {
        Self {
            vram: vram_initiale(),
            palette: palette_initiale(),
            oam: oam_initiale(),
            io: [3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        }
    }
}

impl BusVideoLocal {
    /// Position du registre I/O dans `io`, pour une adresse bus alignée.
    fn index_io(addr: u32) -> Option<usize> {
        let a = addr & !1u32;
        if a == REG_DISPCNT {
            return Some(0);
        }
        // GBATEK : BGxCNT pas de 2 octets ; BGxHOFS/BGxVOFS alternent pas de 4.
        if (REG_BG0CNT..REG_BG0CNT.wrapping_add(0x0008)).contains(&a) {
            let decalage = a.wrapping_sub(REG_BG0CNT) / 2;
            return usize::try_from(decalage.saturating_add(1)).ok();
        }
        if (REG_BG0HOFS..REG_BG0HOFS.wrapping_add(0x0010)).contains(&a) {
            let decalage = a.wrapping_sub(REG_BG0HOFS);
            let rang = usize::try_from(decalage / 4).ok()?;
            return if (decalage & 2) == 0 {
                Some(5 + rang)
            } else {
                Some(9 + rang)
            };
        }
        None
    }
}

impl Bus for BusVideoLocal {
    fn read8(&mut self, addr: u32) -> u8 {
        octet_bus(self, addr)
    }

    fn read16(&mut self, addr: u32) -> u16 {
        self.raw_read16(addr)
    }

    fn read32(&mut self, addr: u32) -> u32 {
        u32::from(self.raw_read16(addr)) | (u32::from(self.raw_read16(addr.wrapping_add(2))) << 16)
    }

    fn write8(&mut self, addr: u32, value: u8) {
        let mot = self.raw_read16(addr & !1u32);
        let remplace = if (addr & 1) == 0 {
            (mot & 0xFF00) | u16::from(value)
        } else {
            (mot & 0x00FF) | (u16::from(value) << 8)
        };
        self.write16(addr & !1u32, remplace);
    }

    fn write16(&mut self, addr: u32, value: u16) {
        let a = addr & 0x0FFF_FFFF;
        if let Some(index) = Self::index_io(a) {
            if let Some(registre) = self.io.get_mut(index) {
                *registre = value;
            }
            return;
        }
        if (0x0500_0000..0x0500_0400).contains(&a) {
            ecrire_demi_mot(&mut self.palette, indice(a, PALETTE_BASE), value);
        } else if (0x0600_0000..0x0602_0000).contains(&a) {
            let decalage = indice(a, VRAM_BASE) % TAILLE_VRAM;
            ecrire_demi_mot(&mut self.vram, decalage, value);
        } else if (0x0700_0000..0x0700_0400).contains(&a) {
            ecrire_demi_mot(&mut self.oam, indice(a, OAM_BASE), value);
        }
    }

    fn write32(&mut self, addr: u32, value: u32) {
        let faible = u16::try_from(value & 0xFFFF).unwrap_or_default();
        let fort = u16::try_from(value >> 16).unwrap_or_default();
        self.write16(addr, faible);
        self.write16(addr.wrapping_add(2), fort);
    }

    fn raw_read16(&self, addr: u32) -> u16 {
        let a = addr & 0x0FFF_FFFF;
        if let Some(index) = Self::index_io(a) {
            return self.io.get(index).copied().unwrap_or_default();
        }
        if (0x0500_0000..0x0500_0400).contains(&a) {
            return demi_mot(&self.palette, indice(a, PALETTE_BASE));
        }
        if (0x0600_0000..0x0602_0000).contains(&a) {
            let decalage = indice(a, VRAM_BASE) % TAILLE_VRAM;
            return demi_mot(&self.vram, decalage);
        }
        if (0x0700_0000..0x0700_0400).contains(&a) {
            return demi_mot(&self.oam, indice(a, OAM_BASE));
        }
        0
    }
}

/// Registres de rendu observés sur le bus au début de la scanline (ADR-011).
#[derive(Debug, Clone, Copy)]
struct Registres {
    dispcnt: u16,
    mode: u8,
    /// GBATEK `BG0CNT`..`BG3CNT`, pas de 2 octets depuis `04000008h`.
    bg_cnt: [u16; 4],
    /// GBATEK `BG0HOFS`..`BG3HOFS`, pas de 4 octets depuis `04000010h`.
    bg_x: [u16; 4],
    /// GBATEK `BG0VOFS`..`BG3VOFS`, pas de 4 octets depuis `04000012h`.
    bg_y: [u16; 4],
}

impl Registres {
    /// Observe les douze registres de fond sur le bus (ADR-011), sans cycle
    /// ni allocation : chaque lecture est un `raw_read16` aux adresses GBATEK.
    fn lire<M: Bus>(bus: &M) -> Self {
        let dispcnt = demi_bus(bus, REG_DISPCNT);
        let mut registres = Self {
            dispcnt,
            mode: u8::try_from(dispcnt & 0x0007).unwrap_or_default(),
            bg_cnt: [0; 4],
            bg_x: [0; 4],
            bg_y: [0; 4],
        };
        for index in 0..4usize {
            let pas = u32::try_from(index).unwrap_or_default();
            if let Some(cnt) = registres.bg_cnt.get_mut(index) {
                *cnt = demi_bus(bus, REG_BG0CNT.wrapping_add(pas.wrapping_mul(2)));
            }
            if let Some(x) = registres.bg_x.get_mut(index) {
                *x = demi_bus(bus, REG_BG0HOFS.wrapping_add(pas.wrapping_mul(4)));
            }
            if let Some(y) = registres.bg_y.get_mut(index) {
                *y = demi_bus(bus, REG_BG0VOFS.wrapping_add(pas.wrapping_mul(4)));
            }
        }
        registres
    }

    /// Registres de l'API historique autonome : seul BG0 y est configurable.
    fn local(mode: u8, dispcnt: u16, bg0_cnt: u16, bg0_x: u16, bg0_y: u16) -> Self {
        Self {
            dispcnt,
            mode,
            bg_cnt: [bg0_cnt, 0, 0, 0],
            bg_x: [bg0_x, 0, 0, 0],
            bg_y: [bg0_y, 0, 0, 0],
        }
    }
}

/// État du PPU : bus vidéo (source des régions et des registres) et framebuffer.
///
/// Structure sérialisable pour le mode Time-Travel ; le framebuffer est
/// pré-alloué à la construction afin d'éviter toute allocation par scanline.
/// `B` est le bus local utilisé par l'API historique autonome ; le rendu sur le
/// bus partagé est fourni par [`Self::render_scanline_from`] (générique sur le
/// bus transmis, sans `dyn`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PpuGenerique<B: Bus> {
    #[serde(flatten)]
    memoire: B,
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
    /// Registre `DISPCNT` conservé dans l'état ; son bit 12 active les objets.
    #[serde(default)]
    dispcnt: u16,
}

/// Alias de l'API historique : PPU autonome sur le bus vidéo local.
///
/// Le type générique [`PpuGenerique`] reste disponible pour tout bus partagé ;
/// l'alias conserve `Ppu::default()` et les accesseurs de vidéo locaux sans
/// exiger d'annotation de type chez les appelants historiques.
pub type Ppu = PpuGenerique<BusVideoLocal>;

impl<B: Bus + Default> Default for PpuGenerique<B> {
    fn default() -> Self {
        Self {
            memoire: B::default(),
            framebuffer: vec![0u16; usize::from(SCREEN_WIDTH) * usize::from(SCREEN_HEIGHT)],
            mode: 3,
            bg0_cnt: 0,
            bg0_x: 0,
            bg0_y: 0,
            dispcnt: 3,
        }
    }
}

impl<B: Bus> PpuGenerique<B> {
    /// Rend la ligne `y` en observant **le bus partagé** `bus` (ADR-011).
    ///
    /// Toutes les données vidéo et tous les registres sont lus par
    /// `bus.raw_read16` aux adresses GBATEK : aucun `Bus::read16`, aucun tick,
    /// aucun cycle, aucun effet de bord I/O. La ligne est composée dans un
    /// tableau sur la pile puis écrite dans le framebuffer pré-alloué ; la
    /// tranche retournée est celle du framebuffer, sans allocation.
    /// Une ligne hors écran (`y >= SCREEN_HEIGHT`) ne touche pas au framebuffer
    /// et retourne une tranche vide.
    pub fn render_scanline_from<M: Bus>(&mut self, y: u16, bus: &M) -> &[u16] {
        let largeur = usize::from(SCREEN_WIDTH);
        if y >= SCREEN_HEIGHT {
            return &[];
        }
        let registres = Registres::lire(bus);
        let mut ligne = [0u16; LARGEUR];
        let mut priorites = [u16::MAX; LARGEUR];
        composer_ligne(
            y,
            bus,
            registres,
            &mut ligne,
            &mut priorites,
            &mut self.framebuffer,
        );
        let debut = usize::from(y) * largeur;
        self.framebuffer.get(debut..debut + largeur).unwrap_or(&[])
    }

    /// Rend la ligne `y` et renvoie ses `SCREEN_WIDTH` demi-mots RGB555.
    ///
    /// API historique autonome : les données vidéo sont observées sur le bus
    /// local du PPU par [`Self::render_scanline_from`]. Dans l'application,
    /// l'hôte utilise directement [`Self::render_scanline_from`] avec le bus
    /// partagé possédé en même temps que le PPU.
    pub fn render_scanline(&mut self, y: u16) -> Vec<u16> {
        let mut ligne = vec![0u16; usize::from(SCREEN_WIDTH)];
        let registres = Registres::local(
            self.mode,
            self.dispcnt,
            self.bg0_cnt,
            self.bg0_x,
            self.bg0_y,
        );
        let mut priorites = [u16::MAX; LARGEUR];
        let bus = &self.memoire;
        let framebuffer = &mut self.framebuffer;
        composer_ligne(y, bus, registres, &mut ligne, &mut priorites, framebuffer);
        ligne
    }

    /// Rend la ligne `y` en composant depuis le **bus vidéo local** du PPU,
    /// sans allocation (W14, chemin headless déterministe).
    ///
    /// Même source que [`Self::render_scanline_from`] — `Bus::raw_read16`
    /// aux adresses GBATEK, aucun tick, aucun cycle — mais le bus observé est
    /// celui que le PPU possède déjà : les champs sont séparés avant l'appel à
    /// [`composer_ligne`] pour éviter tout emprunt croisé. La ligne est
    /// composée sur la pile puis écrite dans le framebuffer pré-alloué ; la
    /// tranche retournée est celle du framebuffer, sans `Vec` intermédiaire.
    /// Une ligne hors écran ne touche pas au framebuffer (GBATEK).
    pub fn render_scanline_local(&mut self, y: u16) -> &[u16] {
        let largeur = usize::from(SCREEN_WIDTH);
        if y >= SCREEN_HEIGHT {
            return &[];
        }
        let registres = Registres::local(
            self.mode,
            self.dispcnt,
            self.bg0_cnt,
            self.bg0_x,
            self.bg0_y,
        );
        let Self {
            memoire,
            framebuffer,
            ..
        } = self;
        let mut ligne = [0u16; LARGEUR];
        let mut priorites = [u16::MAX; LARGEUR];
        composer_ligne(
            y,
            memoire,
            registres,
            &mut ligne,
            &mut priorites,
            framebuffer,
        );
        let debut = usize::from(y) * largeur;
        framebuffer.get(debut..debut + largeur).unwrap_or(&[])
    }

    /// Restitue le mode issu de `DISPCNT` conservé dans l'état.
    pub fn mode(&self) -> u8 {
        self.mode
    }

    /// Restitue le registre `DISPCNT` conservé dans l'état.
    pub fn dispcnt(&self) -> u16 {
        self.dispcnt
    }

    /// Framebuffer RGB555 pré-alloué, `SCREEN_WIDTH * SCREEN_HEIGHT` demi-mots.
    pub fn framebuffer(&self) -> &[u16] {
        &self.framebuffer
    }
}

impl PpuGenerique<BusVideoLocal> {
    /// Mémoire vidéo complète du bus local (`[0x0600_0000, 0x0601_8000)`).
    pub fn vram(&self) -> &[u8] {
        &self.memoire.vram
    }

    /// Accès mutable à la mémoire vidéo du bus local (API historique).
    pub fn vram_mut(&mut self) -> &mut [u8] {
        &mut self.memoire.vram
    }

    /// RAM de palette du bus local (1 Ko = 512 demi-mots RGB555).
    pub fn palette(&self) -> &[u8] {
        &self.memoire.palette
    }

    /// Accès mutable à la RAM de palette du bus local (API historique).
    pub fn palette_mut(&mut self) -> &mut [u8] {
        &mut self.memoire.palette
    }

    /// RAM OAM du bus local (1 Ko = 128 entrées × 8 octets).
    pub fn oam(&self) -> &[u8] {
        &self.memoire.oam
    }

    /// Accès mutable à la RAM OAM du bus local (API historique).
    pub fn oam_mut(&mut self) -> &mut [u8] {
        &mut self.memoire.oam
    }

    /// Sélectionne le mode de rendu (registre `DISPCNT`, bits 0-2).
    pub fn set_mode(&mut self, mode: u8) {
        self.mode = mode;
        let dispcnt = (self.dispcnt & !0x0007) | (u16::from(mode) & 0x0007);
        self.dispcnt = dispcnt;
        self.memoire.write16(REG_DISPCNT, dispcnt);
    }

    /// Stocke le registre `BG0CNT` (GBATEK, « LCD I/O BG Control »).
    pub fn set_bg0_control(&mut self, value: u16) {
        self.bg0_cnt = value;
        self.memoire.write16(REG_BG0CNT, value);
        // L'API historique configure BG0 : son bit DISPCNT (GBATEK bit 8)
        // doit être posé pour que la couche configurée soit composée.
        self.dispcnt |= FOND_BG0;
        self.memoire.write16(REG_DISPCNT, self.dispcnt);
    }

    /// Stocke le défilement `BG0HOFS` / `BG0VOFS` (coins haut-gauche en dots).
    pub fn set_bg0_offset(&mut self, x: u16, y: u16) {
        self.bg0_x = x;
        self.bg0_y = y;
        self.memoire.write16(REG_BG0HOFS, x);
        self.memoire.write16(REG_BG0VOFS, y);
    }

    /// Stocke le registre `DISPCNT` ; le bit 12 active le rendu des objets.
    pub fn set_dispcnt(&mut self, value: u16) {
        self.dispcnt = value;
        self.mode = u8::try_from(value & 0x0007).unwrap_or_default();
        self.memoire.write16(REG_DISPCNT, value);
    }
}

/// Compose une scanline complète : fonds actifs (mode 0) ou bitmap (mode 3
/// par défaut), sprites OAM insérés selon leur priorité, puis écriture dans
/// le framebuffer pré-alloué.
///
/// Toutes les lectures vidéo passent par `raw_read16` du bus transmis, aux
/// adresses GBATEK. Aucune allocation : `ligne` et le tampon de priorité sont
/// des tableaux sur la pile, fournis par l'appelant.
fn composer_ligne(
    y: u16,
    bus: &impl Bus,
    registres: Registres,
    ligne: &mut [u16],
    priorites: &mut [u16],
    framebuffer: &mut [u16],
) {
    let largeur = usize::from(SCREEN_WIDTH);
    if y >= SCREEN_HEIGHT {
        for pixel in ligne.iter_mut() {
            *pixel = 0;
        }
        return;
    }

    for priorite in priorites.iter_mut() {
        *priorite = u16::MAX;
    }

    let debut_ligne = usize::from(y) * largeur;
    if registres.mode == 0 {
        rendre_mode0(y, bus, &registres, ligne, priorites);
    } else {
        for (x, pixel) in ligne.iter_mut().enumerate() {
            let octet_vram = 2 * (debut_ligne + x);
            let addr = VRAM_BASE.wrapping_add(u32::try_from(octet_vram).unwrap_or(u32::MAX));
            *pixel = demi_bus(bus, addr);
        }
    }

    composer_sprites(y, bus, registres.dispcnt, ligne, priorites);

    for (x, pixel) in ligne.iter().enumerate() {
        if let Some(case) = framebuffer.get_mut(debut_ligne + x) {
            *case = *pixel;
        }
    }
}

/// Compose les sprites OAM sur la ligne `ligne` déjà remplie par les fonds
/// (GBATEK, « LCD OBJ — OAM Attributes »), en lisant l'OAM, la VRAM OBJ et la
/// palette OBJ sur le bus. `priorites` porte la priorité du fond retenu en
/// chaque pixel (GBATEK : à priorité égale l'OBJ est devant le fond).
fn composer_sprites(
    y: u16,
    bus: &impl Bus,
    dispcnt: u16,
    ligne: &mut [u16],
    priorites: &mut [u16],
) {
    if (dispcnt & 0x1000) == 0 {
        return;
    }

    for entree in (0..128usize).rev() {
        let base = entree * 8;
        let attr0 = demi_bus(
            bus,
            OAM_BASE.wrapping_add(u32::try_from(base).unwrap_or(u32::MAX)),
        );
        let attr1 = demi_bus(
            bus,
            OAM_BASE.wrapping_add(u32::try_from(base + 2).unwrap_or(u32::MAX)),
        );
        let attr2 = demi_bus(
            bus,
            OAM_BASE.wrapping_add(u32::try_from(base + 4).unwrap_or(u32::MAX)),
        );

        // Objets désactivés, affines ou en mode spécial : hors du ticket.
        if (attr0 & 0x0100) != 0 || (attr0 & 0x0200) != 0 || ((attr0 >> 10) & 0x03) != 0 {
            continue;
        }

        // Forme/size GBATEK : (largeur, hauteur) en tuiles de 8×8 dots.
        let (largeur_tuiles, hauteur_tuiles) = match ((attr0 >> 14) & 0x03, (attr1 >> 14) & 0x03) {
            (0, taille) => {
                let cote = 1usize << taille;
                (cote, cote)
            }
            (1, taille) => match taille {
                0 => (2, 1),
                1 => (4, 1),
                2 => (4, 2),
                _ => (8, 4),
            },
            (2, taille) => match taille {
                0 => (1, 2),
                1 => (1, 4),
                2 => (2, 4),
                _ => (4, 8),
            },
            _ => continue, // forme interdite
        };

        // Repli vertical GBATEK : la coordonnée Y est sur 8 bits (mod 256).
        let ligne_locale = usize::from(y).wrapping_sub(usize::from(attr0 & 0x00FF)) & 0x00FF;
        let hauteur_pixels = hauteur_tuiles * 8;
        if ligne_locale >= hauteur_pixels {
            continue; // sprite absent de cette scanline
        }

        let sprite_x = usize::from(attr1 & 0x01FF);
        let largeur_pixels = largeur_tuiles * 8;
        let tuile_base = usize::from(attr2 & 0x03FF);
        let priorite = (attr2 >> 10) & 0x03;
        let banque = usize::from((attr2 >> 12) & 0x0F);
        let palette_256 = (attr0 & 0x2000) != 0;
        let flip_h = (attr1 & 0x1000) != 0;
        let flip_v = (attr1 & 0x2000) != 0;
        // GBATEK « LCD OBJ — VRAM Character (Tile) Mapping » : le numéro de
        // tuile ATTR2 compte des emplacements 4bpp de 32 octets. En 256
        // couleurs une tuile occupe deux emplacements, donc le pas horizontal
        // passe de 1 à 2 ; en mapping 2D le pas vertical reste 32 emplacements,
        // en mapping 1D il devient 2 × la largeur (tuiles contiguës).
        let pas_horizontal = if palette_256 { 2usize } else { 1usize };
        let pas_tuiles = if (dispcnt & 0x0040) == 0 {
            32usize
        } else {
            largeur_tuiles * pas_horizontal
        };

        for px_local in 0..largeur_pixels {
            let x = sprite_x + px_local;
            if x >= usize::from(SCREEN_WIDTH) {
                continue; // sprite hors de l'écran
            }
            let px_tuile = if flip_h {
                largeur_pixels - 1 - px_local
            } else {
                px_local
            };
            let py_tuile = if flip_v {
                hauteur_pixels - 1 - ligne_locale
            } else {
                ligne_locale
            };
            let tuile = tuile_base + (py_tuile / 8) * pas_tuiles + (px_tuile / 8) * pas_horizontal;
            let colonne = px_tuile % 8;
            let rangee = py_tuile % 8;

            let index = if palette_256 {
                let octet_vram =
                    u32::try_from(tuile * 32 + rangee * 8 + colonne).unwrap_or(u32::MAX);
                let addr = VRAM_OBJ_BASE.wrapping_add(octet_vram);
                usize::from(octet_bus(bus, addr))
            } else {
                let octet_vram =
                    u32::try_from(tuile * 32 + rangee * 4 + colonne / 2).unwrap_or(u32::MAX);
                let addr = VRAM_OBJ_BASE.wrapping_add(octet_vram);
                let octet_tuile = octet_bus(bus, addr);
                usize::from(if (colonne & 1) == 0 {
                    octet_tuile & 0x0F
                } else {
                    octet_tuile >> 4
                })
            };
            if index == 0 {
                continue; // index 0 = transparent
            }

            let couleur = if palette_256 {
                let offset = 0x0200 + 2 * index;
                let addr = PALETTE_BASE.wrapping_add(u32::try_from(offset).unwrap_or(u32::MAX));
                demi_bus(bus, addr)
            } else {
                let offset = 0x0200 + banque * 32 + 2 * index;
                let addr = PALETTE_BASE.wrapping_add(u32::try_from(offset).unwrap_or(u32::MAX));
                demi_bus(bus, addr)
            };

            if let (Some(pixel), Some(priorite_pixel)) = (ligne.get_mut(x), priorites.get_mut(x))
                && priorite <= *priorite_pixel
            {
                *pixel = couleur;
                *priorite_pixel = priorite;
            }
        }
    }
}

/// Échantillonne les fonds actifs du mode 0 (GBATEK, « LCD BG Control »).
///
/// Les bits 8-11 de `DISPCNT` sélectionnent BG0-BG3. Pour chaque pixel, le
/// fond **non transparent** de priorité la plus basse gagne ; à priorité
/// égale, l'indice de fond le plus bas est conservé (les fonds sont parcourus
/// de 0 à 3 et une priorité strictement inférieure est requise pour écraser
/// le pixel courant). L'index de palette 0 est transparent et laisse le fond
/// d'écran (index 0 de la RAM de palette) visible.
fn rendre_mode0(
    y: u16,
    bus: &impl Bus,
    registres: &Registres,
    ligne: &mut [u16],
    priorites: &mut [u16],
) {
    let fond = demi_bus(bus, PALETTE_BASE);
    for pixel in ligne.iter_mut() {
        *pixel = fond;
    }

    let fonds_actifs = registres.dispcnt & FONDS_ACTIFS;
    for index in 0..4usize {
        let bit = FOND_BG0.wrapping_shl(u32::try_from(index).unwrap_or_default());
        if (fonds_actifs & bit) == 0 {
            continue;
        }
        let Some(&bg_cnt) = registres.bg_cnt.get(index) else {
            continue;
        };
        let Some(&bg_x) = registres.bg_x.get(index) else {
            continue;
        };
        let Some(&bg_y) = registres.bg_y.get(index) else {
            continue;
        };

        let priorite = bg_cnt & 0x0003;
        let base_tuiles = usize::from((bg_cnt >> 2) & 0x03) * 0x4000;
        let base_carte = usize::from((bg_cnt >> 8) & 0x1F) * 0x0800;
        let palette_256 = (bg_cnt & 0x0080) != 0;
        let (largeur, hauteur) = match (bg_cnt >> 14) & 0x03 {
            0 => (32usize, 32usize),
            1 => (64, 32),
            2 => (32, 64),
            _ => (64, 64),
        };

        let x_depart = usize::from(bg_x) & 0x01FF;
        let y_carte = (usize::from(y) + (usize::from(bg_y) & 0x01FF)) % (hauteur * 8);
        let tuile_y = y_carte / 8;
        let rangee = y_carte % 8;

        for (x, pixel) in ligne.iter_mut().enumerate() {
            let x_carte = (x + x_depart) % (largeur * 8);
            let tuile_x = x_carte / 8;
            let mut colonne = x_carte % 8;
            let mut ligne_tuile = rangee;

            // Blocs SC0-SC3 de la carte textuelle (GBATEK) : SC1 à +2 Ko,
            // SC2 à +4 Ko, SC3 à +6 Ko.
            let bloc = (tuile_y / 32) * 2 + tuile_x / 32;
            let entree = base_carte + bloc * 0x0800 + 2 * ((tuile_y % 32) * 32 + (tuile_x % 32));
            let addr_carte = VRAM_BASE.wrapping_add(u32::try_from(entree).unwrap_or(u32::MAX));
            let attributs = demi_bus(bus, addr_carte);
            let numero_tuile = usize::from(attributs & 0x03FF);
            let banque = usize::from((attributs >> 12) & 0x0F);

            if (attributs & 0x0400) != 0 {
                colonne = 7 - colonne;
            }
            if (attributs & 0x0800) != 0 {
                ligne_tuile = 7 - ligne_tuile;
            }

            let index = if palette_256 {
                let octet_vram = base_tuiles + numero_tuile * 64 + ligne_tuile * 8 + colonne;
                let addr = VRAM_BASE.wrapping_add(u32::try_from(octet_vram).unwrap_or(u32::MAX));
                usize::from(octet_bus(bus, addr))
            } else {
                let octet_vram = base_tuiles + numero_tuile * 32 + ligne_tuile * 4 + colonne / 2;
                let addr = VRAM_BASE.wrapping_add(u32::try_from(octet_vram).unwrap_or(u32::MAX));
                let octet_tuile = octet_bus(bus, addr);
                let nibble = if (colonne & 1) == 0 {
                    octet_tuile & 0x0F
                } else {
                    octet_tuile >> 4
                };
                usize::from(nibble)
            };

            if index == 0 {
                continue; // index 0 = transparent : le fond reste visible
            }

            let offset = if palette_256 {
                2 * index
            } else {
                2 * (16 * banque + index)
            };
            let addr = PALETTE_BASE.wrapping_add(u32::try_from(offset).unwrap_or(u32::MAX));
            let couleur = demi_bus(bus, addr);

            if let Some(priorite_pixel) = priorites.get_mut(x)
                && priorite < *priorite_pixel
            {
                *pixel = couleur;
                *priorite_pixel = priorite;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BusVideoLocal, PALETTE_BASE, Ppu, REG_BG0CNT, REG_DISPCNT, VRAM_BASE};
    use gba_core::Bus;
    use gba_core::constants::SCREEN_WIDTH;

    /// Une écriture CPU sur le bus partagé doit atteindre le framebuffer : le
    /// PPU ne détient aucune copie de la VRAM qu'il observe (ADR-011).
    #[test]
    fn rendu_depuis_bus_externe_sans_copie_privee() {
        let mut bus = BusVideoLocal::default();
        let couleur = 0x7C00_u16;
        let pixel = 17_usize;
        let y = 8_u16;
        bus.write16(REG_DISPCNT, 3);
        bus.write16(
            VRAM_BASE.wrapping_add(
                u32::try_from(2 * (usize::from(y) * usize::from(SCREEN_WIDTH) + pixel))
                    .unwrap_or(u32::MAX),
            ),
            couleur,
        );

        let mut ppu = Ppu::default();
        let ligne = ppu.render_scanline_from(y, &bus);
        assert_eq!(ligne.get(pixel).copied(), Some(couleur));
        assert_eq!(
            ppu.framebuffer()[usize::from(y) * usize::from(SCREEN_WIDTH) + pixel],
            couleur
        );
        // Le bus interne du PPU reste intact : aucune recopie de la VRAM du bus.
        assert_eq!(
            ppu.vram()[2 * (usize::from(y) * usize::from(SCREEN_WIDTH) + pixel)],
            0
        );
    }

    /// Les registres sont également observés sur le bus : un PPU dont l'état
    /// propre est en mode 3 compose en mode 0 si `DISPCNT` du bus le demande.
    #[test]
    fn registres_observes_sur_le_bus_externe() {
        let mut bus = BusVideoLocal::default();
        let fond = 0x7FFF_u16;
        bus.write16(REG_DISPCNT, 0);
        bus.write16(REG_BG0CNT, 0);
        bus.write16(PALETTE_BASE, fond);

        let mut ppu = Ppu::default();
        assert_eq!(ppu.mode(), 3, "l'état propre du PPU reste en mode 3");
        let ligne = ppu.render_scanline_from(0, &bus);
        assert_eq!(ligne.first().copied(), Some(fond));
    }
}
