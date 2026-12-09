# ADR-014 : Environnement reproductible de mesure (W17)

- **Date :** 2026-12-09
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** aucun ; `gba-core` et les crates d'émulation restent
  inchangés. Outillage externe à la vague : trace mGBA instrumentée
  (`DEVKITARM`, sources épinglées), `pkg-config` et en-têtes ALSA de
  développement. Documentation de provisionnement en référence, sans
  modification de manifeste, de workflow ni de script.

## Contexte

L'ADR-013 retient la mesure différentielle instruction par instruction :
la trace de l'émulateur est `InstructionObservation`, la trace de référence
est produite **hors du dépôt** par instrumentation de mGBA à partir de
sources épinglées, et le résultat est une première divergence par rang,
jamais un écart agrégé ni un score. L'ADR-003 interdit de versionner les ROM
et de faire dépendre le harnais d'un téléchargement externe ; les suites de
référence restent locales, sous `GBA_REF_ROMS=1`. L'ADR-012 sépare un état
*consignable* d'un état *alimenté* par un chemin d'exécution : une mesure
n'ajoute ni cycle, ni observation fabriquée, ni savestate.

Deux chaînes d'outils dépassent le périmètre des crates. La trace
instrumentée exige une chaîne croisée ARM (`DEVKITARM`, `arm-none-eabi-gcc`)
et les sources mGBA épinglées. Le chemin audio natif exige `pkg-config`,
`alsa.pc`, les en-têtes et la bibliothèque de développement ALSA : les études
W13 et W14 ont montré que `cpal` échoue dans le script de build de
`alsa-sys` avant tout code Rust, et que le récepteur silencieux retenu en
W15 évite cette dépendance. Les verrous QA interdisent `cpal` dans les
manifestes ; aucune assertion de `tests/` n'est modifiable.

Un outil non sondé produit deux erreurs opposées : son absence est prise
pour une divergence matérielle, ou une installation locale non documentée
rend la mesure irreproductible ailleurs. Une mesure qui modifie un manifeste,
installe un paquet pendant une exécution de sous-agent ou conditionne le
verdict des suites matérielles à ces outils sort du contrat de l'ADR-013 et
de la porte humaine. Cette décision fixe la forme du provisionnement, la
sonde et le repli ; elle ne change aucune décision antérieure et n'annonce
aucun gain.

## Décision

### 1. L'outillage de mesure reste hors du dépôt et hors des contrats

| Besoin de mesure | Outil externe | Lieu d'exécution | Rapport avec le dépôt |
| :--- | :--- | :--- | :--- |
| Trace de référence (ADR-013) | chaîne croisée `DEVKITARM` et sources mGBA épinglées, instrumentées hors dépôt | poste ou étape CI dédiée, identifiant de source consigné | aucune ROM ni trace versionnée (ADR-003) ; aucun appel depuis `crates/*` |
| Chemin audio natif | `pkg-config` + en-têtes et lien de développement ALSA | image CI ou poste documenté, uniquement pour une compilation `cpal` | aucun manifeste ni `Cargo.lock` modifié ; verrous QA conservés |

Les deux chaînes sont des propriétés de l'environnement de mesure, pas des
contrats `gba-core`. Le bus reste la propriété du CPU avec généricité
statique `<B: Bus>`, le `Scheduler` reste l'unique horloge, et
`Bus::raw_read16` garde son rôle de lecture d'observation sans cycle. Les
benches de mesure du chemin hôte relèvent de la dépendance de développement
déjà déclarée et des cibles de benchmark existantes : cette décision n'en
ajoute aucune.

### 2. Provisionnement explicite et reproductible

Tout outil externe utilisé par une mesure possède une origine, une version
ou révision épinglée, une commande de provisionnement documentée et une
étape CI dédiée, distincte du garde-fou par défaut. L'image du runner n'est
jamais supposée pourvue : la présence s'établit par sonde, pas par
hypothèse. La forme de l'étape ALSA est consignée dans
`docs/roadmap/w14-cpal-provision.md` ; son inscription effective dans la CI
et toute modification de manifeste relèvent d'une porte humaine.

Aucun sous-agent n'installe de paquet, ne modifie `Cargo.toml`,
`Cargo.lock`, un manifeste de crate, un script de garde-fou ou un workflow.
La commande d'installation documentée est une spécification du
provisionnement, pas une action exécutée par la mesure. Chaque étape de
provisionnement consigne son état — outil présent ou absent, version,
identifiant de source — sans mêler cet état au résultat matériel.

### 3. Sonde de présence et repli silencieux

La sonde précède tout appel à l'outil. Son résultat est un état
d'environnement, jamais une observation au sens de l'ADR-012.

| Outil | Sonde | État en cas d'absence |
| :--- | :--- | :--- |
| `DEVKITARM` / `arm-none-eabi-gcc` | résolution du binaire puis `--version` | trace externe non produite ; état « outil absent » consigné, aucune divergence déduite |
| Sources mGBA épinglées | présence du répertoire et identifiant de révision de la source épinglée | aucune trace de référence fabriquée ; état « source absente » consigné |
| `pkg-config` / ALSA | résolution de `pkg-config`, `pkg-config --modversion alsa`, lecture de l'en-tête et résolution `pkg-config --libs alsa` | chemin audio silencieux conservé ; aucun périphérique ni paquet requis par la mesure |

Le repli silencieux est le récepteur audio déterministe déjà en place : en
l'absence de `pkg-config` ou d'ALSA, aucun backend natif n'est activé et
aucune erreur d'environnement n'est confondue avec une divergence matérielle.
Le rapport mentionne explicitement l'outil manquant et l'absence de mesure
correspondante. Un silence ne valide pas un comportement : il constate
l'absence de chaîne d'outillage et ne produit aucune valeur d'oracle, aucune
triplet de substitution et aucune lecture de la colonne `expected`.

### 4. Indépendance du verdict et invariants conservés

Le verdict de référence des suites matérielles est rejoué par l'orchestrateur
seul. Il ne dépend ni de `DEVKITARM`, ni de mGBA instrumenté, ni de la
présence d'ALSA, ni d'une installation locale : le garde-fou par défaut reste
hors ligne et aucun test n'y lit `roms/` à l'exécution (ADR-003). La mesure
externe n'entre dans aucun score, aucune ancre, aucun special-casing de suite,
de PC ou de touche. La table `1S+nI` et `tests/cpu_halt_irq.rs` restent
immuables ; la comparaison par rang de l'ADR-013 les utilise comme
contraintes déjà dérivées, pas comme valeurs ajustables.

Aucun garde-fou n'est assoupli pour accommoder l'outillage : zéro `.unwrap()`,
`.expect()`, `panic!`, `unsafe`, accès à l'horloge système ou tirage
aléatoire ajouté dans `crates/*`, aucun `dyn Bus`, aucun `Arc<Mutex<...>>`,
aucun cycle propre à la sonde. Un correctif de cycles issu d'une mesure
reste subordonné aux portes de l'ADR-013 : divergence réelle sourcée, preuve
RED sur cause matérielle, puis porte humaine dédiée. Les libellés et
décomptes des contrôles appartiennent aux scripts, jamais à cette décision.

## Conséquences

- **Avantages :** la mesure est reproductible par des outils identifiés et
  sondés ; une absence d'outil n'est plus interprétée comme une divergence,
  et une installation locale n'est plus une condition implicite du résultat ;
  la séparation entre provisionnement, observation et verdict est explicite.
- **Contraintes :** `@architect` porte la description du provisionnement et
  toute modification de CI sous porte humaine ; `@qa-reviewer` consigne
  l'état de l'outillage avec la première divergence structurée, sans
  présenter un repli comme une preuve matérielle ; les rôles `@dev-*` ne
  touchent ni aux paquets, ni aux manifestes ; l'orchestrateur garde la
  relecture du verdict et les portes humaines.
- **Inertie :** cette décision ne modifie ni ADR antérieure, ni signature,
  ni champ, ni test, ni script, ni manifeste, ni comportement observable.
  Elle n'annonce aucun gain et ne change ni les contrôles du dépôt ni le
  verdict de référence.

## Croisements

- [ADR-003 : ROMs de référence et bus mémoire](./003-roms-et-bus.md) —
  aucune ROM versionnée, aucune lecture de `roms/` à l'exécution, suites de
  référence locales ; cette décision ne modifie pas cette règle.
- [ADR-012 : observation matérielle consignable](./012-observation-materielle-consignable.md)
  — une sonde d'outillage n'est pas un chemin d'exécution et ne crée pas
  d'observation ; le vocabulaire consignable / alimenté est inchangé.
- [ADR-013 : mesure différentielle instruction par instruction](./013-mesure-differentielle-instruction.md)
  — la trace mGBA instrumentée reste externe, l'appariement reste par rang
  et la première divergence reste structurée ; seule la condition
  d'environnement de cette mesure est précisée ici.
- [ADR-015 : ticket de cycles conditionnel](./015-ticket-cycles-conditionnel.md)
  — la sonde et le provisionnement constatent l'environnement, ils
  n'autorisent aucun correctif : divergence structurée et porte humaine
  dédiée sont requises ; GBATEK et l'appariement par rang sont inchangés.
- [ADR-016 : modèle BIOS HLE](./016-modele-bios-hle.md) — une investigation
  distincte du BIOS HLE ne lève aucun verrou de provisionnement : outillage
  externe et repli silencieux restent des propriétés de l'environnement de
  mesure, sans changement de cycles ni de manifeste ; GBATEK, la sonde et la
  porte humaine de l'ADR-015 demeurent inchangés.
