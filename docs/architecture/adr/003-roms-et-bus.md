# ADR-003 : ROMs de référence et bus mémoire du Sprint 1

- **Date :** 2026-11-28
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** `tests/`, `gba-cli`, `gba-mem` (Sprint 2), CI

## Contexte

Questions ouvertes n°2 et n°3 du [backlog Sprint 1](../../roadmap/backlog-sprint1.md) :

1. **Reproductibilité sans redistribuer de ROM.** La *Definition of Done* exige
   l'exécution d'`armwrestler-gba`, de `gba-tests` (Jsmolka) et des démos TONC,
   mais aucun binaire tiers ne doit être commité, et la CI ne peut pas dépendre
   d'un téléchargement externe (licences, disponibilité, reproductibilité).
2. **« Mémoire plate » du Sprint 1** alors que `gba-mem` (bus complet) n'arrive
   qu'au Sprint 2 : le harnais et `gba-cli` ont besoin d'un bus *maintenant*.

### Licences vérifiées (2026-11-28)

| Suite | Licence | Statut |
| :--- | :--- | :--- |
| `jsmolka/gba-tests` | **MIT** (Julian Smolka, 2019) | Rediffusable, build depuis les sources |
| `armwrestler-gba` | Homebrew, **aucune licence explicite** | Usage local uniquement, pas d'automatisation |
| Démos TONC | Sources publiées par l'auteur | Rebuild local recommandé |

## Décision

### 1. Les ROMs ne transitent jamais par Git

- `roms/` reste dans `.gitignore` : **aucun binaire de ROM n'est versionné**,
  ni par les agents ni par la CI.
- `scripts/fetch-roms.sh` (ajouté au Sprint 1, ticket S1-07) télécharge les
  suites **déclarées redistribuables** (MIT) depuis leurs dépôts officiels et
  vérifie un **SHA-256** listé dans `roms/checksums.txt` — ce fichier de
  sommes **est** versionné, pas les ROMs.
- `armwrestler-gba` (licence non explicite) : **téléchargement manuel** par le
  contributeur, jamais récupéré par un script ni par la CI.
- Exécution en **deux niveaux** :

| Niveau | Commande | ROM requise | Usage |
| :--- | :--- | :--- | :--- |
| Défaut | `scripts/gate.sh` (`cargo test --workspace`) | aucune | Chaque PR, la CI |
| Suites de référence | `GBA_REF_ROMS=1 cargo test --workspace -- --include-ignored ref_` | `roms/` | Rapport d'acceptation (DoD), local |

  Les tests des suites de référence sont écrits `#[ignore = "WIP"]` tant que
  l'exécution n'est pas livrée, puis **activés** ; ils exigent alors les ROMs
  et échouent proprement avec le chemin manquant si `GBA_REF_ROMS=1` est posé.

### 2. Un bus à mémoire plate, local aux dépôts qui en ont besoin

- `tests/common/flat_bus.rs` : implémentation de [`gba_core::Bus`] utilisée par
  le harnais du Sprint 1 — RAM contiguë contenant l'image à `0x0800_0000`
  (GamePak ROM), lectures/écritures 8/16/32 bits little-endian, **sans**
  allocation dans les accès (tampon pré-alloué à la construction).
- `gba-cli` embarque sa propre copie mince (`gba-cli/src/flat_bus.rs`) : la CI
  ne peut pas dépendre de `tests/`. Duplication assumée et **temporaire**.
- **Dès la première livraison de `gba-mem` (Sprint 2)**, le harnais bascule sur
  le bus réel ; `flat_bus` reste en test d'isolation du trait `Bus`.
- Le bus reste la **propriété exclusive** du CPU (aucun `Arc<Mutex<...>>`), la
  coordination passant par le `Scheduler`.

## Conséquences

- **Avantages :**
  - La CI est reproductible et 100 % hors-ligne ; aucun risque juridique de
    redistribution d'`armwrestler-gba` ;
  - le Sprint 1 avance immédiatement sans attendre `gba-mem` ;
  - la bascule Sprint 2 ne touche que l'endroit de construction du bus
    (l'API `Bus` est stable).
- **Contraintes :**
  - `scripts/fetch-roms.sh` et `roms/checksums.txt` sont à livrer avec
    **S1-07** ; le script échoue explicitement sur une somme non conforme ;
  - le DoD d'un Sprint qui mobilise les suites de référence doit être constaté
    **en local** (`GBA_REF_ROMS=1`), le rapport d'audit de PR le mentionne ;
  - la duplication `flat_bus` (tests + CLI) est à supprimer dès `gba-mem`.

## Évolution (S2-09)

La duplication « assumée et temporaire » de `FlatBus` (`tests/` + `gba-cli`)
a été **levée** : le dépôt ne compte plus qu'une seule implémentation de bus,
[`gba_mem::MemoryMap`] (régions, miroirs, bus 8 bits, DISPSTAT/VCOUNT réels,
IRQ, Timers, DMA). `tests/common` ne fournit plus que des alias, et le
binaire `gba-cli` dépend directement de `gba-mem`.

## Croisement (W17)

- [ADR-014 : environnement reproductible de mesure](./014-environnement-reproductible-de-mesure.md)
  — l'outillage de mesure reste externe et provisionné de façon reproductible ;
  aucun binaire de ROM n'est versionné et aucune lecture de `roms/` à
  l'exécution des tests ou des benches. La source de vérité matérielle
  (GBATEK) est inchangée.

## Croisement (W18)

- [ADR-015 : ticket de cycles conditionnel](./015-ticket-cycles-conditionnel.md)
  — une mesure ne suffit pas à autoriser un correctif : la première
  divergence structurée et la porte humaine dédiée sont requises avant tout
  code. Aucune lecture de `roms/` à l'exécution, GBATEK reste la source de
  vérité matérielle et l'appariement par rang d'instruction est inchangé.
