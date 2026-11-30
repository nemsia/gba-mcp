# Documentation — GBA-MCP (Émulateur Game Boy Advance en Rust)

Émulateur Game Boy Advance (`ARM7TDMI`, 16,78 MHz, 240×160) développé en Rust avec moteur de **Time-Travel** (rembobinage déterministe) et serveur **MCP (Model Context Protocol)** intégré, structuré pour un développement collaboratif piloté par une équipe d'agents IA.

> **Accès :** le fichier [`AGENTS.md`](./AGENTS.md) est aussi exposé à la **racine
> du dépôt** sous forme de symlink, afin que tout agent (ou outil) le découvre
> en premier.
>
> **État d'avancement :** Sprint 1 ✅ · Sprint 2 ✅ (S2-11 `⬜`) · Sprints 3-4 `⬜`
> — voir [`roadmap/sprints.md`](./roadmap/sprints.md).

## Index de la documentation

| Document | Contenu | Public cible |
| :--- | :--- | :--- |
| [`AGENTS.md`](./AGENTS.md) | Règles globales, invariants matériels et protocole d'escalade | Tous les agents |
| [`.opencode/agents/`](../.opencode/agents/) | Fichiers d'agents OpenCode : `description`, `mode`, `permissions` et **prompt système des 5 rôles** (source unique du prompt) | Tous les agents |
| [`.opencode/commands/`](../.opencode/commands/) | Commande **`/ticket`** : déroule les 5 étapes du pipeline pour un ticket (`agent: build`, fusion humaine) | Chef de projet, Agents |
| [`architecture/workspace-and-rules.md`](./architecture/workspace-and-rules.md) | Découpage du Cargo Workspace, règles d'architecture et outils MCP | `@architect`, Devs |
| [`architecture/adr/000-template.md`](./architecture/adr/000-template.md) | Gabarit des décisions d'architecture (ADR) | `@architect` |
| [`architecture/adr/001-contrat-machine.md`](./architecture/adr/001-contrat-machine.md) | ADR-001 : contrat d'entrée `Machine` et supertrait `Savestate` | `@architect`, Tous les agents |
| [`architecture/adr/002-cli-headless.md`](./architecture/adr/002-cli-headless.md) | ADR-002 : emplacement du binaire CLI headless (`gba-cli`) | `@architect`, `@dev-core` |
| [`architecture/adr/003-roms-et-bus.md`](./architecture/adr/003-roms-et-bus.md) | ADR-003 : ROMs de référence (jamais versionnées) et bus mémoire du Sprint 1 | `@architect`, `@qa-reviewer`, `@dev-core` |
| [`architecture/adr/004-scheduler-open-bus-waitstates.md`](./architecture/adr/004-scheduler-open-bus-waitstates.md) | ADR-004 : `Scheduler` par `gba-mem`, open bus = 0, waitstates par compteur d'accès | `@architect`, `@dev-core` |
| [`agents/README.md`](./agents/README.md) | Matrice des rôles, périmètres exclusifs et responsabilités | Chef de projet, Agents |
| [`agents/architect.md`](./agents/architect.md) | Fiche de rôle de `@architect` — prompt système : [`.opencode/agents/architect.md`](../.opencode/agents/architect.md) | `@architect` |
| [`agents/dev-core.md`](./agents/dev-core.md) | Fiche de rôle de `@dev-core` — prompt système : [`.opencode/agents/dev-core.md`](../.opencode/agents/dev-core.md) | `@dev-core` |
| [`agents/dev-media.md`](./agents/dev-media.md) | Fiche de rôle de `@dev-media` — prompt système : [`.opencode/agents/dev-media.md`](../.opencode/agents/dev-media.md) | `@dev-media` |
| [`agents/dev-mcp.md`](./agents/dev-mcp.md) | Fiche de rôle de `@dev-mcp` — prompt système : [`.opencode/agents/dev-mcp.md`](../.opencode/agents/dev-mcp.md) | `@dev-mcp` |
| [`agents/qa-reviewer.md`](./agents/qa-reviewer.md) | Fiche de rôle de `@qa-reviewer` — prompt système : [`.opencode/agents/qa-reviewer.md`](../.opencode/agents/qa-reviewer.md) | `@qa-reviewer` |
| [`workflow/git-workflow.md`](./workflow/git-workflow.md) | Conventions de branches, commits et cycle de vie des PR | Tous les agents |
| [`workflow/quality-gates.md`](./workflow/quality-gates.md) | Lints Cargo, script `gate.sh` et garde-fous CI | Tous les agents, CI |
| [`roadmap/sprints.md`](./roadmap/sprints.md) | Plan de livraison en 4 sprints et critères d'acceptation | Chef de projet, `@qa-reviewer` |
| [`roadmap/backlog-sprint1.md`](./roadmap/backlog-sprint1.md) | Backlog détaillé du Sprint 1 : tickets, dépendances, questions ouvertes | Chef de projet, `@architect`, `@dev-core` |
| [`roadmap/backlog-sprint2.md`](./roadmap/backlog-sprint2.md) | Backlog détaillé du Sprint 2 : bus, IRQ, DMA, Timers, HLE BIOS | Chef de projet, `@architect`, `@dev-core` |
