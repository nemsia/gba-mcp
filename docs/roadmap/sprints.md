# Plan de livraison en 4 Sprints

| Sprint | Objectif | Agents mobilisés | Critère d'acceptation (`Definition of Done`) |
| :--- | :--- | :--- | :--- |
| **1. Fondation & CPU** | Compilation du workspace et exécution des instructions ARM/Thumb en mémoire plate. | `@architect`, `@dev-core`, `@qa-reviewer` | Passage à 100 % des suites de tests **armwrestler-gba** (instructions ARM et Thumb) en CLI headless. |
| **2. Bus, DMA & BIOS** | Gestion complète de la mémoire, des interruptions, des timers et des appels système BIOS (HLE). | `@dev-core`, `@qa-reviewer` | Passage des tests **gba-tests** (Jsmolka) sur les transferts DMA, les timers et les interruptions. |
| **3. PPU & Affichage** | Rendu graphique par *scanline* et affichage dans une fenêtre desktop. | `@dev-media`, `@qa-reviewer` | Exécution et affichage fidèle des démos **TONC** (modes bitmap, défilement de tuiles, sprites et rotation affine). |
| **4. Audio, Time-Travel & MCP** | Ajout du son FIFO, du rembobinage en anneau et de l'API MCP. | `@dev-media`, `@dev-mcp`, `@qa-reviewer` | Un agent externe connecté en MCP lance une ROM homebrew, avance de 300 frames, lit la VRAM, appuie sur `Start` et rembobine de 60 frames sans fuite mémoire. |
