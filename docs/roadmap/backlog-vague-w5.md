# Backlog — Vague W5 (corrections MCP/PPU et noyau applicatif)

Règles de la vague (ADR-006) : tests d'abord (`test/*`, `#[ignore = "WIP"]`),
puis implémentation (`feat/*`) depuis `integ/w5`, `scripts/gate.sh` vert avant
chaque fusion dans la vague, verdict 14 suites par ticket, audit
`@qa-reviewer`, fusion finale de la PR en *merge-commit*. Les deux portes
humaines ne sont jamais franchies par un sous-agent.

## Admissibilité (§1 de la commande `/wave`)

- **Dépendances livrées** : serveur MCP et session (W4), compositing sprites
  4bpp (W4), `Ppu`/VRAM/palette/framebuffer (W1/W3/W4), décodeur `gba-cpu`,
  `gba-core::constants` (`SCREEN_WIDTH/HEIGHT`, `CYCLES_PER_SCANLINE`,
  `SCANLINES_PER_FRAME`). `gba-app` déclare déjà toutes ses dépendances de crate.
- **Aucun ticket de cycles** : aucun ticket ne modifie `gba-cpu`/`gba-mem` ; le
  verdict doit rester strictement inchangé.
- **Périmètres disjoints** : `crates/gba-mcp/` (`@dev-mcp`),
  `crates/gba-ppu/` et `crates/gba-app/` (`@dev-media`) ; trois crates
  distincts, aucun `crates/gba-core/`, aucun `Cargo.toml` racine.
- **Base au cadrage** : `origin/main = 6c69d18` (fin de la vague W4), arbre propre, ROMs épinglées
  vérifiées (`sha256sum -c` depuis `roms/`). Verdict de référence consigné dans
  le LEDGER généré — aucune valeur n'est recopiée ici.
- **Portée GUI** : `eframe`/`egui`/`cpal` ne sont pas en cache dans
  l'environnement et leur compilation système est risquée. W5 livre le **noyau
  applicatif déterministe** ; l'ouverture de fenêtre réelle et la sortie audio
  système sont tracées pour W6. Aucune dépendance GUI n'est ajoutée dans cette
  vague — ni au `Cargo.toml` racine, ni à `crates/gba-app/Cargo.toml`.

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S4-06** | W5 | **Corrections serveur MCP** : F1 (id de transport JSON-RPC) et F3 (`#[serde(default)]` des champs de `Session`) | `@dev-mcp` | `test/mcp-fixes` → `feat/mcp-fixes` | `tests/mcp_server.rs` (révision QA) | S4-04 (W4) | ✅ **Livré** (contrats #107/#108, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |
| **S3-04** | W5 | **Correctif sprites 8bpp** : pas de tuile 2 en 2D et 1D (GBATEK 256 couleurs) | `@dev-media` | `test/ppu-8bpp` → `feat/ppu-8bpp` | `tests/ppu_sprites.rs` (révision QA) | S3-03 (W4) | ✅ **Livré** (contrats #107/#108, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |
| **S3-05** | W5 | **Noyau applicatif déterministe** : boucle à cycles, accumulateur, framebuffer, clavier, hooks MCP | `@dev-media` | `test/app-core` → `feat/app-core` | `tests/app_desktop.rs` (nouveau, QA) | `gba-core::constants`, PPU W1/W3/W4 | ✅ **Livré** (contrats #107/#108, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |

## Révisions de contrat (F1, F2) — décision du Chef de Projet

F1 et F2 touchent des assertions QA déjà fusionnées sur `main`. La PR A de W5
les corrige **avant** toute implémentation, avec une porte humaine :

- **F1** — `tests/mcp_server.rs::rpc_save_et_load_snapshot_deterministes`
  compare aujourd'hui l'enveloppe entière, forçant `save_snapshot`/`load_snapshot`
  à répondre avec `params.id` (entorse à JSON-RPC 2.0 §4.2). La révision ne
  compare que `result` et ajoute un contrat d'écho de l'**id de transport** pour
  les deux outils. Les huit autres outils conservent déjà l'id de transport.
- **F2** — `tests/ppu_sprites.rs` ne couvre que le 4bpp. La révision ajoute un
  contrat 8bpp dérivé de GBATEK : en 256 couleurs, le pas de numéro de tuile est
  **2** (2D : `04h/06h` puis `24h/26h` ; 1D : `04h/06h` puis `08h/0Ah`) ; une
  tuile 8bpp occupe 64 octets. Aucune assertion existante n'est supprimée.

## Surface d'API à amorcer dans la PR A — `gba-app` (S3-05)

Comme pour les vagues précédentes, la PR A contient des amorces **non
fonctionnelles** écrites par le propriétaire du crate :

```rust
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct App { /* Ppu, accumulateur de cycles, compteur de frames, clavier */ }
impl App {
    pub fn new() -> Self
    pub fn advance_cycles(&mut self, cycles: u64)
    pub fn framebuffer(&self) -> &[u16]      // 240 × 160 demi-mots RGB555
    pub fn frame_count(&self) -> u64
    pub fn keypad_state(&self) -> u16
    pub fn set_keypad(&mut self, bits: u16)
    pub fn cycle_remainder(&self) -> u64     // cycles non encore consommés
}
```

- Le cadencement est dérivé de `gba-core::constants` : **1232 cycles par
  scanline**, **228 scanlines par frame**, 160 lignes visibles ; l'accumulateur
  conserve le reste entre deux appels (aucune perte, aucun double comptage).
- Aucun `Instant`/`SystemTime`/`rand`/socket : le temps est **injecté** par
  `advance_cycles`. Aucun `.unwrap()`/`.expect()`/`panic!()`/`unsafe`.
- Amorce : `new()` initialise un état neutre, `advance_cycles` ne fait rien,
  `framebuffer()` renvoie des zéros — les contrats restent RED une fois activés.

## Contrats attendus (écrits par `@qa-reviewer` avant tout code)

1. **Cadencement** — un multiple de `CYCLES_PER_SCANLINE` rend exactement le
   nombre de lignes correspondant ; `SCANLINES_PER_FRAME × CYCLES_PER_SCANLINE`
   avance d'une frame ; un reste inférieur à une scanline est conservé et
   repris à l'appel suivant.
2. **Framebuffer** — longueur `SCREEN_WIDTH × SCREEN_HEIGHT` ; les lignes
   visibles sont écrites via `Ppu::render_scanline`, les lignes de HBlank ne
   changent pas le tampon.
3. **Clavier / hooks** — `set_keypad` conserve le masque KEYINPUT et le expose
   via `keypad_state` ; l'état complet de `App` survit à un aller-retour `serde`.
4. **Garde** — aucune dépendance GUI ajoutée dans les deux `Cargo.toml`, aucun
   `Instant`/`rand`/`unwrap`/`expect`/`panic!`/`unsafe`, aucune assertion
   existante modifiée hors révisions F1/F2.

## Critères d'acceptation de la vague W5

- Une seule PR de contrats (`test/w5-contracts`) fusionnée par l'humain avant
  tout code ; une seule PR d'intégration (`integ/w5`) fusionnée en
  merge-commit par l'humain.
- `gate.sh` = 0 rejoué par l'orchestrateur sur chaque branche de ticket avec
  `GBA_DIFF_BASE=integ/w5`, puis `check-perimeter.sh` = 0, puis verdict 14
  suites avant chaque `git merge --no-ff`.
- Verdict strictement inchangé ; LEDGER régénéré une seule fois depuis les
  journaux réels.
- Worktrees et branches de ticket supprimés juste après leur fusion dans la
  vague.

## Révision de contrat et dettes restantes

- **PR #108** — le contrat C1 du noyau applicatif exigeait à tort un reste de
  1232 cycles après une scanline entière ; le dev avait contourné en ajoutant
  une scanline surnuméraire (229 par frame). La révision QA a corrigé
  l'assertion (reste 0, 228 scanlines = 1 frame) avant le re-dispatch ; le
  accumulateur final est strictement linéaire, sans amorçage.
- **F4 (W4)** — câblage bus→APU des registres `TMnCNT_*` : non traité dans W5
  car il touche `gba-mem` (unique ticket de cycles potentiel). Reporté en W6.
- **GUI** — `eframe`/`egui`/`cpal` ne sont pas ajoutés : W5 livre le noyau
  déterministe, l'ouverture de fenêtre réelle et la sortie audio système sont
  tracées pour W6.
- **F-A (audit W5, mineur)** — un snapshot JSON avec `"scanline": 65535` est
  accepté puis fait déborder `u16` dans `App::rendre_ligne()` (panic en debug,
  frame sautée en release). L'API normale ne produit jamais cette valeur ; à
  durcir en W6 (normalisation à la désérialisation ou incrément masqué) avec un
  contrat QA sur snapshot hors domaine — sans toucher aux cycles ni au verdict.
