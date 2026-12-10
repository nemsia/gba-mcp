# Backlog — Vague W12 (chemin SIO Normal, infirmation IntrRet et contrats de support)

Règles de la vague (ADR-006 amendée le 2026-12-08) : tests d'abord
(`test/*`, `#[ignore = "WIP"]`), puis implémentation (`feat/*`) depuis
`integ/w12`, `scripts/gate.sh` vert avant chaque fusion dans la vague, verdict
14 suites rejoué par ticket, audit `@qa-reviewer`, fusion finale de la PR en
*merge-commit*. Les tickets de périmètres disjoints peuvent être exécutés en
parallèle, avec un sous-agent propre par ticket et un brief prescriptif ; un
seul agent écrit un fichier ou un crate donné, et au plus un ticket modifie le
modèle de cycles de `gba-cpu`/`gba-mem`. Les portes humaines de contrats et de
fusion ne sont jamais franchies par un sous-agent. Une escalade peut ouvrir une
PR de contrats complémentaire (A2), fusionnée par l'humain avant toute
implémentation des tickets concernés.

## Admissibilité (§1 de la commande `/wave`)

- **Dépendances livrées** : table `1S+nI` committée de `irqBase` + `IntrMain`
  + `IntrRet` (`tests/cpu_halt_irq.rs`, immuable), contrat `IrqWindow` / ADR-009,
  lecture pure de `TMxCNT_L` + ADR-010 (W11), sonde SRAM permanente enrichie
  en ventilation par phase, oracle `sio-timing.c`, sources mGBA/libgba locales.
  Contrats W12 livrés par la PR A (`test/w12-contracts`, fusionnée).
- **Preuve de départ (diagnostic, pas une constante)** : exécutée sur `main`
  depuis `/tmp/opencode/w11-sonde-sram.log`, la sonde classe les 4 scénarios
  Multi `SKIPPED` (timeout matériel) et les 4 scénarios Normal en
  « Got X vs Y », **tous avec le même écart brut**. La phase « lecture compteur »
  montre `TM1CNT_L` à sa recharge et `TM0CNT_H` désarmé : le chemin revient
  bien, il mesure trop peu de cycles. Cet écart est une observation de
  diagnostic ; il n'est autorisé à devenir une valeur d'implémentation que
  s'il est dérivé instruction par instruction de la table committée.
- **Hypothèse initiale (INFIRMÉE)** : le déficit uniforme provenait d'une étape
  `IntrRet` (`InterruptDispatcher.s` L96-L110) non facturée sur le chemin sans
  handler. La ROM épinglée dit l'inverse : `no_handler` L66-L71 se termine par
  `mov pc,lr` vers `irqBase+8`, et `IntrRet` n'est joignable que depuis
  `got_handler` (`adr lr,IntrRet ; bx r2`). Le contrat vert
  `ecart_des_deux_chemins_egale_lecart_de_la_table`
  (`tests/cpu_halt_irq.rs`) exige que l'écart entre les deux chemins soit
  exactement l'écart de la table `1S+nI` ; ajouter l'épilogue au chemin
  `no_handler` casserait ce contrat. Aucune assertion n'a été écrite pour
  « rattraper » l'écart brut, aucune valeur d'oracle ni gain reconstitué.
- **Six tickets répertoriés, aucun ticket de cycles actif** : la dérivation QA initiale
  (`tests/`) et les commentaires d'audit (`docs/`) sont livrés ; la correction
  CPU est arrêtée ; la re-dérivation QA (`tests/`, fichier distinct) est à
  lancer ; les deux tickets de support (garde-fous, MCP) attendent la porte
  de contrats A2 et ne modifient pas le modèle de cycles.
- **Périmètres disjoints** : `tests/w12_sio_rederive.rs` (`@qa-reviewer`),
  `tests/mcp_rewind_state.rs` et le nouveau test de `tests/vague_workflow.rs`
  (autre sous-agent `@qa-reviewer`, fichiers distincts), `docs/`
  (`@architect`), `scripts/` + documentation des garde-fous (`@architect`,
  ticket S5-06), `crates/gba-mcp/` (`@dev-mcp`). Aucun `gba-core`, aucun
  `gba-cpu` tant que la re-dérivation n'est pas validée, aucun `gba-mem`, aucun
  `Cargo.toml` racine. Deux agents ne partagent jamais un même fichier.
- **Base au cadrage** : `origin/main = a0d3778` après la PR A (fin du cadrage
  W12), arbre propre, ROMs épinglées vérifiées. Verdict de référence consigné
  dans le LEDGER généré — aucune valeur n'est recopiée ici.
- **Écarté** : l'offset plat rejeté en W9, le décalage de valeur retiré en W10,
  la lecture pure livrée en W11 (score inchangé), l'ajout de `IntrRet` au
  chemin `no_handler` (infirmé), `cpal`, Multiply long, Misc edge cases et
  Timer count-up (hors périmètre W12).
- **Règle d'arrêt (déclenchée)** : la trace ayant infirmé l'hypothèse
  `IntrRet`, le sous-agent s'est arrêté avant tout code. Aucun quatrième
  contournement ; escalade documentée, puis re-dérivation par un sous-agent
  neuf (retours S2-17 et W10).

## Arrêt de S2-28 / escalade

**S2-28 est ARRÊTÉ / ESCALADE, pas livré.** Le sous-agent `@dev-core` n'a écrit
aucune ligne de code, n'a retiré aucun `#[ignore]` et n'a ouvert aucune PR :
la ROM suite.gba épinglée montre que le chemin SIO sans handler retourne au
stub via `no_handler` (`mov pc,lr` vers `irqBase+8`), sans `IntrRet`. Le
journal `/tmp/opencode/w12-trace-sio.log` confirme la fenêtre `IF=0x0080`
(`IntrMain` → retour `irqBase+8/+9`) et, à l'inverse, le passage par
`IntrRet` de la fenêtre Timer1 `IF=0x0010`. L'ADR-009 est amendée pour consigner
cette topologie ; l'ADR-006 est amendée pour autoriser la concurrence sur des
périmètres disjoints sans perdre l'attribution par ticket.

Le déficit uniforme des scénarios Normal reste **ouvert** : il n'existe aucune
valeur d'oracle, aucun gain reconstitué et aucune instruction manquante
démontrée. **Toute nouvelle branche `gba-cpu` est bloquée** jusqu'à la
re-dérivation S9-06, à sa preuve RED et à la porte humaine de contrats qui la
valide. Un futur ticket de cycles sera un ticket neuf, confié à un sous-agent
neuf, avec un brief citant l'infirmation ; l'invariant « au plus un ticket
modifie le modèle de cycles » reste intégral (ADR-006 amendée).

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S9-04** | W12 | **Dérivation initiale du déficit SIO Normal** : tracer la fenêtre IRQ du chemin `Halt`/SIO, contrats RED sur l'étape supposée manquante et son coût dérivé de la table committée | `@qa-reviewer` | `test/w12-contracts` | `tests/w12_sio_normal.rs` | audit W11, sonde SRAM | ✅ **Livré** (PR A #127 ; hypothèse ensuite infirmée, aucun contrat d'ajustement) |
| **S5-05** | W12 | **Commentaires d'audit W11** : tracer la bascule de référence de dénominateur entre W10 et la PR A, aligner la prose sur le helper partagé `cycles_lecture_compteur` | `@architect` | `arch/w11-audit-comments` → `test/w12-contracts` | aucun nouveau test (contrat neutre) | audit W11 (F6, F7) | ✅ **Livré** (PR A #127) |
| **S2-28** | W12 | **Facturation de l'étape manquante** : faire exécuter et facturer l'étape dérivée dans le chemin de retour de la fenêtre IRQ, sans offset plat ni valeur d'oracle | `@dev-core` | `feat/cpu-irq-epilogue` depuis `integ/w12` (branch abandonnée, non fusionnée) | `tests/w12_sio_normal.rs` | S9-04, S5-05 | ⛔ **ARRÊTÉ / ESCALADE** — aucun code ; hypothèse infirmée |
| **S9-06** | W12 | **Re-dérivation du déficit SIO Normal** : repartir des sources matérielles épinglées pour identifier la cause du déficit uniforme, sans présumer `IntrRet` ni imputer un coût au chemin `no_handler` | `@qa-reviewer` (sous-agent neuf) | `test/w12-extra-contracts` depuis `origin/main` | `tests/w12_sio_rederive.rs` (nouveau, distinct de `tests/w12_sio_normal.rs`) | infirmation S2-28, trace SIO, sonde SRAM, table immuable | ✅ **Livré** — infirmation verrouillée par 2 contrats verts ; aucun `+22`, déficit toujours ouvert |
| **S5-06** | W12 | **Garde-fous fail-open, ancres et documentation** : corriger la détection des motifs interdits dans les scripts de contrôle et documenter la limite des ancres sans recopier de libellé de gate | `@architect` | `arch/w12-guard-fix` depuis `integ/w12` | `tests/vague_workflow.rs` (contrat RED de l'A2, devenu vert) | contrats A2 fusionnés par l'humain | ✅ **Livré** — plus de SIGPIPE, contrat RED→vert, aucun cycle |
| **S4-01-R** | W12 | **Rewind MCP complet** : restaurer l'état complet de la session et garantir la désérialisation des snapshots antérieurs | `@dev-mcp` | `feat/mcp-rewind` depuis `integ/w12` | `tests/mcp_rewind_state.rs` (PR A2) | contrats A2 fusionnés par l'humain | ✅ **Livré** — snapshots complets et compatibles, aucun cycle |

> **Numérotation :** `S4-01` reste l'identifiant du ticket RingBuffer de
> `docs/roadmap/backlog-vague-w1.md`. Le rewind complet de cette vague porte
> désormais `S4-01-R` (suffixe `-R` pour *rewind*) : cette distinction lève la
> duplication d'identifiant sans modifier le contenu ni le statut du ticket
> livré.

## Surfaces d'API

### `tests/` (S9-04) — `@qa-reviewer` — livré

- `tests/w12_sio_normal.rs` : contrats annotés `#[ignore = "WIP"]`, dérivés de
  la table `1S+nI` immuable et des sources archivées (`hle-bios.s::irqBase`,
  `InterruptDispatcher.s::IntrMain` / `IntrRet`, `sio-timing.c`) ;
- la trace demandait de nommer l'étape présente ou absente dans la fenêtre
  IRQ réelle du chemin `Halt`/SIO (achèvement, entrée BIOS, `IntrMain`,
  handler, `IntrRet`, retour Thumb) et de vérifier le total facturé contre la
  somme dérivée — jamais une valeur lue dans la colonne `expected` de
  l'oracle ;
- l'infirmation est une issue prévue par le cadrage : **aucun contrat
  d'ajustement** n'a été ajouté, aucun `#[ignore]` supplémentaire, aucune
  assertion existante touchée.

### `docs/` (S5-05) — `@architect` — livré

- dans `docs/roadmap/backlog-vague-w11.md`, provenance des deux références de
  verdict (`7002` avant la PR A, `6998` après : 4 scénarios Multi `SKIPPED`
  par timeout matériel, effet de harnais) consignée pour éviter toute lecture
  en gain ou perte ;
- prose alignée sur l'implémentation réelle : la surcharge de trait est
  définie, `io_read8` appelle le helper partagé `cycles_lecture_compteur`,
  même dérivation, aucune double facturation ;
- aucun changement de code, aucun `gba-core`, aucun compteur recopié depuis
  un journal dans un libellé de gate.

### `gba-cpu` (S2-28) — `@dev-core` — arrêté

- aucun code écrit, aucun `#[ignore]` retiré, aucune branche fusionnée ; la
  cause identifiée est matérielle (`no_handler` retourne au stub BIOS sans
  `IntrRet`), pas un décodage CPU à corriger ;
- l'ajout de l'épilogue au chemin sans handler est interdit : il casserait
  `ecart_des_deux_chemins_egale_lecart_de_la_table` et la table `1S+nI` est
  immuable ;
- aucun offset plat, aucune constante issue de l'oracle, aucun special-casing
  `suite.gba`/PC/`KEY_A`, aucun détournement de `take_access_cycles` ;
- si une dérive est trouvée par S9-06, un ticket de cycles neuf sera cadré,
  validé par porte humaine, puis confié à un sous-agent neuf ; aucune
  réactivation implicite de S2-28.

### `tests/` (S9-06) — `@qa-reviewer` — sous-agent neuf

- archiver la re-dérivation dans `tests/w12_sio_rederive.rs` (fichier distinct,
  branche distincte) à partir de `suite.gba` désassemblé, `gba_bios.bin`,
  `sio-timing.c`, sources mGBA locales (`io.c`, `sio.c`, `memory.c`, `gba.c`),
  GBATEK, table committée, trace `/tmp/opencode/w12-trace-sio.log` et sonde
  `/tmp/opencode/w11-sonde-sram.log` ;
- explorer sans les privilégier : facturation fixe du SWI `Halt`
  (`exec_swi 0x02` / `attente_reveil`), latence d'achèvement SIO et échéance
  IRQ (gba-mem), échantillonnage de `TMxCNT_L` après W11, retour au code Thumb
  après `subs pc,lr,#4` ;
- si une dérive instruction par instruction est trouvée : contrats
  `#[ignore = "WIP"]` RED dont l'attendu vient de la table/source dérivée,
  jamais de la colonne `expected` de l'oracle ni d'un offset plat, avec preuve
  RED journalisée ; porte humaine avant tout code ;
- si aucune dérive n'est trouvée : **aucun** contrat d'ajustement, rapport
  d'infirmation et escalade au Chef de Projet — issue acceptable ;
- interdictions : aucun ajout de coût au chemin `no_handler`, aucune valeur
  d'oracle, aucun special-casing, aucune assertion existante modifiée, aucun
  `#[ignore]` ajouté hors WIP, table `cpu_halt_irq.rs` immuable, aucun
  `crates/*`, aucun `docs/`, aucun script.

### Contrats complémentaires A2 — `@qa-reviewer`, porte humaine

- branche `test/w12-support-contracts` : `tests/mcp_rewind_state.rs` (RED sur
  la complétude du rewind) et un **nouveau** test WIP dans
  `tests/vague_workflow.rs` (RED sur le fail-open des scripts), preuves RED
  journalisées ; aucune assertion existante modifiée ;
- fusion par le Chef de Projet **avant** toute implémentation de S5-06 et
  S4-01-R ; `gate.sh` vert et aucun compteur de gate recopié dans la prose.

### `scripts/` + documentation des garde-fous (S5-06) — `@architect` — après A2

- corriger le fail-open `printf … | grep -q` sous `pipefail` (sortie SIGPIPE du
  producteur masquant une correspondance trouvée) dans
  `scripts/check-branch-integrity.sh` et `scripts/check-perimeter.sh` : un
  motif interdit doit être refusé même sur un gros diff ;
- consolider le traitement des ancres de score connues sans introduire de
  nouvelle ancre ni de compteur codé en dur ; documenter la limite heuristique
  dans `docs/workflow/quality-gates.md` et le `README.md` racine, dont la
  description des contrôles pré-PR doit rester une référence à `gate.sh` sans
  libellé ni décompte recopiés ;
- aucun changement au modèle de cycles, aucun `tests/` hors retrait autorisé
  après livraison, aucun `gba-core`.

### `gba-mcp` (S4-01-R) — `@dev-mcp` — après A2

- `rewind_frames(count)` doit restaurer la Session complète (mémoire, clavier,
  compteurs `frames`/`instructions`, PC) et non le seul `session.pc` ; les
  snapshots restent sérialisables (ADR-001) et une session antérieure à W4
  avec `pc_history` vide doit se désérialiser ;
- aucun cycle matériel, aucun changement au `Scheduler`, aucune valeur
  d'oracle ; seul le retrait des `#[ignore]` des contrats A2 ciblés est
  autorisé dans `tests/`.

## Critères d'acceptation de la vague W12

- PR A (`test/w12-contracts`) déjà fusionnée par l'humain ; PR A2
  (`test/w12-amendment`, regroupant `arch/w12-cadrage-extra`,
  `test/w12-support-contracts` et `test/w12-extra-contracts`) fusionnée par
  l'humain avant toute implémentation des tickets de support ; PR d'intégration
  `integ/w12` fusionnée en **Pull request / merge-commit** par l'humain.
- `gate.sh` = 0 rejoué par l'orchestrateur sur chaque branche de ticket avec
  `GBA_DIFF_BASE=integ/w12`, puis `check-perimeter.sh` = 0, puis verdict 14
  suites rejoué par ticket ; pour les tickets hors cycles, l'orchestrateur
  consigne l'absence de changement de verdict au lieu d'un gain supposé.
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté par une branche
  d'implémentation, aucun ajustement empirique (décision CP S2-17), aucune
  valeur d'oracle ni gain reconstitué, table `1S+nI` immuable.
- S2-28 reste arrêté : aucune branche `gba-cpu` ne peut être fusionnée dans
  `integ/w12` sans re-dérivation S9-06 validée et ticket de cycles neuf.
- Verdict sans régression ; LEDGER régénéré une seule fois depuis les journaux
  réels ; `release_check.sh` sans `FAIL` sur `main`.
- Aucun compteur de gate recopié dans un libellé de documentation ; mode de
  fusion conservé : **Pull request / merge-commit** (`check-doc-drift.sh`).
- Worktrees et branches de ticket supprimés juste après leur fusion dans la
  vague ; la branche abandonnée de S2-28 n'est pas fusionnée.

## Livraison W12 — outillage et rewind, déficit SIO toujours ouvert

Les deux tickets de support sont livrés : les garde-fous ne sont plus
fail-open sous SIGPIPE (le contrat RED de l'A2 est devenu vert), et le rewind
MCP restaure désormais l'état complet de la session avec compatibilité des
snapshots antérieurs. Leurs quatre et un contrats respectivement ne sont pas
des gains de verdict : ils verrouillent des garanties d'outillage et de
Time-Travel.

Le verdict 14 suites est identique à la référence de la vague : aucune suite
en régression, aucun point gagné, PC final stable. La table générée depuis les
deux journaux réels consigne cette égalité ; aucun gain n'est reconstitué.

S2-28 reste arrêté et sa branche n'est pas fusionnée. Le déficit uniforme des
scénarios Normal reste une dette ouverte : l'hypothèse `IntrRet` est infirmée
par la ROM épinglée et par la table immuable, et la re-dérivation S9-06 n'a
trouvé aucune étape dérivable sans calage. Toute reprise exigera un ticket de
cycles neuf, un sous-agent neuf et une porte humaine de contrats.
