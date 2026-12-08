# ADR-009 : Contrat de fenêtre d'IRQ matérielle pour `Halt` (W10)

- **Date :** 2026-12-07
- **Statut :** Accepté — amendé le 2026-12-08 (chemin IRQ sans handler, voir §« Amendement du 2026-12-08 ») — livré
- **Auteur :** `@architect`
- **Crates impactés :** `gba-core` (contrat S5-03 de cette PR), `gba-cpu` et `gba-mem` (exécution livrée en W10 par S2-26 ; amendement documentaire livré en W12, S2-28 arrêté sans code), `tests/` (contrat de cycles TDD de `@qa-reviewer`)

## Contexte

La vague W9 a livré `Event::SioComplete` et le réveil d'attente à l'échéance
matérielle de l'IRQ, mais le chemin `Halt` (SWI `0x02`) reste une réplication
HLE : `Cpu::simule_dispatch_irq` (`crates/gba-cpu/src/exec.rs`) pose le bit du
miroir `03007FF8h` et acquitte `IF` **sans exécuter le stub BIOS ni le
dispatcher utilisateur**. Les chemins `IntrWait` / `VBlankIntrWait`
(SWI `0x04`/`0x05`) exécutent déjà une fenêtre imbriquée réelle via
`Cpu::execution_imbriquee`. Cette asymétrie est la dette W10 consignée dans
`docs/roadmap/backlog-vague-w9.md` §« Dette W10 » (le fichier
`backlog-vague-w10.md` n'est pas encore présent sur `origin/main` au moment de
cette décision ; aucun roadmap n'est modifié ici).

Une tentative antérieure avait compensé l'écart de cycles par un offset plat ;
elle a été rejetée par deux audits indépendants comme **calage empirique**
(décision CP S2-17). La règle de la vague est donc : le décompte doit être
**dérivé instruction par instruction** depuis `hle-bios.s::irqBase` (mGBA) et
`libgba InterruptDispatcher.s::IntrMain`, sans constante issue de l'oracle ni
special-casing de la suite de référence.

Le trait `Bus` définit déjà la *portée* d'une fenêtre imbriquée
(`enter_nested_execution` / `exit_nested_execution`, ADR-004 §3), et le
`Scheduler` fournit l'unique horloge partagée. À cette date, il manquait la
**description matérielle des points de passage** que le CPU devait suivre pour
exécuter cette fenêtre, afin que QA puisse écrire le contrat de cycles avant
l'implémentation et que `@dev-core` n'ait pas à deviner ni à modifier le
contrat. Ce contrat a été livré (S5-03, PR #120) ; l'exécution a suivi en W10
(S2-26) et la topologie des épilogues a été amendée en W12, sans altérer le
contrat.

## Décision

### 1. Un descripteur sérialisable, sans cycle

Le module public `gba_core::irq` fournit :

- les constantes adresse `IRQ_VECTOR_ADDR` (`00000018h`),
  `IRQ_HANDLER_POINTER_ADDR` (`03007FFCh`) et `IRQ_FLAG_ADDR`
  (`03007FF8h`) ;
- l'énumérateur `IrqRegister` (`R0`, `R1`, `R2`, `R3`, `R12`, `Lr`) : exactement
  les six registres empilés puis restaurés par le stub BIOS
  (`stmfd sp!, {r0-r3, r12, lr}` / `ldmfd …`), dans l'ordre de la pile ;
- la structure `IrqWindow { vector: u32, handler_pointer: u32, flag: u32,
  saved_registers: [IrqRegister; 6] }`, avec la constante `IrqWindow::GBATEK`,
  le constructeur `IrqWindow::new(…)`, la méthode `preserves(IrqRegister) ->
  bool` et `Default = GBATEK`.

Tous deux dérivent `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`,
`Serialize` et `Deserialize`. **Aucun champ, aucune méthode et aucun
commentaire normatif du contrat ne contient une durée** : ni coût d'entrée, ni
coût de stub, ni latence de dispatch, ni table de cycles. La valeur décrit des
*adresses* et des *registres*, pas un temps.

### 2. Un accesseur à défaut neutre sur `Bus`

```rust
pub trait Bus {
    // ... inchangé ...
    fn irq_window(&self) -> IrqWindow {
        IrqWindow::GBATEK
    }
}
```

Les items sont ré-exportés à la racine (`gba_core::{IrqWindow, IrqRegister,
IRQ_VECTOR_ADDR, …}`). Le défaut est purement descriptif : à la livraison du
contrat, il n'était appelé par aucun code existant ; depuis la livraison W10
(S2-26), `crates/gba-cpu/src/exec.rs` consulte l'accesseur. `MemoryMap`,
`StubBus`, `TestBus` et `BusReveil` restent inchangés ; `cargo check`,
`cargo test`, `gate.sh` et le verdict 14 suites n'ont pas bougé à la livraison
du contrat, sans gain annoncé. Un bus qui charge une image BIOS différente
pourra surcharger l'accesseur sans toucher au CPU ; la généricité statique
`<B: Bus>` reste
respectée, aucun `dyn Bus`, aucun `Arc<Mutex<…>>`.

### 3. Sémantique GBATEK et frontières de responsabilité

Le CPU entre par le vecteur BIOS, le stub sauvegarde les six registres sur la
pile IRQ, charge le PC du dispatcher depuis le pointeur utilisateur, exécute
les instructions du dispatcher, puis restaure les registres et revient à
l'instruction interrompue. Le miroir `03007FF8h` est mis à jour par le code du
dispatcher applicatif (`IntrMain`) — c'est le front que `IntrWait` re-consulte ;
les sauvegardes **internes** de `IntrMain` (SPSR, IME, registre de base, LR IRQ)
sont des instructions ordinaires de la fenêtre et ne font pas partie de
`IrqWindow::saved_registers`, qui ne décrit que le contrat du stub BIOS.

- **`@qa-reviewer`** possède le tableau de cycles : chaque instruction est
  dérivée de sa source (`hle-bios.s::irqBase`, `InterruptDispatcher.s::IntrMain`,
  tables waitstates GBATEK) et verrouillée dans `tests/`. Le contrat
  `gba-core` ne fournit que les points de passage et les registres à observer.
- **`@dev-core`** possède l'exécution, livrée en W10 par S2-26 : dans `gba-cpu`,
  la fenêtre réelle remplace `simule_dispatch_irq` sur le chemin `Halt`, avec la
  paire `enter`/`exit_nested_execution` existante, la garde de profondeur et la
  comptabilité `t1 − t0 == cycles`. Dans `gba-mem`, le stub BIOS déjà présent
  (`BIOS_IRQ_DISPATCH`) reste la source des instructions exécutées ; aucune
  surcharge de `irq_window` n'a été nécessaire, aucune image BIOS réelle n'ayant
  été chargée.

### 4. Compatibilité Time-Travel et absence de dépendance circulaire

`IrqWindow` et `IrqRegister` sont sérialisables dès leur création (ADR-001) :
un descripteur peut être capturé dans une trace ou un savestate sans `dyn`, sans
pointeur brut et sans allocation imposée. Le défaut `Bus::irq_window`
n'ajoute **aucun état** aux bus existants : ceux-ci n'ont donc aucune nouvelle
donnée à sérialiser et les snapshots antérieurs restent lisibles. Le module ne
dépend que de `serde`, ne référence aucun autre crate du workspace et tourne
le sens de dépendance unique `gba-cpu`/`gba-mem` → `gba-core` : aucun cycle,
aucune horloge système, aucune génération aléatoire, aucune panique
(`.unwrap()`/`.expect()`/`panic!()` interdits).

## Conséquences

- **Avantages :** contrat d'abord — QA a écrit le décompte dérivé avant
  l'implémentation ; `@dev-core` a disposé d'une cible stable (adresses et
  registres) sans toucher à `gba-core` ; l'asymétrie `Halt` / `IntrWait` est
  rendue explicite au niveau du contrat ; compatibilité Time-Travel préservée.
- **Livraison `@dev-core` (W10 / S2-26, hors de cette PR de contrat) :** dans
  `crates/gba-cpu/src/exec.rs`, le chemin `simule_dispatch_irq` utilisé par
  `attente_reveil`/`exec_swi` pour le SWI `0x02` a été remplacé par l'exécution
  de la fenêtre matérielle via `execution_imbriquee`, les points de passage
  sont lus par `self.bus.irq_window()`, et la garde
  `PROFONDEUR_MAX_IMBRIQUEE` ainsi que l'invariant de cycles sont conservés ;
  `crates/gba-mem/src/map.rs` (`BIOS_IRQ_DISPATCH`) n'a pas été revu, aucune
  image BIOS n'ayant changé. Aucun offset plat, aucune constante d'oracle.
- **Livraison `@qa-reviewer` :** le contrat TDD de la vague W10 a été écrit en
  dérivant les cycles instruction par instruction, sans modifier d'assertion
  existante ni ajouter d'`#[ignore]` ; la sonde SRAM et le verdict 14 suites
  ont été rejoués avant/après implémentation, sans gain annoncé.
- **Inertie de la PR de contrat :** cette PR n'exécutait aucune instruction,
  n'armait aucune échéance, ne modifiait aucun test et ne changeait aucun
  comportement observable ; `gate.sh` et `check-doc-drift.sh` sont restés
  verts à verdict inchangé. Les livraisons W10 et W12 n'ont pas annoncé de gain.

## Amendement du 2026-12-08 — clarification du chemin IRQ sans handler

Cet amendement est purement documentaire : il ne modifie ni le contrat
`gba-core`, ni le code de `gba-cpu`/`gba-mem`, ni aucune assertion dans
`tests/`. La description matérielle du §3 reste valable : la fenêtre IRQ
réelle exécute bien `IntrMain` et le stub BIOS restaure les registres
empilés. La précision porte sur **deux épilogues distincts**.

**État livré :** la fenêtre IRQ est en place depuis W10 (exécution S2-26) ;
W12 a livré sa caractérisation contractuelle et documentaire (S9-04, S9-06,
S5-05), sans reprendre le modèle de cycles : S2-28 (« facturation de l'étape
manquante ») est arrêté / escaladé, aucune branche `gba-cpu` n'a été fusionnée
et aucun gain n'est annoncé. Le déficit Normal reste ouvert.

Dans la ROM épinglée (`suite.gba`), la branche `no_handler` de
`InterruptDispatcher.s` L66-L71 acquitte `IF` puis se termine par
`mov pc,lr` vers `irqBase+8` : le chemin **sans handler** retourne donc
directement au stub BIOS sans traverser `IntrRet` (L96-L110). Celui-ci
n'est joignable que depuis `got_handler`, qui pose `adr lr,IntrRet` avant
`bx r2`. Le journal `/tmp/opencode/w12-trace-sio.log` confirme les deux
topologies : la fenêtre SIO (`IF=0x0080`) passe par `IntrMain` puis revient à
`irqBase+8/+9`, tandis que la fenêtre Timer1 (`IF=0x0010`) traverse
`IntrRet` avant ce même retour.

Corollaire normatif : **aucun cycle n'est à facturer artificiellement sur le
chemin sans handler** au titre de `IntrRet`. Le contrat vert
`ecart_des_deux_chemins_egale_lecart_de_la_table`
(`tests/cpu_halt_irq.rs`) exige que l'écart entre les deux chemins reste
l'écart dérivé de la table `1S+nI`, qui est immuable ; ajouter l'épilogue au
chemin `no_handler` casserait ce contrat. L'hypothèse W12 d'un déficit uniforme
causé par `IntrRet` non exécuté est ainsi **infirmée** (voir
`docs/roadmap/backlog-vague-w12.md`) : le déficit Normal reste ouvert et doit
être re-dérivé instruction par instruction par `@qa-reviewer` (S9-06) avant
toute nouvelle branche `gba-cpu`.
