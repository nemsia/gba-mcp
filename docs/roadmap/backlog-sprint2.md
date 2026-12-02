# Backlog détaillé — Sprint 2 « Bus, DMA & BIOS »

Source : [`sprints.md`](./sprints.md). Objectif : *passage des tests
**gba-tests** (Jsmolka) sur les transferts **DMA**, les **Timers** et les
**interruptions**, avec un bus réel et un `Scheduler` branché.*

Rappel du pipeline (`../workflow/git-workflow.md`) : tests d'abord
(`test/*`, `#[ignore = "WIP"]`), puis implémentation (`feat/*`), `scripts/gate.sh`
vert sur chaque PR, audit `@qa-reviewer`, *squash and merge*.

## Tickets

| ID | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S2-01** | ADR-004 : `gba-mem` propriétaire du `Scheduler`, politique *open bus* et *waitstates* par région | `@architect` | `arch/*` | — | — | ✅ Livré (ADR-004 + `Bus::tick`/`take_access_cycles`/`irq_pending`) |
| **S2-02** | Carte mémoire complète (miroirs EWRAM/IWRAM/VRAM/GamePak, fenêtres I/O, SRAM bus 8 bits) | `@dev-core` | `feat/mem-map` | `tests/mem_map.rs` | S2-01 | ✅ Livré (11 tests verts) — **correctifs S2-10** (`fix/mem-rom` + `arch/bus-load-rom`) : GamePak ROM **non inscriptible** (GBATEK Write « - ») via `Bus::load_rom`, lecture hors bornes = bus cartouche `(adresse >> 1)` → **suite « ROM store » 42 → 0 échec** |
| **S2-03** | Branchement du `Scheduler` : HBlank/VBlank au cycle exact, séquenceur de trame | `@dev-core` | `feat/mem-scheduler` | `tests/mem_events.rs` | S2-02 | ✅ Livré (7 tests verts) |
| **S2-04** | Contrôleur d'interruptions `IE`/`IF`/`IME` + entrée en mode IRQ (vecteur `0x18`, `SUBS PC,LR,#4`) | `@dev-core` | `feat/mem-irq` | `tests/mem_irq.rs` | S2-03 | ✅ Livré (7 tests verts : enables DISPSTAT, IF « 1 efface », entrée 0x18, masque I, retour SUBS) |
| **S2-05** | 4 canaux DMA (priorité DMA0 > DMA1 > DMA2 > DMA3, modes 0-3, déclencheurs) | `@dev-core` | `feat/mem-dma` | `tests/mem_dma.rs` | S2-04 | ✅ Livré (9 tests verts : 16/32 bits, count 0 = 16384, ajustements, VBlank one-shot/repeat, HBlank, IRQ IF8, désactivé) — **revue GBATEK S2-10** (`fix/mem-dma-gbatek`, 13 tests verts) : carte CNT_H corrigée (type bit **10**, dest 5-6, source 7-8, timing 12-13, IRQ **14**, repeat **9**), alignement source/dest sur l'unité, masques SAD/DAD 27/28 bits (DMA0SAD = mémoire interne), count DMA3 = **65536**, **traces de bus** sur sources BIOS/inutilisées, front 0→1 de l'enable. **Suite Memory : 589 → 199 échecs** |
| **S2-06** | 4 Timers (précharge, cascade, écritures ON/OFF) | `@dev-core` | `feat/mem-timers` | `tests/mem_timers.rs` | S2-03 | ✅ Livré (8 tests verts : préscaleurs 1/64/256/1024, recharge, cascade, IRQ IF3..6) |
| **S2-07** | HLE BIOS minimal : `SWI` Div/DivArm/Sqrt + `jsmolka/bios.gba` au fetch (implémenté dans `gba-cpu` — la HLE ne peut pas dépendre de `gba-mem`) | `@dev-core` | `feat/cpu-bios-hle` | `tests/cpu_swi.rs` | S2-04* | ✅ Livré (6 tests verts) — **`CpuSet`/`CpuFastSet` HLE ajouté en S2-10** (`feat/cpu-cpuset` : 12 tests verts — copie/remplissage 16/32, alignements ARM7, arrondi ×8, rejet source BIOS ; suite Memory : **174 → 40 lignes `swi`**) — `Halt`/`IntrWait` à venir avec IRQ/PPU |
| **S2-08** | `DISPSTAT`/`VCOUNT` réels pilotés par le `Scheduler` (remplace le hack bit0 de l'ADR-003) | `@dev-core` | `feat/mem-dispstat` | `tests/mem_dispstat.rs` | S2-03 | ✅ Livré (8 tests verts) — hack ADR-003 supprimé, **`suite.gba` débloquée côté I/O** |
| **S2-09** | Bascule `tests/common` et `gba-cli::FlatBus` vers `gba-mem` (supprime la duplication ADR-003) | `@dev-core` + `@qa-reviewer` | `refactor/mem-buses` | — | S2-02 | ✅ Levé : `tests/common` = alias, `gba-cli` dépend de `gba-mem`, `FlatBus` supprimés (ADR-003 « évolution ») |
| **S2-10** | Suites de référence **`mgba-emu/suite` (MIT)** : build, harnais `ref_*`, instruction du verdict + revue open bus (130 *I/O read tests*) | `@qa-reviewer` + `@dev-core` | `test/mem-ref-suite` | lui-même | S2-05, S2-06, **S2-08** | ✅ **Harnais VERT** : exécution stable (20 M instr., 5 IRQ dispatchés) + **verdict instruit** (journal SRAM/`savprintf` + `activeTestInfo`). 4 bugs corrigés : `fix/cpu-bl-lr`, `fix/cpu-irq-lr`, `feat/mem-bios-irq` (dispatch GBATEK), `fix/cpu-thumb-addsp`. `KEYINPUT` livré (`feat/mem-keyinput`). **Revue open bus LIVRÉE** (`arch/bus-open-bus` + `feat/mem-io-read`) : **suite `ioRead` 130/130** (contre 10/130 avant) — open bus `0xDEAD` sur registres *write-only*/zone inutilisée (ADR-004 §2 révisé sur preuve), 51 masques de lecture, 14 adresses à 0, I/O sans miroir. **Suite Memory : 589 → 0 échec** au fil des revues (open bus I/O, CpuSet/CpuFastSet, ROM, DMA GBATEK, pré-fetch CPU, écritures octet + miroir VRAM, SRAM 8 bits, **protection BIOS** — `arch/bios-protection` + `feat/mem-bios-protection` avec `roms/gba_bios.bin` officiel, placement manuel ADR-003 ; ADR-004 §2 = **4 canaux prouvés**) |
| **S2-11** | Benchmarks : coût d'un appel mémoire, 60 FPS maintenus (criterion) | `@qa-reviewer` | `test/mem-bench` | `benches/` | S2-02 | ⬜ À faire |
| **S2-12** | *Waitstates* GamePak (4/2/3/2, séquentiel/non) + *prefetch buffer* derrière `take_access_cycles` (ADR-004 §3) — conditionne les *Timing tests* | `@dev-core` | `feat/mem-waitstates` | `tests/mem_waitstates.rs` | S2-03 | ✅ **Partiellement livré** (5 tests verts, `arch/waitstates` + `feat/mem-waitstates`) : tables WAITCNT N/S (GBATEK dans la forme mGBA), modèle complet par instruction — fetch `1 + S`, charge `N + 2`, écriture `N + 1`, pénalité `N − S`, refill `2 + N + S`, entrée IRQ/SWI = `ARMWritePC` — **suite Timing : 6 → 306/2020**, total 14 suites **3438 → 3720**. **S2-12c (correctif)** : le fetch ARM était compté deux fois (régression de `feat/mem-waitstates`, `2×N16+3` cycles de trop par instruction) — corrigé en TDD, **Timing 304 → 758/2020, total 3726 → 4246**. **S2-13 (cycles MUL, livré)** : GBATEK `1S+mI` (`m` = 1..4 sur les bits de poids fort de Rs, signé vs non signé) + attente `N − S` ajoutée par mGBA sans accès de données — **Timing 758 → 976/2020**, total **4246 → 4449** ; preuve : 498−218 = 280 = exactement les colonnes prefetch. **S2-12b (restes)** : granularité *intra-instruction* des Timers (calibration + « Timer IRQ » décalés de 1-4 cycles), LDM/STM exact, cycles SWI — ventilation restante (après **S2-14** + **S2-15**) : LDM/STM 172 + load/store 96 + prefetch `S=1` 104 (Timing 652), Timer count-up 676 + Timer IRQ 90, DMA 305 (artefact SRAM), SIO 73, Multiply long 20, Carry/Misc 20 — **BIOS math (SWI) → 0 échec (S2-14)** |
 | **S2-14** | HLE BIOS **ArcTan** (`0x09`) + **ArcTan2** (`0x0A`) : polynôme Q14, secteurs/quadrants, registres `r0`/`r1`/`r3` de l'oracle mGBA | `@dev-core` | `feat/cpu-swi-arctan` | `tests/cpu_swi.rs` | S2-07 | ✅ **Livré** (15 tests verts) : `119 vecteurs` extraits de `roms/mgba-suite/src/bios-math.c` verrouillés en TDD (RED `r3 = 0` → GREEN), reproduisant `_ArcTan`/`_ArcTan2` de mGBA (`src/gba/bios.c`) y compris `r1` = rapport `t = -(x*x >> 14)` (inchange sur les axes d'`ArcTan2`), `r3` = accumulateur et **`r3 = 0x170`** pour ArcTan2, `r2` + `NZCV` intacts. **Correctif Div par zéro** (signe du quotient inversé, confirmé par l'oracle : `+1` si dividende ≥ 0). **suite BIOS math 292 → 615/615 (100 %)**, total 14 suites **4449 → 4771** ; DMA 937 → 936 = artefact journal/SRAM (les 3 Div-par-zéro sont ceux de la suite exécutée avant DMA). GBATEK ne documente **aucun** coût de SWI → « cycles SWI » classé S2-18 |

| **S2-15** | *Prefetch buffer* GamePak (WAITCNT bit 14) — `GBAMemoryStall` de mGBA, contrat `Bus::prefetch_stall` + `set_exec_context` | `@architect` + `@dev-core` | `arch/prefetch-contract` puis `feat/mem-prefetch` | `tests/mem_waitstates.rs` | S2-12 | ✅ **Livré** (4 tests verts, TDD RED → GREEN) : buffer 8 × 16 bits rempli pendant les temps morts, conditions GBATEK (prefetch actif **et** exécution en ROM), fil d'eau `lastPrefetchedPc` conservé/remis à zéro à la branche ; pénalité `N − S` intégrée à `take_access_cycles` (compensation prouvée, contribution toujours ≥ 0) ; attentes MUL routées par `Cpu::multiply_cycles`. **Suite Timing 976 → 1368/2020, total 4771 → 5166/7002** (+395, aucune régression). **Reste S2-15b (104 colonnes)** : variantes `S = 1` (`4010`/`4014`) à 1 cycle — `GBAMemoryStall` + `POST_BODY` donnent 0 là où la table attend 1 (mGBA calcule 2, table = 3) : divergence **mGBA/hardware** à réconcilier avec S2-16, pas un ajustement empirique. |

| **S2-16b** | **Granularité exacte des levées IRQ** : Timers O(1) au cycle exact (alignement absolu du préscaleur, cascade), HBlank/VBlank au cycle `at`, consommation intercalée des échéances, DMA événementielle `at + 7` | `@dev-core` + `@qa-reviewer` | `test/mem-irq-granularity` → `feat/mem-irq-granularity` | `tests/mem_timer_granularity.rs`, `tests/mem_irq_granularity.rs` | S2-16, S2-18 lot A | ✅ **Implémenté, PR #53 en revue** : **`count-up` 434 → 528/936 (+94)**, `Timer IRQ` 71/90 stable, autres suites et PC final inchangés → **`5951/7002`**. **Cible actée `+94` (plancher)** : la prédiction `+20..+35` venait du prototype à **phase relative** ; l'alignement **absolu** prescrit (mGBA `GBATimerUpdateRegister`) donne relative 461 → absolue 528 (les **67 tests d'écart** = groupes `/64` `8b` + `/1024` `10b`). Décisions post-audit entérinées (ADR-004 §3) : DMA événementielle `at + 7` / immédiate `now`, « premier débordement seulement » (fuzz différentiel **2 000 728 cas**, écart ≤ 7 cycles), échéance expirée **consommée** (R5). **Hors ticket** : VCount exact → **S2-08** (interaction finding D, dispatch ≤ 7 cycles tôt). **Dettes mineures** : finding **E** (`Vec` → tableau *stack* borné à 4) et finding **F** (bench du chemin chaud `advance_time`). |

| **S2-18** | **Coûts matériels restants** — **lot B** : cycles des SWI (`biosStall` Div/Sqrt/ArcTan, `CpuSet`) ; **lot A** : latence de dispatch des IRQ (`GBA_IRQ_DELAY = 7` de mGBA) + coût d'entrée IRQ 3 → 2 | `@architect` + `@dev-core` + `@qa-reviewer` | **lot B** `test/mem-swi-cycles` → `feat/mem-swi-cycles` (livré) ; **lot A** `arch/irq-delay` (cadrage) → `test/mem-irq-delay` → `feat/mem-irq-delay` | **lot B** `tests/cpu_swi_cycles.rs` ; **lot A** `tests/mem_irq_delay.rs` (+ réécriture `mem_timer_granularity::C3`) | S2-07, S2-15 | ✅ **Lot B livré** (PR #47, 7 tests verts) : Div linéaire `13 × Δloops`, base `45 + N16 + refill retour`, `biosStall` Sqrt/ArcTan, CpuSet ; **Timing 1388 → 1508 (+120), total 14 suites 5609 → 5729/7002**, PC final identique (`0x0800298A`), 20 colonnes « CpuSet » à −16 constant (hypothèse ouverte). 🚧 **Lot A implémenté, mesures faites** (`feat/mem-irq-delay`, ADR-004 §3) : décision **(B)** (différé dans le bus via `Bus::irq_dispatchable`/`wake_dispatchable`, ligne `IF` toujours immédiate), armement `+7` (levée matérielle) / `+6` (écriture `IE`/`IF`/`IME`), réveil Halt/IntrWait sur échéance, entrée IRQ **3 → 2**. **Mesuré : `5857/7002` (+128)** — `Timer IRQ 28 → 71/90` (+43), count-up `349 → 434/936` (+85), autres suites inchangées, PC final `0x0800298A`. A1-A4 GREEN ; **2 rouges de tests à ré-dériver par la QA** (`mem_timer_granularity::C3`, `cpu_swi_nested_depth` — observable `IF3` de fin remplacé par une trace d'effacement, ADR-004 §3). La granularité exacte (décision (ii)) **n'est pas un correctif du lot A** : le prototype mesurait `+27` count-up, **0** Timer IRQ → ticket **S2-16b**, désormais **mesuré `+94`** (528/936, ADR-004 §3). Cible lot A révisée : **+120..+135**. |

## Chemin critique

```
S2-01 ─> S2-02 ─> S2-03 ─┬─> S2-04 ─> S2-05 ─> S2-10
                          ├─> S2-06 ─────────────┘
                          ├─> S2-07 (SWI Div : déjà présent dans les suites actuelles)
                          └─> S2-08 ─> S2-09
```

## Critères d'acceptation du Sprint 2 (DoD)

1. `./scripts/gate.sh` vert sur `main` et **aucune régression** des 2 suites
   de référence (`arm.gba`, `thumb.gba` restent à 100 %).
2. Les tests **DMA, Timers et interruptions** exigés par `sprints.md` passent
   en CLI headless (`gba-cli`).
3. Les `FlatBus` de `tests/` et de `gba-cli` sont **supprimés** (ADR-003,
   duplication levée) : un seul bus, `gba-mem`.
4. Aucun `.unwrap()`/`panic!()` dans `crates/*`, tout état sérialisable.

## Questions ouvertes

1. **Suites DMA/Timer/IRQ** : le dépôt `jsmolka/gba-tests` n'expose pas de
   dossier `dma`/`timer` (arm, thumb, memory, ppu, save, bios, unsafe, nes).
   Quelle(s) source(s) utiliser pour la DoD ? Pistes : les tests `bios`/`unsafe`
   de Jsmolka (appels SWI + zones I/O), **FuzzARM** (DenSinH), ou les tests
   mGBA — à choisir (licences à vérifier, ADR-003 fait foi : MIT/opensource
   uniquement, téléchargement scriptable avec SHA-256).
2. **Bus et Timing réel** : introduire les *waitstates* GamePak (16 bits vs 32
   bits, séquential/non-sequential) dès S2-02 ou différer après les suites ?
   (Impact sur le décompte exact de `run_frame` — les suites actuelles sont
   indifférentes, le PPU du Sprint 3 lui ne l'est pas.)
