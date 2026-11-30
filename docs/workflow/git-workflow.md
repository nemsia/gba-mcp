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
3. **Implémentation isolée (`@dev-*`) :**
   L'agent développeur crée `feat/<crate>-<ticket>` depuis `main`, retire l'attribut `#[ignore]` des tests ciblés (seul retrait autorisé : **ajouter** un `#[ignore]` est bloqué en CI par `scripts/check-perimeter.sh`) et développe jusqu'à leur validation complète.
4. **Vérification automatique (CI Gate) :**
   L'agent exécute localement `scripts/gate.sh` (et la CI rejoue les contrôles sur la PR) avant de marquer la PR comme *Ready for Review*.
5. **Audit & Merge (`@qa-reviewer` -> Chef de Projet) :**
   `@qa-reviewer` publie un rapport d'audit sur la PR. Le Chef de Projet effectue le **Squash and Merge** vers `main` et supprime la branche de travail.
