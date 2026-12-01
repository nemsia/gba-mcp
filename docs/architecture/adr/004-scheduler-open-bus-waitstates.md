# ADR-004 : Propriété du `Scheduler`, *open bus* et *waitstates* (Sprint 2)

- **Date :** 2026-11-28
- **Statut :** Accepté — **§2 révisé le 2026-11-29 sur preuve (S2-10, 3 canaux)**
- **Auteur :** `@architect`
- **Crates impactés :** `gba-mem`, `gba-core` (trait `Bus`), `gba-cpu` (comptage des cycles)

## Contexte

Le [backlog Sprint 2](../../roadmap/backlog-sprint2.md) ouvre trois questions
structurantes avant les tickets S2-02 à S2-08 :

1. **Qui possède le `Scheduler` ?** `workspace-and-rules.md` dit « le bus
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
