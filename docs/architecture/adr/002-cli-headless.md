# ADR-002 : Emplacement du binaire CLI headless

- **Date :** 2026-11-28
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** `gba-cli` (nouveau), `gba-app`, `gba-emu` (racine)

## Contexte

La *Definition of Done* du Sprint 1 (`../../roadmap/sprints.md`) impose l'exécution
de la suite `armwrestler-gba` **en CLI headless**. Trois emplacements étaient
candidates (question ouverte n°1 du backlog Sprint 1) :

1. **`crates/gba-app/`** — déjà prévu pour la boucle principale, mais c'est le
   crate `@dev-media` qui devra y ajouter `eframe`/`cpal` au Sprint 3 : les
   garde-fous du Sprint 1 compile­raient l'interface graphique pour rien.
2. **Binaire du crate racine `gba-emu`** — le crate racine est le périmètre de
   `@qa-reviewer` (tests/benches). Un binaire d'exécution y mêlerait les rôles et
   compliquerait le contrôle des périmètres en CI.
3. **Nouveau crate `crates/gba-cli/`** — un crate supplémentaire à entretenir,
   mais isolé, sans dépendance d'interface, et dont le périmètre est explicite.

## Décision

Création d'un **nouveau crate binaire `gba-cli`** (cible `gba-cli`), périmètre
exclusif de **`@dev-core`** jusqu'au Sprint 2 puis partagé, avec les règles
suivantes :

```toml
# crates/gba-cli/Cargo.toml
[[bin]]
name = "gba-cli"
path = "src/main.rs"
```

- **Dépendances autorisées :** `gba-core`, `gba-cpu` (+ `gba-mem` dès le
  Sprint 2). Aucune dépendance d'interface graphique ou audio.
- **Rôle :** en-tête `main` minimaliste — parsing d'arguments (`--rom`,
  `--frames`, `--trace`), construction de la machine via le trait
  [`gba_core::Machine`](../../architecture/adr/001-contrat-machine.md),
  exécution headless, code de retour non nul en cas d'échec de test.
- **Aucune logique d'émulation** n'y vit : le CLI orchestre, les crates
  implémentent.
- **`gba-app`** reste l'application desktop (`@dev-media`, Sprint 3) et
  réutilise les mêmes crates.

## Conséquences

- **Avantages :**
  - Les garde-fous du Sprint 1 compilent un binaire sans `eframe`/`cpal` ;
  - la CLI est utilisable en CI et par le harnais `armwrestler-gba` ;
  - périmètre CI vérifiable : une branche `feat/*` de `@dev-core` touche
    `crates/gba-cli/` sans jamais croiser `gba-app` ni `tests/`.
- **Contraintes :**
  - `Cargo.toml` racine (membres du workspace) et `docs/AGENTS.md`
    (matrice des périmètres) sont mis à jour en conséquence ;
  - le binaire ne doit jamais dépendre d'un crate `@dev-media` : toute demande
    d'interface passe par `gba-app`.
