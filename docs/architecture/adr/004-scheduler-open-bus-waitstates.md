# ADR-004 : Propriété du `Scheduler`, *open bus* et *waitstates* (Sprint 2)

- **Date :** 2026-11-28
- **Statut :** Accepté — **§2 révisé le 2026-11-29 sur preuve (S2-10, 3 canaux)**, **§3 complété le 2026-12-02 (S2-18 lot A, latence de dispatch IRQ)**, **§3 révisé le 2026-12-02 sur mesure (lot A : décision (ii), cible et observable du repli — `arch/irq-granularity`)**, **§3 entériné le 2026-12-02 après mesure de S2-16b (cible `+94`, DMA événementielle `at + 7`, consommation d'échéance — `arch/irq-granularity-adr`)**
- **Auteur :** `@architect`
- **Crates impactés :** `gba-mem`, `gba-core` (trait `Bus`), `gba-cpu` (comptage des cycles)

## Contexte

Le [backlog Sprint 2](../../roadmap/backlog-sprint2.md) ouvre trois questions
structurantes avant les tickets S2-02 à S2-08 :

1. **Qui possède le `Scheduler` ?** `../workspace-and-rules.md` dit « le bus
   (`gba-mem`) porte le `Scheduler` » — à verrouiller en contrat.
2. **Open bus** : que lisent les adresses non mappées ? (Les *I/O read tests*
   de `mgba-emu/suite`, 123 tests, ciblent précisément ce comportement.)
3. **Waitstates** : le timing réel dépend des attentes GamePak (4/2/3/2,
   *prefetch*) — or `Cpu::step_instruction` compte aujourd'hui 1 cycle par
   instruction et le trait `Bus` ne porte aucune notion de coût.

## Décision

### 1. `gba-mem` est le propriétaire unique du `Scheduler`

- Une instance unique, créée avec la machine, exposée par
  `MemoryMap::scheduler()` / `scheduler_mut()`.
- Le passage du temps est appelé par l'exécuteur **après chaque instruction**
  via la méthode **`Bus::tick(n_cycles)`** (à implémentation par défaut : no-op,
  même mécanisme que le compteur d'accès §3) ; le bus propriétaire déclenche
  `HBlank`, `VBlank`, débordements de Timers et transferts DMA au cycle exact.
- **Aucun `Arc<Mutex<...>>`** (règle inchangée) : le CPU possède le bus, le
  bus possède le `Scheduler`.

### 2. Open bus : décision revue sur preuve (S2-10)

- **Preuve reçue** (S2-10, suite `mgba-emu/suite`, tests *I/O read*, 130
  attentes) : les registres I/O *write-only* et la zone inutilisée
  (`04000400h-0FFFFFFFh`) doivent renvoyer la **dernière instruction
  pré-fetchée** — le test place `.word 0xDEADDEAD` juste après le `ldrh`
  pour rendre cette valeur déterministe (79 attentes `0xDEAD` ; les 14
  adresses inutilisées documentées lisent `0`, les 51 autres appliquent un
  masque de lecture GBATEK).
- **Décision :** le trait `Bus` gagne `set_open_bus(value)` (défaut `0`,
  même mécanisme que `tick`/`irq_pending`) ; `Cpu::step_instruction` pousse
  la valeur avant chaque instruction (pipeline à deux profondeurs : Thumb =
  demi-mot à `fetch + 4`, ARM = mot à `fetch + 8`).
- **Portée (3ᵉ révision, S2-10) :** les preuves sont désormais reçues pour
  **quatre canaux** :
  1. **I/O** : open bus = pré-fetch (PR `feat/mem-io-read`) ;
  2. **DMA** sur BIOS/mémoires inutilisées : **traces** du bus — dernière
     unité réellement transférée (PR `fix/mem-dma-gbatek`) ;
  3. **CPU** sur mémoires inutilisées (`00004000h-01FFFFFFh`,
     `10000000h+`) : **pré-fetch assemblé** — ARM `[$+8]`, Thumb `[$+4]`
     dupliqué + rotation/isolement d'adresse (PR `feat/cpu-open-bus-unused`) ;
  4. **Protection BIOS** (lecture avec PC hors BIOS = *dernier opcode
     fetché*) : **prouvée** par `suite.gba` avec l'image officielle
     (`roms/gba_bios.bin`, MD5 `a860e8c0b6d573d191e4ec7db1b1e4f6`,
     placement manuel ADR-003) — les 10 attentes de la section
     « BIOS load » (`04 20 A0 E3` décalé par les rotations ARM7) valident
     le modèle mGBA `biosPrefetch` : capture à la sortie de la région
     exécutée (mot à `PC+8`) + `movs pc, lr` (`188h`) après SWI → pré-fetch
     `[18Ch, 190h]` = `E3A02004` (PR `arch/bios-protection` +
     `feat/mem-bios-protection`) — **suite Memory : 10 → 0 échec**.
  Il **reste** éventuellement l'ouverture du pré-fetch aux autres régions
  déjà couvertes par des preuves spécifiques (aucune attente en attente).
- La continuité des `FlatBus` d'ADR-003 est préservée : `open_bus` vaut `0`
  tant que le CPU ne l'a pas poussé — les 2 suites de référence restent à
  100 %.

### 3. Waitstates : compteur d'accès avec défauts dans le trait `Bus`

Le trait `Bus` **garde sa signature** (aucune rupture pour `FlatBus`, `gba-cli`
et les tests) et s'enrichit de deux méthodes **à implémentation par défaut** :

```rust
pub trait Bus {
    // ... lectures/écritures inchangées ...

    /// Remet à zéro le compteur d'accès de l'instruction en cours.
    fn reset_access_cycles(&mut self) {}
    /// Consomme et retourne les cycles d'accès mémorisés (0 par défaut).
    fn take_access_cycles(&mut self) -> u64 { 0 }
}
```

- `Cpu::step_instruction` : `reset_access_cycles()` avant l'exécution,
  `take_access_cycles()` après → `cycles = 1 + accès` (le *1* = coût de
  décodage/exécution de base, placeholder conservé).
- **S2-02** livre la carte **sans timing** (compteur toujours 0).
- **S2-03** branche le `Scheduler` ; **S2-12** ajoute les *waitstates*
  GamePak derrière `take_access_cycles` — **livré** (`arch/waitstates` +
  `feat/mem-waitstates`, modèle mGBA validé par `suite.gba`) :
  - tables `region_waits` = `(N16, S16, N32, S32)` (WAITCNT bits 0-10,
    EWRAM 2/2/5/5, interne 0) ; accès de données comptés au niveau le
    plus externe (`charge = N + 2`, `écriture = N + 1`) ;
  - par instruction : `1 + S(fetch)` + accès + pénalité `N − S` si
    load/store + refill `2 + N + S` si écriture du PC (B/BL/BX/LDR-PC/
    LDM-PC/SUBS-PC) + entrées IRQ/SWI = `ARMWritePC` ;
  - fenêtre *spéculative* (`set_speculative`) : pré-fetch open bus et
    fetch réel non comptés (leur coût = `fetch_cycles`) ;
  - **verdict** : suite Timing **6 → 306/2020**, total 14 suites
    **3438 → 3720**.
  - **correctif de régression (S2-12c)** : `step_instruction` relisait
    l'opcode ARM avec `read32(fetch)` **après** `set_speculative(false)`,
    alors que le mot avait déjà été lu dans la fenêtre spéculatif. Ce
    second fetch était comptabilisé comme un accès de données
    (`N + 2`) plus la pénalité `N − S` : **`2×N16 + 3` cycles de trop par
    instruction ARM** (`nop` en ROM = 17 au lieu de 6). Mesuré puis corrigé
    en TDD (`tests/cpu_exec_arm.rs`, RED 17 → GREEN 6) ; le chemin Thumb
    était épargné car il réutilise le `raw` déjà lu.
    **verdict : Timing 304 → 758/2020, total 3726 → 4246**.
  - **cycles MUL (S2-13, livré)** : GBATEK « 1S+mI » — `m` = 1..4 selon
    les bits de poids fort de **Rs** (signé : 0 *ou* 1, non signé : 0
    seul), `+1I` MLA/UMULL/SMULL, `+2I` UMLAL/SMLAL — **plus** l'attente
    `N − S` que mGBA ajoute même sans accès de données
    (`DEFINE_MULTIPLY_INSTRUCTION_*`). `multiply_wait()` + la règle
    Thumb (comptée sur **Rd original**, mGBA `ARM_WAIT_SMUL(rd, 0)`).
    **verdict : Timing 758 → 976/2020.**
    - **preuve de justesse** : 498 − 218 = **280** = exactement le nombre
      de colonnes **prefetch** des tests MUL (50×4 + 10×8). Toutes les
      colonnes non-`P` passent : il ne reste que le bit 14.
    - la suite `Multiply long tests` (52/72) est **inchangée** → ses 20
      échecs ne sont **pas** des cycles (valeur/opcode), à traiter hors
      S2-12.
  - **SWI `ArcTan`/`ArcTan2` (S2-14, livré)** : `0x09`/`0x0A` tombaient
    dans le `_ => {}` de `exec_swi` (**r0 inchangé**) — la suite
    `bios-math.c` leur impute 5 champs par cas. Fidélité à **l'HLE BIOS de
    mGBA** (`src/gba/bios.c`, `_ArcTan`/`_ArcTan2`), oracle des valeurs
    attendues : polynôme de Horner Q14 (`t = -(x*x >> 14)`, 7
    coefficients depuis `0xA9`, troncature `int16_t` de `r0`), secteurs
    d'`ArcTan2` (rapport `y/x` ou `x/y`, `+0x8000` / `+0x10000` /
    `0x4000-` / `0xC000-`), `r1` = rapport (**inchange sur les axes**) et
    **`r3 = 0x170`** (constante mGBA `cpu->gprs[3] = 0x170`), `r2` et
    `NZCV` intacts (`outPsr = 0x1F` sur les 123 tests).
    **119 vecteurs** extraits de `bios-math.c` verrouillés en TDD
    (`tests/cpu_swi.rs`, RED `r3 = 0` → GREEN) + **correctif** : signe du
    quotient Div par zéro (GBATEK « endless loop » ; oracle mGBA `+1` si
    dividende ≥ 0, `-1` sinon — notre code était inversé).
    **verdict : suite BIOS math 292 → 615/615 (100 %), total 4449 → 4771.**
    - **cycles non traités (S2-18)** : le test `BIOS ArcTan` de `timing.c`
      attend 150 cycles ; GBATEK ne documente la durée d'aucun SWI, la
      dérivation reste empirique.
    - **note DMA (artefact)** : le correctif Div fait basculer DMA
      937 → 936. Les 3 seuls appels Div-par-zéro du run sont ceux de la
      suite BIOS math, exécutée **avant** DMA : `r0` change → lignes
      `savprintf` différentes en SRAM → `dma.c` (source = SRAM) lit d'autres
      octets. Même couplage journal/SRAM que ci-dessous, pas une
      régression d'émulation.
  - **buffer de prefetch (S2-15, livré)** : WAITCNT bit 14 était
    **ignoré** — les 4 colonnes `4000/4004/4010/4014` de `timing.c`
    recevaient la valeur « prefetch désactivé ». Modèle repris de mGBA
    **`GBAMemoryStall`** (contrat `Bus::prefetch_stall`, cycle `arch/*`
    PR #30) : le buffer (8 × 16 bits, GBATEK) est rempli pendant les temps
    morts et **paie l'accès courant**, y compris les attentes internes de
    multiplication (mGBA `ARM_WAIT_SMUL`/`ARM_WAIT_UMUL` → `memory.stall`).
    Deux conditions nécessaires (GBATEK) : prefetch actif **et** exécution
    en ROM ; fil d'eau `lastPrefetchedPc` conservé d'une instruction
    séquentielle à l'autre, remis à zéro à toute discontinuité (mGBA
    `GBASetActiveRegion`, appelé par `ARMWritePC`).
    - **refactor associé** : la pénalité `N − S` (`*_POST_BODY`) est
      désormais intégrée à `Bus::take_access_cycles` (elle peut être
      compensée par le buffer — contribution **toujours ≥ 0**, prouvé) ;
      le CPU ne l'ajoute plus, évitant un double comptage. Les
      multiplications passent par `Cpu::multiply_cycles` (`stall` + pénalité).
    - **verdict : suite Timing 976 → 1368/2020, total 4771 → 5166/7002.**
      Aucune autre suite ne bouge (DMA 936 → 939 = artefact
      journal/SRAM, ±3).
    - **reste S2-15b (mesuré, 104 colonnes)** : les colonnes prefetch
      **S = 1** (`4010`/`4014`) restent à 1 cycle près — 80 des 104.
      Écart **structurel, pas un bug de calcul** : pour `ldrh r2,[sp]`
      Thumb `4010`, `GBAMemoryStall(2)` vaut `2 − (4−1) − 2 = −3` et
      `THUMB_LOAD_POST_BODY = 4 − 1 = 3`, soit 0 — mGBA calcule donc
      `1 + 1 + 0 = 2` alors que la table attend **3**. Les 3 autres
      variantes (`4000`, `4004`, `4014`… sauf S=1) tombent juste. La
      table paraît **calée sur le matériel** là où le modèle mGBA
      dérive d'1 cycle ; à réconcilier avec S2-16 (granularité Timer,
      Calibration +2 inchangé) plutôt que par ajustement empirique.
  - **reste S2-12b** : *prefetch buffer* — colonnes `S = 1` (cf. S2-15b,
    104 colonnes) ; granularité *intra-instruction* des Timers
    (Calibration +2 cycles constants, qui s'annulent dans
    `value − calibration`), LDM/STM exact, cycles SWI, DMA (286).
  - **note DMA** : les tests `dma.c` lisent la **SRAM comme source**, où
    `savprintf` journalise — leur verdict dépend du contenu du journal
    (mesuré : 952 → 937 au parcours complet, mais **941 → 941** quand la
    suite tourne seule avec une SRAM vierge). C'est un artefact du harnais
    de `suite.gba`, pas une régression d'émulation.
- **fast-forward d'attente Halt/IntrWait (S2-07, contrat livré —
  `arch/tick-during-instruction`)** : `Bus::tick_during_instruction(cycles)`
  (défaut `tick`, ajout pur) fait avancer le temps **au milieu** d'une
  instruction sans clore la fenêtre S2-16 (ouverte par `set_exec_context`,
  fermée par le `tick` de fin) : les cycles d'attente s'accumulent avec ceux
  des lectures de compteur (`pre_ticked`), le tick de fin décompte
  `total − pre_ticked` et la frontière `départ + total` reste exacte — le
  total renvoyé par `step_instruction` inclut l'attente (jusqu'à ~280 896
  cycles pour `VBlankIntrWait` en une seule instruction), `run_frame` et la
  CLI ne sous-comptent rien. `MemoryMap` surcharge (livrée avec
  l'implémentation `feat/*` — tant que rien n'appelle la méthode, le défaut
  est inerte et aucun comportement ne bouge) ; le défaut `tick` couvre les
  bus sans fenêtre. Prédicat de réveil associé `Bus::wake_pending`
  (défaut `true`, GBATEK « IE AND IF ≠ 0, IME don't care » — distinct de
  `irq_pending`, qui exige `IME`) : voir la doc du trait.
- **fenêtre d'exécution imbriquée (contrat livré — `arch/nested-exec-window`)** :
  `Bus::enter_nested_execution()` / `Bus::exit_nested_execution()` (défauts
  **no-op**, ajout pur) sauvegardent et restaurent la fenêtre d'exécution
  S2-16 au profit d'une **boucle d'instructions imbriquée** exécutée au sein
  d'un SWI `Halt`/`IntrWait` (entrée IRQ + stub BIOS + handler utilisateur) —
  prérequis qui débloque les suites Timer *count-up* (673 échecs) et *misc*
  (11), restées bloquées après S2-07 (PR #40) :
  - **état couvert (bus)** : `in_instruction`/`pre_ticked`, compteur d'accès
    (`reset_access_cycles`/`take_access_cycles`) + fenêtre spéculative,
    contexte S2-15 (`set_exec_context`), état BIOS
    (`set_bios_exec`/`bios_prefetch`) ;
  - **responsabilité de l'appelant (`gba-cpu`)** : `Cpu::cycles` (les cycles
    imbriqués sont avancés et comptés **une seule fois** par leurs propres
    `step_instruction` — `exec_swi` ne doit pas les ajouter à son total),
    `Cpu::prefetch`, registres/mode/LR/SPSR ;
  - **forme : paires `enter`/`exit`, pas de closure `FnOnce`** — l'appelant
    (`Cpu::exec_swi`) doit piloter le CPU **pendant** la fenêtre, or le bus
    est un champ de `Cpu` : une closure `FnOnce(&mut Self)` emprunterait
    `self.bus` pour toute la durée de la boucle imbriquée, en conflit avec le
    `&mut self` exigé par `step_instruction` (emprunts exclusifs) — seule une
    réécriture de l'exécuteur en fonctions de champs disjoints (périmètre
    `@dev-core`, invasive) l'aurait rendue possible. Invariant d'appel
    **documenté, non vérifié**, comme `tick_during_instruction` : `exit` sans
    fenêtre ouverte = no-op, réentrance LIFO, zéro panique ; le contrat est
    **sans état** côté trait (défauts no-op), l'instantané éventuel de
    `MemoryMap` restant transitoire — toujours vide à toute frontière de
    sérialisation, la fenêtre étant restaurée avant tout retour au
    scheduler ;
  - **V4a (`note_swi` en fin d'`exec_swi`, prérequis périmètre `@dev-core`,
    fait en `feat/*`)** : le contrat **ne l'exige pas et ne l'empêche pas** —
    il sauvegarde `bios_exec`/`bios_prefetch`, donc la position actuelle
    (1ʳᵉ ligne, instantané déjà posé à l'entrée de la fenêtre) comme la
    position matérielle exacte (fin d'`exec_swi`, après restauration)
    restent vertes sur la suite Memory ; V4a demeure recommandée comme
    position matérielle exacte (audit PR #40 §3).
  - **défauts sur les 4 impls existantes** : `MemoryMap`, `StubBus`,
    `TestBus`, `BusReveil` → aucun comportement ne bouge tant que `feat/*`
    n'appelle pas la paire ; `cargo test --workspace` 273/273, `gate.sh`
    code 0.
- **latence de dispatch IRQ (S2-18 lot A — cadrage `arch/irq-delay`)** :
  mGBA ne dispatche **pas** une IRQ au cycle où `IE & IF` devient non nul.
  `GBATestIRQ` (`src/gba/gba.c` L591-597) programme l'événement `irqEvent`
  à `GBA_IRQ_DELAY − cyclesLate` (`GBA_IRQ_DELAY = 7`, L28) **seulement
  s'il n'est pas déjà programmé** (`mTimingIsScheduled`) ; à l'échéance,
  `_triggerIRQ` (L1035-1047) pose `halted = 0` (**réveil de Halt**) puis
  re-teste `IE & IF` et n'entre en IRQ que si `IME && !CPSR.i`
  (`ARMRaiseIRQ`, `src/arm/arm.c` L124-141).
  - **Décision : option (B) — le différé vit dans le bus, pas dans la
    ligne.** `Bus::irq_pending` / `Bus::wake_pending` **gardent** leur
    sémantique de *latch* (immédiat), et le trait gagne deux méthodes à
    **défaut neutre** (ajout pur, aucune rupture de signature) :
    - `irq_dispatchable(&self) -> bool` — défaut `irq_pending()` : le CPU
      peut consommer l'instruction courante (ligne **et** échéance dues) ;
    - `wake_dispatchable(&self) -> bool` — défaut `wake_pending()` : la
      boucle de fast-forward doit rendre la main (échéance due, ligne
      indifférente).
    En `feat/*`, `Cpu::step_instruction` (garde d'entrée),
    `attente_reveil` (boucle + réplication `simule`), `hle_intr_wait`
    (condition de fenêtre) basculent sur ces prédicats ; les **4 impls**
    (`MemoryMap`, `StubBus`, `TestBus`, `BusReveil`) sont inchangées sur
    cette branche (défauts).
  - **Pourquoi (B) plutôt que (A) « différé dans `irq_pending` »** :
    1. **fidélité mGBA** — `IF` est un latch immédiat ; le différé est un
       événement du *board* (`mTiming`), séparé du test de ligne ;
    2. **stabilité des contrats** — changer la sémantique de
       `irq_pending`/`wake_pending` romprait des assertions **GREEN** de la
       couche bus (`mem_irq.rs` ×6, `mem_dispstat` L114/L118, `mem_dma`
       L172, `mem_timers` L121, `mem_timer_granularity::C3`, et
       `cpu_swi_halt::wake_pending_reflete_...` L118-141), qui décrivent
       légitimement le latch et devraient toutes être réécrites (+7) ;
       (B) n'en réécrit **qu'une** (C3, contrat de *dispatch*) ;
    3. **testabilité** — ligne et dispatch sont observables séparément
       (contrats A1-A4 ci-dessous) ;
    4. **coût** — deux méthodes à défaut, quatre impls intactes, aucune
       régression de test sur la branche de cadrage.
    La variante (A) n'est pas retenue : elle couple le contrôleur à une
    latence qui ne concerne que le point de dispatch, et déplace ~10
    assertions sans preuve matérielle supplémentaire.
  - **Règles d'armement** (implementables telles quelles dans
    `MemoryMap`) :
    - état `irq_deadline: Option<u64>` — cycle **absolu** du `Scheduler`,
      sérialisé avec la carte (`#[serde(default)]` pour les snapshots
      antérieurs) ;
    - **levée matérielle** (`set_interrupt_flag`, point unique
      Timer/HBlank/VBlank/VCount/DMA) : si `IE & IF ≠ 0` **après** la pose
      du bit, `deadline = scheduler.now() + 7` (`GBATestIRQ(gba, 0)`) ;
    - **écriture `IE`/`IF`/`IME`** (`04000200h-04000209h`, toutes largeurs)
      : si `IE & IF ≠ 0` après l'écriture, `deadline = scheduler.now() + 6`
      (`GBATestIRQ(gba, 1)` : `7 − 1`, le cycle du store déjà consommé) ;
    - **pas de ré-armement** tant que `now < deadline` (mGBA
      `!mTimingIsScheduled`) : deux levées à 3 cycles d'intervalle
      conservent la **première** échéance ;
    - une **échéance expirée** (`now >= deadline`) est **consommée** par
      `advance_time` (`deadline = None` + `irq_wake = true`), comme mGBA
      retire l'événement de la file `mTiming` (`_triggerIRQ`) ; elle n'est
      **pas** conservée « due en permanence ». La levée/écriture suivante
      ré-arme (mGBA `!mTimingIsScheduled`). **Motif de la consommation** :
      une échéance expirée laissée en place resterait due pour les
      prédicats, et toute `swi Halt` ultérieure rendrait la main
      immédiatement (`Halt` collant) — la consommation est à la fois le
      comportement fidèle et le moins surprenant ;
    - une **extinction** de `IE & IF` **n'annule pas** l'échéance : si la
      ligne redevient non nulle avant l'échéance, l'entrée survient à
      l'échéance d'origine ; si elle est encore nulle à l'échéance, le
      **réveil** a quand même lieu (`_triggerIRQ` pose `halted = 0` avant
      le re-test) mais **pas** l'entrée IRQ (`irq_dispatchable` exige
      `irq_pending()` ; `wake_dispatchable` n'exige que l'échéance) ;
    - **sans échéance armée**, les deux prédicats retombent sur la ligne
      (défauts du trait) : une ligne déjà haute avant la halte/le pas reste
      dispatchable. Écart assumé avec mGBA (`GBAHalt` ne reprogramme pas un
      événement consommé, ce qui bloquerait la halte), nécessaire pour ne
      pas suspendre les bus de test et préserver les contrats bus.
  - **Cycle de référence — granularité S2-16** : `set_interrupt_flag`
    appelé depuis `record()`/`advance_time` ne connaît que la **fin de
    chunk** (`scheduler.now()` = fin du chunk, pas le cycle exact de
    l'événement HBlank/VBlank/VCount, ni le sous-cycle Timer). **Décision
    (i) : assumer `fin de chunk + 7`**, documenté. La prescription (ii)
    « `record()` fournit le cycle exact » est **hors périmètre du lot A**
    (elle exigerait de propager `next_event().at` dans `record` pour
    HBlank/VBlank/VCount et d'étendre `update_timers` — périmètre S2-16) ;
    à rouvrir si la sonde Timer IRQ ne converge pas à ±1 cycle.
  - **Réveil Halt / IntrWait** : `attente_reveil` teste
    `wake_dispatchable` → le budget de réveil gagne **+7** (échéance après
    la levée). Les 7 contrats de `tests/cpu_swi_halt.rs` (assertions `≥`)
    et les contrats de `cpu_swi_nested.rs` restent **compatibles** ;
    `cpu_swi_nested_depth.rs` est le seul test sensible au chronométrage
    (fragilité déjà documentée, +365-520 cycles) : à **re-mesurer**, jamais
    à assouplir. **Mesure du lot A** : l'observable de fin `IF3 == 0` devient
    faux sans que la garde soit en cause — la dernière échéance de Timer tombe
    à la borne anti-hang, avec `IME = 0` posé par le handler ; il est remplacé
    par un observable de trace (voir la révision post-mesure ci-dessous),
    **pas** par un assouplissement.
  - **Coût d'entrée IRQ 3 → 2** : `ARMRaiseIRQ` (arm.c L124-141) facture
    `ARMWritePC` (`include/mgba/internal/arm/isa-inlines.h` L73-81) =
    `2 + activeNonseqCycles32 + activeSeqCycles32` ; pour la BIOS les
    tables valent `0`/`0` (`src/gba/memory.c` L36/L38 :
    `GBA_BASE_WAITSTATES_32[0]`, `GBA_BASE_WAITSTATES_SEQ_32[0]`) → **2
    cycles**. Aujourd'hui `step_instruction` facture
    `CYCLES_PER_INSTRUCTION + branch_refill_cycles(0x18)` = `1 + 2`
    (`crates/gba-cpu/src/exec.rs` L144-145), et `execution_imbriquee` de
    même (L1934-1935) : **retirer `CYCLES_PER_INSTRUCTION` aux deux sites**
    — le `2` d'`ARMWritePC` est le coût total de l'entrée.
  - **Portée mesurée** : sonde fraîche S2-18 (PR #46) — plateau `Timer IRQ`
    `Got 76/77` vs attendu `81/82` (−5/−6 systématique). Le lot A **livré**
    (`26a1ea9` + `4519bc1`) mesure **`5857/7002` (+128)** : `Timer IRQ`
    `28 → 71/90` (+43), count-up `349 → 434/936` (+85), autres suites
    inchangées (`Timing` 1508, `BIOS math` 615, `DMA` 1244, `Memory` 1552),
    PC final `0x0800298A` identique. Le plateau ne converge **pas** à ±1
    (voir la révision post-mesure ci-dessous) ; l'acceptation de bout en bout
    reste `tests/ref_mgba_suite.rs` (14 suites, `5729/7002` au départ).
  - **Contrats de test** (livrable du cadrage, `@qa-reviewer`) :
    nouveau `tests/mem_irq_delay.rs` — **A1** levée matérielle dispatchable
    à `+7` seulement, **A2** non-ré-armement, **A3** écriture `IE` à `+6`,
    **A4** réveil lié à l'échéance (delta exact de 7) ; réécriture de
    `mem_timer_granularity::C3` **dans la PR d'implémentation**
    (`feat/*`, jamais `#[ignore]`). `mem_irq::hblank_renvoie_le_bit1`
    reste **inchangé** (contrat de latch, réécriture nécessaire seulement
    si (A) avait été retenu).
  - **Révision post-mesure du lot A — décision (ii) et granularité exacte
    (2026-12-02, `arch/irq-granularity`)** : la décision (i) était « à
    rouvrir si la sonde Timer IRQ ne converge pas à ±1 ». **Elle ne converge
    pas** : plateau `83-85` au lieu de `81-82` (3 × `0x53` + 12 lectures
    `5/6/7` avant le stop). La prescription (ii) a donc été **prototypée et
    mesurée** (branche de travail locale depuis `26a1ea9`, aucun commit
    livré) avant d'être tranchée.
    - **Décision : (ii) n'est pas retenue comme correctif du lot A.** Le lot
      A reste sur (i) (`fin de chunk + 7`) et fusionne avec `+128`. La
      granularité exacte devient le ticket **S2-16b**, avec la sémantique
      ci-dessous. Motif : sur le prototype exact (événements HBlank/VBlank
      au cycle `at` + débordements Timer au cycle exact, échéances consommées
      chronologiquement), le bilan est **`5884/7002` (+27 vs lot A)**,
      `count-up 434 → 461/936`, **`Timer IRQ 71/90 inchangé`**, toutes les
      autres suites identiques (`Timing` 1508, `DMA` 1244, `Memory` 1552) et
      PC final identique. Autrement dit : **0 des 19 échecs Timer IRQ** et
      **+27 count-up** (16xv 96 → 75, 1xv 117 → 111 ; les 16xs et 1xs ne
      bougent pas). La granularité n'explique donc ni le plateau, ni les
      502 count-up résiduels.
    - **Pourquoi le plateau ne converge pas même à cycle exact** : les 19
      échecs restants se répartissent en **4 rampes à Δ +1** et **15
      plateaux**. Le prototype exact fait passer 4 lectures (3 × `0x53` et
      un `0x07`) à `0x52` (−1 cycle, cohérent avec `at + 7`) mais **aucun
      test ne change** : (a) `FFFF` attend `0x51` : les 4 lectures devenues
      `0x52` restent rouges — le dernier cycle est imputable à la **lecture
      de compteur pré-comptée** (S2-16, `advance_timer_read`), pas à
      l'échéance ; (b) les lectures `5/6/7`
      arrivent **avant** l'entrée du handler, car le nombre de cycles
      écoulés entre deux colonnes du test est plus court que la latence
      d'entrée (~82 cycles) — c'est le **coût par instruction / accès I/O**
      qui est en cause, pas le cycle de l'événement.
    - **Sémantique exacte spécifiée pour S2-16b puis livrée** (aucun contrat
      `gba-core` modifié ; helpers internes `gba-mem`, périmètre `@dev-core`) :
      - **Ordre des opérations dans `advance_time`** : `chunk_start = now` ;
        `scheduler.advance(cycles)` ; calculer les levées Timer (offsets
        exacts) et les événements PPU dus (`at`) ; les fusionner par `at`
        croissant ; pour chaque levée `at` : **consommer d'abord** toute
        échéance `deadline <= at` (`deadline = None`, `irq_wake = true`),
        puis poser `IF` et armer `at + 7` si la ligne est haute et qu'aucune
        échéance n'est programmée ; appliquer les effets de bord PPU
        (`record` : DMA, `frame_base`, `hblank_index`) au même `at` ; à la
        fin, consommer `deadline <= now`.
      - **Pourquoi l'ordre importe** : propager `at` en gardant la
        consommation en fin de chunk est **faux** sur les gros chunks. Ex.
        `tick(197_120)` : le premier HBlank (960) armerait 967 ; le VBlank
        (197 120) verrait encore `deadline = Some` et ne ré-armerait pas ;
        après consommation finale, l'IRQ serait dispatchable à 197 120 au
        lieu de 197 127 (contrat A1 cassé). La consommation doit être
        intercalée.
      - **HBlank/VBlank** : `at = frame_base + hblank_index × 1232 + 960`
        (HBlank) / `frame_base + 160 × 1232` (VBlank) — les formules
        existantes de `next_event()`, simplement propagées à `record()`.
        Sûr : aucune signature publique, aucun ordre I/O modifié.
      - **VCount** : `at = frame_base + line × 1232`, uniquement si
        `line == DISPSTAT[15:8]` et bit 5 armé ; **itérer les transitions
        de ligne** d'un chunk (l'implémentation actuelle ne compare que la
        dernière ligne et peut manquer une IRQ intermédiaire sur un gros
        chunk). À traiter avec S2-08, pas dans S2-16b si le coût le sort du
        lot. **Interaction mineure (finding D, S2-16b)** : une échéance
        antérieure expirée peut être consommée en fin de chunk avant la
        propagation VCount (`at = now`), d'où un dispatch pouvant survenir
        **≤ 7 cycles tôt** ; écart borné, sans impact observable mesuré,
        à traiter avec S2-08.
      - **Timers (faisable en O(1) par timer et par chunk, zéro contrat)** :
        pour un timer non-cascade, premier incrément à
        `(prescaler − fraction) % prescaler` (ou `prescaler` si
        `fraction == 0`), période `prescaler` ; premier débordement à
        `premier_incrément + (0x1_0000 − compteur − 1) × période` ; période
        de débordement suivante `(0x1_0000 − reload) × période`. En
        **cascade**, les incréments du timer `n` sont les débordements du
        timer `n−1` : premier incrément = premier débordement du parent,
        période = période de débordement du parent (récursion sur les 4
        timers, parent traité avant l'enfant). C'est exactement ce que le
        prototype a implémenté sans toucher au trait `Bus`.
        **Précision mGBA (`GBATimerUpdateRegister`)** : l'horloge est
        **alignée sur des frontières absolues** (`currentTime &= ~((1 <<
        prescaleBits) − 1)`, `lastEvent` réinitialisé à la frontière courante
        à l'activation) — le premier tick tombe sur la **prochaine frontière
        absolue**, pas `prescaler` cycles après l'activation. Le prototype
        (+27) utilisait une phase relative, **équivalent pour prescaler 1**
        (tous les tests count-up concernés) ; S2-16b doit adopter
        l'alignement absolu et le tester en prescaler 64/1024. À noter aussi
        (`GBATimerWriteTMCNT_LO`) : écrire `TMxCNT_L` **ne touche pas** le
        compteur courant — le +1 de rampe observé n'est donc pas une
        sémantique de recharge, mais la lecture pré-comptée de S2-16.
        **Preuve du `at + 7`** : `GBATimerUpdate` passe son `cyclesLate` à
        `GBARaiseIRQ` → `GBATestIRQ(cyclesLate)`, qui programme
        `GBA_IRQ_DELAY − cyclesLate` — soit exactement `at + 7` avec
        `at = now − cyclesLate`, et non `fin de chunk + 7`.
      - **Écritures `IE`/`IF`/`IME`** : inchangées, `at = now + 6` (le store
        est déjà consommé) ; une écriture qui **efface** `IE & IF` n'annule
        pas l'échéance (déjà spécifié).
      - **DMA — IRQ événementielle `at + 7`, immédiate `now`** : `record_at`
        rejoue la DMA déclenchée par un événement PPU **au cycle `at` de
        l'événement** ; l'IRQ de fin de transfert est donc armée à
        **`at + 7`**, pas à `now` (fin de chunk). C'est la fidélité mGBA :
        `GBARaiseIRQ(dma, cyclesLate)` → `GBATestIRQ(cyclesLate)` →
        `GBA_IRQ_DELAY − cyclesLate`, avec `cyclesLate` = retard du callback,
        d'où `at + 7` quand `at = now − cyclesLate`. `now` ne vaut que pour
        une **DMA immédiate** (déclenchée par une écriture de registre, le
        store étant déjà consommé). Le test `mem_dma` ne vérifie que le latch
        `IF` : aucune suite ne change. La granularité intra-transfert reste
        hors périmètre.
      - **Gros chunks — sémantique retenue (approximation assumée)** : mGBA
        ne garde qu'un seul `irqEvent`. Sans écriture CPU ni dispatch inside
        chunk, `IE`/`IF` sont invariants ; les expirations intermédiaires sont
        idempotentes (`irq_wake` booléen, `IF` latché). L'état de fin est donc
        déterminé par la **dernière levée** `r_last <= now` : si la ligne est
        haute et qu'aucune échéance n'est survivante, `deadline = r_last + 7` ;
        si `deadline <= now`, elle est consommée. **Simplification actée** :
        seul le **premier débordement de chaque Timer** dans le chunk arme une
        échéance (`premier + 7`) ; les débordements suivants latchnt `IF` sans
        reprogrammer (mGBA `mTimingIsScheduled`). Les **valeurs finales**
        (compteur, nombre de débordements, cascade) restent **exactes** —
        modèle O(1) validé par un fuzz différentiel (**2 000 728 cas**) contre
        l'ancienne simulation incrément par incrément — et aucun événement
        observable n'est perdu, `IF` étant latché. L'écart maximal est borné à
        **≤ 7 cycles** dans le cas étroit « plusieurs débordements encadrent
        `now − 7` avec un événement PPU intercalé ». La « consommation
        chronologique » du texte initial est donc **approximée** par ce
        modèle : on ne rejoue pas chaque levée, on retient la première non
        consommée avant chaque expiration puis la dernière levée après la
        dernière expiration. La variante « toutes les levées » a été
        **écartée** (mesurée) : elle masque **durablement** l'échéance en
        rafale `/1` et fait boucler la suite au budget de **2×10⁹** cycles.
        Les effets de bord PPU (DMA, compteurs de trame) restent néanmoins
        rejoués **tous**, dans l'ordre.
      - **Résultat mesuré et cible révisée (S2-16b, 2026-12-02)** : la
        prédiction `+20..+35` (total `5877..5895`) venait du prototype à
        **phase relative**. L'implémentation livrée applique l'**alignement
        absolu** du préscaleur (mGBA `GBATimerUpdateRegister`, prescrit
        ci-dessus) et mesure **`count-up` 434 → 528/936 (+94)**,
        **`Timer IRQ` 71/90 stable**, toutes les autres suites et le PC final
        inchangés → **`5951/7002`**. Expérience contrôlée du dev sur la seule
        phase : relative → **461/936**, absolue → **528/936** ; les **67
        tests supplémentaires** sont les groupes **`/64` (`8b`)** et
        **`/1024` (`10b`)**. **`+94` est acté comme résultat de référence
        S2-16b** — **plancher, pas plafond** : la fourchette de l'ADR est
        corrigée en conséquence. Les `16xs +112/+128` (67 cas, 22 + 45)
        restent **structurels et préexistants** (16 incréments × 7/8 cycles)
        et ne bougent pas.
    - **Cible révisée (lot A)** : le `+365..+520` du cadrage venait de la
      sonde périmée (49 lignes) et de l'hypothèse « un seul défaut ». La cible
      du lot A est **`+128` mesuré, acceptance `+120..+135`**, avec
      `Timer IRQ ≥ 71/90`, `count-up ≥ 434/936`, aucune régression de suite
      et PC final inchangé. Ne pas promettre davantage : les 1145 échecs
      résiduels de `5857/7002` sont **19 Timer IRQ + 502 count-up + 512
      Timing + 20 Multiply long + 65 SIO R/W + 8 SIO timing + 8 Carry + 11
      Misc** — dominés par S2-16 (lecture/coût par instruction), S2-15b
      (prefetch `S=1`), SIO et MUL long, indépendants de la latence.
      **Après S2-16b** : `5951/7002`, résiduels **19 Timer IRQ + 408
      count-up + 512 Timing + 20 Multiply long + 65 SIO R/W + 8 SIO timing
      + 8 Carry + 11 Misc = 1051** (cf. résultat mesuré ci-dessus).
    - **Count-up hors lot A** : oui. Le gain `+85` déjà acquis reste dans le
      lot A (il est vert et non régressif) ; les 502 restants (dont 67
      structurels) allaient au ticket **S2-16b** avec la granularité exacte,
      qui en a livré **+94** (528/936 ; 408 résiduels, dont les 67
      structurels). Le lot A n'a pas été bloqué sur `count-up 936/936`.
  - **Observable du repli `simule` — révision de `cpu_swi_nested_depth`
    (2026-12-02)** : l'assertion de fin `IF3 == 0` n'est **pas** un invariant
    d'émulation sous latence. Instrumentation du scénario adversarial :
    la garde atteint bien `depth = 8` et `simule_dispatch_irq` acquitte
    `IF3` de nombreuses fois ; le **dernier** retour de `hle_intr_wait` a
    `attente == BORNE_ATTENTE_SWI` (1 122 560), `IF = 0008`, `IME = 0`,
    `flag = 0`. Le Timer relève `IF3` à 1 122 304 et son échéance est
    consommée à 1 122 311 (donc **avant** la borne), mais aucune nouvelle
    fenêtre n'est ouverte : la dernière fenêtre s'est refermée avec
    `IME = 0`, et l'attente atteint sa borne. Sur matériel
    réel, `IME = 0` + handler qui n'acquitte jamais `IF` = *lock-up* GBATEK ;
    la borne est notre écart de conception, pas la latence. **Tranche : (b)
    ré-dérivation QA seule, aucun correctif `@dev-core` bloquant.** Le test
    doit remplacer l'observable de fin par une **trace** possédée par la QA
    (`TraceBus<MemoryMap>` dans `tests/common`, qui délègue tous les appels
    `Bus` et enregistre les `write16` sur `IF`) : le handler du scénario
    n'écrit **jamais** `IF`, donc **tout effacement de `IF3` prouve
    `simule_dispatch_irq`**. Assertions conservées : plafond
    `compteur >= PROFONDEUR_MAX_IMBRIQUEE`, `if3_efface_au_moins_une_fois`,
    retour sain (`PC`/mode/drapeau), bornage `< 5 trames`, comptabilité
    `t1 − t0 == cycles`. L'assertion `IF3 == 0` en fin de scénario est
    **retirée** (elle teste la borne, pas la garde). La condition d'arrêt
    `PC == pc_retour` de `execution_imbriquee` est un **artefact de la
    récursion HLE** (`pc_retour = 0x03000138` est aussi la cible de boucle
    du handler) et non un défaut d'émulation : durcissement optionnel
    `PC == pc_retour && CPSR == cpsr_externe`, non bloquant, à ne pas mêler
    au lot A. `mem_timer_granularity::C3` est réécrit de la même façon :
    latch `IF` immédiat, `irq_dispatchable` faux jusqu'à `+7`, entrée à la
    **première frontière d'instruction où le prédicat est vrai** (pas
    « l'instruction suivante » à l'octet près, qui dépend de S2-16).

  - **Révision post-mesure S2-16b — décisions entérinées (2026-12-02,
    `arch/irq-granularity-adr`)** : la PR #53
    (`feat/mem-irq-granularity`) implémente la sémantique ci-dessus. L'audit
    a relevé deux écarts à la lettre de l'ADR et un finding de gouvernance
    (cible) ; ils sont actés ici, **doc-only**, sans modifier les crates :
    1. **Cible `+94`, plancher** : `count-up` 434 → **528/936**, `Timer IRQ`
       71/90 stable, autres suites et PC final inchangés → **`5951/7002`**.
       La fourchette `+20..+35` / `5877..5895` est **corrigée** : elle venait
       du prototype à phase relative, alors que l'implémentation applique
       l'alignement absolu prescrit. Expérience contrôlée sur la seule phase :
       relative → **461/936**, absolue → **528/936** (les 67 tests d'écart =
       groupes `/64` `8b` et `/1024` `10b`). `+94` est le résultat de
       référence S2-16b, **pas un plafond**.
    2. **DMA événementielle `at + 7`, immédiate `now`** : cf. bullet DMA
       amendé. `record_at` rejoue la DMA au cycle `at` de l'événement PPU ;
       l'IRQ est armée à `at + 7` (`GBARaiseIRQ(dma, cyclesLate)` →
       `GBATestIRQ(cyclesLate)` → `GBA_IRQ_DELAY − cyclesLate`). `now` ne
       vaut que pour une DMA immédiate (écriture de registre). `mem_dma` ne
       vérifie que le latch `IF` : aucune suite ne bouge.
    3. **Premier débordement seulement** : simplification actée (cf. bullet
       gros chunks). Valeurs finales exactes (fuzz différentiel **2 000 728
       cas**), `IF` latché, aucun événement observable perdu ; écart maximal
       borné à **≤ 7 cycles** dans le cas étroit « plusieurs débordements
       encadrent `now − 7` avec un événement PPU intercalé ». La
       « consommation chronologique » initiale est **approximée** par ce
       modèle ; la variante « toutes les levées » est **écartée** (masquage
       permanent de l'échéance en rafale `/1`, bouclage de la suite au budget
       de 2×10⁹ cycles).
    4. **Consommation d'échéance (R5)** : une échéance expirée est
       **consommée** (`deadline = None`, `irq_wake = true`) dans
       `advance_time`, pas laissée « due en permanence » ; c'est le
       comportement mGBA et il évite un `Halt` collant. Le bullet « Règles
       d'armement » est corrigé en conséquence.
    5. **VCount exact — hors S2-16b** : reste rattaché à **S2-08**. Finding
       D (une échéance antérieure expirée, consommée en fin de chunk, peut
       faire dispatcher **≤ 7 cycles tôt**) est borné, sans impact observable
       mesuré, et se traite avec S2-08.
    6. **Dettes mineures (backlog)** : finding **E** (`Vec` du flux Timer →
       tableau *stack* borné à 4) et finding **F** (bench du chemin chaud
       `advance_time`) — aucune ne bloque S2-16b.

### 4. Cible de trame

`CYCLES_PER_FRAME = 280 896` reste la cible de `run_frame` ; avec les
waitstates, les cycles consommés par instruction augmentent naturellement —
le nombre d'instructions par trame diminue, le temps total reste identique.

## Conséquences

- **Avantages :** aucun changement de signature → `tests/` et `gba-cli`
  continuent de passer à l'identique ; le timing réel se branche par simple
  implémentation de deux méthodes ; propriété claire du `Scheduler` (testable
  sans concurrence).
- **Contraintes :** `MemoryMap` doit appeler `tick` après chaque instruction
  (S2-03) avant que les suites *Timing* (1560 tests, `mgba-emu/suite`) soient
  envisageables ; l'*open bus* hors région I/O reste un écart connu
  documenté (révision §2 livrée en S2-10 pour la région I/O).
- **Croisement :** [ADR-012 : observation matérielle consignable](./012-observation-materielle-consignable.md) — toute observation consignable est produite par le chemin d'exécution déjà cadencé : le `Scheduler` du bus reste l'unique avancement du temps, sans cycle propre ajouté.

## Suites (plan d'exécution, 2026-12-02)

1. **QA — `test/mem-irq-delay-v2`** (depuis `feat/mem-irq-delay`) :
   réécrire `mem_timer_granularity::C3` (latch immédiat, `irq_dispatchable`
   faux jusqu'à `+7`, entrée à la première frontière dispatchable) et
   ré-dériver `cpu_swi_nested_depth` avec `TraceBus<MemoryMap>` (effacement
   de `IF3` au moins une fois, plafond, retour sain, bornage). Aucun
   `#[ignore]`.
2. **`@dev-core` — `feat/mem-irq-delay`** : fusionner la branche QA
   ci-dessus, vérifier `cargo test --workspace`, `scripts/gate.sh`,
   `scripts/check-perimeter.sh`, puis PR → `main`. Le lot A fusionne avec
   `+128`, **sans** (ii).
3. **S2-16b — granularité exacte** : nouvelle branche
   `test/mem-irq-granularity` (contrats HBlank/VBlank/Timer exacts, cascade,
   gros chunks) puis `feat/mem-irq-granularity` (sémantique §3 ci-dessus) —
   noms distincts de `feat/mem-timer-granularity` (S2-16, déjà livré).
   Ticket séparé : il n'a pas bloqué le lot A. **Livré et mesuré** :
   **`+94`** count-up (`5951/7002`, cf. révision post-mesure), `Timer IRQ`
   stable ; il ne prétend pas fermer `Timer IRQ` (S2-16/S2-08).
4. **`@qa-reviewer`** : revue des deux PR ; vérifier que `main` reste vert à
   chaque fusion et qu'aucun contrat vivant ne passe par `#[ignore]`.
