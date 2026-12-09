# ADR-013 : Mesure différentielle instruction par instruction (W16)

- **Date :** 2026-12-09
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** `gba-cpu` (`InstructionObservation`, source de trace existante, inchangée), `gba-core` (contrats existants, inchangés), `tests/` (contrats RED de divergence), outillage externe à la vague (trace mGBA instrumentée, hors dépôt)

## Contexte

L'ADR-001 impose un contrat d'entrée unique, `Machine: Savestate`, et la
généricité statique sur `dyn` : toute relecture déterministe d'une exécution
part d'un état sérialisable et d'un seul vocabulaire. L'ADR-004 fait du
`Scheduler` du bus l'unique horloge : aucun canal d'observation n'a de cycle
propre et le temps n'avance que par les cycles déjà comptés par l'exécuteur.
L'ADR-003 interdit de versionner les ROM et de faire dépendre le harnais de
téléchargements externes.

Un verdict agrégé ne localise pas un déficit de cycles : des écarts de sens
contraires se compensent et un total peu dégradé peut masquer deux causes
matérielles distinctes. La vague W15 a levé le blocage de la mesure en livrant
`InstructionObservation` (`pc`, `mnemonic`, `cycles`), type `Copy` publié à
chaque pas par `Cpu::step_instruction` et relu par `Cpu::last_observation`.
Ce point d'observation est passif : il reporte un résultat déjà calculé, sans
modifier le calcul des cycles ni le `Scheduler`. L'ADR-012 distingue par
ailleurs un état *consignable* d'un état *alimenté* par un chemin
d'exécution ; la trace d'instructions appartient à la seconde catégorie.

L'ADR-008 a établi `Event::SioComplete` comme signal d'achèvement structuré,
sans donnée de transfert dans la variante ni ajustement du délai matériel.
L'ADR-009 a verrouillé le descripteur de fenêtre IRQ et la table `1S+nI`, et
son amendement a infirmé la facturation artificielle du chemin sans handler.
L'ADR-011 a réservé `Bus::raw_read16` à l'observation vidéo/audio sans cycle.
Ces décisions restent en vigueur : aucune d'elles n'autorise une mesure à
devenir un ajustement. La tentative antérieure d'offset plat a été rejetée
comme calage empirique (décision CP S2-17) ; la règle est donc de dériver le
comportement depuis GBATEK et les sources épinglées, puis de comparer les
chemins instruction par instruction.

Cette décision fixe la méthode d'investigation, la forme de son résultat et
les portes qui conditionnent tout correctif. Elle n'ajoute ni cycle, ni
signature, ni champ, ni test, ni valeur d'oracle.

## Décision

### 1. La trace émulateur est `InstructionObservation`

La source de vérité de la trace de l'émulateur est le triplet
`(pc, mnemonic, cycles)` déjà publié par `crates/gba-cpu` :

- `pc` : adresse de fetch de l'instruction, avant exécution ;
- `mnemonic` : mnémonique statique issu du décodeur pur, sans allocation ;
- `cycles` : cycles consommés par le pas, tels que retournés par l'exécuteur.

Aucun champ n'est ajouté à cette structure, au trait `Machine` ni au trait
`Bus`. `last_observation` reste un état transitoire exclu des instantanés
Time-Travel : la collecte d'une trace est une lecture au point d'observation,
pas une modification de savestate. La trace est produite par le chemin
d'exécution réel, au sens de l'ADR-012 §2 : elle n'est pas injectée par
sérialisation et ne crée pas d'observation là où aucun chemin matériel ne
s'est exécuté.

### 2. La trace de référence est externe et dérivée des sources épinglées

La trace de comparaison est produite **en dehors du dépôt**, par
instrumentation de mGBA à partir des sources épinglées pour la vague ; son
identifiant de source et sa provenance sont consignés dans le rapport de
mesure. Les cycles de référence sont dérivés du chemin d'exécution décrit par
ces sources et par GBATEK, y compris les waitstates et les points d'entrée
déjà documentés (ADR-008, ADR-009, ADR-011).

Sont exclus comme source de la mesure : la colonne `expected` de
`sio-timing.c`, tout score agrégé, toute ancre de verdict, toute constante de
calage, tout special-casing de suite, de PC ou de touche. Aucune ROM ni trace
instrumentée n'est versionnée, et aucun test du dépôt ne lit `roms/` à
l'exécution (ADR-003). `Bus::raw_read16` reste l'accesseur de lecture pure
réservé au rendu et à l'audio (ADR-011) : il n'est ni un oracle de cycles, ni
un point de production de la trace de référence.

### 3. Appariement et première divergence structurée

Les deux traces sont appariées sur une exécution déterministe : même état
sérialisable (ADR-001), même image ROM, même séquence d'entrées, même
frontière d'arrêt. L'appariement se fait par **rang d'instruction exécutée**,
avec PC et mnémonique comme contrôles d'alignement ; un décalage d'alignement
est une divergence à part entière, jamais un décalage d'offset appliqué aux
cycles.

Le résultat de la mesure est une **première divergence structurée**, c'est-à-dire
le plus petit rang où les deux observations diffèrent, qualifié par les champs
suivants :

| Champ | Contenu normatif |
| :--- | :--- |
| `rang` | Index de l'instruction dans l'appariement déterministe |
| `pc_emulateur` / `mnemonique_emulateur` / `cycles_emulateur` | Triplet `InstructionObservation` lu au pas correspondant |
| `pc_reference` / `mnemonique_reference` / `cycles_reference` | Triplet dérivé de la trace mGBA instrumentée et des sources épinglées |
| `cause_materielle` | Provenance GBATEK ou fichier source épinglé décrivant l'écart, sans valeur d'oracle |

Les divergences de rang supérieur ne sont pas interprétées tant que la
première n'est pas expliquée par une cause matérielle sourcée. Le résultat
n'est **jamais** un écart agrégé, une somme d'écarts, un score ni un
compensateur : deux erreurs de sens contraires ne s'annulent pas dans la
mesure. La table `1S+nI` et `tests/cpu_halt_irq.rs` restent immuables ; la
comparaison les utilise comme contraintes déjà dérivées, pas comme valeurs
ajustables. Le chemin IRQ sans handler reste décrit par l'amendement de
l'ADR-009, sans cycle facturé artificiellement.

### 4. Portes avant tout correctif de cycles

La mesure ne modifie aucun modèle de cycles. Toute correction issue d'une
divergence constatée est conditionnée, dans l'ordre, à :

1. une divergence instruction par instruction réelle, documentée avec sa
   cause matérielle sourcée et sa preuve de reproductibilité ;
2. un contrat RED `#[ignore = "WIP"]` échouant sur cette cause matérielle, avec
   journal `--ignored --nocapture` (code 101) portant la preuve, sans erreur de
   compilation ni fixture absente ; aucune assertion existante n'est modifiée ;
3. une porte humaine dédiée, distincte des portes de vague, prise avant tout
   code dans `crates/gba-cpu/` ou `crates/gba-mem/`.

L'ouverture d'un ticket SIO suit la même condition : elle n'a lieu que sur
divergence réelle démontrée, preuve RED et porte humaine acquises avant tout
code. En cas d'échec identique répété, la règle d'escalade de `docs/AGENTS.md`
s'applique : arrêt des contournements, documentation du symptôme et escalade
vers `@architect` pour un contrat `gba-core` ou vers le Chef de Projet.

Invariants conservés : le `Scheduler` reste l'unique horloge (ADR-004) ; le
dispatch reste statique `<B: Bus>`, sans `dyn Bus` ni `Arc<Mutex<...>>`
(ADR-001) ; aucun `.unwrap()`, `.expect()`, `panic!`, `unsafe`, accès à
l'horloge système ni tirage aléatoire n'est introduit dans `crates/*` ; aucun
`+22`, offset plat, ancre de score ni recopiage de verdict dans une assertion.
Les libellés et décomptes des contrôles appartiennent aux scripts, jamais à
cette décision.

## Conséquences

- **Avantages :** un déficit de cycles est localisé à une instruction et à une
  cause matérielle identifiable, au lieu d'être noyé dans un total ; la mesure
  est reproductible par l'état sérialisable et par des sources épinglées, hors
  ROM versionnée ; la séparation entre observation (ADR-011, ADR-012), signal
  (ADR-008) et fenêtre matérielle (ADR-009) est préservée.
- **Contraintes :** `@qa-reviewer` porte la trace de référence et la première
  divergence structurée ; `@dev-core` ne touche au modèle de cycles qu'après
  preuve RED et porte humaine dédiée ; l'orchestrateur garde la relecture du
  verdict de référence et les portes humaines. Toute extension de `gba-core`
  relève d'une décision architecturale distincte.
- **Inertie :** cette décision ne modifie ni ADR antérieure, ni signature, ni
  champ, ni test, ni script, ni comportement observable. Elle n'annonce aucun
  gain et ne change ni les contrôles du dépôt ni le verdict de référence.

## Croisements

- [ADR-001 : contrat d'entrée machine](./001-contrat-machine.md) — état
  sérialisable et généricité statique pour l'appariement déterministe.
- [ADR-003 : ROMs de référence et bus mémoire](./003-roms-et-bus.md) — aucune
  ROM versionnée, aucune lecture de `roms/` par les tests.
- [ADR-004 : propriété du `Scheduler`](./004-scheduler-open-bus-waitstates.md)
  — horloge unique, aucun cycle propre à l'observation.
- [ADR-008 : événement `SioComplete`](./008-evenement-sio-complete.md) —
  signal d'achèvement structuré, sans donnée ni ajustement dans le contrat.
- [ADR-009 : fenêtre d'IRQ matérielle](./009-fenetre-irq-halt.md) — table
  `1S+nI` immuable et chemin sans handler sans cycle facturé.
- [ADR-011 : accès mémoire PPU/APU](./011-acces-memoire-ppu-apu.md) —
  `raw_read16` reste une lecture d'observation sans cycle.
- [ADR-012 : observation matérielle consignable](./012-observation-materielle-consignable.md)
  — la trace d'instructions est produite par exécution et consignée hors
  savestate ; le texte de l'ADR-012 est inchangé.
- [ADR-014 : environnement reproductible de mesure](./014-environnement-reproductible-de-mesure.md)
  — outillage de mesure externe, provisionné de façon reproductible ; GBATEK
  reste la source de vérité matérielle et l'appariement par rang
  d'instruction est inchangé.
- [ADR-015 : ticket de cycles conditionnel](./015-ticket-cycles-conditionnel.md)
  — la mesure ne suffit pas : une divergence structurée documentée et une
  porte humaine dédiée sont requises avant tout correctif. GBATEK reste la
  source de vérité matérielle et l'appariement par rang est inchangé.
