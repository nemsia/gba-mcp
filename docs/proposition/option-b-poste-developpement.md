# Note technique — Option B : faire de `gba-mcp` un poste de développement GBA pilotable par agent

> **Statut :** proposition acceptée ; chantier ouvert.
> **Date :** 2026-12-10. **Référence :** `main` = `9525748` (état après la fusion de la PR #166).
> **Rangement :** `docs/proposition/`, source de vérité du projet, sous le périmètre `@architect` et le workflow `/ticket`.

---

## 1. Objectif

Passer d'un **émulateur observable** à un **poste de développement** : un agent IA
doit pouvoir builder, charger, exécuter, inspecter, patcher et déboguer le jeu
`agb` produit dans `/home/nemsia/opencode/gba-jeu`, via un serveur MCP stdio.

**Périmètre visé**

- Ajouter un transport MCP stdio et un binaire serveur hébergé dans `gba-app` (point 1).
- Rendre l'exécution pilotée réelle et ajouter les outils de debug (point 2).
- Ajouter un binaire desktop pour jouer/voir le rendu (point 3).
- Réaliser le tout selon le workflow en 5 étapes du dépôt (point 4).

**Hors objectif explicite**

- Corriger les dettes d'exactitude (SIO Normal en NO-GO, divergence HLE
  `unclassified`, 6 sondes WIP) : la release reste « non déclarée prête ».
- Modifier `crates/gba-core/` (périmètre `@architect` sur `arch/*`).
- Réécrire l'émulateur : on ajoute une couche hôte autour de l'existant.

---

## 2. État actuel — constats vérifiés dans le code

| Fait | Localisation | Conséquence pour l'option B |
|---|---|---|
| `McpServer::handle(&str) -> String` est une **fonction pure** : ni socket, ni stdio, ni fichier, ni horloge, ni aléa | `crates/gba-mcp/src/lib.rs:1496` | Il faut un **binaire hôte** pour le transport. |
| 10 outils seulement : `get_cpu_state`, `read_memory`, `disassemble_at`, `inspect_oam_sprites`, `step_instruction`, `step_frame`, `rewind_frames`, `set_keypad_state`, `save_snapshot`, `load_snapshot` | `lib.rs:1382-1487` | Aucun `write_memory`, `load_rom`, capture d'écran ni breakpoint. |
| `Session::step_instruction()` fait `pc += 4`, `instructions += 1`, capture un snapshot — **aucune instruction n'est exécutée** | `lib.rs:1064-1069` | Le « pas à pas » actuel ne débogue pas la ROM. |
| `McpServer.machine: Option<Cpu<MemoryMap>>` est attachable (`attacher_machine`) mais `#[serde(skip)]` : ROM et bus ne sont pas sérialisés ; `machine_mut()` est **déjà publique** | `lib.rs:1324`, `lib.rs:1340`, `lib.rs:1351` | La machine réelle existe déjà côté hôte : c'est le point d'accroche naturel, sans nouveau contrat. |
| `consigner_machine()` lit IRQ, VRAM, drain audio **sans piloter l'exécution** | `lib.rs:1249-1275` | À réutiliser avant chaque capture de pas. |
| `Session::write_memory(addr, bytes)` existe (repli modulo 64 Ko) mais n'est pas exposé comme outil MCP | `lib.rs:1005` | L'écriture côté session est disponible ; l'écriture sur le **bus réel** reste à câbler. |
| `Cpu::step_instruction() -> u64` (cycles), `Cpu::run_frame()`, `Machine::load_rom(&[u8]) -> Result<(), RomError>` | `gba-cpu/src/exec.rs:197,379` ; `gba-core/src/machine.rs:67` | API prête pour un pas à pas authentique. |
| `Bus::write8/16/32` | `gba-core/src/bus.rs:37-43` | Point d'écriture matériel pour `write_memory`. |
| `Ppu::framebuffer() -> &[u16]` (RGB555, 240×160), déjà exposé par `App::framebuffer()` | `gba-ppu/src/lib.rs:394` ; `gba-app/src/lib.rs:340` | Source de la capture d'écran (76 800 octets bruts), côté hôte `gba-app`. |
| `App::run_avec_rom(&[u8])` existe | `gba-app/src/lib.rs:403` | Il n'y a **aucun binaire** dans `gba-app` : impossible de lancer la fenêtre aujourd'hui. |
| Seul binaire du workspace est `gba-cli` | `crates/gba-cli/Cargo.toml:14` | Le rendu graphique n'est accessible qu'en écrivant un binaire. |
| Les contrôles et leurs libellés appartiennent à `scripts/gate.sh`, rejoués par l'orchestrateur | `scripts/gate.sh` | Porte de livraison inchangée ; aucune valeur recopiée ici. |

---

## 3. Architecture cible

```
  agent IA / OpenCode
         │  JSON-RPC 2.0, une requête par ligne, stdin/stdout
         ▼
  gba-mcp-server (binaire hôte, dans gba-app)
         │  protocole MCP : initialize / tools/list / tools/call / ping
         ▼
  McpServer (librairie pure, état sérialisable)  ──►  Session (Time-Travel)
         │  machine attachée (déjà prévue, machine_mut() publique)
         ▼
  Cpu<MemoryMap> + Ppu + Apu  (machine réelle, cadencée par le Scheduler)
         │  capture d'écran servie par l'hôte via App::framebuffer()
```

**Principe directeur conservé :** `McpServer::handle` reste une fonction pure.
Le transport, les accès fichier, l'horloge hôte et la fenêtre appartiennent au
**binaire serveur**, hébergé dans `gba-app` qui possède déjà `Ppu` et dépend de
`gba-mcp`. Cela préserve le déterminisme, la sérialisation universelle et
l'interdiction de `.unwrap()` / `panic!()` dans `crates/*`.

### Découpage de code proposé

| Fichier | Rôle | Périmètre |
|---|---|---|
| `crates/gba-mcp/src/protocole.rs` (nouveau) | Handshake MCP, `tools/list`, `tools/call`, enveloppes d'erreur | `@dev-mcp` |
| `crates/gba-app/src/bin/gba-mcp-server.rs` (nouveau) | Boucle stdio, `--rom`, capture d'écran via `App::framebuffer()`, journalisation sur stderr | `@dev-media` |
| `crates/gba-mcp/src/lib.rs` (édité) | Outils réels, breakpoints, snapshot enrichi | `@dev-mcp` |
| `crates/gba-app/src/main.rs` (nouveau) + `[[bin]]` | Binaire desktop | `@dev-media` (le `Cargo.toml` du crate est dans son périmètre ; le `Cargo.toml` racine reste inchangé) |
| `tests/mcp_stdio_transport.rs`, `tests/mcp_debug_tools.rs`, … (nouveaux) | Contrats TDD | `@qa-reviewer` |

---

## 4. Point 1 — Transport MCP stdio et binaire serveur

**Transport.** MCP sur stdio = messages JSON-RPC 2.0 **délimités par une nouvelle ligne**
(`\n`), un objet JSON par ligne. `stdout` est réservé au protocole ; tout log
d'erreur ou de diagnostic va sur `stderr` (faute de quoi le client parse du bruit).
Ligne invalide → `-32700` ; requête sans `method` → `-32600` ; méthode inconnue →
`-32601` ; paramètres invalides → `-32602`. Le code `-32602` est **déjà produit**
par `outil` (`lib.rs:1386`, `1397`, `1451`, `1475`) : seul le transport est à ajouter.

**Méthodes à ajouter au-dessus de `handle` :**

| Méthode | Réponse |
|---|---|
| `initialize` | `protocolVersion`, `capabilities: { tools: {} }`, `serverInfo` |
| `notifications/initialized` | notification, pas de réponse |
| `ping` | `{}` |
| `tools/list` | 10 outils actuels + nouveaux outils, avec `inputSchema` JSON Schema et `description` |
| `tools/call` | `{ name, arguments }` → délègue à `handle` (enveloppé en `content: [{type:"text",text:...}]`) |

L'état (`McpServer`) vit pour toute la durée du processus : `initialize` ne doit
**pas** réinitialiser la session.

**Binaire.** `gba-mcp-server --rom <fichier.gba> [--capacity 64]`, hébergé dans
`gba-app` :
1. lit la ROM (gestion d'erreur sans panique, code de sortie non nul) ;
2. construit `Cpu<MemoryMap>`, appelle `load_rom`, attache via `attacher_machine` ;
3. initialise la session et entre dans la boucle stdio.

**Testabilité.** Comme `gba_cli::run`, exposer
`pub fn run_io(entree: &mut dyn Read, sortie: &mut dyn Write, err: &mut dyn Write, rom: &[u8]) -> i32`
dans la couche hôte `gba-app`, le binaire n'étant qu'une enveloppe. Les tests
injectent des chaînes en mémoire, sans sous-processus.

---

## 5. Point 2 — Exécution réelle et outils de debug

### 5.1 `step_instruction` réel

**Point d'accroche déjà présent :** `McpServer::machine_mut()` est publique
(`crates/gba-mcp/src/lib.rs:1351`) et renvoie `Option<&mut Cpu<MemoryMap>>`. Le vrai
`step_instruction` peut donc appeler `Machine::step_instruction()`
(`gba-core/src/machine.rs:70`) / `Cpu::step_instruction()`
(`gba-cpu/src/exec.rs:197`) **sans nouveau contrat dans `gba-core` et sans
dépendance supplémentaire**. Aucun `Arc<Mutex<...>>` croisé n'est nécessaire.

Comportement cible, dans cet ordre :

1. si un breakpoint est posé sur le PC courant → ne pas exécuter, répondre
   `halted: true, reason: "breakpoint"` ;
2. `consigner_machine(&mut session, &mut machine, &mut sink)` **avant** le pas
   (observations matérielles, voir ADR-012) ;
3. `let cycles = machine.step_instruction()` (vrai décodage/exécution ARM/Thumb) ;
4. mettre à jour la `Session` depuis l'état matériel réel : `pc`, registres,
   compteurs de cycles/instructions, observations ;
5. capturer le snapshot de frontière d'instruction dans le `RingBuffer`.

En mode sans machine attachée, conserver le chemin actuel (`pc += 4`) comme
repli explicite et documenté, afin de ne pas casser les contrats existants du
serveur pur.

**Décision à trancher (ADR proposé) — contenu du snapshot.** `Session.memory`
est aujourd'hui un tableau de 64 Ko avec repli circulaire, **pas** une carte
mémoire complète (la ROM 96 Mo ne peut pas être sérialisée à chaque pas). Deux
options :

- **A (recommandé)** : garder la ROM et le bus hors sérialisation (`machine`
  reste `#[serde(skip)]`) ; enrichir `Snapshot` des **registres CPU** et d'un
  miroir des régions observées, avec `#[serde(default)]` pour rester
  désérialisable par les sessions antérieures.
- **B** : sérialiser la machine entière → coût prohibitif et risque de casser
  le determinisme ; déconseillé.

### 5.2 Nouveaux outils

| Outil | Paramètres | Résultat | Notes |
|---|---|---|---|
| `write_memory` | `address`, `bytes` (hex/base64), `width` (8/16/32) | `address`, `written` | Écriture via `Bus::write8/16/32` sur la machine attachée ; repli `Session::write_memory` sinon. Refuser ou signaler comme non persistant les écritures dans la plage ROM (`0x0800_0000..0x0E00_0000`). |
| `load_rom` | `path` **côté hôte** | `loaded`, `size` | Implémenté dans le **binaire**, pas dans la lib pure : pas d'accès FS pilotable par un paramètre JSON. Reconstruit `Cpu<MemoryMap>`, `load_rom`, réinitialise la session et les breakpoints. Variante `base64` possible plus tard si besoin d'un serveur sans FS. |
| `capture_screen` | `format: "rgb555" \| "png"` | `width`, `height`, `data` (base64) | **Servi par le binaire hôte `gba-app`**, depuis `App::framebuffer()` (`gba-app/src/lib.rs:340`). RGB555 brut = 76 800 octets, sans nouvelle dépendance. Le PNG implique une dépendance `png` à arbitrer par `@architect`. |
| `set_breakpoint` | `address` | `address`, `active` | Stocké dans `Session`, donc sérialisé et restauré par le Time-Travel. |
| `clear_breakpoint` | `address` | `cleared` | — |
| `list_breakpoints` | — | `[address]` | — |
| `continue` | `max_instructions` (borné) | `halted`, `reason`, `pc`, `instructions` | Boucle `step_instruction` jusqu'à breakpoint ou limite ; évite une boucle infinie côté agent. |

**Dépendances — décision retenue.** `gba-mcp` ne dépend aujourd'hui que de
`gba-core`, `gba-cpu`, `gba-mem`, `serde`, `serde_json`. `gba-app` possède déjà
`Ppu` (via `gba-ppu`) et dépend déjà de `gba-mcp` : le binaire serveur vit dans
`gba-app` et c'est cette couche hôte qui sert `capture_screen` depuis
`App::framebuffer()`. **Aucune dépendance ajoutée, aucun cycle introduit.** La
voie « ajouter `gba-ppu` dans `gba-mcp` » est tranchée **non retenue** : elle
imposerait un arbitrage de la matrice de dépendances par `@architect` et un
contrôle de cycle, sans bénéfice.

### 5.3 Invariants à ne pas casser

- Zéro `.unwrap()`, `.expect()`, `panic!()` dans `crates/*` ; conversions
  saturantes / masquantes conformes au matériel.
- Aucun `std::time::Instant` ni aléa dans les crates d'émulation : le temps
  reste cadencé par le `Scheduler`.
- Toute structure d'état dérive `Serialize + Deserialize` ; champs nouveaux
  avec `#[serde(default)]` pour compatibilité ascendante des savestates.
- `handle` reste pur : pas d'I/O dans la librairie.
- GBATEK reste la source de vérité matérielle ; aucun ajustement empirique.

---

## 6. Point 3 — Binaire desktop

1. Créer `crates/gba-app/src/main.rs` : parser `--rom <chemin>` (et `-h`),
   lire les octets, construire `App::new()` (`gba-app/src/lib.rs:233`), appeler
   `app.run_avec_rom(&rom)` (`lib.rs:403`). Aucune logique d'émulation dans le
   binaire ; calquer le style de `gba-cli/src/main.rs`.
2. Déclarer `[[bin]] name = "gba-app"` dans `crates/gba-app/Cargo.toml` (ce
   fichier appartient à `@dev-media` ; le `Cargo.toml` racine n'est pas modifié).
3. `run_avec_rom` étant inerte sous `cfg(test)`, tester le **parseur d'arguments**
   dans une fonction de bibliothèque (`gba_app::cli::parse`) plutôt que la
   fenêtre elle-même.
4. Vérifier que la feature `audio` (active par défaut) retombe bien sur
   `RecepteurApuSilencieux` sans ALSA, et que `--no-default-features` garde le
   chemin headless compilable.

---

## 7. Point 4 — Workflow `/ticket` (portes humaines incluses)

Découpage recommandé en **4 tickets** (ou une `/wave` si les périmètres
restent disjoints et qu'on veut une seule PR de contrats + une seule PR
d'intégration, ADR-006) :

| Ticket | Sujet | Rôle | Périmètre |
|---|---|---|---|
| T1 | Transport MCP stdio + `tools/list` + binaire serveur (hôte `gba-app`) | `@dev-mcp` (lib) + `@dev-media` (binaire hôte) | `crates/gba-mcp/`, `crates/gba-app/src/bin/` |
| T2 | `step_instruction` réel + `write_memory` + `load_rom` + breakpoints | `@dev-mcp` | `crates/gba-mcp/` |
| T3 | Capture d'écran depuis `App::framebuffer()` + binaire desktop | `@dev-media` | `crates/gba-app/` |
| T4 | Solde documentaire général, au besoin | `@architect` | `docs/`, `README.md` |

**Séquence retenue — premier lot T1 + T2.** Les contrats TDD de T1 et T2 sont
écrits **avant le code** par `@qa-reviewer` sur des branches `test/*`, puis
fusionnés sur `main` après **validation et fusion humaines**. Ce n'est qu'après
cette porte que l'implémentation de T1 puis de T2 commence ; les tickets T3 puis
T4 suivent, chacun avec son propre cycle contrats → implémentation.

Pour **chaque** ticket, le chef de projet orchestrateur suit `.opencode/commands/ticket.md` :

1. **Cadrage** : lire le backlog, rappeler le périmètre, preflight
   `.opencode/agents/` + `AGENTS.md`.
2. **Spécification exécutable (TDD)** : branche `test/<crate>-<sujet>`, `@qa-reviewer`
   écrit les contrats dans `tests/` avec `#[ignore = "WIP"]` ; **validation et
   fusion humaines** avant l'implémentation.
3. **Implémentation** : `fetch origin` puis branche `feat/<crate>-<sujet>` depuis
   `origin/main` dans son worktree ; sous-agent propre avec **brief prescriptif**
   (crate, branche, ids de tests, preuves exigées, hors-objectif). Interdictions
   rappelées : pas de `gba-core`, pas d'assertion modifiée dans `tests/`, pas de
   calibration empirique, pas de push/PR/merge.
4. **Vérification indépendante** : l'orchestrateur **rejoue** `./scripts/gate.sh`
   (code 0 exigé) puis le verdict de référence (`gate.sh` ne couvre pas
   `ref_mgba_suite`). Après 3 échecs identiques : escalade, pas de 4ᵉ contournement.
5. **Audit & fusion** : `@qa-reviewer` audite le diff ; l'orchestrateur ouvre la
   PR ; **la fusion en merge-commit reste humaine**.

Règle complémentaire : un sous-agent propre par ticket ; un correctif après
audit = **nouveau sous-agent** dans le même worktree avec un brief neuf.

---

## 8. Contrats TDD à écrire AVANT le code

| Lot | Fichier (`tests/`, `@qa-reviewer`) | Contrats minimaux |
|---|---|---|
| T1 | `mcp_stdio_transport.rs` | `initialize` / `tools/list` / `tools/call` ; une ligne JSON par message ; rien d'autre sur stdout ; erreurs `-32700/-32600/-32601/-32602`. |
| T2 | `mcp_step_execution.rs` | Avec machine attachée, `step_instruction` modifie les registres et le PC **selon l'opcode réel** ; le cycle compté correspond à `Cpu::step_instruction()` ; observation consignée avant le snapshot. |
| T2 | `mcp_memory_and_rom.rs` | `write_memory` écrit sur le bus ; plage ROM protégée ; `load_rom` attache une machine et réinitialise la session ; taille invalide → erreur sans panique. |
| T2 | `mcp_breakpoints.rs` | Poser/lister/retirer un breakpoint ; `continue` s'arrête **au** PC visé ; `max_instructions` borne l'exécution ; breakpoints sérialisés et restaurés. |
| T3 | `mcp_screen_capture.rs` | Capture RGB555 240×160 = 76 800 octets ; réglettes de couleur connues ; aucun `.unwrap()`. |
| T3 | `app_desktop_binary.rs` | Parseur d'arguments `--rom` / `-h` ; ROM absente → code d'erreur ; chemin headless `--no-default-features` compile. |

Ces contrats sont ajoutés, **jamais** modifiés ni supprimés ; un `#[ignore]` ne
peut être retiré que par la PR d'implémentation du ticket concerné.

---

## 9. Risques et décisions à arbitrer en amont

| Risque | Arbitrage retenu ou suggéré |
|---|---|
| `Session.memory` (64 Ko à repli) n'est pas une carte mémoire ; la ROM ne peut pas être snapshotée | Option A du §5.1 : garder `machine` hors sérialisation, enrichir `Snapshot` des registres avec `#[serde(default)]`. |
| `handle` pur vs I/O de `load_rom` / `capture_screen` | I/O dans le binaire hôte `gba-app` ; la lib expose des API typées déjà présentes (`attacher_machine`, `machine_mut`) et la capture est servie côté hôte. |
| Ajout de `gba-ppu` dans `gba-mcp` | **Non retenu** : `gba-app` possède déjà `Ppu` et dépend de `gba-mcp` ; la capture passe par `App::framebuffer()`, sans dépendance ni cycle nouveau. |
| Toxicity de stdout (logs qui cassent le protocole) | Logs sur stderr, test explicite dans `mcp_stdio_transport.rs`. |
| Coût de la capture d'écran (76 800 octets par appel) | RGB555 brut d'abord ; PNG optionnel et arbitré séparément. |
| `release_check.sh` rouge par construction (6 sondes WIP) | Ne pas confondre gate vert et release prête ; reporter l'état dans la note de livraison, sans liste d'exceptions. |
| Sécurité : chemin de ROM contrôlé par l'agent | `load_rom` réservé au lanceur du binaire (`--rom`), pas un outil MCP arbitrary-path. |

---

## 10. Ordre recommandé et critères d'acceptation

**Ordre retenu :** contrats TDD T1 + T2 (`test/*`, fusion humaine) →
implémentation T1 + T2 → T3 → T4. T1 seul suffit déjà à brancher un agent sur
l'émulateur ; T2 le rend réellement utile pour déboguer le jeu `agb`.

**Acceptation d'un lot :**

- [ ] `./scripts/gate.sh` = 0, rejoué par l'orchestrateur ;
- [ ] verdict de référence rejoué et consigné dans le LEDGER généré
      (`tests/README.md`), sans valeurs recopiées ici ;
- [ ] `scripts/check-perimeter.sh` = 0 et `check-doc-drift.sh` = 0 ;
- [ ] contrats TDD du lot fusionnés sur `main` avant l'implémentation (porte humaine) ;
- [ ] audit `@qa-reviewer` traité, PR ouverte, fusion humaine en merge-commit ;
- [ ] ROMs de référence du dépôt (`suite.gba`, `arm.gba`, sommes dans
      `roms/checksums.txt`) chargées via `load_rom` (ou `--rom`) et exécutées sous
      `step_instruction` réel, avec PC/cycles cohérents avec `gba-cli`.

**Critère secondaire, hors dépôt :** le jeu `agb` de
`/home/nemsia/opencode/gba-jeu` se charge via `load_rom` et progresse sous
`step_instruction` réel ; il n'entre pas dans la porte d'acceptation du dépôt.

**Alternative court terme (hors dépôt) si l'on veut brancher un agent tout de
suite :** un petit adaptateur stdio séparé qui traduit MCP en appels à
`gba_mcp::McpServer::handle` et à `Cpu::step_instruction`, sans toucher à
`gba-mcp`. Il ne couvre pas la capture d'écran ni les breakpoints persistants,
mais valide le protocole avant d'engager les tickets.
