# Organisation de l'équipe d'agents IA

## Matrice des rôles et périmètres

| Agent | Périmètre exclusif | Mission principale | Fiche détaillée |
| :--- | :--- | :--- | :--- |
| **`@architect`** | `Cargo.toml`, `docs/`, `crates/gba-core/` | Définir les traits, types partagés, le `Scheduler` et arbitrer les blocages. | [`architect.md`](./architect.md) |
| **`@dev-core`** | `crates/gba-cpu/`, `crates/gba-mem/`, `crates/gba-cli/` | Implémenter le CPU `ARM7TDMI`, le bus mémoire, les timers, le DMA, les IRQ et la CLI headless. | [`dev-core.md`](./dev-core.md) |
| **`@dev-media`** | `crates/gba-ppu/`, `crates/gba-apu/`, `crates/gba-app/` | Implémenter le rendu scanline, le mixage audio FIFO et l'interface desktop. | [`dev-media.md`](./dev-media.md) |
| **`@dev-mcp`** | `crates/gba-mcp/` | Développer le *Ring-Buffer* Time-Travel, le désassembleur et le serveur MCP. | [`dev-mcp.md`](./dev-mcp.md) |
| **`@qa-reviewer`** | `tests/`, `benches/`, revues de PR | Rédiger les tests TDD avant le code, exécuter les ROMs de test et auditer les PR. | [`qa-reviewer.md`](./qa-reviewer.md) |

## Règles de collaboration

1. **Cloisonnement strict :** Aucun agent développeur ne modifie `gba-core` ou `tests/`. Toute évolution d'interface passe par une demande à `@architect`.
2. **TDD piloté par spécifications :** `@qa-reviewer` livre les tests d'intégration sur `main` (marqués `#[ignore = "WIP"]`) *avant* que l'agent développeur n'ouvre sa branche `feat/`.
3. **Validation automatique :** Aucune Pull Request n'est soumise sans validation complète de `scripts/gate.sh` (voir [`../workflow/quality-gates.md`](../workflow/quality-gates.md)).
