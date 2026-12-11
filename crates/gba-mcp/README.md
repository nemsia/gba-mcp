# `gba-mcp`

Observabilité de l'émulation : Time-Travel, désassembleur live et serveur MCP.

## Exemple : piloter une ROM avec les outils MCP

```sh
cargo run -p gba-mcp --example mcp_play_rom -- roms/mon-jeu.gba
```

La ROM est fournie localement (ou par `GBA_ROM`) : elle n'est pas versionnée (ADR-003). L'exemple lit les octets côté hôte puis ne pilote la machine que par des appels `tools/call` au serveur MCP.
