# Backlog — Vague pilote W1 (PPU & MCP)

Règles de la vague (ADR-006) : tests d'abord (`test/*`, `#[ignore = "WIP"]`),
puis implémentation (`feat/*`) depuis `integ/w1`, `scripts/gate.sh` vert avant
chaque fusion dans la vague, verdict 14 suites par ticket quand le backlog le
demande, audit `@qa-reviewer`, fusion finale de la PR en *merge-commit*. Les
deux portes humaines (validation des contrats, fusion de la vague) ne sont
jamais franchies par un sous-agent.

Périmètres disjoints : `gba-ppu` relève de `@dev-media`, `gba-mcp` de
`@dev-mcp`. Aucun ticket de cette vague ne modifie le modèle de cycles de
`gba-cpu` ou `gba-mem`, ni `crates/gba-core/`.

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S3-01** | W1 | Rendu **mode 3 bitmap** d'une scanline : tampon RGB555 240×160, lecture de la VRAM, zéro allocation par scanline | `@dev-media` | `feat/ppu-mode3` | `tests/ppu_mode3.rs` (p1, p2, p3) | — | ✅ **Livré** (PR #96 contrats, PR #98 intégration — `main` `ea3502d`) |
| **S4-01** | W1 | **RingBuffer** de snapshots avec rembobinage déterministe et aller-retour de sérialisation | `@dev-mcp` | `feat/mcp-ring-buffer` | `tests/mcp_ring_buffer.rs` (m1, m2, m3) | — | ✅ **Livré** (PR #96 contrats, PR #98 intégration — `main` `ea3502d`) |

## Contrats attendus (écrits par `@qa-reviewer` avant tout code)

### S3-01 — `tests/ppu_mode3.rs`

- `p1_framebuffer_noir_au_reset` : `gba_ppu::Ppu::default()` expose un tampon
  de `SCREEN_WIDTH` × `SCREEN_HEIGHT` demi-mots initialisés à zéro.
- `p2_mode3_pixel_egale_vram` : après écriture d'un demi-mot en VRAM à
  `0x0600_0000 + 2 * (y * SCREEN_WIDTH + x)`, `render_scanline(y)[x]`
  restitue exactement ce demi-mot (RGB555, sans conversion).
- `p3_etat_serialisable` : aller-retour `serde` de l'état du PPU conserve le
  tampon et la VRAM.

API supposée : `Ppu::default()`, `vram()` / `vram_mut() -> &mut [u8]`,
`render_scanline(y: u16) -> Vec<u16>` (remplit aussi le framebuffer interne),
`framebuffer() -> &[u16]`, type d'état dérivant `Serialize` + `Deserialize`.
`@dev-media` peut ajouter
`serde = { workspace = true }` dans `crates/gba-ppu/Cargo.toml` (son périmètre).
Aucune modification de `crates/gba-core/`.

### S4-01 — `tests/mcp_ring_buffer.rs`

- `m1_rewind_retourne_etat_precedent` : après plusieurs `push`, `rewind(n)`
  rend l'état daté de `n` frames plus tôt.
- `m2_rewind_au_dela_de_l_historique_reste_sans_effet` : un rewind plus long
  que l'historique rend `None` et ne corrump pas l'état courant.
- `m3_serde_aller_retour_preserve_historique` : aller-retour `serde` du buffer
  conserve les états empilés et la position courante.

API supposée : `RingBuffer::<T>::new(capacity)`, `push(T)`,
`rewind(frames) -> Option<&T>`, `len()`, `is_empty()`, type dérivant
`Serialize` + `Deserialize`. `@dev-mcp` reste limité à `crates/gba-mcp/`.

## Amorçage d'API (décision du Chef de Projet)

Les deux crates cibles sont des squelettes vides : un contrat TDD ne peut pas
compiler sans types publics. La PR de contrats contient donc, **outre les tests
`#[ignore = "WIP"]`**, une amorce d'API non fonctionnelle écrite par les agents
des crates concernés — aucune règle métier n'est implémentée à ce stade, les
tests doivent rester rouges quand on les active.

- `gba-ppu` : `Ppu` dérivant `Serialize` + `Deserialize`, `Default`,
  `vram_mut() -> &mut [u8]`, `vram() -> &[u8]`,
  `render_scanline(y: u16) -> Vec<u16>` (longueur `SCREEN_WIDTH`, valeurs
  neutres), `framebuffer() -> &[u16]` (longueur `SCREEN_WIDTH * SCREEN_HEIGHT`).
  `serde` est ajouté aux dépendances du crate.
- `gba-mcp` : `RingBuffer<T>` dérivant `Serialize` + `Deserialize`,
  `new(capacity)`, `push(T)`, `rewind(frames) -> Option<&T>`, `len()`,
  `is_empty()` — historique vide, `rewind` rend `None`.

Aucune évolution de `gba-core`, aucun `.unwrap()` / `.expect()` / `panic!()`.

## Critères d'acceptation de la vague

- Une seule PR de contrats, fusionnée par l'humain avant toute implémentation.
- Un verdict `gate.sh` vert par ticket, rejoué par l'orchestrateur, avec
  `GBA_DIFF_BASE=integ/w1` sur chaque branche de ticket.
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté par une
  branche `feat/*`, aucun `.unwrap()` / `.expect()` / `panic!()` dans `crates/*`.
- Le verdict 14 suites reste inchangé : aucun ticket ne touche au timing.
- `tests/README.md` n'est régénéré qu'à la fin de la vague, depuis les deux
  journaux réels.
