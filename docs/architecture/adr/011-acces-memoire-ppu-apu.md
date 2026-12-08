# ADR-011 : Accès mémoire partagé PPU/APU au bus (W13)

- **Date :** 2026-12-08
- **Statut :** Accepté — livré
- **Auteur :** `@architect`
- **Crates impactés :** `gba-core` (contrat W13-08, cette PR), `gba-mem` (surcharge `raw_read16` livrée), `gba-ppu` (rendu bus-backed générique livré), `gba-apu` (modèle d'entrée conservé), `gba-app` (câblage hôte différé en PR A, puis livré en W14, hors de cette PR), `tests/` (contrats TDD de `@qa-reviewer`)

## Contexte

L'audit W12 a mis au jour deux états disjoints. `gba-mem::MemoryMap` détient
les régions vidéo et y reçoit les écritures du CPU et du DMA ; `gba-ppu::Ppu`
détient ses propres vecteurs `vram`, `palette` et `oam`, que lisent
`render_scanline` et `composer_sprites`. Une écriture applicative n'atteint
donc jamais le framebuffer. Côté audio, l'ADR-007 a posé le pont d'écritures
(`note_audio_write` / `drain_audio_writes`), mais le câblage des FIFO est
encore à livrer ; l'APU ne doit pas pour autant devenir propriétaire d'une
copie de la mémoire.

GBATEK « Internal Memory Map » impose **une seule** RAM de palette
(`05000000h-050003FFh`, 1 Ko), **une seule** VRAM (`06000000h-06017FFFh`,
96 Ko utiles dans une fenêtre de 128 Ko) et **une seule** OAM
(`07000000h-070003FFh`, 1 Ko). Le CPU y écrit, les périphériques doivent y
lire les mêmes données. Ces régions et les registres I/O sont des bus 16 bits
(GBATEK « Bus-Width ») : l'unité d'observation canonique est le demi-mot
aligné sur 2.

Trois contraintes structurent la décision :

1. **ADR-001** : tous les échanges inter-crates passent par `gba-core`, avec
   généricité statique (`<B: Bus>`) et état matériel `Serialize + Deserialize`
   pour le *Time-Travel* ; aucun `dyn`, aucun `Arc<Mutex<...>>`.
2. **ADR-004** : le `Scheduler` appartient au bus. Faire lire la vidéo au PPU
   par `Bus::read16` facturerait des waitstates, modifierait l'open bus, les
   timers, les IRQ et le prefetch, et dégraderait le verdict matériel.
3. **ADR-007** : le pont audio est un miroir d'écritures sans cycle propre ;
   le modèle « valeur pure, file dans l'émetteur, consommateur générique »
   est repris ici pour la lecture, sans introduire de second mécanisme
   d'échange.

## Décision

### 1. Une seule méthode neutre sur `Bus`

```rust
pub trait Bus {
    // ... lectures/écritures et méthodes de timing inchangées ...

    /// Lecture d'observation, sans effet de bord ni cycle.
    fn raw_read16(&self, addr: u32) -> u16 {
        let _ = addr;
        0
    }
}
```

`raw_read16` est une lecture **immuable** de l'état déjà présent dans le bus :
elle n'appelle ni le `Scheduler`, ni `advance_time`, ni `Bus::tick`, ni
`Bus::read16`, ne prélève pas `Bus::take_access_cycles`, ne touche ni aux IRQ,
ni au DMA, ni à l'open bus, ni au prefetch, ni aux timers. La valeur retournée
est purement dérivée de l'état sérialisable du bus (ADR-001) : l'observation
est reproductible et rejouable.

Le défaut `0` a garanti l'absence de régression à la livraison du contrat :
`FlatBus`, `StubBus`, `TestBus` et `BusReveil` n'ont pas été modifiés.
`MemoryMap` a depuis reçu dans `gba-mem` la surcharge livrée de `raw_read16`,
sans cycle encodé ; la PR de contrat n'a modifié aucune implémentation
existante.

### 2. Séquence d'appels attendue (contrat pour les agents)

1. Le CPU ou le DMA écrit en VRAM, palette, OAM ou I/O via `Bus::write8` /
   `write16` / `write32` de `gba-mem` ; la carte mémoire reste l'unique
   propriétaire des régions.
2. À une frontière déterministe (typiquement `Event::HBlankStart`), l'hôte
   `gba-app` possède simultanément le bus et le PPU et transmet le bus par
   référence : `ppu.render_scanline_from(ligne, &bus)` avec `B: Bus`.
3. Le PPU compose la scanline en appelant `bus.raw_read16(addr)` aux adresses
   GBATEK (VRAM, palette, OAM, `DISPCNT`/`BG0CNT`/défilements). Il ne tick
   jamais le bus et ne détient aucune copie des régions.
4. Le temps continue d'avancer exclusivement par les cycles du CPU et du
   `Scheduler` ; le rendu n'en génère aucun. L'émission HBlank/VBlank reste
   la responsabilité de `gba-mem`.
5. L'APU conserve son modèle d'entrée : les écritures I/O et DMA vers ses
   registres arrivent par le pont ADR-007 (`drain_audio_writes`), et
   `Apu::step(cycles)` reste la seule source de cadence audio.
   `raw_read16` fournit symétriquement une observation en lecture sans que
   l'APU dépende de `gba-mem` ; aucun appelant n'est ajouté dans cette PR.

La source de vérité sur le bus reste la carte mémoire : aucun tampon miroir,
aucun recopiage depuis/vers le PPU ou l'APU, aucune allocation par scanline.

### 3. Options écartées

- **Utiliser `Bus::read16` depuis le PPU** : facturation des waitstates,
  effets de bord I/O, désynchronisation du verdict matériel (ADR-004/010).
- **Étendre le pont d'écritures ADR-007 aux régions vidéo** (plan B) :
  corrigerait le symptôme en maintenant deux copies et imposerait un drain
  par écriture ; la lecture pure supprime la duplication à la source.
- **Ajouter un trait `VideoMemory` à tranches dédié** : contrat parallèle,
  surfaces d'API supplémentaires et risque de divergence avec le bus réel.
  Un seul demi-mot immuable suffit à lire VRAM, palette, OAM et registres,
  avec dispatch statique et sans allocation.
- **`dyn Bus` ou `Arc<Mutex<...>>` partagé** : dispatch dynamique dans la
  boucle de rendu, verrous croisés, état non sérialisable (ADR-001).

## Conséquences

- **Avantages :** une seule source de vérité matérielle ; aucun cycle ajouté,
  donc aucun risque de régression des suites Timing/IRQ ; Time-Travel intact ;
  `gba-ppu` et `gba-apu` restent génériques sur `gba-core` sans dépendance
  croisée vers `gba-mem`.
- **Livraisons :** `@dev-core` a surchargé `raw_read16` dans `gba-mem` par un
  accès direct aux régions (sans `Bus::read16`, sans cycle encodé) ;
  `@dev-media` a rendu le PPU générique sur `B: Bus` et fourni
  `render_scanline_from`, couvert par les contrats armés ; `@qa-reviewer` a
  verrouillé l'absence de copies privées sur ce chemin et l'identité du
  verdict 14 suites avant/après, sans gain annoncé. Le CPU et le DMA ne
  doivent **jamais** emprunter `raw_read16`.
- **Périmètre et historique :** la PR de contrat ne livrait que `raw_read16` et
  cet ADR ; le câblage de l'hôte `gba-app` sur `on_hblank` a été différé en PR A,
  puis livré en W14 via `MemoryMap::pour_chaque_evenement` → `App::on_event` →
  `on_hblank` → `render_scanline_from`, couvert par `tests/w14_host_render.rs`
  (3 contrats armés). Le helper `render_scanline_local` conserve un chemin
  headless sans cycle ni copie de régions. La décision normative reste
  inchangée : lecture pure `raw_read16`, aucun cycle encodé, aucun `dyn`.
