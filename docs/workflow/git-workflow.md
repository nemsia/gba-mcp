# Workflow Git, branches et cycle de vie des Pull Requests

## 1. Convention de nommage des branches

La branche `main` est **protégée** (aucun commit direct autorisé). Chaque tâche correspond à une branche courte créée depuis `main` :

| Préfixe | Agent autorisé | Usage | Exemple |
| :--- | :--- | :--- | :--- |
| `arch/<sujet>` | `@architect` | Évolution de `gba-core`, `Cargo.toml` ou `docs/` | `arch/dma-scheduler-traits` |
| `docs/<sujet>` | `@architect` | Documentation et outillage du dépôt **seuls** (`docs/`, `.opencode/`, `README.md`, `scripts/`, CI) — sans toucher aux contrats | `docs/opencode-agents` |
| `test/<crate>-<sujet>` | `@qa-reviewer` | Ajout des tests d'acceptation TDD dans `tests/` | `test/cpu-thumb-alu` |
| `feat/<crate>-<sujet>` | `@dev-*` | Implémentation d'une fonctionnalité dans son crate | `feat/cpu-thumb-alu` |
| `fix/<crate>-<sujet>` | `@dev-*` | Correction d'un défaut identifié par un test ou une revue | `fix/mem-ewram-mirror` |

> **Priorité entre `arch/` et `docs/` :** `arch/<sujet>` quand `crates/gba-core/`
> ou `Cargo.toml` change **aussi** ; `docs/<sujet>` quand **seule** la
> documentation ou l'outillage change. À noter : `scripts/check-perimeter.sh` ne
> contrôle que `feat/*` et `fix/*` — aucun garde-fou automatisé sur ces deux
> préfixes, la revue humaine fait foi.

---

## 2. Convention des messages de commit (Conventional Commits)

Tous les commits doivent respecter le format `<type>(<scope>): <description impérative>` :

- `arch(core): définir le trait DmaController et les événements VBlank`
- `test(cpu): ajouter les vecteurs de test Thumb formats 1 à 5`
- `feat(cpu): implémenter le décodage et l'exécution Thumb ALU`
- `fix(mem): corriger le masquage d'adresse sur le miroir EWRAM`
- `docs(agents): mettre à jour les invariants de sérialisation`

---

## 3. Cycle de vie d'une fonctionnalité (Pipeline en 5 étapes)

1. **Cadrage (Chef de Projet + `@architect`) :**
   Définition du besoin du ticket. Si de nouveaux traits sont nécessaires, `@architect` met à jour `crates/gba-core/` sur une branche `arch/...`, puis fusionne sur `main`.
2. **Spécification exécutable (`@qa-reviewer`) :**
   `@qa-reviewer` crée une branche `test/<crate>-<ticket>`, écrit les tests d'intégration dans `tests/` et ouvre une PR. Le Chef de Projet valide que les tests reflètent le besoin, puis fusionne sur `main` (les tests sont annotés `#[ignore = "WIP"]` tant que l'implémentation n'est pas livrée).
3. **Implémentation isolée en boucle `/goal` (`@dev-*`) :**
   L'orchestrateur `/ticket` crée `feat/<crate>-<ticket>` (ou `fix/…`) depuis `main`, dans un **worktree** dédié, puis ouvre une **session dev** dans ce worktree avec l'agent lu au backlog (`dev-core`, `dev-media` ou `dev-mcp`). Il arme la commande native `/goal` sur cette session via l'API (`POST /api/session/<ID>/command`, corps `{"name":"goal","text":"<objectif court>"}`) ; le protocole complet est dans [`AGENTS.md` §Boucle goal](../AGENTS.md#boucle-goal-étapes-3-4-du-pipeline).
   L'objectif est court (crate, branche, tests ciblés du backlog) ; la session retire les `#[ignore]` des tests ciblés (seul retrait autorisé : **ajouter** un `#[ignore]` est bloqué en CI par `scripts/check-perimeter.sh`) et travaille jusqu'à `gate.sh` = 0. Le reviewer interne du goal (`done` / `continue` / `blocked`) ne fait que piloter la boucle.
   L'orchestrateur rapporte l'ID de session à l'humain et s'arrête ; **il ne pousse pas, n'ouvre pas de PR et ne merge pas** à cette étape.
   > **Prérequis :** OpenCode **≥ 2.2.1** pour `/goal`. La commande n'est **pas** disponible dans `opencode run` (mode non interactif) ; l'API est le chemin scriptable.
4. **Vérification indépendante (CI Gate + verdict ROM) :**
   Quand l'humain annonce « gate vert », l'orchestrateur **relance lui-même** `scripts/gate.sh` dans le worktree (validation machine indépendante du verdict du reviewer) : code de sortie **0 exigé**. Il lance ensuite le **verdict 14 suites**, seul juge des cycles matériels :
   `GBA_REF_ROMS=1 GBA_REF_MAX_STEPS=2000000000 cargo test --release --test ref_mgba_suite ref_mgba_suite_demarre -- --ignored --nocapture` — le tableau avant/après, le **TOTAL** et le **PC final** sont joints à la PR. `gate.sh` ne couvre pas ce verdict (retour d'expérience S2-17) : un goal `done` ne dispense jamais de ce re-run. La CI rejoue ensuite ses contrôles sur la PR.
   Échec de l'un ou l'autre → retour en étape 3 avec un nouvel objectif goal court citant l'échec exact. **Après 3 échecs identiques** → le reviewer rend `blocked`, le goal passe en pause et l'escalade vers `@architect` ou le Chef de Projet est déclenchée (jamais un 4ᵉ contournement).
5. **Audit & Merge (`@qa-reviewer` -> Chef de Projet) :**
   `@qa-reviewer` publie un rapport d'audit sur la PR. Le Chef de Projet effectue le **Squash and Merge** vers `main` et supprime la branche de travail.

> **Règle d'or — un goal ne franchit jamais une porte humaine.**
> Les portes de merge (étape 2 « tests TDD validés et fusionnés », étape 5
> « squash and merge ») restent strictement humaines. Un goal s'arrête ou se met
> en pause **avant** la porte ; `gate.sh` vert ne vaut pas autorisation de merge.
>
> **Mapping escalade :** même échec gate **3 fois de suite** → reviewer
> `blocked` → goal en **pause** → escalade `@architect` (contrat `gba-core`) ou
> Chef de Projet. Un redémarrage du service met aussi les goals en pause ;
> reprendre avec `/goal resume`.
