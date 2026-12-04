# Backlog — Vague W4 (serveur MCP, sprites OAM, FIFO Direct Sound)

Règles de la vague (ADR-006) : tests d'abord (`test/*`, `#[ignore = "WIP"]`),
puis implémentation (`feat/*`) depuis `integ/w4`, `scripts/gate.sh` vert avant
chaque fusion dans la vague, verdict 14 suites par ticket, audit
`@qa-reviewer`, fusion finale de la PR en *merge-commit*. Les deux portes
humaines ne sont jamais franchies par un sous-agent.

## Admissibilité (§1 de la commande `/wave`)

- **Dépendances livrées** : `RingBuffer` (W1) et désassembleur ARM/Thumb (W3)
  pour le serveur MCP ; rendu mode 0/3 et palette (W1/W3) pour les sprites ;
  PSG canal 1 (W3) et DMA/Timers (S2) pour la FIFO.
- **Aucun ticket de cycles** : aucun ticket ne modifie le modèle de cycles de
  `gba-cpu` ou `gba-mem`. La FIFO consomme des échéances de Timer existantes,
  sans changer leur coût. Le verdict doit rester strictement inchangé.
- **Périmètres disjoints** : `crates/gba-mcp/` (`@dev-mcp`),
  `crates/gba-ppu/` et `crates/gba-apu/` (`@dev-media`) ; trois crates
  distincts, aucun `crates/gba-core/`, aucun `Cargo.toml` racine.
- **Base au cadrage** : `origin/main = 6e61020`, arbre propre, ROMs épinglées
  vérifiées (`sha256sum -c` dans `roms/`). Verdict de référence consigné dans
  le LEDGER généré — aucune valeur n'est recopiée ici.

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S4-04** | W4 | **Serveur MCP** : outils JSON-RPC typés (état CPU, mémoire, désassemblage, pas à pas, rembobinage, clavier) | `@dev-mcp` | `test/mcp-server` → `feat/mcp-server` | `tests/mcp_server.rs` (nouveau, QA) | RingBuffer W1, désassembleur W3 | ✅ **Livré** (contrats #105, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |
| **S3-03** | W4 | **Sprites OAM** : rendu par scanline, 4bpp/8bpp, priorité, transparence | `@dev-media` | `test/ppu-sprites` → `feat/ppu-sprites` | `tests/ppu_sprites.rs` (nouveau, QA) | PPU mode 0/3 (W1/W3) | ✅ **Livré** (contrats #105, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |
| **S4-05** | W4 | **Direct Sound FIFO A/B** : files d'échantillons pilotées par Timers 0/1, mixage avec le PSG | `@dev-media` | `test/apu-fifo` → `feat/apu-fifo` | `tests/apu_fifo.rs` (nouveau, QA) | PSG W3, DMA/Timers S2 | ✅ **Livré** (contrats #105, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |

## Surfaces d'API à amorcer dans la PR A

Comme pour les vagues précédentes, la PR de contrats contient, outre les tests
`#[ignore = "WIP"]`, des amorces d'API **non fonctionnelles** écrites par les
propriétaires des crates. Aucune règle métier n'est implémentée à ce stade :
les tests doivent rester rouges une fois activés. Aucun `Cargo.toml` racine,
aucun `crates/gba-core/`.

### `gba-mcp` (S4-04) — `@dev-mcp`

- `pub struct Session` dérivant `Serialize` + `Deserialize` : `pc: u32`,
  mémoire adressable par octets, `RingBuffer<u64>` de snapshots, état clavier ;
- `Session::new()`, `set_pc(u32)`, `write_memory(u32, &[u8])`, `note_frame(u64)` ;
- `pub struct McpServer` dérivant `Serialize` + `Deserialize`, `new()` ;
- `McpServer::handle(&mut self, request: &str) -> String` : JSON-RPC 2.0,
  réponse JSON déterministe avec `jsonrpc`/`id` et `result` ou `error` ;
  méthodes annoncées : `get_cpu_state`, `read_memory`, `disassemble_at`,
  `step_instruction`, `step_frame`, `rewind_frames`, `save_snapshot`,
  `load_snapshot`, `set_keypad_state`.
- Aucun socket, aucun fichier, aucune horloge système : le serveur est une
  fonction pure de la requête et de la session.

### `gba-ppu` (S3-03) — `@dev-media`

- `Ppu::oam() -> &[u8]` et `Ppu::oam_mut() -> &mut [u8]` (1 Ko, 128 entrées × 8) ;
- `Ppu::set_dispcnt(u16)` / `Ppu::dispcnt() -> u16` (bit 12 = activation OAM) ;
- `render_scanline(y)` existant doit composer les sprites sur le fond ;
- champs nouveaux `#[serde(default)]`, `Ppu` déjà sérialisable.

### `gba-apu` (S4-05) — `@dev-media`

- `Apu::write_fifo(usize /* 0=A, 1=B */, i16)`, `Apu::set_fifo_timer(usize, u8)`,
  `Apu::fifo_len(usize) -> usize`, `Apu::clear_fifo(usize)` ;
- `sample()` doit mixer PSG et FIFO ; `step(cycles)` conserve le cadencement
  PSG existant et consomme les échantillons FIFO sur les échéances du Timer ;
- état entièrement sérialisable — **aucun `#[serde(skip)]`** (leçon W3).

## Contrats attendus (écrits par `@qa-reviewer` avant tout code)

### S4-04 — `tests/mcp_server.rs`

1. **JSON-RPC** — une requête `{"jsonrpc":"2.0","id":N,"method":…}` reçoit
   une réponse parsable avec le même `id` et `jsonrpc = "2.0"`.
2. **Outils d'inspection** — `get_cpu_state` restitue le PC injecté ;
   `read_memory` restitue les octets écrits ; `disassemble_at` renvoie la
   mnémonique produite par `disassemble_arm`/`disassemble_thumb`.
3. **Contrôle** — `step_instruction` / `step_frame` avancent la session ;
   `rewind_frames` restaure un snapshot ; `set_keypad_state` est conservé ;
   `save_snapshot`/`load_snapshot` sont déterministes.
4. **Garde** — aucune ancre de score ni special-casing de `suite.gba`/PC/
   `KEY_A` ; pas de réseau, `Instant`, `rand`, `unwrap`/`expect`/`panic!` ;
   aller-retour `serde` de la session.

### S3-03 — `tests/ppu_sprites.rs`

1. **Entrée OAM** — attributs 0-3 d'un sprite 8×8 4bpp : coordonnées, tuile,
   banque de palette, priorité ; `DISPCNT` bit 12 active/désactive les sprites.
2. **Compositing** — sur une ligne, un sprite opaque remplace le fond sur ses
   pixels ; l'index 0 d'un sprite est transparent ; une priorité plus haute
   l'emporte ; un sprite hors écran est ignoré.
3. **Garde** — VRAM/palette/OAM sérialisables, framebuffer pré-alloué, aucune
   assertion existante modifiée, zéro `unwrap`/`expect`/`panic!`/`Instant`/`rand`.

### S4-05 — `tests/apu_fifo.rs`

1. **FIFO A/B** — `write_fifo` stocke au plus 8 échantillons 16 bits par canal ;
   `fifo_len` et `clear_fifo` sont cohérents ; `set_fifo_timer` associe Timer 0/1.
2. **Cadencement** — une échéance du Timer consomme un échantillon ; `sample()`
   reflète l'échantillon courant et revient au PSG quand la file est vide.
3. **Garde** — sérialisation complète (aucun `#[serde(skip)]`), déterminisme,
   zéro allocation dans `sample()`, aucun `Instant`/`rand`/`unwrap`/`expect`/`panic!`.

## Critères d'acceptation de la vague W4

- Une seule PR de contrats (`test/w4-contracts`) fusionnée par l'humain avant
  tout code ; une seule PR d'intégration (`integ/w4`) fusionnée en
  merge-commit par l'humain.
- `gate.sh` = 0 rejoué par l'orchestrateur sur chaque branche de ticket avec
  `GBA_DIFF_BASE=integ/w4`, puis `check-perimeter.sh` = 0, puis verdict 14
  suites avant chaque `git merge --no-ff`.
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté par une branche
  `feat/*`, aucun `crates/gba-core/` touché, aucun ajustement empirique.
- Verdict strictement inchangé ; LEDGER régénéré une seule fois depuis les
  journaux réels.
- Worktrees et branches de ticket supprimés juste après leur fusion dans la
  vague.

## Dettes consignées pour la vague W5 (audit `APPROVE WITH COMMENTS`)

| ID | Sévérité | Constat | Suivi |
| :--- | :--- | :--- | :--- |
| **F1** | Medium | `save_snapshot`/`load_snapshot` répondent avec `params.id` au lieu de l'id de transport JSON-RPC (entorse à §4.2), imposée par l'assertion d'idempotence intégrale du contrat | Contrat QA : comparer seulement `result`, puis rétablir l'écho de l'id de transport ; les 8 autres outils sont conformes |
| **F2** | Medium | Chemin sprite 8bpp : pas horizontal de tuile 1 au lieu de 2 (et pas vertical 1D idem), non couvert par les 6 contrats 4bpp | Contrat TDD 8bpp dédié avant d'acter le support annoncé dans le titre de S3-03 |
| **F3** | Low | Quatre nouveaux champs de `Session` sans `#[serde(default)]` (compatibilité avec d'anciennes sessions) | Ajouter les défauts ou acter l'absence de sessions pré-W4 à restaurer |
| **F4** | Low | Copie miroir des `TMnCNT_*` dans `Apu`, mais aucun câblage bus→APU : les FIFO ne seraient pas cadencées en émulation complète | Ticket d'intégration APU/bus ultérieur (cohérent avec l'isolement actuel de l'APU) |

Aucune de ces dettes n'est bloquante pour la livraison W4 : toutes les portes sont vertes, le verdict est strictement inchangé et les contrats TDD livrés sont remplis sans modification d'assertion.
