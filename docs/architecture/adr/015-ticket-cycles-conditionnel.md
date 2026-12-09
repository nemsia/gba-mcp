# ADR-015 : Ouverture conditionnelle d'un ticket de cycles (W18)

- **Date :** 2026-12-09
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** aucun ; `gba-core`, `gba-cpu`, `gba-mem` et `tests/`
  restent inchangés. Artefacts hors dépôt : trace mGBA instrumentée, journal
  de contrat RED, décision de porte humaine.

## Contexte

L'ADR-013 retient la mesure différentielle instruction par instruction : la
trace de l'émulateur est `InstructionObservation`, la trace de référence est
produite hors dépôt par instrumentation de mGBA sur sources épinglées, et le
résultat est une première divergence par rang, jamais un écart agrégé ni un
score. L'ADR-014 précise l'environnement : outils sondés, provisionnement hors
dépôt, absence d'outil consignée sans en déduire une divergence. L'ADR-012
sépare un état *consignable* d'un état *alimenté* par un chemin d'exécution :
une mesure n'injecte ni cycle ni observation fabriquée. L'ADR-003 interdit de
versionner les ROM et de lire `roms/` à l'exécution des tests ; le verdict des
suites matérielles est rejoué par l'orchestrateur seul.

La vague W18 n'ouvre aucun ticket de cycles. Un écart agrégé ne localise pas
une cause matérielle : des erreurs de sens contraires se compensent, et un
total peu dégradé masque deux défauts distincts. La décision CP S2-17 interdit
tout ajustement empirique destiné à reconstituer un score ; les garde-fous
bloquent les définitions de calibration, les ancres connues et la suppression
d'assertions, sans remplacer l'audit humain. Un gate vert constate les
contrôles de code : il ne mesure pas la suite de référence
(`GBA_REF_ROMS=1`), n'établit aucune preuve de cycles et n'autorise aucun
correctif.

Cette décision pose la condition d'ouverture d'un ticket de cycles SIO :
quatre preuves cumulatives, puis une porte humaine dédiée avant tout code.
Elle n'ajoute ni cycle, ni signature, ni champ, ni test, ni valeur d'oracle,
ne modifie aucune décision antérieure et n'annonce aucun gain.

## Décision

### 1. Quatre preuves cumulatives, toutes requises

Aucune preuve ne se substitue à une autre. L'absence d'une seule preuve
interdit l'ouverture du ticket et l'écriture de tout code de cycles ; l'état
est consigné comme mesure incomplète, jamais comme divergence matérielle.

1. **Trace mGBA instrumentée reproductible ×2.** Deux rejeux intégraux de la
   même exécution produisent la même trace : même état sérialisable
   (ADR-001), même image ROM locale non versionnée (ADR-003), même séquence
   d'entrées, même frontière d'arrêt, même identifiant de source épinglée
   (ADR-014). La reproductibilité porte sur les champs de la divergence, pas
   sur un total ni sur une valeur de verdict. Un outil absent, une source non
   épinglée ou un rejeu divergent donne un état d'environnement ou une mesure
   invalide, jamais une cause matérielle.

2. **Première divergence structurée.** Le plus petit rang d'appariement où
   les traces diffèrent est qualifié par `rang`, par le triplet de
   l'émulateur (`pc_emulateur`, `mnemonique_emulateur`, `cycles_emulateur`) et
   par celui de la référence (`pc_reference`, `mnemonique_reference`,
   `cycles_reference`), conformément à l'ADR-013 §3. PC et mnémonique servent
   de contrôles d'alignement : un décalage d'alignement est une divergence,
   jamais un offset appliqué aux cycles. Les rangs supérieurs ne sont pas
   interprétés tant que la première divergence reste inexpliquée. Le résultat
   n'est ni somme d'écarts, ni compensateur, ni score.

3. **Cause matérielle localisée par source.** La divergence est rattachée à
   une entrée GBATEK ou à un fichier source épinglé décrivant le chemin
   exécuté : waitstate, fenêtre IRQ ou point d'entrée SIO. La colonne
   `expected` de `sio-timing.c`, une ancre de verdict, une constante de
   calage et tout special-casing de suite, de PC ou de touche sont exclus
   comme provenance. Sans cause sourcée, la mesure reste ouverte et aucun
   ticket n'est ouvert.

4. **Contrat QA RED.** Un contrat `#[ignore = "WIP"]` porte la cause
   matérielle identifiée. Sa preuve est un journal `--ignored --nocapture`
   (code 101) montrant l'échec sur cette cause, avec compilation intacte et
   fixture présente. Aucune assertion existante n'est modifiée ni supprimée ;
   aucun `#[ignore]` n'est ajouté hors WIP. Un échec de compilation, une
   fixture absente ou un échec sans rapport avec la cause ne constituent pas
   cette preuve.

### 2. Porte humaine dédiée

Les quatre preuves sont présentées ensemble avant toute décision d'ouverture.
La porte humaine est distincte de la validation et de la fusion des contrats
TDD sur `main`, ainsi que de la fusion finale en merge-commit : elle est
prise avant l'ouverture du ticket et avant tout code dans `crates/gba-cpu/`
ou `crates/gba-mem/`. L'orchestrateur porte cette porte ; aucun sous-agent ne
la franchit. Le brief prescriptif du ticket borne alors le crate, la branche,
les tests ciblés, les preuves exigées et le hors-objectif, avec un seul agent
écrivain par fichier. Un gate vert ne remplace pas cette décision humaine.

En cas d'échec identique répété trois fois, la règle d'escalade de
`docs/AGENTS.md` s'applique : arrêt des contournements, documentation du
symptôme exact et de l'hypothèse d'origine, escalade vers `@architect` pour
un contrat `gba-core` ou vers le Chef de Projet. Aucun quatrième contournement
n'est tenté et aucun calage n'est appliqué.

### 3. Invariants conservés

La table `1S+nI` et `tests/cpu_halt_irq.rs` restent immuables ; elles sont des
contraintes déjà dérivées, pas des valeurs ajustables. Le `Scheduler` reste
l'unique horloge (ADR-004), le dispatch reste statique `<B: Bus>`, sans
`dyn Bus` ni `Arc<Mutex<...>>`, et le sens de dépendance reste
`gba-cpu`/`gba-mem`/`gba-ppu`/`gba-apu`/`gba-mcp` → `gba-core`. Aucun
`.unwrap()`, `.expect()`, `panic!`, `unsafe`, accès à l'horloge système ni
tirage aléatoire n'est introduit dans `crates/*`.

Le verdict de référence reste indépendant de la mesure : l'orchestrateur le
rejoue seul, sans le recopier dans une assertion ni dans une prose, sans
offset plat, sans `+22`, sans ancre de score et sans special-casing de suite,
de PC ou de touche. Aucune valeur de `expected` n'alimente le modèle de
cycles. Les libellés et décomptes des contrôles appartiennent aux scripts,
jamais à cette décision.

### 4. État d'ouverture à la date de la décision

Aucun ticket de cycles n'est ouvert par cette décision. Celle-ci ne constate
aucune divergence, ne produit aucun contrat RED et n'autorise aucun code de
cycles : elle énonce uniquement la condition. Toute ouverture ultérieure est
subordonnée aux quatre preuves cumulatives puis à la porte humaine dédiée.

## Conséquences

- **Avantages :** l'ouverture d'un ticket de cycles est conditionnée à une
  cause matérielle sourcée et à une preuve de reproductibilité, au lieu d'un
  écart global ; les rôles restent séparés entre mesure, contrat QA, porte
  humaine et implémentation ; aucune reconstruction de score n'est admise.
- **Contraintes :** `@qa-reviewer` porte les deux rejeux, la première
  divergence structurée, la cause sourcée et le contrat RED ; l'orchestrateur
  porte le verdict indépendant et la porte humaine ; les rôles `@dev-*` ne
  touchent au modèle de cycles qu'après cette porte ; toute extension de
  `gba-core` relève d'une décision architecturale distincte sur `arch/*`.
- **Inertie :** cette décision ne modifie ni ADR antérieure, ni signature,
  ni champ, ni test, ni script, ni manifeste, ni comportement observable.
  Elle n'annonce aucun gain et ne change ni les contrôles du dépôt ni le
  verdict de référence.

## Croisements

- [ADR-003 : ROMs de référence et bus mémoire](./003-roms-et-bus.md) —
  aucune ROM versionnée, aucune lecture de `roms/` à l'exécution des tests ;
  cette décision ne modifie pas cette règle.
- [ADR-012 : observation matérielle consignable](./012-observation-materielle-consignable.md)
  — une trace de mesure n'est pas une observation fabriquée ni une
  consignation ; le vocabulaire consignable / alimenté est inchangé.
- [ADR-013 : mesure différentielle instruction par instruction](./013-mesure-differentielle-instruction.md)
  — appariement par rang, première divergence structurée et portes avant
  correctif restent en vigueur ; aucune décision de cette ADR n'est modifiée.
- [ADR-014 : environnement reproductible de mesure](./014-environnement-reproductible-de-mesure.md)
  — outillage hors dépôt, sondé et consigné ; une absence d'outil reste sans
  effet sur le verdict, et cette décision ne modifie pas la précédente.
- [ADR-016 : modèle BIOS HLE](./016-modele-bios-hle.md) — l'investigation
  distincte du BIOS HLE constate un écart structurel, sans cause matérielle
  sourcée ni contrat RED : elle ne crée aucun droit de correctif. Les quatre
  preuves cumulatives et la porte humaine dédiée restent requises, et cette
  décision n'est pas modifiée.
