# Organisation de l'équipe d'agents IA

## Matrice des rôles et périmètres

| Agent | Périmètre exclusif | Mission principale | Fiche détaillée |
| :--- | :--- | :--- | :--- |
| **`@architect`** | `Cargo.toml`, `docs/`, `.opencode/`, `crates/gba-core/` + outillage (`scripts/`, `.github/`, `clippy.toml`, `rust-toolchain.toml`, `README.md`, `.gitignore`, `AGENTS.md`, `Cargo.lock`) | Définir les traits, types partagés, le `Scheduler`, l'outillage du dépôt et arbitrer les blocages. | [`architect.md`](./architect.md) |
| **`@dev-core`** | `crates/gba-cpu/`, `crates/gba-mem/`, `crates/gba-cli/` | Implémenter le CPU `ARM7TDMI`, le bus mémoire, les timers, le DMA, les IRQ et la CLI headless. | [`dev-core.md`](./dev-core.md) |
| **`@dev-media`** | `crates/gba-ppu/`, `crates/gba-apu/`, `crates/gba-app/` | Implémenter le rendu scanline, le mixage audio FIFO et l'interface desktop. | [`dev-media.md`](./dev-media.md) |
| **`@dev-mcp`** | `crates/gba-mcp/` | Développer le *Ring-Buffer* Time-Travel, le désassembleur et le serveur MCP. | [`dev-mcp.md`](./dev-mcp.md) |
| **`@qa-reviewer`** | `tests/`, `benches/`, `src/` (ADR-002), `roms/checksums.txt`, revues de PR | Rédiger les tests TDD avant le code, exécuter les ROMs de test et auditer les PR. | [`qa-reviewer.md`](./qa-reviewer.md) |

> **Repli :** tout fichier non couvert par un périmètre ci-dessus revient à
> `@architect` (point d'escalade unique) — voir [`../AGENTS.md`](../AGENTS.md).

## Règles de collaboration

1. **Cloisonnement strict :** Aucun agent développeur ne modifie `gba-core`, ni **affaiblit** `tests/` (ajout d'un `#[ignore]` bloqué en CI). Le *retrait* d'un `#[ignore]` après livraison reste autorisé (`../workflow/git-workflow.md` §3, étape 3). Toute évolution d'interface passe par une demande à `@architect`.
2. **TDD piloté par spécifications :** `@qa-reviewer` livre les tests d'intégration sur `main` (marqués `#[ignore = "WIP"]`) *avant* que l'agent développeur n'ouvre sa branche `feat/`.
3. **Validation automatique :** Aucune Pull Request n'est soumise sans validation complète de `scripts/gate.sh` (voir [`../workflow/quality-gates.md`](../workflow/quality-gates.md)).

## Activation dans OpenCode

Les 5 rôles sont des agents **`mode: all`** définis dans
[`.opencode/agents/`](../../.opencode/agents/) :

- **Agent principal** — ouvrir une session puis sélectionner le rôle
  (« je travaille comme `@dev-core` ») : le prompt système, le périmètre et la
  checklist de revue sont alors chargés d'emblée.
- ***Subagent*** — l'agent principal **`build`** délègue via l'outil `subagent`
  (usage attendu : lancer `qa-reviewer` pour auditer une PR sans encombrer le
  contexte). Les 5 rôles portent `subagent * → deny`, suivi de
  `subagent explore → allow` : **`explore` reste autorisé en lecture seule**
  pour les recherches, mais aucun rôle sélectionné comme agent principal ne
  délègue à un autre rôle d'agent.

Les `permissions` des **quatre rôles `@dev-*` et `@qa-reviewer`** refusent
l'édition hors périmètre (`@architect` fait exception par sa règle de repli) ; c'est un
**garde-fou de courtoisie** (une commande shell le contourne). `tests/**` est
déclaré chez les trois rôles `@dev-*` **uniquement** pour **retirer** un
`#[ignore]` des tests ciblés : l'ajout d'attribut et la modification
d'assertions restent interdits. En CI, `scripts/check-perimeter.sh` applique le
champ `perimeter:` sur `feat/*`/`fix/*` et les contrôles globaux sur `integ/*`,
**en plus** des deux contraintes historiques (`crates/gba-core/` et ajout de
`#[ignore]`). Source unique et détail des contrôles :
[`../workflow/quality-gates.md`](../workflow/quality-gates.md) §3.

### Point d'entrée unique : `/ticket <id>`

[`.opencode/commands/ticket.md`](../../.opencode/commands/ticket.md) déroule les
**5 étapes** de [`../workflow/git-workflow.md`](../workflow/git-workflow.md) §3
pour un ticket donné : cadrage → tests TDD sur `main` → implémentation sur
branche + worktree → `gate.sh` → audit `@qa-reviewer`.

- La commande porte **`agent: build`** : c'est le seul profil disposant du
  catalogue complet de *subagents* (les 5 rôles ont `subagent * → deny`, avec
  `subagent explore → allow` en lecture seule, par conception). Le frontmatter
  fait **bascuer la session sur `build`** avant
  soumission — `/ticket` peut donc être appelé depuis n'importe quelle session,
  y compris celle d'un rôle, et s'exécute quand même en `build`.
- **La fusion de la PR reste humaine** (mode *Pull request* / merge-commit) :
  la commande ouvre la PR et rapporte les verdicts, elle ne fusionne jamais.
- **Étape 3 = sous-agent + brief prescriptif** : l'orchestrateur crée le
  worktree puis lance `@dev-*` avec un brief détaillé (crate, branche, tests
  ciblés, preuves, hors-objectif). Le protocole (critère `gate.sh` = 0,
  interdictions, escalade, portes humaines) vit dans
  [`../AGENTS.md` §Implémentation](../AGENTS.md#implémentation-étapes-3-4-du-pipeline).
  La variante `/goal` a été rejetée (ADR-005 §Rejet).

### Vagues : `/wave <id-de-vague>`

Quand plusieurs tickets indépendants sont cadrés, `/wave` regroupe leurs
contrats TDD dans une seule PR et leurs implémentations dans une branche
`integ/<vague>` fusionnée sur `main` en *merge-commit*. Chaque ticket garde son
worktree, son sous-agent neuf, son brief prescriptif et son verdict 14 suites ;
l'orchestrateur fusionne les tickets dans la branche d'intégration avec un
commit de fusion et supprime leur worktree juste après. Deux PR et deux portes
humaines pour la vague entière, contre deux PR et deux portes par ticket.
Voir [`../workflow/git-workflow.md` §4](../workflow/git-workflow.md#4-vagues-de-tickets-adr-006)
et l'ADR-006. `/ticket` reste le repli à ticket unique.

> **Limite vérifiée :** la découverte de `.opencode/` part **du répertoire courant
> vers la racine** du système de fichiers (doc V2 §Locations). Un worktree créé
> **avant** l'ajout de `.opencode/agents/` ne les contient donc pas tant que la
> branche n'est pas fusionnée — création de worktree à faire *après*, ou merge
> préalable. Le preflight de `/ticket` (§1 et §3.1.1) vérifie cette présence et
> la branche effectivement matérialisée depuis `origin/main` à jour ; la
> recette et la correction restent définies dans `ADR-005` §Décision 4 et
> `/ticket`, sans duplication ici.
