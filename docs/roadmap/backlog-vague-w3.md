# Backlog — Vague W3 (mode 0 PPU, désassembleur MCP, PSG APU)

Règles de la vague (ADR-006) : tests d'abord (`test/*`, `#[ignore = "WIP"]`),
puis implémentation (`feat/*`) depuis `integ/w3`, `scripts/gate.sh` vert avant
chaque fusion dans la vague, verdict 14 suites par ticket, audit
`@qa-reviewer`, fusion finale de la PR en *merge-commit*. Les deux portes
humaines ne sont jamais franchies par un sous-agent.

## Admissibilité (§1 de la commande `/wave`)

- **Dépendances livrées** : S3-01 (mode 3, vague W1) fournit le framebuffer,
  la VRAM et `render_scanline` ; le décodeur pur `gba-cpu::decode`
  (`decode_arm`/`decode_thumb`) est livré et vérifié par ses vecteurs ;
  `gba-core::Scheduler` est livré (S2-01).
- **Aucun ticket de cycles** : aucun ticket ne modifie le modèle de cycles de
  `gba-cpu` ou `gba-mem`. Le verdict de référence doit donc rester inchangé —
  tout écart signalerait un effet de bord hors périmètre.
- **Périmètres disjoints** : `crates/gba-ppu/` et `crates/gba-apu/` relèvent de
  `@dev-media`, `crates/gba-mcp/` de `@dev-mcp` ; trois crates distincts, aucun
  fichier partagé, aucun `crates/gba-core/` touché.
- **Base au cadrage** : `origin/main = 9bc5c32`, arbre propre, ROMs épinglées
  présentes (non suivies, copiées dans les worktrees). La branche
  d'intégration a ensuite absorbé `origin/main` après la révision #103. Verdict
  de référence déjà rejoué par la vague W2 et consigné dans le LEDGER généré —
  aucune valeur n'est recopiée ici.

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S3-02** | W3 | Rendu **mode 0** d'une scanline : tuiles 4bpp, BG0, palette, défilement horizontal | `@dev-media` | `test/ppu-mode0` → `feat/ppu-mode0` | `tests/ppu_mode0.rs` (nouveau, QA) | S3-01 (W1) | ✅ **Livré** (contrats #102, révision #103, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |
| **S4-02** | W3 | **Désassembleur live** ARM/Thumb réutilisant le décodeur pur de `gba-cpu` | `@dev-mcp` | `test/mcp-disassembler` → `feat/mcp-disassembler` | `tests/mcp_disassembler.rs` (nouveau, QA) | `decode_arm`/`decode_thumb` (livré) | ✅ **Livré** (contrats #102, révision #103, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |
| **S4-03** | W3 | **PSG canal 1** (onde carrée) : registres `SOUND1CNT_*`, génération d'échantillons déterministe | `@dev-media` | `test/apu-psg` → `feat/apu-psg` | `tests/apu_psg.rs` (nouveau, QA) | S2-01 (`Scheduler`) | ✅ **Livré** (contrats #102, révision #103, implémentation et verdict rejoués par ticket ; table et provenance dans le LEDGER généré) |

## Surfaces d'API à amorcer dans la PR A

Comme pour la vague W1, les trois crates cibles sont des squelettes : la PR de
contrats contient, **outre les tests `#[ignore = "WIP"]`**, des amorces d'API
**non fonctionnelles** écrites par les propriétaires des crates. Aucune règle
métier n'est implémentée à ce stade : les tests doivent rester rouges une fois
activés. Aucune évolution de `crates/gba-core/`.

### `gba-ppu` (S3-02) — `@dev-media`

- `Ppu::set_mode(&mut self, mode: u8)`, `Ppu::mode(&self) -> u8` ;
- `Ppu::set_bg0_control(&mut self, value: u16)`, `Ppu::set_bg0_offset(&mut self, x: u16, y: u16)` ;
- `Ppu::palette(&self) -> &[u8]`, `Ppu::palette_mut(&mut self) -> &mut [u8]` (1 Ko, palette RAM) ;
- existants conservés : `vram()`, `vram_mut()`, `render_scanline(y)`, `framebuffer()` ;
- état sérialisable (`Serialize` + `Deserialize`) — nouveaux champs avec valeurs par défaut.

### `gba-mcp` (S4-02) — `@dev-mcp`

- `pub fn disassemble_arm(word: u32) -> String` ;
- `pub fn disassemble_thumb(halfword: u16) -> String` ;
- dépendance déjà déclarée sur `gba-cpu` (décodeur uniquement) ; fonctions pures,
  sans état, sans horloge système.

### `gba-apu` (S4-03) — `@dev-media`

- `pub struct Apu` dérivant `Serialize` + `Deserialize`, `Default`/`new()` ;
- `Apu::write16(&mut self, addr: u32, value: u16)` (décodage `SOUND1CNT_L/H/X`) ;
- `Apu::step(&mut self, cycles: u64)`, `Apu::sample(&self) -> i16` ;
- zéro allocation par échantillon, déterminisme strict, aucun `Instant`/`rand`.

## Contrats attendus (écrits par `@qa-reviewer` avant tout code)

### S3-02 — `tests/ppu_mode0.rs`

1. **Sélection du mode** — `set_mode(0)` est conservé dans l'état et ne modifie
   pas le framebuffer ; `mode()` le restitue.
2. **Tuile 4bpp** — une tuile 8×8 écrite à la base de tuiles annoncée par
   `BG0CNT`, palette indexée via `palette_mut()`, donne sur `render_scanline(y)`
   les demi-mots RGB555 attendus (little-endian) ; l'index 0 reste transparent
   (couleur de fond).
3. **Défilement** — `set_bg0_offset(x, y)` décale la ligne rendue sans réallouer
   le framebuffer.
4. **Garde** — sérialisation aller-retour conserve mode/BG0/palette/VRAM ; aucun
   `unwrap`/`expect`/`panic!`/`Instant`/`rand` ajouté ; aucune assertion existante
   modifiée ; la table de `timing.c` n'est pas concernée.

### S4-02 — `tests/mcp_disassembler.rs`

1. **Vecteurs ARM** — `0xE3A00042` → mnémonique `mov`, registre `r0` et
   immédiat `0x42` ; `0xE7910002` → `ldr` avec `[r1, r2]` ; `0xE92D4FF0` →
   `push`. Vecteurs vérifiés par `tests/cpu_decode_arm.rs`.
2. **Vecteurs Thumb** — `0x46C0` → `mov r8, r8` ; `0x4770` → `bx lr`
   (vérifiés par `tests/cpu_decode_thumb.rs`).
3. **Totalité** — un encodage indéfinis renvoie une chaîne déterministe
   (pas de panic, pas de chaîne vide) ; les deux fonctions sont pures et
   reproductibles.
4. **Garde** — aucune horloge système, aucun état global, aucun appel réseau ;
   commentaires FR.

### S4-03 — `tests/apu_psg.rs`

1. **Décodage des registres** — `SOUND1CNT_H` (duty bits 6-7 : 12,5 / 25 / 50 /
   75 %) et `SOUND1CNT_X` (fréquence bits 0-10, bit 15 = redémarrage) sont
   conservés et pilotent le générateur.
2. **Forme d'onde** — à duty 50 %, `sample()` alterne signes par demi-période
   dérivée de `2048 − frequency` (GBATEK) ; la séquence est déterministe sur
   un nombre fixe de `step(cycles)`.
3. **Invariants** — zéro allocation dans le chemin d'échantillonnage (contrôle
   de structure), aller-retour `serde` de l'état, aucun `Instant`/`rand`,
   aucun `unwrap`/`expect`/`panic!`.

Les contrats sont des **contrats de structure** là où une mesure murale serait
non déterministe, dans le style de `tests/vague_workflow.rs` et `tests/mem_bench.rs`.

## Critères d'acceptation de la vague W3

- Une seule PR de contrats (`test/w3-contracts`) fusionnée par l'humain avant
  tout code ; une seule PR d'intégration (`integ/w3`) fusionnée en
  merge-commit par l'humain.
- `gate.sh` = 0 rejoué par l'orchestrateur sur chaque branche de ticket avec
  `GBA_DIFF_BASE=integ/w3`, puis `check-perimeter.sh` = 0, puis verdict 14
  suites avant chaque `git merge --no-ff`.
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté par une branche
  `feat/*`, aucun `crates/gba-core/` touché, aucun ajustement empirique.
- Verdict strictement inchangé (aucun ticket de cycles) ; LEDGER régénéré une
  seule fois depuis les journaux réels, sans valeur manuscrite.
- Worktrees et branches de ticket supprimés juste après leur fusion dans la
  vague.

## Réparation documentaire jointe

Les deux lignes de `docs/roadmap/backlog-vague-w1.md` portaient encore
`⬜ Contrats TDD en cours` alors que la vague W1 est livrée depuis la PR #98.
La PR A les passe en ✅ livré — aucun code ni test concerné.

## Révisions de contrat (PR #103)

Deux fixtures de la PR #102 contredisaient la source de vérité matérielle et
ont été corrigées par `@qa-reviewer`, avec une porte humaine sur `main` avant
toute fusion d'implémentation :
- **S3-02** : octet de tuile `0x2F` → `0xF2` (GBATEK : nibble bas = pixel
  gauche) et `BG0VOFS = 1` → `0` avec attente `HOFS = 3` ajustée au dot 15 puis
  au fond ; l'implémentation reste strictement GBATEK.
- **S4-03** : ap5 comparait le futur restauré au passé consommé, ce qui
  imposait `sample(phase) = −sample(phase)` malgré l'antipériodicité GBATEK ;
  la comparaison porte désormais sur les futurs depuis un état identique. Le
  modèle APU sérialise intégralement sa phase absolue — aucun `#[serde(skip)]`,
  aucun champ reconstruit, Time-Travel préservé.
