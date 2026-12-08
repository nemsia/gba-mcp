# Backlog — Vague W11 (attribution du cycle de lecture I/O, chemin SIO Normal)

Règles de la vague (ADR-006) : tests d'abord (`test/*`, `#[ignore = "WIP"]`),
puis implémentation (`feat/*`) depuis `integ/w11`, `scripts/gate.sh` vert avant
chaque fusion dans la vague, verdict 14 suites avant/après le ticket de
cycles, audit `@qa-reviewer`, fusion finale de la PR en *merge-commit*. Les
deux portes humaines ne sont jamais franchies par un sous-agent.

## Admissibilité (§1 de la commande `/wave`)

- **Dépendances livrées** : table `1S+nI` de la fenêtre IRQ committée et
  immuable (W10, `tests/cpu_halt_irq.rs`), contrat `gba_core::irq` / ADR-009
  (W10), fenêtre IRQ `Halt` réellement exécutée, timeouts Multi matériels
  (W10), sonde SRAM permanente `#[ignore = "diagnostic SIO permanent"]`,
  oracle `sio-timing.c`, sources mGBA locales (`io.c`, `sio.c`) et GBATEK.
- **Trois tickets, un seul ticket de cycles** : le contrat `gba-core` n'ajoute
  qu'une méthode à implémentation par défaut neutre ; le ticket `@dev-core`
  modifie seul le modèle de cycles, dans `gba-mem` uniquement ; la dérivation
  QA est documentaire et diagnostique.
- **Périmètres disjoints** : `tests/` (`@qa-reviewer`), `crates/gba-core/` +
  `docs/architecture/adr/` (`@architect`), `crates/gba-mem/` (`@dev-core`).
  Aucun `crates/gba-cpu/`, aucun script/CI, aucun `Cargo.toml` racine.
- **Base au cadrage** : `origin/main = 9f89c3d` (fin W10), arbre propre, ROMs
  épinglées vérifiées. Verdict de référence consigné dans le LEDGER généré —
  aucune valeur n'est recopiée ici.
- **Écarté** : l'offset plat rejeté en W9, le décalage de valeur retiré en W10
  après trois itérations, `cpal` (dépendances système absentes), Multiply long
  (C/V non significatifs d'après GBATEK/mGBA), Misc edge cases et Timer
  count-up (deux périmètres + contrat supplémentaire).

## Tickets

| ID | Vague | Ticket | Agent | Branche | Tests TDD associés | Dépend de | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S9-03** | W11 | **Diagnostic et contrats du point de lecture** : ventiler les scénarios SIO Normal par phase dans le journal SRAM, contrats RED sur la frontière d'échantillonnage des compteurs et sur l'absence de mutation d'état due à la lecture | `@qa-reviewer` | `test/w11-contracts` | `tests/w11_io_read_boundary.rs` (nouveau), sonde SRAM existante enrichie en diagnostic brut | audit W10 | ✅ **Livré** (PR A #125 ; RED prouvé sur la mutation du Scheduler, aucune assertion existante touchée) |
| **S5-04** | W11 | **Contrat de séparation facturation / échantillonnage** : méthode neutre sur `Bus` pour le point de lecture d'un compteur, ADR-010 | `@architect` | `arch/io-read-attribution` → `test/w11-contracts` | aucun nouveau test (contrat neutre) | `gba_core::Bus`, ADR-004/009, dette W10 | ✅ **Livré** (PR A #125 ; défaut neutre, aucun cycle encodé) |
| **S2-27** | W11 | **Échantillonnage sans double facturation** : appliquer le contrat dans `gba-mem` pour lire `TMxCNT_L` à la frontière de fin d'accès sans avancer le Scheduler deux fois ni muter timers/IRQ | `@dev-core` | `feat/mem-sio-read-path` depuis `integ/w11` | `tests/w11_io_read_boundary.rs`, `tests/mem_sio_timing.rs` (sonde diagnostique) | S9-03, S5-04 | ✅ **Livré** (lecture pure et projetée, 4 contrats réarmés, aucune suite en régression ; **aucun gain de score**, dette W12) |

## Surfaces d'API

### `tests/` (S9-03) — `@qa-reviewer`

- nouveau fichier `tests/w11_io_read_boundary.rs` : contrats annotés
  `#[ignore = "WIP"]`, dérivés de GBATEK « Timers » et mGBA `io.c`
  (`GBAIORead`, `GBATimerUpdateRegister(gba, n, 2, ...)`) :
  la valeur lue est échantillonnée à la frontière de fin de l'accès I/O ; les
  `1N+1I` sont facturés **une seule fois** par `Bus::take_access_cycles` ;
  la lecture ne modifie ni l'échéance IRQ, ni les registres des timers au-delà
  de l'avance déjà due ;
- aucun attendu de cycles n'est recopié depuis les colonnes de l'oracle,
  aucune valeur d'oracle ni ancre de score, table `1S+nI` de `cpu_halt_irq.rs`
  immuable ;
- la sonde SRAM existante est enrichie de lignes de diagnostic **brutes**
  (ventilation par phase : achèvement, IRQ `+7`, lecture du compteur, retour)
  sans modifier ses assertions ni son motif
  `#[ignore = "diagnostic SIO permanent"]` ;
- preuve RED fournie avant implémentation (exécution ciblée des contrats
  `WIP` avec `--ignored`, journal conservé).

### `gba-core` (S5-04) — `@architect`

- une seule méthode sur `Bus`, avec implémentation par défaut neutre
  (`0`) : `timer_read_elapsed_cycles(&self, addr: u32) -> u64`, documentée
  comme les cycles déjà écoulés dans l'instruction courante **au point de
  lecture** d'un `TMxCNT_L`, hors les `1N+1I` facturés une seule fois par
  `take_access_cycles` ; aucun cycle encodé, aucun changement de comportement
  des bus existants ;
- ADR-010 consignant la séparation entre facturation de l'accès et
  échantillonnage de la valeur, avec les références GBATEK/mGBA et le retour
  d'expérience W10 (double comptage puis régression), sans consigner le gain
  rejeté ;
- les types d'état matériel ajoutés, s'il y en a, dérivent
  `Serialize` / `Deserialize` (ADR-001).

### `gba-mem` (S2-27) — `@dev-core`

- surcharger `timer_read_elapsed_cycles` dans `MemoryMap` et l'employer dans
  le chemin de lecture de `TMxCNT_L` : la valeur retournée reflète la
  frontière de fin d'accès, **sans** second `advance_time`, **sans** écriture
  dans les registres de timers ni armement d'IRQ en avance ; `pre_ticked`
  reste l'unique comptabilité des cycles intra-instruction ;
- aucune constante issue de l'oracle, aucun offset plat, aucun
  special-casing `suite.gba`/PC/`KEY_A`, aucun détournement de
  `take_access_cycles` ;
- si une modification de `gba-cpu` apparaît nécessaire, arrêt et arbitrage
  avant tout code : le ticket reste confiné à `gba-mem`.

## Règle d'arrêt (retour W10)

La latence de lecture a déjà fait l'objet de trois itérations en W10. W11 ne
rejoue **aucune** de ces hypothèses : il part du diagnostic SRAM et de
l'hypothèse d'un échantillonnage sans mutation d'état. Si la sonde ne permet
pas de formuler une dérive GBATEK/mGBA inédite, ou si la même hypothèse échoue
trois fois de suite, le dispatch s'arrête et l'on escalade vers `@architect`
(contrat `gba-core`) ou le Chef de Projet — sans quatrième contournement.

## Critères d'acceptation de la vague W11

- Une seule PR de contrats (`test/w11-contracts`) fusionnée par l'humain avant
  tout code ; une seule PR d'intégration (`integ/w11`) fusionnée en
  merge-commit par l'humain.
- `gate.sh` = 0 rejoué par l'orchestrateur sur chaque branche de ticket avec
  `GBA_DIFF_BASE=integ/w11`, puis `check-perimeter.sh` = 0, puis verdict 14
  suites avant/après le ticket de cycles (S2-27).
- Aucune assertion existante modifiée, aucun `#[ignore]` ajouté par une branche
  d'implémentation, aucun ajustement empirique (décision CP S2-17).
- Verdict sans régression ; LEDGER régénéré une seule fois depuis les journaux
  réels ; `release_check.sh` sans `FAIL` sur `main`.
- Worktrees et branches de ticket supprimés juste après leur fusion dans la
  vague.

## Livraison W11 — gain structurel, score inchangé

La lecture de `TMxCNT_L` est désormais une projection pure : le contrat
`Bus::timer_read_elapsed_cycles` garde son défaut neutre dans `gba-core` et sa
surcharge est définie dans `gba-mem`, où elle délègue au helper partagé
`cycles_lecture_compteur`. C'est ce helper que `io_read8` appelle directement
pour échantillonner la valeur à la frontière de fin d'accès : même dérivation
des cycles déjà écoulés dans les deux chemins, sans double facturation. Le
chemin de lecture n'appelle plus `advance_time` ni n'ajoute à `pre_ticked`, et
`take_access_cycles` reste l'unique facturation de l'accès I/O. Les quatre
contrats `WIP` sont réarmés et verts ; la projection est vérifiée contre un tick
réel par des tests unitaires du bus.

Le verdict 14 suites est inchangé en points : aucune suite en régression, aucun
point gagné. La référence d'avant la PR A #125 utilisait le dénominateur de W10,
où les quatre scénarios Multi étaient encore évalués ; après la PR A, ces
scénarios sont `SKIPPED` pour timeout matériel (`doResult` de `sio-timing.c`),
ce qui fait basculer le dénominateur. C'est un effet du harnais, ni un gain ni
une perte de points ; la table générée depuis les deux journaux réels le
consigne, sans valeur recopiée ici ni gain reconstitué.

## Dette W12 — chemin SIO Normal

Les scénarios Normal de SIO timing restent en échec : la pureté de la lecture
des compteurs n'était pas la cause restante. La sonde SRAM enrichie ventile
désormais chaque échec par phase (achèvement, IRQ `+7`, lecture du compteur,
retour) ; elle reste `#[ignore = "diagnostic SIO permanent"]` et n'est pas un
contrat de livraison. À reprendre en W12 à partir de cette ventilation, sans
valeur d'oracle ni calage, table `1S+nI` immuable.
