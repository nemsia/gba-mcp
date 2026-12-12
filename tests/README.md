# `tests/` — périmètre exclusif de `@qa-reviewer`

## Règles

1. **TDD piloté par spécifications GBATEK** : les tests sont écrits et fusionnés
   sur `main` *avant* l'ouverture de la branche `feat/*` correspondante.
2. Tant que l'implémentation n'existe pas, un test est annoté
   `#[ignore = "WIP"]` : il doit compiler et documenter le comportement attendu.
3. Aucune branche `feat/*` ni `fix/*` ne peut **affaiblir** ce dossier : ajouter un
   `#[ignore]` est bloqué en CI (`scripts/check-perimeter.sh`). Le **retrait**
   d'un `#[ignore]` après livraison de l'implémentation reste autorisé
   (`../docs/workflow/git-workflow.md` §3, étape 3).
4. **Aucune sonde de debug ne survit à la merge** : les fichiers de sonde
   temporaires (`zz_probe.rs` et consorts) sont supprimés sur la branche de la
   merge, jamais documentés ici.

## Conventions de nommage

| Fichier | Objet |
| :--- | :--- |
| `smoke.rs` | Invariants de base du workspace (compilation, constantes, sérialisation). |
| `gbatek_constants.rs` | Constantes matérielles GBATEK (horloge, résolution, cadence trame). |
| `contract_bus.rs` | Contrat `Bus` de `gba-core`, consommé en générique statique. |
| `savestate_contract.rs` | Contrainte « Sérialisation universelle » et aller-retours d'état. |
| `machine_contract.rs` | Contrat d'entrée `Machine` (ADR-001) piloté en générique statique. |
| `cpu_registers.rs` | Fichier de registres ARM7TDMI : banques de modes, CPSR/SPSR (S1-02). |
| `cpu_decode_arm.rs` | Vecteurs de décodage **ARM 32-bit** (S1-03). |
| `cpu_decode_thumb.rs` | Vecteurs de décodage **Thumb 16-bit** (S1-04). |
| `cpu_exec_arm.rs` | Exécuteur ARM : drapeaux, pipeline `PC + 8`, mémoire, branches (S1-05). |
| `cpu_exec_thumb.rs` | Exécuteur Thumb : formats 1 à 19, pipeline `PC + 4` (S1-06). |
| `cpu_ref_roms.rs` | Harnais des suites de référence (S1-07, `#[ignore = "roms"]`, verdict r12/r7). |
| `cli_headless.rs` | Contrat de la CLI headless (S1-08) : codes 0/1/2, rapport, trace registres. |
| `mem_map.rs` | Carte mémoire `gba-mem` (S2-02) : régions, miroirs, bus 8 bits SRAM, BIOS lecture seule. |
| `mem_events.rs` | Branchement du `Scheduler` (S2-03) : HBlank/VBlank/fin de trame au cycle exact. |
| `mem_dispstat.rs` | `DISPSTAT`/`VCOUNT` réels (S2-08). |
| `mem_keypad.rs` | Registre `KEYINPUT` (S2-10) : `0x03FF` par défaut, lecture seule, injection `set_keys`. |
| `ref_mgba_suite.rs` | Harnais pilote des 14 suites `mgba-emu/suite` (verdict SRAM/`activeTestInfo`). |
| `common/mod.rs` | Alias vers `gba_mem::MemoryMap`, l'unique bus du dépôt (S2-09, ADR-003 « évolution »). |
| `cpu_<sujet>.rs` | Validation des instructions ARM/Thumb (`armwrestler-gba`, suites de référence). |
| `mem_<sujet>.rs` | DMA, Timers, interruptions, miroirs mémoire (`gba-tests`). |
| `ppu_<sujet>.rs` | Modes de rendu, sprites, fenêtres, blending (demos TONC). |
| `mcp_<sujet>.rs` | Outils MCP, snapshots et rembobinage. |

La convention est au **souligné** : `cpu_armwrestler.rs`, `mem_dma.rs`, etc.

## État du Sprint 1 (livré sur `main`)

| Test | Statut |
| :--- | :--- |
| `smoke.rs`, `gbatek_constants.rs`, `contract_bus.rs`, `savestate_contract.rs`, `machine_contract.rs`, `cpu_registers.rs` | ✅ verts : ils verrouillent les **contrats** livrés par `@architect`. |
| `cpu_decode_arm.rs`, `cpu_decode_thumb.rs` | ✅ **verts** (S1-03 / S1-04 livrés par `feat/cpu-decode`) : 25 vecteurs GBATEK vérifiés contre Capstone. |
| `cpu_exec_arm.rs` | ✅ **verts** (S1-05 livré par `feat/cpu-exec-arm`) : **33 tests** d'exécution ARM, dont **`une_instruction_arm_en_rom_coute_1_plus_s32`** (S2-12c, RED 17 → GREEN 6 : le fetch ARM ne doit être compté qu'**une** fois), les 4 tests **S2-13** (`mul_arm_coute_1_plus_s_plus_m_plus_penalite`, `mla_ajoute_un_cycle_d_accumulation`, `mull_distingue_les_regles_signee_et_non_signee`, `umlal_ajoute_deux_cycles_d_accumulation_64_bits`) : GBATEK `1S+mI` + attente `N − S`, et **`mul_prefetch_reduit_le_temps_mort_interne`** (S2-15 : `12 → 6` cycles avec WAITCNT bit 14 — mGBA `ARM_WAIT_SMUL` passe par `memory.stall`). |
| `cpu_exec_thumb.rs` | ✅ **verts** (S1-06 livré par `feat/cpu-exec-thumb`) : **18 tests** d'exécution Thumb, dont **`mul_thumb_coute_1_plus_s_plus_m_plus_penalite`** (S2-13) : le comptage MUL Thumb dépend de **Rd original** (mGBA `ARM_WAIT_SMUL(rd, 0)`). |
| `cli_headless.rs` | ✅ **verts** (S1-08 livré par `feat/cli-headless`) : 6 tests de la CLI. |
| `cpu_ref_roms.rs` | ✅ **2 SUITES À 100 %** : `arm.gba` (verdict r12 = 0) et `thumb.gba` (verdict r7 = 0) passent intégralement ; armwrestler reste manuel (licence). |
| `cpu_armwrestler.rs` | 🟡 **1 test, `#[ignore = "roms"]`** : la ROM (homebrew sans licence) se place manuellement en `roms/armwrestler.gba`. **Première exécution instruite** : le PC n'est jamais identique d'un pas au suivant — la zone chaude est une routine de copie ROM→VRAM **à boucles imbriquées** — l'ancien critère « PC identique pendant N instructions » était donc structurellement inatteignable, alors que l'exécution est saine (cycles strictement positifs, aucun blocage matériel). Le harnais retient désormais une **détection de cycle** : fenêtre de PC de taille fixe (mémoire bornée), **pleine** puis période **confirmée** sur toute la fenêtre, budget d'instructions inchangé. Ce critère mesure la **stabilité de l'exécution**, pas les résultats propres d'armwrestler : le **verdict d'affichage VRAM** exige toujours le PPU du Sprint 3. |

## État du Sprint 2

| Test | Statut |
| :--- | :--- |
| `mem_map.rs` | ✅ **13 verts** (S2-02 + correctifs S2-10 `fix/mem-byte-writes`) : régions, miroirs, bus 8 bits SRAM, BIOS lecture seule, **écritures octet** (palette/VRAM BG dupliquées, OBJ VRAM/OAM ignorées — GBATEK Write 16/32), **miroir VRAM** par masque `17FFFh` (32 Ko haute → OBJ VRAM, verrouillé par suite.gba). |
| `mem_events.rs` | ✅ **verts** (S2-03 livré par `feat/mem-scheduler`) : HBlank/VBlank/fin de trame au cycle exact. |
| `mem_irq.rs` | ✅ **9 verts** (S2-04 + dispatch BIOS S2-10) : `IE`/`IF`/`IME`, entrée IRQ, **dispatch GBATEK** vers l'handler utilisateur `[03007FFC]`, retour `SUBS PC, LR, #4` à l'instruction interrompue. |
| `cpu_swi.rs` | ✅ **15 verts** (S2-07 + S2-10 + S2-14) : `Div`/`DivArm`/`Sqrt` HLE + **`CpuSet`/`CpuFastSet`** (copie/remplissage 16/32 bits, alignements ARM7 `LDRH [pair] ROR 8`, arrondi `CpuFastSet` ×8, rejet silencieux de la source BIOS) + **`ArcTan`/`ArcTan2`** (`0x09`/`0x0A`) : **119 vecteurs** de `roms/mgba-suite/src/bios-math.c` verrouillant le polynôme Q14, les secteurs/quadrants, `r1` = rapport, `r3` (accumulateur / `0x170`), la conservation de `r2` et de `NZCV` — **suite BIOS math 292 → 615/615**. |
| `mem_dma.rs` | ✅ **13 verts** (S2-05 + revue GBATEK S2-10 `fix/mem-dma-gbatek`, **alignés S2-19b** par la PR QA dédiée) : transferts 16/32, `count 0` = 16384 (DMA0-2) / **65536 (DMA3)**, ajustements, VBlank/HBlank one-shot vs repeat, IRQ `IF8..11`, **alignement** src/dest sur l'unité, **masques SAD/DAD** 27/28 bits, **traces de bus** sur sources BIOS/inutilisées. Les valeurs, IRQ et effacements d'enable sont désormais observés **après** l'échéance finale dérivée (`+3` setup, `2 + waitstates[src] + waitstates[dst]` par mot, `+2` pénalité `_dmaEvent`) — verts sur la base synchrone **et** sur l'implémentation datée ; **aucune assertion de valeur n'a été modifiée**. |
| `mem_dma_values.rs` | ✅ **3 verts** (S2-19a, spec exécutable rédigée sur `test/mem-dma-values`, livrée par `feat/mem-dma-values`) : **C1** latch 16 bits **dupliqué** en 32 bits sur lecture DMA depuis la BIOS (`0xBABEBABE` + variante sans latch préalable → `0`, R2), **C2** source GamePak ROM → **incrément forcé** malgré un réglage fixe (4 mots distincts + contrôle négatif IWRAM : 4× le même mot, R3), **C3** latch **conservé** sur le double passage `R+0x10` (passe 1 ROM puis passe 2 BIOS `SAD=0x10` → `0xDEADDEAD`, R4). Observations déplacées après les échéances calculées dans le fichier (ROM N32/S32 = 7/5, EWRAM 5, IWRAM/BIOS 0) — valeurs inchangées. |
| `cpu_dma_block.rs` | ✅ **Livré** (S2-19c, spec exécutable rédigée sur `test/cpu-dma-block`, **RED initial vérifié** sur `adb43f5`, puis **révisée par la PR QA dédiée (option A)** sur `8875d2f` — RED rejoué, GREEN avec le patch dev `08e8405`) : B1 `CNT_H` ne bloque pas à `now=3`, le 1ᵉʳ service à `now=4` pose le drapeau ; B2 horloge de reprise **inchangée** (1/16 mots, IWRAM/ROM) ; B3 étape bloquée = **34** cycles depuis le 1ᵉʳ service ; B4 horloge finale **identique** avec/sans `LDR` EWRAM (la durée variant) ; B5 reprise PC/registres + marqueur écrit à la reprise. Dérivations GBATEK et identifiants de scénarios conservés ; les `#[ignore = "WIP"]` ont été retirés par la PR d'implémentation `feat/cpu-dma-block`, sans modification des assertions. Statut courant dans la section LEDGER générée. |
| `mem_dma_fin.rs` | ✅ **Livré** (PR #87) : RED 4/5 vérifié (R1 `1/3`, R2 `0/2`, R3 `(true,true)/(true,false)`, R4 `(1,0)/(3,1)`), R5 garde S2-19c verte. DMA3 repeat HBlank IWRAM→IWRAM 614 mots : ré-déclenchement à `2192` dans la fenêtre `]2189;2193]`, ancienne `fin` `2193` supplantée par le nouveau `when` `2195`, IRQ à `2202` (`+7`). Les 5 `#[ignore]` ont été retirés par la PR d'implémentation (#87) ; contrats **R1–R5 5/5** sur `main`. |
| `mem_dma_cycles.rs` | ✅ **Livré** (S2-19b, spec exécutable rédigée sur `test/mem-dma-cycles`) : **T1** front d'enable **daté** à `t+3`, **T2** coût par mot et contrôle négatif (échéance finale **13** pour 4 mots IWRAM→IWRAM, écart **6** — ex-11/4 non dérivables), **T3** pénalité finale `+2` si une extrémité `< ROM0`, absente ROM→ROM, **T4** `CNT_L` figé au front d'enable, **T5** lecture « bad » = latch, **T6** IRQ de fin à `at+7`. Dérivations GBATEK et identifiants de scénarios conservés ; les `#[ignore = "WIP"]` ont été retirés par la PR d'implémentation `feat/mem-dma-cycles`, sans modification des assertions. Statut courant dans la section LEDGER générée. Résidu **O-1** hors périmètre, dette S2-16. |
| `mem_timers.rs` | ✅ **9 verts** (S2-06 + **correctif carte** `fix/mem-timer-map`) : recharge, préscaleurs, cascade, débordement → `IF 3..6`, démarrage par **écriture 32 bits** (motif `suite.gba`). Carte GBATEK `TMxCNT_H` à **+2** (pas de 4) — l'ancien pas de 8 (contrôle à +4) empêchait le moteur de voir `enable` : hang de la suite « Timer count-up ». |
| `mem_dispstat.rs` | ✅ **8 verts** (S2-08 livré par `feat/mem-dispstat`) : drapeaux depuis l'horloge, IRQ VCount, lecture seule. |
| `mem_keypad.rs` | ✅ **5 verts** (S2-10 livré par `feat/mem-keyinput`) : `KEYINPUT` matériel (`0x03FF`), lecture seule, injection. |
| `mem_io_read.rs` | ✅ **5 verts** (S2-10 livré par `arch/bus-open-bus` + `feat/mem-io-read`) : masques de lecture I/O (GBATEK), registres *write-only* → **open bus** (`Bus::set_open_bus`, ADR-004 §2 révisé sur preuve), zone `04000400h+` sans miroir, poussée CPU `fetch + 4`/`fetch + 8`. **Suite `ioRead` : 130/130.** |
| `mem_sram.rs` | ✅ **3 verts** (S2-10 livré par `fix/mem-sram-8bit`) : miroir `0F000000h`, lectures = **octet de l'adresse exacte** dupliqué (16/32), écritures = **adresse exacte** + octet de poids faible (bus 8 bits, sans alignement). **Suite SRAM : 71 → 0 échec.** |
| `mem_bios.rs` | ✅ **3 verts** (S2-10 livré par `arch/bios-protection` + `feat/mem-bios-protection`) : **protection BIOS** GBATEK — hors exécution, lectures = *dernier opcode fetché* (lanes `biosPrefetch` mGBA), exécution = image brute, capture à la sortie de région + retour SWI (`movs pc, lr` `188h` → pré-fetch `190h`). **Suite « BIOS load » : 10 → 0 échec — suite Memory : 0.** |
| `mem_waitstates.rs` | ✅ **8 verts** (S2-12 livré par `arch/waitstates` + `feat/mem-waitstates`, S2-15 par `arch/prefetch-contract` + `feat/mem-prefetch`) : coûts **GBATEK/mGBA** par région (tables WAITCNT N/S, EWRAM 3/6, interne 1), fetch/refill/pénalité, fenêtre spéculative exclue du compteur + **buffer de prefetch** (`prefetch_compense_les_accès_de_données_pendant_lexecution_en_rom` : `4 → 0` cycle ; conditions GBATEK ; fil d'eau `lastPrefetchedPc` conservé/remis à zéro). **Suite Timing : 6 → 306/2020**, puis **758** après le correctif S2-12c, puis **976** après les cycles MUL (S2-13), puis **1368/2020** après le prefetch (S2-15). |
| `cpu_open_bus.rs` | ✅ **3 verts** (S2-10 livré par `feat/cpu-open-bus-unused`) : lectures CPU des mémoires **inutilisées** = pré-fetch assemblé (ARM `[$+8]`, Thumb `[$+4]` dupliqué, isolement d'adresse — GBATEK « Unpredictable Things ») ; garde-fou `CpuSet` = 0 (attendus `{0}` de la suite). **BIOS-OOB + OOB : 10 → 0 échec.** |
| `mem_rom.rs` | ✅ **3 verts** (S2-10 livré par `arch/bus-load-rom` + `fix/mem-rom`) : GamePak ROM **non inscriptible** (GBATEK Write « - »), chargement via `Bus::load_rom` (contrat), lecture **hors bornes** = bus cartouche `(adresse >> 1)` (attentes `suite.gba` + mGBA). **Suite « ROM store » : 42 → 0 échec.** |
| `ref_mgba_suite.rs` | ✅ **VERT** (S2-10, **parcours 14 suites**) — **harnais pilote** : parcourt les suites par injection `KEY_A`/`KEY_B`/`KEY_DOWN`, verdict lu dans le journal **SRAM/`savprintf`** (cumulatif, tronqué à 32 Ko) et `activeTestInfo` (IWRAM `0x030000AC`). **S2-12c** : tolère les suites **sans `run()`** (Video, verdict visuel — `testId` ne s'active jamais) et publie le **verdict par suite** via les compteurs `passes`/`totalResults`. **TOTAL 4771/7002** (après **S2-13** cycles MUL : 4449, puis **S2-14** ArcTan : 4771 ; **5223** au contrat PR #38, puis **5405/7002** après **S2-07** HLE `Halt`/`IntrWait`/`VBlankIntrWait` — DMA 945→1124, count-up 263→265, misc 0→1, mesuré par `@qa-reviewer` sur `c7cf3b8` → `a593596` ; **5609/7002** après **S2-count-up** PR #44 : count-up 265→349, Memory 1552 et DMA 1244 stables, toutes autres suites inchangées, mesuré par `@qa-reviewer` à l'audit) ; **5729/7002** après **S2-18 lot B** PR #47 : Timing 1388→**1508** (**+120** : Division ×2, Sqrt ×3 et ArcTan passent au vert, 0 FAIL ; les 20 colonnes « CpuSet » restent à **−16 constant**, hypothèse ouverte documentée), **BIOS math 615 et count-up 349 / Timer IRQ 28 / DMA 1244 figés**, PC final identique (`0x0800298A`), mesuré par `@qa-reviewer` à l'audit (base `8ab79a4` → `8cd0436`, comparaison avant/après au niveau suite) ; **5857/7002** après **S2-18 lot A** (branche `feat/mem-irq-delay`, PR #51) : **+128** exactement — **Timer IRQ 28 → 71/90** (+43) et **count-up 349 → 434/936** (+85), **toutes les autres suites inchangées** (`Timing` 1508, `BIOS math` 615, `DMA` 1244, `Memory` 1552), PC final `0x0800298A` identique, mesuré par `@qa-reviewer` à l'audit ; **5951/7002** après **S2-16b** (branche `feat/mem-irq-granularity`, commits `c4ab402` impl + `e6089b0` activation G1-G5) : **+94** exactement — **count-up 434 → 528/936** (+94, granularité exacte au cycle de la levée), **Timer IRQ 71/90 stable** (le plateau ne converge toujours pas à ±1, ADR-004 §3), **toutes les autres suites inchangées** (`Timing` 1508, `BIOS math` 615, `DMA` 1244, `Memory` 1552, `I/O read` 130), PC final `0x0800298A` identique, mesuré par `@qa-reviewer` à l'audit de S2-16b. Requiert **`roms/gba_bios.bin`** (BIOS officiel 16 Ko, MD5 `a860e8c0b6d573d191e4ec7db1b1e4f6` — placement **manuel**, ADR-003 : chargé par `Bus::load_bios` pour la protection BIOS). **Sonde S2-19a (étape 0)** : `sonde_suite_dma_9_ventile_les_echecs_par_famille` (`#[ignore = "WIP"]`) — machine fraîche, DOWN×9 jusqu'à la suite DMA, **journal frais** (hors troncature 32 Ko) ventilé par famille (R4 `R+0x10`, R2 BIOS, R3 ROM, artefact SRAM, Old, R5 résiduel + échantillon de `testName`). |
| `mem_timer_granularity.rs` | ✅ **4 verts** (S2-16 livré par PR #35 ; **C3 ré-dérivé** par S2-16b, branche `feat/mem-irq-granularity`) : **C1** l'activation ne pré-compte pas le coût de l'instruction (variante `STRH` + variante écriture 32 bits motif `suite.gba`), **C2** la lecture de `TMxCNT_L` reflète les cycles de l'instruction en cours, **C3** latence de dispatch de **7 cycles à partir du cycle exact de la levée** (`at + 7`, et non `fin de chunk + 7`) — `IF` bit 3 et `irq_pending()` posés dès la fin de l'instruction du débordement (latch immédiat), `irq_dispatchable()` faux tant que l'échéance exacte n'est pas due, puis entrée à la **première frontière d'instruction dispatchable**. Plancher **dérivé** de l'horloge observée : `t_activation = scheduler.now()` après l'activation, `echeance = t_activation + 1 + 7` (mesuré : activation **42**, levée **43**, échéance **50**, première frontière **54**). Assertions : `avant >= echeance` à l'entrée, `!dispatchable ⇒ avant < echeance` avant l'échéance, `IF3`/`irq_pending()` avant l'entrée, `dispatchable ⟺ entrée`, borne 16 instructions. **RED vérifié sur `main` (`29189bc`)** : à la frontière 54 le prédicat reste faux alors que l'échéance exacte 50 est due (l'ancien plancher fin de chunk vaudrait 55), donc aucune régression silencieuse vers « fin de chunk + 7 ». Valeurs **non écrites en dur** (le coût absolu des instructions peut évoluer) ; l'exactitude `+7` au niveau bus reste verrouillée par `mem_irq_delay::A1/A3` et `mem_irq_granularity::G1-G5`. |
| `mem_irq_delay.rs` | ✅ **4 verts (A1-A4)** (S2-18 lot A, spec exécutable rédigée sur `test/mem-irq-delay` — **RED 4/4** constaté, les 4 `#[ignore = "WIP"]` retirés par la PR d'implémentation `feat/mem-irq-delay`) : contrats de la **latence de dispatch IRQ** (ADR-004 §3, mGBA `GBA_IRQ_DELAY = 7`, `GBATestIRQ`/`_triggerIRQ`) via les prédicats à défaut neutre `Bus::irq_dispatchable` / `Bus::wake_dispatchable` — **A1** levée matérielle dispatchable à `+7` seulement (latch `irq_pending` immédiat, dispatch faux à 197 120 et 197 126, vrai à 197 127), **A2** non-ré-armement (`mTimingIsScheduled` : ré-écriture d'`IE` à 197 123, échéance d'origine 197 127 conservée), **A3** écriture `IE` armant à `+6` (197 126) vs levée matérielle `+7` (197 120 → 126 vrai), **A4** réveil `Halt` lié à l'échéance : deux runs identiques (`IME = 0`, `CPSR.I` libre, `IF0` posé à 197 120), **delta exact `cycles_b − cycles_a == 7`** (base du SWI annulée) + `t1 − t0 == cycles` par run. Ancres `cycle_vblank() = 160 × 1232 = 197 120` ; `mem_irq::hblank_renvoie_le_bit1` inchangé (contrat de latch). |
| `mem_irq_granularity.rs` | ✅ **6 verts (G1-G6)** (S2-16b, spec exécutable rédigée sur `test/mem-irq-granularity` — **RED 5/5** constaté, `left: 0 / right: 1` sur chaque assertion centrale, tous les prérequis verts ; les 5 `#[ignore = "WIP"]` ont été **retirés par la PR d'implémentation** `feat/mem-irq-granularity`, commit `e6089b0`, **GREEN 5/5** constaté à l'audit) : granularité **exacte** des levées IRQ (ADR-004 §3, mGBA `GBATimerUpdateRegister` / `GBATestIRQ` / `mTimingIsScheduled`), échéances **`levée + 7`** et consommation **intercalée** dans `advance_time` — **G1** VBlank dépassé par le chunk (`tick(197 150)` : échéance spec 197 127 consommée → `irq_dispatchable()` vrai vs RED fin de chunk 197 157), **G2** overflow Timer dépassé (`tick(400)`, débordement à 256 : échéance spec 263 vs RED 407), **G3** alignement **absolu** du préscaleur /64 (activation à 5 : `TM0CNT_L` spec 1 à 64, 2 à 128 vs RED phase relative 0 puis 1), **G4** deux HBlanks dans un chunk (960/2192 : 1ʳᵉ échéance 967 consommée à la 2ᵉ, 2ᵉ 2199 consommée à 3000 → vrai vs RED deux levées vues à 3000, échéance 3007), **G5** cascade TM0 `0xFFFE` → TM1 `0xFF80` (128ᵉ débordement au cycle 256 : échéance spec 263 vs RED 407). **G6 — finding A de l'audit PR #53** (ajouté par la revue, contrat **actif**) : la phase absolue du préscaleur doit être recalée sur la **fin** de l'instruction d'activation, pas son début. Montage ARM mesuré : préambule `MOV`/`ADD`/`MOV`/`STRH`/`MOV` → `now = 33` au début de la `STRH` d'activation, coût **9**, donc `t_activation = 42` ; en `/64` la frontière absolue est **64**, la phase attendue `42 % 64 = 42` donne `TM0CNT_L == 1` à 64 (contrôle : 2 à 128). **Correctif QA du montage** : l'opcode d'activation valait `#0x41` (`IRQ | /64`) sans le bit **`ENABLE` 0x80** — le timer n'était jamais activé et le test ne prouvait rien ; corrigé en `#0x81` (`ENABLE | /64`). L'ancienne implémentation prend `now = 33` (début) → phase 33, premier incrément à 73 → **RED mesuré sur `2f4ce92` : `TM0CNT_L == 0` à 64 et `== 1` à 128**. **GREEN mesuré sur `fbb1298`** après le correctif `@dev-core` (recalage `timer_fraction = scheduler.now() % prescaler` à la consommation de `timer_recharge_pending`, `now` = fin d'instruction) : `TM0CNT_L == 1` à 64, `== 2` à 128, **G1-G6 6/6**. Ancres `cycle_vblank() = 160 × 1232 = 197 120`, HBlank `n × 1232 + 960`. |
| `cpu_swi_halt.rs` | ✅ **7 tests VERTS** (S2-07 2ᵉ volet, spec exécutable rédigée sur `test/mem-swi-halt` — **RED 6/7** constaté sur `c7cf3b8`, seul le plafond anti-hang passait par accident ; les 6 `#[ignore = "WIP"]` ont été retirés par la PR d'implémentation) : **Halt (0x02)** réveil sur `IE & IF` avec `IME = 0` + `CPSR.I` levé (scheduler ≥ +197 120, `IF0` posé, registres/CPSR inchangés, aucune entrée IRQ), **IntrWait (0x04)** `r0 = 0` ancien drapeau `[03007FF8h]` → retour immédiat + bits consommés (`left: 1 / right: 0`), `r0 = 1` → discard + budget ≥ HBlank (+960), `IME` forcé à 1, `IF` intact, drapeau vidé, **VBlankIntrWait (0x05)** facture ≥ le restant de trame (+197 120), prédicat **`Bus::wake_pending`** (`IE & IF ≠ 0`, « IME don't care », `left: 1 / right: 0` sur le défaut `true`), + garde **anti-hang** `IE = 0` (plafond 4 trames = hypothèse ouverte) et **contrat 5** (ajouté à l'audit : réveil dispatchable `IME = 1` + `CPSR.I` libre → réplication du dispatch : `flag |= IE & IF`, `IF` acquitté, **handler non exécuté** — écart verrouillé du ticket « fenêtre imbriquée »). Comptabilité S2-16 verrouillée : `t1 − t0 == cycles` (`left: 8 / right: 197120` en RED). |
| `cpu_swi_nested.rs` | ✅ **4 tests VERTS** (fenêtre d'exécution imbriquée S2-count-up, spec exécutable rédigée sur `test/mem-timer-countup` — **RED 2/4** constaté ; les 4 `#[ignore = "WIP"]` ont été retirés par la PR d'implémentation `feat/cpu-swi-nested`, **GREEN 4/4** constaté à l'audit) : **C1** `intr_wait_execute_le_handler_utilisateur_au_sein_du_swi` — scénario count-up (TM0 recharge `0xFFFE`, préscaleur 1024, `IntrWait(1, 8)`) + handler installé au vecteur `[03007FFCh]` qui désarme TM0 et marque l'IWRAM : après **une seule** `step_instruction`, marqueur = `0x42` (**RED `left: 0 / right: 66`** — la réplication seule n'exécute jamais le handler), **C4** `vblank_intr_wait_execute_le_handler_utilisateur_au_sein_du_swi` — même mécanique par l'entrée HLE `0x05` (réveil VBlank +197 120, **RED `left: 0 / right: 66`**) : substitution ciblée au volet « Misc. edge » (hypothèse ouverte : sous-famille non identifiable sans `suite.gba`), **C2** `la_fenetre_imbriquee_conserve_les_cycles_exterieurs` — `t1 − t0 == Cpu::cycle() == cycles` (**déjà vert**, garde contre perte/double comptage des cycles imbriqués), **C3** `bios_prefetch_preserve_apres_le_handler` — état BIOS = valeur `note_swi` retour `0xE3A02004` (**déjà vert**, garde contre `bios_exec`/`bios_prefetch` non restaurés : naïf → `0xEA000018` / sentinelle `0xDEADBEEF` au motif `144h`). Contrat 5 de `cpu_swi_halt.rs` **non modifié** : configs disjointes (Halt `0x02` sans handler vs `0x04`/`0x05` avec handler) ; risque latent documenté en hypothèse ouverte (une extension de la fenêtre au Halt casserait le contrat 5, `[03007FFC] = 0` → saut à `00000000h`). |
| `cpu_swi_cycles.rs` | ✅ **7 tests VERTS** (S2-18 lot B, spec exécutable rédigée sur `test/mem-swi-cycles` — **RED 7/7** constaté sur la base `d9e26a9` ; les 7 `#[ignore = "WIP"]` ont été retirés par la PR d'implémentation `feat/mem-swi-cycles`, **GREEN 7/7** constaté à l'audit PR #47) : **B1** Div linéaire `13 × Δloops` = 260 (stalls mGBA 284 / 24, diviseur nul gardé), **B2** `coût(Sqrt(0)) == coût(ArcTan(0xFF))` + Δ exact **1031** (ancrages 53 / 168 / 1084 — trois valeurs ensemble éliminent toute constante plate), **B3** CpuSet : insensibilité au bit 14 de WAITCNT, Δ régions **21 / 17 / 4**, linéarité `0x100 × 7`, **B4** base HLE `45 + N16 + refill retour` (Δ ROM−IWRAM **21** ARM / **12** Thumb). |
| `cpu_cpuset_cycles.rs` | ✅ **Livré** (PR #93) : **RED 2/5 prouvé** sur `64a8390` : C1 `left [3374, 3395, 46]` / `right [3390, 3411, 62]`, C2 `left [46, 46]` / `right [62, 62]` ; C3/C4/C5 déjà verts en RED — simples gardes de non-régression, aucun échec fabriqué) : surcoût fixe de **16 cycles** dérivé de `hle-bios.s`/`bios.c` (`ARMRaiseSWI 2` + 7 `nop` comptés dans l'agrégat `45` (le `hle-bios.s` actuel en exécute 9) + `movne lr,pc` + `bxne r12` + `swieq` non pris) et de l'oracle `timing.c` (3397 − 7 / 3453 − 42 = 3390 / 3411), jamais du verdict ; `bus_copy`, waitstates et prefetch inchangés. Les `#[ignore]` ont été retirés par la PR d'implémentation (#93) ; contrats **C1–C5 5/5** sur `main`.** |
| `cpu_ldm_stm.rs` | 🔴 **6 contrats actifs + 1 garde verte** (S2-17 lot 1, spec exécutable rédigée sur `test/cpu-ldm-stm` avant tout code — **RED 5/5** constaté sur `efe3642`, A1-A5 **verts** sur `e482f28` après le correctif ; **6ᵉ contrat A6 ajouté à l'audit, RED avant correctif** : `left: [3, 1, 1]` / `right: [20, 18, 18]`, valeurs PC ← `[sp]`, `[base] = fetch+12` et write-back `0x40` vertes en RED — seul le temps diffère). Aucun `#[ignore]` sur `feat/cpu-ldm-stm` : coût exact des blocs ARM **LDMIA/STMIA** mesuré par `Cpu::step_instruction()`, oracle GBATEK `1S+nI+1I` + refill PC et mGBA `LDM_LOOP`/`STM_LOOP` + `*_POST_BODY` + `ARMWritePC`, ancres de `roms/mgba-suite/src/timing.c` L349-396 (colonnes `0000/4000/0004/4004/0010/4010/0014/4014/EWRAM/IWRAM`). **A1** pente LDM IWRAM `n+2` = 3/4/8 (`left: [3,5,13]`), **A2** pente STM IWRAM `n+1` = 2/3/7 (témoin vert) puis ROM `4000` = 6/6/7 (`left: [6,6,6]`), **A3** matrice LDM ROM 1 reg 10/9/9/6 (témoin vert) et 2 reg 11/10/10 (`left: [12,11,11]`), **A4** variantes `x2` 20/12 (témoins verts) puis 2/6 reg `22/16` (`left: [24,13]`), **A5** réveil PC `n+2 + ARMWritePC(2)` = 6 (`left: 7`). Valeurs transférées vérifiées dans A1/A2/A3/A4/A5 : seul le chronométrage diffère. **Rectification d'ancre** : le x2 préfetch `4000` vaut **12** dans `timing.c` L361 (16 est la colonne `0014`). Montage OAM→ROM écarté (oracle dépendant du contenu cartouche hors ROM). Les 138 colonnes rouges relevées par l'orchestrateur viennent des 12 lignes linéaires/`x2` × 10 colonnes et des 5 variantes de débordement × 20 colonnes. **A6** `masque_vide_facture_seize_acces_et_le_writeback` verrouille le **masque vide** (`list = 0` = 16 registres GBATEK ; mGBA `LDM_LOOP`/`STM_LOOP`, `memory.c` L1450/L1568) : `ldmia sp, {}` = **20** cycles (`1 + 16 + 1 + ARMWritePC 2`), `stmia sp, {}` et `stmia sp!, {}` = **18** (`1 + 16 + 1`) en IWRAM. |
| `cpu_swi_nested_depth.rs` | ✅ **1 test VERT** (garde de profondeur d'imbrication, correctif audit PR #44 — livré par `@dev-core`, observable **ré-dérivé** par le lot A S2-18) : plafond `PROFONDEUR_MAX_IMBRIQUEE`, repli `simule` prouvé par la **trace** des écritures sur `IF` (`TraceBus<MemoryMap>` dans `tests/common`, délégation complète du trait `Bus` — `if3_efface_au_moins_une_fois`, le handler n'écrit jamais `IF`), retour sain, bornage < 5 trames, `t1 − t0 == cycles`. L'assertion de fin historique `IF3 == 0` est **retirée** (elle testait la borne anti-hang, pas la garde — ADR-004 §3, « Observable du repli `simule` »). **Bornes de cycles dérivées** (plancher 4 trames − 1024, plafond 5 trames) : à re-vérifier à chaque évolution du coût des entrées (+7 cycles de dispatch au lot A). |
| `verdict_ledger.rs` | ✅ **Livré** (PR #86) : V1 génération depuis les deux journaux (valeur issue du journal, `UNKNOWN` sans `TOTAL`), V2 mode `--check` refusant toute divergence de suite/`TOTAL`/`PC final` avec `fichier:ligne`, V3 marqueur `VERDICT:SHA256` déterministe et sensible à un octet, V4 `release_check.sh --verdict` refusant un journal fabriqué, V5 anti-dérive (décompte calculé, `gate.sh` inchangé). Aucune valeur de score réelle n'est écrite en dur : les journaux sont synthétiques et l'artefact canonique reste la section LEDGER de ce fichier. |

### Résolution de l'escalade S2-19b (PR QA dédiée, option (a) du Chef de Projet)

Trois échecs identiques de `gate.sh` (PR #62 : `mem_dma` **1/12**,
`mem_dma_cycles` **5/6**, T2) ont conduit à l'escalade après 3 tentatives.
L'arbitrage QA aligne les contrats S2-05/S2-19a sur la **sémantique DMA datée**
déjà spécifiée par S2-19b, sans toucher aux implémentations :

- `mem_dma.rs` / `mem_dma_values.rs` : l'observation (valeurs, `IF`, effacement
  de l'enable) est déplacée **après** l'échéance dérivée de mGBA
  (`GBADMAWriteCNT_HI` `+3`, `GBADMAService` `2 + waitstates[src] + waitstates[dst]`
  par mot, `_dmaEvent` `+2`) ; les **valeurs attendues et la couverture sont
  conservées telles quelles**.
- `mem_dma_cycles.rs` : T2(b) passe d'une échéance finale **11** (non
  dérivable) à **13** = `3 + 2 + 3×2 + 2` ; contrôle négatif `13 − 7 = 6`.
  T2(c) applique la même correction sur ROM→IWRAM (finale **27** = `3+7+3×5+2`,
  pas d'événement à 25). T2(d) tick jusqu'à **12** au lieu de 10
  (`pop_due()` ne consomme que `at <= now`) et attend `[Some(12), None]`.
  T1/T3/T4/T5/T6 et les 6 `#[ignore]` (retirés par la PR d'implémentation)
  ne sont pas modifiés.
- Vérification : 13 + 3 + (6 avec `--include-ignored`) verts sur la base
  synchrone `68236b4` **et** avec le patch `feat/mem-dma-cycles` appliqué sur
  un worktree jetable ; `cargo fmt --all -- --check` et `gate.sh` verts.

### Révision S2-19c (PR QA dédiée, option A du Chef de Projet)

Le modèle initial bloquait le CPU au **front d'enable** (`dma[*].actif`) et
faisait régresser le verdict 14 suites de **5910 → 5866/7002** (Timing 1542 →
1498). `@dev-core` a livré le modèle mGBA-faithful au commit `08e8405` :
`cpu_blocked() = actif && !premier`, drapeau posé au **premier service réel**
(`GBADMAService`, `dma.c` L270) et levé à la finalisation datée
(`GBADMAUpdate`, L255) ; `GBADMAWriteCNT_HI` (L139) ne date que `when = now+3`
et `GBAProcessEvents` (`gba.c` L331-359) lit `cpuBlocked` **après** l'instruction
en cours. Verdict restauré à **5910/7002**, Timing **1542**, PC `0x0800298A`
et journal SRAM identiques. Le développeur n'ayant aucun droit sur `tests/`,
c'est la PR QA qui réaligne les cinq contrats (les `#[ignore = "WIP"]` restent
en place) :

| Contrat | Révision |
| :--- | :--- |
| B1 | À la fin de l'enable (`now=3`) `cpu_blocked() == false` et le marqueur est intact ; l'instruction de setup s'exécute normalement (`0x42` écrit), le blocage devient `true` au 1ᵉʳ service (`now=4`) puis se lève à la finalisation (`38`). |
| B2 | Horloge de reprise **inchangée** `[(8,8),(38,38),(13,13),(88,88)]` pour 1/16 mots IWRAM→IWRAM et 1/16 mots ROM→IWRAM. |
| B3 | Écart d'enable à 1 cycle (`MOV r0,r0`, `3 → 4`) : l'étape bloquée part du 1ᵉʳ service et rapporte **34** cycles (`37−3`), au lieu de 35 (`37−2`) dans le modèle initial ; `t1−t0 == cycles`, `Cpu::cycle()` suivi. |
| B4 | On ne compare plus la **durée** de l'étape (8 cycles avec le `STR` IWRAM, 2 avec le `LDR` EWRAM) mais l'**horloge finale `fin`** : `13` dans les deux runs (ROM→IWRAM, 1 mot). |
| B5 | PC et registres conservés pendant le blocage, marqueur `0x42` écrit à la reprise, PC + 4 après l'instruction de reprise (le marqueur est déplacé après un écart d'un cycle). |

Vérification : **RED 5/5** rejoué sur `8875d2f` (valeurs `left`/`right`
relevées dans le doc-comment de `cpu_dma_block.rs`), **GREEN 5/5** avec le
patch `crates/` de `08e8405` appliqué sur un worktree jetable (fichiers QA
recopiés par-dessus) ; `cargo fmt --all -- --check` et `gate.sh` verts. Aucune
assertion d'une autre suite n'a été modifiée.

### Suivi du Sprint 2

| Ticket | Statut |
| :--- | :--- |
| **S2-11** — benchmarks coût d'appel mémoire / 60 FPS (`benches/`) | ✅ **Livré** — banc `cpu_bus` et banc de l'ordonnanceur dans [`../benches/README.md`](../benches/README.md), qui documente la couverture restante. Statut courant dans la section LEDGER générée. |

> **Sprints 3 et 4** : les suites `ppu_*` et `mcp_*` existent et sont vertes —
> les lignes correspondantes des conventions ci-dessus décrivent désormais des
> suites livrées ; leur statut courant figure dans la section LEDGER générée.


### Instruction du verdict `suite.gba` (S2-10)

La suite est un **menu interactif** : elle ne se « stabilise » jamais (le PC
circule dans `updateTextGrid`), l'ancien critère « PC identique 64× » était
donc inatteignable. Le verdict se lit sur deux canaux :

1. **SRAM (`savprintf`) en `0x0E000000`** — journal **cumulatif** : en-tête
   `Game Boy Advance Test Suite`, puis chaque échec au format
   `<test>: Got 0x.. vs 0x..: FAIL`. C'est le canal exploitable.
2. **`activeTestInfo` en IWRAM `0x030000AC`** (symbole de `suite.elf`) —
   magic `Info` + `testId`/`suiteId` : prouve que le moteur de tests tourne.

Les compteurs `passes`/`totalResults` sont remis à zéro à chaque exécution de
suite : inutilisables tels quels.

**Note d'exécution :** `KEYINPUT` (0x04000130) est désormais au comportement
matériel (`0x03FF` = aucune touche, injection via `set_keys`) : l'harnais
**pilote le menu** en pressions cycliques (`KEY_A` = lancer, `KEY_B` = retour,
`KEY_DOWN` = suite suivante). La revue *open bus* a porté la suite `ioRead`
de **10/130 à 130/130** (registres *write-only* → open bus `0xDEAD`, masques
de lecture GBATEK, zone `04000400h+` sans miroir).

## Harnais de ROMs

Les ROMs de test communautaires se téléchargent dans `roms/` (ignoré par git).
Le harnais d'exécution headless doit être déterministe et ne jamais
déalouer en boucle : échec explicite avec le PC et le registre fautif.

<!-- LEDGER:HUMAN:BEGIN -->
## IDs de ticket (zone humaine — non régénérée)

| Test | Ticket |
| :--- | :--- |
| `cpu_ldm_stm.rs` | S2-17 |
| `mem_dma_cycles.rs` | S2-19b |
| `cpu_dma_block.rs` | S2-19c |

<!-- LEDGER:HUMAN:END -->

<!-- LEDGER:BEGIN -->

## Ledger généré

Généré par `tests/tools/update_ledger.py` à partir de la sortie réelle de `cargo test` et du verdict `ref_mgba_suite`. Ne pas éditer cette section à la main : sans preuve, le statut est `UNKNOWN`.

| Test | Statut |
| :--- | :--- |
| `app_desktop.rs` | GREEN (8 passed, 0 ignored) |
| `app_gui.rs` | GREEN (7 passed, 0 ignored) |
| `apu_bus_wiring.rs` | GREEN (8 passed, 0 ignored) |
| `apu_fifo.rs` | GREEN (5 passed, 0 ignored) |
| `apu_psg.rs` | GREEN (5 passed, 0 ignored) |
| `cli_audio_loop.rs` | GREEN (3 passed, 0 ignored) |
| `cli_headless.rs` | GREEN (6 passed, 0 ignored) |
| `contract_bus.rs` | GREEN (5 passed, 0 ignored) |
| `cpu_armwrestler.rs` | WIP (1 ignored) |
| `cpu_boot_irq_flag.rs` | GREEN (1 passed, 0 ignored) |
| `cpu_carry.rs` | GREEN (3 passed, 0 ignored) |
| `cpu_cpuset_cycles.rs` | GREEN (5 passed, 0 ignored) |
| `cpu_decode_arm.rs` | GREEN (28 passed, 0 ignored) |
| `cpu_decode_thumb.rs` | GREEN (23 passed, 0 ignored) |
| `cpu_dma_block.rs` | GREEN (5 passed, 0 ignored) |
| `cpu_exec_arm.rs` | GREEN (33 passed, 0 ignored) |
| `cpu_exec_thumb.rs` | GREEN (18 passed, 0 ignored) |
| `cpu_halt_irq.rs` | GREEN (7 passed, 0 ignored) |
| `cpu_ldm_stm.rs` | GREEN (7 passed, 0 ignored) |
| `cpu_open_bus.rs` | GREEN (3 passed, 0 ignored) |
| `cpu_ref_roms.rs` | WIP (2 ignored) |
| `cpu_registers.rs` | GREEN (6 passed, 0 ignored) |
| `cpu_swi.rs` | GREEN (15 passed, 0 ignored) |
| `cpu_swi_cycles.rs` | GREEN (7 passed, 0 ignored) |
| `cpu_swi_halt.rs` | GREEN (7 passed, 0 ignored) |
| `cpu_swi_nested.rs` | GREEN (4 passed, 0 ignored) |
| `cpu_swi_nested_depth.rs` | GREEN (1 passed, 0 ignored) |
| `gbatek_constants.rs` | GREEN (5 passed, 0 ignored) |
| `gbatek_multiply_cases.rs` | GREEN (1 passed, 0 ignored) |
| `machine_contract.rs` | GREEN (6 passed, 0 ignored) |
| `mcp_breakpoints.rs` | GREEN (1 passed, 0 ignored) |
| `mcp_capture_alias.rs` | GREEN (2 passed, 0 ignored) |
| `mcp_capture_hote.rs` | GREEN (2 passed, 0 ignored) |
| `mcp_disassembler.rs` | GREEN (7 passed, 0 ignored) |
| `mcp_frame_execution.rs` | GREEN (1 passed, 0 ignored) |
| `mcp_keypad_bus.rs` | GREEN (1 passed, 0 ignored) |
| `mcp_load_rom.rs` | GREEN (2 passed, 0 ignored) |
| `mcp_memory_and_rom.rs` | GREEN (1 passed, 0 ignored) |
| `mcp_observation.rs` | GREEN (1 passed, 0 ignored) |
| `mcp_panic_detection.rs` | GREEN (1 passed, 0 ignored) |
| `mcp_rewind_state.rs` | GREEN (4 passed, 0 ignored) |
| `mcp_ring_buffer.rs` | GREEN (3 passed, 0 ignored) |
| `mcp_server.rs` | GREEN (10 passed, 0 ignored) |
| `mcp_stdio_transport.rs` | GREEN (1 passed, 0 ignored) |
| `mcp_step_execution.rs` | GREEN (1 passed, 0 ignored) |
| `mcp_tap_bg_tile.rs` | GREEN (2 passed, 0 ignored) |
| `mem_bench.rs` | GREEN (3 passed, 0 ignored) |
| `mem_bios.rs` | GREEN (3 passed, 0 ignored) |
| `mem_dispstat.rs` | GREEN (8 passed, 0 ignored) |
| `mem_dma.rs` | GREEN (13 passed, 0 ignored) |
| `mem_dma_cycles.rs` | GREEN (6 passed, 0 ignored) |
| `mem_dma_fin.rs` | GREEN (5 passed, 0 ignored) |
| `mem_dma_values.rs` | GREEN (3 passed, 0 ignored) |
| `mem_events.rs` | GREEN (7 passed, 0 ignored) |
| `mem_io_read.rs` | GREEN (5 passed, 0 ignored) |
| `mem_irq.rs` | GREEN (9 passed, 0 ignored) |
| `mem_irq_delay.rs` | GREEN (4 passed, 0 ignored) |
| `mem_irq_granularity.rs` | GREEN (6 passed, 0 ignored) |
| `mem_keypad.rs` | GREEN (5 passed, 0 ignored) |
| `mem_map.rs` | GREEN (13 passed, 0 ignored) |
| `mem_prefetch_s1.rs` | GREEN (5 passed, 0 ignored) |
| `mem_rom.rs` | GREEN (3 passed, 0 ignored) |
| `mem_sio_read.rs` | GREEN (7 passed, 0 ignored) |
| `mem_sio_timing.rs` | GREEN (9 passed, 1 ignored) |
| `mem_sram.rs` | GREEN (3 passed, 0 ignored) |
| `mem_timer_granularity.rs` | GREEN (4 passed, 0 ignored) |
| `mem_timers.rs` | GREEN (9 passed, 0 ignored) |
| `mem_waitstates.rs` | GREEN (8 passed, 0 ignored) |
| `ppu_mode0.rs` | GREEN (4 passed, 0 ignored) |
| `ppu_mode0_multibg.rs` | GREEN (2 passed, 0 ignored) |
| `ppu_mode3.rs` | GREEN (3 passed, 0 ignored) |
| `ppu_sprites.rs` | GREEN (7 passed, 0 ignored) |
| `ref_mgba_suite.rs` | GREEN (1 passed, 4 ignored) |
| `rgb555_channel_order.rs` | GREEN (1 passed, 0 ignored) |
| `savestate_contract.rs` | GREEN (4 passed, 0 ignored) |
| `smoke.rs` | GREEN (4 passed, 0 ignored) |
| `vague_workflow.rs` | GREEN (5 passed, 0 ignored) |
| `verdict_ledger.rs` | GREEN (5 passed, 0 ignored) |
| `vram_free_head_store.rs` | GREEN (1 passed, 0 ignored) |
| `w11_io_read_boundary.rs` | GREEN (4 passed, 0 ignored) |
| `w12_sio_normal.rs` | GREEN (1 passed, 0 ignored) |
| `w12_sio_rederive.rs` | GREEN (2 passed, 0 ignored) |
| `w13_apu_fifo.rs` | GREEN (8 passed, 0 ignored) |
| `w13_cli_args.rs` | GREEN (2 passed, 0 ignored) |
| `w13_mcp_extra.rs` | GREEN (3 passed, 0 ignored) |
| `w13_ppu_vram.rs` | GREEN (3 passed, 0 ignored) |
| `w13_timer_countup.rs` | GREEN (3 passed, 0 ignored) |
| `w14_audio_queue.rs` | GREEN (5 passed, 0 ignored) |
| `w14_doc_consistency.rs` | GREEN (4 passed, 0 ignored) |
| `w14_host_render.rs` | GREEN (7 passed, 0 ignored) |
| `w14_mcp_time_travel.rs` | GREEN (3 passed, 0 ignored) |
| `w15_misc_cases.rs` | GREEN (4 passed, 0 ignored) |
| `w15_multiply_lock.rs` | GREEN (4 passed, 0 ignored) |
| `w15_silent_audio.rs` | GREEN (3 passed, 0 ignored) |
| `w15_sio_trace.rs` | GREEN (4 passed, 0 ignored) |
| `w15_tt_producers.rs` | GREEN (3 passed, 0 ignored) |
| `w16_audio_frame.rs` | GREEN (3 passed, 0 ignored) |
| `w16_audio_trace.rs` | GREEN (4 passed, 0 ignored) |
| `w16_if_mirror_real.rs` | GREEN (2 passed, 0 ignored) |
| `w16_no_calage.rs` | GREEN (4 passed, 0 ignored) |
| `w16_observation_guard.rs` | GREEN (4 passed, 0 ignored) |
| `w16_sio_diff.rs` | GREEN (4 passed, 0 ignored) |
| `w16_sio_pilot.rs` | GREEN (3 passed, 0 ignored) |
| `w16_tt_end_to_end.rs` | GREEN (4 passed, 0 ignored) |
| `w17_audio_bench.rs` | GREEN (4 passed, 0 ignored) |
| `w17_observation_bench.rs` | GREEN (4 passed, 0 ignored) |
| `w17_release_contract.rs` | GREEN (4 passed, 0 ignored) |
| `w17_sio_format.rs` | GREEN (3 passed, 0 ignored) |
| `w17_sio_format_pilot.rs` | GREEN (9 passed, 0 ignored) |
| `w17_video_scope.rs` | GREEN (3 passed, 0 ignored) |
| `w18_bench_isolation.rs` | GREEN (3 passed, 0 ignored) |
| `w18_sio_leak.rs` | GREEN (3 passed, 0 ignored) |
| `w18_sio_report.rs` | GREEN (5 passed, 0 ignored) |
| `w18_trace_provenance.rs` | GREEN (3 passed, 0 ignored) |
| `w19_ci_repro.rs` | GREEN (2 passed, 0 ignored) |
| `w19_cpal_ready.rs` | GREEN (3 passed, 0 ignored) |
| `w19_hle_report.rs` | GREEN (3 passed, 0 ignored) |
| `w19_no_cycle_lock.rs` | GREEN (4 passed, 0 ignored) |
| `w20_cause_sourcee.rs` | GREEN (1 passed, 3 ignored) |
| `w20_doc_consistency.rs` | GREEN (3 passed, 0 ignored) |
| `w20_no_cycle_lock.rs` | GREEN (4 passed, 0 ignored) |
| `w21_doc_consistency.rs` | GREEN (3 passed, 0 ignored) |
| `w21_evenements_hle.rs` | GREEN (1 passed, 3 ignored) |
| `w21_no_cycle_lock.rs` | GREEN (6 passed, 0 ignored) |
| `w28_halt_retour.rs` | GREEN (1 passed, 0 ignored) |
| `w29_epilogue_bios.rs` | GREEN (1 passed, 0 ignored) |
| `w34_app_reset_hooks.rs` | GREEN (1 passed, 0 ignored) |
| `w34_app_rom_path.rs` | GREEN (1 passed, 0 ignored) |

### Verdict 14 suites

| Suite | Avant | Après |
| :--- | :--- | :--- |
| Memory tests | 1552/1552 | 1552/1552 |
| I/O read tests | 130/130 | 130/130 |
| Timing tests | 1587/2020 | 1587/2020 |
| Timer count-up tests | 495/936 | 495/936 |
| Timer IRQ tests | 71/90 | 71/90 |
| Shifter tests | 140/140 | 140/140 |
| Carry tests | 93/93 | 93/93 |
| Multiply long tests | 52/72 | 52/72 |
| BIOS math tests | 615/615 | 615/615 |
| DMA tests | 1244/1244 | 1244/1244 |
| SIO register R/W tests | 90/90 | 90/90 |
| SIO timing tests | 0/4 | 0/4 |
| Misc. edge case tests | 4/12 | 4/12 |
| Video tests | NON EXECUTE | NON EXECUTE |
| **TOTAL** | 6073/6998 | 6073/6998 |
| **PC final** | 0x0800298A | `0x0800298A` |

<!-- VERDICT:SHA256 58b24ff76db17046bdc377a77acca85a8d9ed792c9b064ed4fcfc2034d5ccfb2 -->

<!-- LEDGER:END -->
