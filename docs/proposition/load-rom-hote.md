# Proposition : chargement d'une ROM en cours de session MCP (`load_rom(path)`)

- **Statut :** **Proposé** — cadrage uniquement, aucun code, aucune porte franchie, aucune décision normative nouvelle.
- **Date :** 2026-12-11.
- **Référence :** issue `#193`, point 3 (P1) ; base `main = 7630fa1`, arbre propre à l'ouverture.
- **Auteur :** `@architect`.
- **Périmètre de ce commit :** ce document nouveau uniquement. Aucun ADR existant, aucun manifeste, aucun script, aucun crate, aucun test ni aucune ROM n'est modifié.

> **Mise à jour factuelle — W33/W34/W27, sans décision nouvelle (2026-12-12).**
> Le statut **Proposé** ci-dessus et le corps du cadrage qui suit sont conservés
> tels quels : ils datent l'état à l'ouverture. La capacité décrite a été livrée
> depuis ; cet encart ne modifie ni le statut historique du document ni aucune
> décision, et il ne franchit aucune porte. Aucune valeur de verdict, de score,
> de PC, de cycle, d'ancre ni de compteur de contrôle n'est recopiée. Le NO-GO /
> ESCALADE W14-03, le classement `unclassified`, l'arbitrage HLE en attente et
> les six sondes WIP restent maintenus ; la release n'est pas déclarée prête.
>
> Registre factuel : [`docs/roadmap/statut-livraisons.md`](../roadmap/statut-livraisons.md) — renvoi unique aux livraisons déjà consignées, sans décision nouvelle.
>
> - **Issue #193 — fermée le 2026-12-11.** Multi-BG P0 livré (contrats #197,
>   implémentation #198) ; `tap_keys` / `read_bg_tile` livré (contrats #196,
>   implémentation #199).
> - **`load_rom(path)` — livré.** Cadrage #194, contrat T2 #203 et
>   implémentation #204 fusionnés : capacité fournie par un `ChargeurRom`
>   injecté, avec refus par défaut hors capacité. Le code est dans
>   `crates/gba-mcp/src/lib.rs` et la résolution de chemin dans
>   `crates/gba-app/src/main.rs`.
> - **Vague W34 — livré.** Contrats #206, investigation HLE #207 et intégration
>   #208 : reset effectif de l'App hôte, chemin ROM refusé vide et lecture
>   bornée ; arbitrage HLE en attente, sans ticket de cycles.
> - **Vague W27 — synthèse des artefacts de mesure livrée.** La synthèse #209
>   est fusionnée ; classement `unclassified`, NO-GO maintenu.
> - **Convention des worktrees — #205.** Les worktrees sont sous
>   `.worktree/<nom>`.

## 1. Besoin et périmètre

L'issue `#193` rapporte que chaque connexion MCP est figée sur l'image fournie au
démarrage : le projet `gba-jeu` a dû déclarer deux serveurs distincts dans sa
configuration OpenCode pour tester deux ROM. Un outil `load_rom(path)` permettrait
de remplacer l'image **dans la même session**, à condition d'imposer un reset
explicite et de ne pas ouvrir la surface d'un chemin arbitraire contrôlé par un
agent.

Ce document ne traite **que** ce point 3. Les autres points de l'issue (fonds
multi-BG, VBlank strict, appui « tap », introspection des fonds, description de
`capture_screen`) restent hors sujet. Il ne fixe pas de date de livraison et ne
convertit pas cette proposition en ADR accepté : une décision structurante
n'entrerait en vigueur qu'après la porte humaine habituelle.

## 2. Faits vérifiés dans l'état courant

| Fait | Localisation | Conséquence pour le cadrage |
| :--- | :--- | :--- |
| `McpServer::charger_rom` reçoit déjà des **octets** et renvoie une `RomError` typée ; une image invalide est refusée avant toute mutation. | `crates/gba-mcp/src/lib.rs` | Le contrat de chargement existe ; il n'y a pas à inventer un second chemin de chargement. |
| `McpServer::new()` crée une session vierge, une table de snapshots nommés vide et aucune machine. `attacher_machine`, `machine` et `machine_mut` exposent la machine possédée par le serveur. | `crates/gba-mcp/src/lib.rs` | Le reset explicite peut être défini par rapport à cet état de référence, sans propriété croisée. |
| `charger_rom` remplace la session et la machine après validation, puis synchronise le PC et le cycle avec l'amorçage de la machine. La table des snapshots **nommés** n'est pas remise à zéro aujourd'hui. | `crates/gba-mcp/src/lib.rs` | Le cadrage doit combler ce trou : un snapshot nommé ancien ne doit pas survivre à un changement de ROM. |
| `run_io_avec_video` construit **un seul** serveur, charge l'image d'amorçage, puis parcourt les lignes de `stdin` jusqu'à fermeture. | `crates/gba-mcp/src/lib.rs` | Une session chargée reste dans le même processus : aucun redémarrage, aucune reconnexion. |
| `run_io` délègue à `run_io_avec_video` avec un hôte vidéo nul ; les outils de capture suivent déjà le motif « non exécutable sans hôte ». | `crates/gba-mcp/src/lib.rs` | Le même motif peut gérer l'absence de capacité de chargement sans casser les appelants existants. |
| Le binaire `gba-mcp-server` (dans `gba-app`) analyse `--rom`, vérifie que le chemin est un fichier, le lit avec `fs::read`, puis appelle la boucle. `stdout` est réservé au protocole, les diagnostics vont sur `stderr`. | `crates/gba-app/src/main.rs` | C'est le **seul** endroit habilité à résoudre un chemin. |
| `HoteVideo` porte `on_events` et `capture_png` ; l'hôte `HoteMcpVideo` possède un `App` avec PPU, framebuffer et indice de scanline. | `crates/gba-app/src/hote_video.rs`, `crates/gba-app/src/lib.rs` | L'état vidéo hôte est extérieur au serveur : un reset complet doit aussi l'atteindre. |
| Le drain audio du chemin MCP est traité dans `step_frames` avec un récepteur neutre propre à l'appel ; l'adaptateur graphique possède son propre récepteur APU. | `crates/gba-mcp/src/lib.rs`, `crates/gba-app/src/gui.rs` | La remise à zéro de l'APU hôte est une responsabilité de l'hôte, pas du serveur. |
| Aucune ROM n'est versionnée ; les sommes seules sont suivies. | [ADR-003](../architecture/adr/003-roms-et-bus.md) | Aucun chemin de ROM du dépôt ne peut être codé en dur dans une bibliothèque. |
| Le chargement par chemin a déjà été arbitré « côté binaire, pas dans la lib pure », avec un refus d'accès FS piloté par `params`. | [Option B, §9](./option-b-poste-developpement.md) | Toute ouverture doit rester une **capacité explicite de l'hôte**, pas un droit de l'agent. |

## 3. Invariants à respecter

1. **Aucune E/S fichier pilotée par `params` dans `gba-mcp`.** La bibliothèque ne
   résout pas de chemin, n'appelle pas `fs::read` et ne devine pas de racine. Son
   unique entrée binaire reste `McpServer::charger_rom(&[u8])`.
2. **Le binaire `gba-mcp-server` (`gba-app`) est le seul point de résolution de
   chemin.** `--rom` demeure l'image par défaut au démarrage ; un chargement en
   cours de session ne le remplace qu'après accord explicite et réussite.
3. **ADR-003 inchangé** : aucune ROM versionnée, aucun chemin en dur vers une ROM
   du dépôt dans la bibliothèque, aucune lecture de `roms/` à l'exécution.
4. **Reset explicite et total côté serveur**, avec une liste fermée de ce qui est
   conservé et de ce qui est perdu (§5). Une image invalide ne modifie rien.
5. **Refus par défaut d'un chemin arbitraire.** Un agent MCP peut demander n'importe
   quel chemin : l'hôte doit exiger une permission explicite et ne jamais lire
   hors de la permission qu'il a lui-même déclarée.
6. **Transport stdio éphémère** : une session chargée vit dans le même processus
   jusqu'à la fermeture de `stdin`. Pas de second processus, pas de reconnexion,
   pas de `initialize` rejoué automatiquement.
7. **Contrats inchangés** : sérialisation de tout état matériel (ADR-001/ADR-012),
   seul champ exclu demeurant la machine attachée ; déterminisme strict ; zéro
   `.unwrap()` / `.expect()` / `panic!()` dans les crates ; aucun `Arc<Mutex<...>>`
   croisé ; généricité statique dans la boucle critique, aucun `dyn Bus`.
8. **Ajout, non substitution** : les signatures publiques existantes
   (`run_io`, `run_io_avec_video`, `McpServer::handle`, `charger_rom`) restent
   compatibles ; la nouvelle capacité passe par un point d'entrée additionnel.

## 4. Surface d'attaque et permission explicite

L'outil proposé accepte un paramètre `path` fourni par l'agent. Ce paramètre est
une **demande**, jamais un droit d'accès. La politique est entièrement détenue
par l'hôte :

- **`--allow-rom-load`** active la capacité. Sans ce drapeau, l'outil n'est pas
  annoncé dans `tools/list` et `tools/call` répond `-32601` sans effet de bord,
  exactement comme les outils de capture sans hôte.
- **Racines et extensions autorisées fournies par l'hôte** (par exemple des
  options répétables de type `--rom-dir` et `--rom-ext`). Aucune racine implicite
  : ni répertoire courant, ni répertoire de l'image de démarrage, ni `roms/`, ni
  variable d'environnement non déclarée. Sans racine déclarée, toute demande est
  refusée même si le drapeau d'activation est présent.
- **Validation avant lecture** : chemin non vide, résolution canonique, appartenance
  component-wise à une racine autorisée (y compris après résolution de liens
  symboliques), fichier régulier, extension autorisée, taille bornée par une limite
  fixée par l'hôte. Le refus produit une erreur typée, sans lecture et sans
  mutation de session.
- **Aucun repli silencieux** : sur refus, on ne retombe ni sur l'image de
  démarrage, ni sur une autre ROM, ni sur un chemin mémorisé. Sur échec de lecture
  ou image invalide, la session courante reste intacte.
- **Aucun canal de contournement** : pas d'envoi d'octets encodés dans `params`
  (variante base64 non retenue), pas d'écriture de chemin dans un snapshot, pas de
  lecture de fichier depuis un hook présenté comme purement observationnel.
- **Diagnostics sur `stderr` uniquement** ; `stdout` continue de ne transporter
  que des réponses JSON-RPC.

Cette permission est distincte du droit du lanceur de fournir `--rom` : le
lanceur dispose déjà du système de fichiers, l'agent connecté ne l'hérite pas.

## 5. Reset explicite : conservé et perdu

Le reset est une opération **atomique** : la validation de l'image et la décision
d'autorisation précèdent toute mutation. En cas de succès, l'état observable est
celui d'un serveur neuf, sauf le PC et le cycle qui proviennent de l'amorçage de
la nouvelle machine — jamais d'une valeur fabriquée.

**Conservé :**

- le processus, les descripteurs `stdin` / `stdout` / `stderr` et la boucle de
  lecture en cours ;
- la numérotation des ids de transport JSON-RPC et le fait que `initialize` reste
  pure (aucune réinitialisation implicite) ;
- la configuration de capacité décidée par l'hôte au démarrage ;
- la forme sérialisée des états : la session entière reste `Serialize`/`Deserialize`,
  la machine attachée reste le seul champ exclu.

**Perdu (remis à zéro) :**

- `Session` : PC et miroir mémoire, les trois historiques bornés (snapshots
  scalaires, historique de PC, historique d'états matériels complets), dernière
  frontière d'instruction, masque `KEYINPUT` et son maintien, compteurs de frames
  et d'instructions, fenêtre d'IRQ, lecture vidéo brute, écritures audio en
  attente, état du récepteur APU, dernière observation d'instruction, points
  d'arrêt et cycle courant ;
- la table des **snapshots nommés** du serveur : sa non-remise à zéro actuelle est
  un angle mort à corriger dans le cadre de cette évolution, sinon un snapshot
  d'une ROM précédente pourrait être restauré sur une autre ROM ;
- la machine attachée : l'ancienne `Cpu<MemoryMap>`, son bus, son ordonnanceur et
  son image ROM sont remplacés par une machine neuve ;
- les hooks hôtes : PPU et framebuffer RGB555, indice de scanline, reste de cycles,
  compteur de frames, miroir clavier de l'hôte et état de son adaptateur APU.

**Conséquence client :** après un chargement réussi, le client doit considérer
ses points d'arrêt, ses snapshots et ses observations comme invalides et les
recréer explicitement. Aucune valeur de l'ancienne session ne doit être réinjectée
par le serveur. La réponse de l'outil porte le seul résultat typé du chargement
(chargement réussi, taille de l'image) ; elle ne contient ni PC, ni cycle, ni verdict.

## 6. Designs comparés

### Design A — capacité hôte injectée dans la boucle

Un point d'entrée **additionnel** de la boucle stdio reçoit, outre l'hôte vidéo
déjà présent, une capacité de chargement détenue par le binaire. Cette capacité
expose une opération de lecture de ROM à partir d'une chaîne de chemin : la
politique d'autorisation et l'accès au système de fichiers restent dans
`gba-app`. Le point d'entrée existant délègue avec une capacité qui refuse, ce
qui préserve tous les appelants et tous les contrats actuels.

Côté serveur, l'outil `load_rom` n'existe que si la capacité est présente. Un
appel passe par le processeur JSON-RPC existant : la bibliothèque demande les
octets à la capacité hôte, appelle `charger_rom`, puis demande à l'hôte de
réinitialiser ses propres hooks avant d'envelopper la réponse avec le bon id. Le
hook vidéo peut recevoir une opération de remise à zéro **à implémentation par
défaut vide**, afin de ne pas casser les hôtes de test existants. C'est toujours
la bibliothèque qui possède l'enveloppe, le catalogue et les codes d'erreur.

### Design B — message protocolaire consommé par le binaire

La bibliothèque signalerait une « action hôte en attente » au lieu d'exécuter
l'outil, ou le binaire intercepterait lui-même `tools/call load_rom` avant de
confier la requête au serveur. Le binaire résoudrait le chemin, lirait les
octets, réinitialiserait ses hooks, appellerait `charger_rom` et produirait la
réponse.

### Comparaison

| Critère | A — callback hôte injectée | B — message consommé par le binaire |
| :--- | :--- | :--- |
| E/S fichier | Confinée à l'hôte ; la lib ne voit que des octets. | Confinée à l'hôte, mais le binaire doit aussi interpréter la requête. |
| Propriété du protocole | `handle` / `appel_outil_avec_video` restent l'unique source de l'enveloppe, des ids et des erreurs. | Risque de deux sources : id, `-32601` / `-32602` et format de contenu à reconstituer hors de la lib. |
| `stdout` | Inchangé : une seule écriture, par la boucle. | Risque d'écriture parasite si l'hôte répond de son côté. |
| Reset des hooks | Ordonné par la lib après succès ; ordre « validation → reset serveur → reset hôte → réponse » explicite. | L'hôte peut tout faire dans l'ordre, mais doit connaître l'état interne du serveur pour décider du succès. |
| Catalogue `tools/list` | Conditionné à la présence de la capacité, comme les outils de capture. | Même conditionnement à prévoir côté lib de toute façon ; double lecture du catalogue. |
| Testabilité | Testable avec un faux chargeur injecté, sans binaire ni système de fichiers. | Nécessite le binaire et un transport réel pour valider le comportement. |
| Compatibilité | Ajout d'un point d'entrée ; les signatures existantes restent intactes. | Interception à insérer dans une boucle déjà testée ; davantage de chemins à non-régresser. |
| Boucle critique | Généricité statique sur la capacité ; aucun `dyn`, aucun verrou. | Idem, mais avec un état d'attente supplémentaire à propager dans le traitement. |

### Recommandation

**Design A recommandé.** Il conserve la propriété du protocole dans la
bibliothèque, limite le binaire à son rôle déjà documenté de résolveur de
chemin, permet de tester le refus et le succès avec un chargeur factice, et
rend l'atomicité du reset plus facile à vérifier. Le design B n'apporte pas de
garantie supplémentaire : dès qu'on lui demande de ne pas réécrire l'enveloppe
JSON-RPC, il retombe sur un passage typé d'octets — c'est le design A. Le design B
n'est à envisager que si l'on refuse toute extension de la surface publique de
`gba-mcp`, auquel cas il devra respecter les mêmes critères de non-régression.

**Variante non retenue :** `load_rom` avec octets encodés dans `params`. Elle
court-circuite la politique de chemin de l'hôte, gonfle le contexte de l'agent et
n'apporte rien au besoin décrit, puisque `charger_rom(&[u8])` existe déjà.

## 7. Déroulé proposé (sans implémentation ici)

1. L'hôte démarre avec `--rom`, comme aujourd'hui : c'est l'image par défaut.
2. Un client appelle `tools/call load_rom` avec un chemin.
3. Si la capacité est absente : `-32601`, aucun effet.
4. Si la capacité est présente : l'hôte valide et résout le chemin selon sa
   politique, puis lit les octets. Sur refus ou erreur de lecture : erreur typée,
   session et hooks inchangés.
5. La bibliothèque appelle `charger_rom(&octets)`. Sur `RomError` : erreur typée,
   session et hooks inchangés.
6. Sur succès : reset complet du serveur (session, snapshots nommés, machine) et
   des hooks hôtes ; la réponse JSON-RPC est produite par la boucle avec l'id
   d'origine.
7. La session reste ouverte sur la nouvelle image jusqu'à la fermeture de
   `stdin`. Aucun nouvel `initialize` n'est émis par le serveur.

## 8. Critères de non-régression pour une future implémentation

Ces critères sont à porter par des contrats TDD séparés, rédigés par
`@qa-reviewer` avant tout code ; le présent document n'en modifie aucun.

- Le démarrage `--rom`, `run_io`, `run_io_avec_video`, `McpServer::handle` et
  `McpServer::charger_rom` gardent leur comportement et leur signature : sans
  capacité, `load_rom` est absent du catalogue et non exécutable.
- Le catalogue des autres outils, le motif `-32601` sans effet de bord, la
  conservation de l'id de transport et la séparation `stdout` / `stderr`
  restent inchangés.
- Aucune dépendance de `gba-mcp` vers le système de fichiers ni vers une crate
  d'entrée/sortie de ROM ; aucun chemin de ROM du dépôt codé en dur dans une
  bibliothèque (ADR-003).
- Refus hors permission, refus de symlink sortant de la racine, refus de fichier
  non régulier, refus d'extension non autorisée, refus de taille excessive et
  image invalide : **aucune** mutation de session ni de hooks dans chaque cas.
- Après succès : snapshots nommés, points d'arrêt, historiques ring, clavier,
  compteurs, observations, machine et hooks hôtes remis à zéro ; PC et cycle
  alignés sur l'amorçage de la nouvelle machine, sans valeur fabriquée.
- Aucun `Arc<Mutex<...>>`, aucun `dyn Bus`, aucune lecture d'horloge système,
  aucune génération aléatoire, aucune panique dans les crates ; le `Scheduler`
  reste la seule source de cadence.
- `./scripts/gate.sh` rejoué par l'orchestrateur, contrôle d'intégrité des
  branches, contrôle de périmètre, dérive doc, LEDGER `--check` sur les journaux
  archivés, `git diff --check`, formatage et Clippy : tous au vert ; sondes WIP
  inchangées.
- Aucune assertion de test modifiée, aucun `#[ignore]` ajouté, aucune valeur de
  verdict, de score, de PC ni ancre recopiée dans la documentation.

## 9. Portes et décisions à prendre

Ce document ne franchit aucune porte. Une décision d'implémentation devra
arbitrer, sous réserve de la porte humaine : le nom exact du point d'entrée
additionnel, la forme de la capacité hôte, la liste des options de ligne de
commande, la borne de taille d'image et le sort réservé aux snapshots nommés
(remise à zéro retenue ici). Un changement structurant confirmé donnerait lieu à
un ADR dédié ; il ne sera pas écrit dans un ADR existant à cette occasion.
