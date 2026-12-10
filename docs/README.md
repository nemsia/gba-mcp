# Documentation — GBA-MCP (Émulateur Game Boy Advance en Rust)

Émulateur Game Boy Advance (`ARM7TDMI`, 16,78 MHz, 240×160) développé en Rust avec moteur de **Time-Travel** (rembobinage déterministe) et serveur **MCP (Model Context Protocol)** intégré, structuré pour un développement collaboratif piloté par une équipe d'agents IA.

> **Accès :** le fichier [`AGENTS.md`](./AGENTS.md) est aussi exposé à la **racine
> du dépôt** sous forme de symlink, afin que tout agent (ou outil) le découvre
> en premier.
>
> **État d'avancement :** Sprint 1 ✅ · Sprint 2 ✅ (S2-11 livré) · Sprints 3-4 ✅
> · vagues W1–W21 closes — voir
> [`roadmap/synthese-programme.md`](./roadmap/synthese-programme.md) ; détail
> par sprint : [`roadmap/sprints.md`](./roadmap/sprints.md).

## Index de la documentation

| Document | Contenu | Public cible |
| :--- | :--- | :--- |
| [`AGENTS.md`](./AGENTS.md) | Règles globales, invariants matériels et protocole d'escalade | Tous les agents |
| [`.opencode/agents/`](../.opencode/agents/) | Fichiers d'agents OpenCode : `description`, `mode`, `permissions` et **prompt système des 5 rôles** (source unique du prompt) | Tous les agents |
| [`.opencode/commands/`](../.opencode/commands/) | Commande **`/ticket`** : déroule les 5 étapes du pipeline pour un ticket (`agent: build`, fusion humaine) | Chef de projet, Agents |
| [`.opencode/commands/wave.md`](../.opencode/commands/wave.md) | Commande **`/wave <id-de-vague>`** : regroupe les tickets d'une vague sur `integ/<vague>`, sous-agent neuf par ticket, verdict mesuré par ticket et deux portes humaines | Chef de projet, Agents |
| [`architecture/workspace-and-rules.md`](./architecture/workspace-and-rules.md) | Découpage du Cargo Workspace, règles d'architecture et outils MCP | `@architect`, Devs |
| [`architecture/adr/000-template.md`](./architecture/adr/000-template.md) | Gabarit des décisions d'architecture (ADR) | `@architect` |
| [`architecture/adr/001-contrat-machine.md`](./architecture/adr/001-contrat-machine.md) | ADR-001 : contrat d'entrée `Machine` et supertrait `Savestate` | `@architect`, Tous les agents |
| [`architecture/adr/002-cli-headless.md`](./architecture/adr/002-cli-headless.md) | ADR-002 : emplacement du binaire CLI headless (`gba-cli`) | `@architect`, `@dev-core` |
| [`architecture/adr/003-roms-et-bus.md`](./architecture/adr/003-roms-et-bus.md) | ADR-003 : ROMs de référence (jamais versionnées) et bus mémoire du Sprint 1 | `@architect`, `@qa-reviewer`, `@dev-core` |
| [`architecture/adr/004-scheduler-open-bus-waitstates.md`](./architecture/adr/004-scheduler-open-bus-waitstates.md) | ADR-004 : `Scheduler` par `gba-mem`, open bus = 0, waitstates par compteur d'accès | `@architect`, `@dev-core` |
| [`architecture/adr/005-goal-workflow.md`](./architecture/adr/005-goal-workflow.md) | ADR-005 : boucle `/goal` rejetée ; sous-agent `@dev-*` + brief prescriptif et fetch avant worktree | `@architect`, Chef de projet |
| [`architecture/adr/006-vagues-integration.md`](./architecture/adr/006-vagues-integration.md) | ADR-006 : vagues sur branche d'intégration, concurrence par périmètres disjoints | Chef de projet, Agents |
| [`architecture/adr/007-pont-ecritures-audio.md`](./architecture/adr/007-pont-ecritures-audio.md) | ADR-007 : pont d'écritures audio du bus vers l'APU | `@dev-core`, `@dev-media` |
| [`architecture/adr/008-evenement-sio-complete.md`](./architecture/adr/008-evenement-sio-complete.md) | ADR-008 : variante `Event::SioComplete` pour l'achèvement série | `@dev-core`, `@qa-reviewer` |
| [`architecture/adr/009-fenetre-irq-halt.md`](./architecture/adr/009-fenetre-irq-halt.md) | ADR-009 : contrat de fenêtre d'IRQ matérielle pour `Halt` | `@dev-core`, `@qa-reviewer` |
| [`architecture/adr/010-attribution-cycle-lecture-io.md`](./architecture/adr/010-attribution-cycle-lecture-io.md) | ADR-010 : attribution du cycle de lecture des compteurs `TMxCNT_L` | `@dev-core`, `@qa-reviewer` |
| [`architecture/adr/011-acces-memoire-ppu-apu.md`](./architecture/adr/011-acces-memoire-ppu-apu.md) | ADR-011 : accès mémoire partagé PPU/APU au bus | `@dev-core`, `@dev-media` |
| [`architecture/adr/012-observation-materielle-consignable.md`](./architecture/adr/012-observation-materielle-consignable.md) | ADR-012 : observation matérielle consignable | Tous les agents |
| [`architecture/adr/013-mesure-differentielle-instruction.md`](./architecture/adr/013-mesure-differentielle-instruction.md) | ADR-013 : mesure différentielle instruction par instruction | `@qa-reviewer`, `@dev-core` |
| [`architecture/adr/014-environnement-reproductible-de-mesure.md`](./architecture/adr/014-environnement-reproductible-de-mesure.md) | ADR-014 : environnement reproductible de mesure | `@architect`, `@qa-reviewer` |
| [`architecture/adr/015-ticket-cycles-conditionnel.md`](./architecture/adr/015-ticket-cycles-conditionnel.md) | ADR-015 : ouverture conditionnelle d'un ticket de cycles | Chef de projet, Agents |
| [`architecture/adr/016-modele-bios-hle.md`](./architecture/adr/016-modele-bios-hle.md) | ADR-016 : modèle BIOS HLE et divergence `unclassified` du `swi 0x20000` | `@dev-core`, `@qa-reviewer` |
| [`architecture/adr/017-qualification-cause-materielle.md`](./architecture/adr/017-qualification-cause-materielle.md) | ADR-017 : qualification d'une cause matérielle sourcée | `@qa-reviewer`, Tous les agents |
| [`architecture/adr/018-appariement-evenements-materiels.md`](./architecture/adr/018-appariement-evenements-materiels.md) | ADR-018 : appariement par événements matériels datés | `@architect`, `@qa-reviewer` |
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
| [`roadmap/backlog-vague-w1.md`](./roadmap/backlog-vague-w1.md) | Backlog — Vague pilote W1 (PPU & MCP) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w2.md`](./roadmap/backlog-vague-w2.md) | Backlog — Vague W2 (prefetch `S = 1` et benchmarks mémoire) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w3.md`](./roadmap/backlog-vague-w3.md) | Backlog — Vague W3 (mode 0 PPU, désassembleur MCP, PSG APU) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w4.md`](./roadmap/backlog-vague-w4.md) | Backlog — Vague W4 (serveur MCP, sprites OAM, FIFO Direct Sound) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w5.md`](./roadmap/backlog-vague-w5.md) | Backlog — Vague W5 (corrections MCP/PPU et noyau applicatif) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w6.md`](./roadmap/backlog-vague-w6.md) | Backlog — Vague W6 (fenêtre desktop, SIO R/W) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w7.md`](./roadmap/backlog-vague-w7.md) | Backlog — Vague W7 (câblage APU, polish GUI, carry ADC/SBC/RSC) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w8.md`](./roadmap/backlog-vague-w8.md) | Backlog — Vague W8 (boucle audio hôte, timing SIO, hygiène QA) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w9.md`](./roadmap/backlog-vague-w9.md) | Backlog — Vague W9 (événement SIO, achèvement matériel, hygiène QA) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w10.md`](./roadmap/backlog-vague-w10.md) | Backlog — Vague W10 (fenêtre IRQ `Halt`, timing SIO par la voie matérielle) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w11.md`](./roadmap/backlog-vague-w11.md) | Backlog — Vague W11 (attribution du cycle de lecture I/O, chemin SIO Normal) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w12.md`](./roadmap/backlog-vague-w12.md) | Backlog — Vague W12 (chemin SIO Normal, infirmation `IntrRet` et contrats de support) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w13.md`](./roadmap/backlog-vague-w13.md) | Backlog — Vague W13 (bus mémoire partagé, dettes ciblées et contrats de support) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w14.md`](./roadmap/backlog-vague-w14.md) | Backlog — Vague W14 (contrats de support, dettes W13 et préparation SIO Normal) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w15.md`](./roadmap/backlog-vague-w15.md) | Backlog — Vague W15 (observation et traçabilité, zéro ticket de cycles) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w16.md`](./roadmap/backlog-vague-w16.md) | Backlog — Vague W16 (mesure différentielle et traçabilité bout en bout, zéro ticket de cycles) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w17.md`](./roadmap/backlog-vague-w17.md) | Backlog — Vague W17 (environnement de mesure et garde-fous de performance, zéro ticket de cycles) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w18.md`](./roadmap/backlog-vague-w18.md) | Backlog — Vague W18 (boucle de mesure SIO sous provisionnement contrôlé, zéro ticket de cycles) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w19.md`](./roadmap/backlog-vague-w19.md) | Backlog — Vague W19 (investigation BIOS HLE et traçabilité de la divergence SIO, zéro ticket de cycles) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w20.md`](./roadmap/backlog-vague-w20.md) | Backlog — Vague W20 (qualification d'une cause matérielle sourcée, cohérence documentaire, zéro ticket de cycles) | Chef de projet, Agents |
| [`roadmap/backlog-vague-w21.md`](./roadmap/backlog-vague-w21.md) | Backlog — Vague W21 (appariement L3 par événements matériels datés, zéro ticket de cycles) | Chef de projet, Agents |
| [`roadmap/synthese-programme.md`](./roadmap/synthese-programme.md) | Synthèse finale du programme : état livré des vagues W1–W21 et invariants conservés | Chef de projet, Tous les agents |
| [`ci/w19-reproducibilite.md`](./ci/w19-reproducibilite.md) | Épinglage descriptif de l'environnement de mesure : image devkitARM, mGBA, sysroot ALSA et job bench non bloquant | `@architect`, CI |
