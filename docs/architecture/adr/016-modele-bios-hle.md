# ADR-016 : Modèle BIOS HLE et divergence `unclassified` du `swi 0x20000` (W19)

- **Date :** 2026-12-09
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** aucun ; `gba-core`, `gba-cpu`, `gba-mem`, `gba-ppu`,
  `gba-apu`, `tests/`, scripts, manifestes, CI et verdict restent inchangés.
  Artefacts hors dépôt : rapport de mesure instrumentée, traces reproductibles,
  décision de porte humaine.

## Contexte

L'ADR-013 retient la mesure différentielle instruction par instruction : la
trace de l'émulateur est `InstructionObservation`, la trace de référence est
produite hors dépôt par instrumentation de mGBA sur sources épinglées, et le
résultat est une première divergence par rang, jamais un écart agrégé ni un
score. L'ADR-014 fixe le provisionnement et la sonde de cette mesure. L'ADR-015
subordonne tout ticket de cycles à quatre preuves cumulatives puis à une porte
humaine dédiée. L'ADR-001 verrouille le contrat `Machine: Savestate` et la
généricité statique sur `dyn` ; l'ADR-003 interdit de versionner les ROM, de lire
`roms/` à l'exécution des tests et de recopier le verdict. Aucune de ces
décisions n'est modifiée ici.

La mesure instrumentée de W18, appariée par rang, donne une première divergence
au rang 14 : `swi` à `0x03000264`, 131 206 cycles côté émulateur contre 3 côté
mGBA, identique sur les deux exécutions. Les rangs antérieurs coïncident en PC,
en mnémonique et en cycles. Au rang suivant, la référence poursuit dans le
vecteur BIOS `0x00000008` puis dans la routine `0x00000140…`, tandis que
l'émulateur reprend en IWRAM à `0x03000268`.

Cette divergence est classée `unclassified` au sens de l'ADR-015 : elle constate
un écart reproductible, elle n'établit aucune cause matérielle localisée par
GBATEK ni par un fichier source épinglé décrivant le chemin exécuté. L'écart est
structurel. L'émulateur remplace le `swi 0x20000` (`Halt`, SWI 0x02) par un
fast-forward en une instruction, cadencé par le `Scheduler` jusqu'à
`wake_pending`, avec une fenêtre IRQ imbriquée décrite par `IrqWindow`
(ADR-009) ; mGBA interprète le BIOS, entre par le vecteur `08h` et exécute la
routine. Les deux traces comparent ainsi deux programmes machine différents au
même rang, et non le coût d'une instruction ARM7TDMI isolée. L'écart brut de
cycles ne désigne ni un waitstate erroné, ni une échéance SIO erronée, ni une
faute de décodage.

Un ajustement destiné à résorber cet écart par un offset plat, une ancre de
score ou un calage sur la suite, le PC ou une touche est exclu par la décision CP
S2-17 et par l'ADR-015. La classification `unclassified` interdit l'ouverture
d'un ticket de cycles ; elle n'interdit pas l'investigation de la cause.

Cette décision ouvre une investigation distincte du modèle BIOS HLE, sans ticket
de cycles. Elle n'ajoute ni cycle, ni trait, ni signature, ni champ, ni test, ni
valeur d'oracle, ne modifie aucune décision antérieure et n'annonce aucun gain.

## Décision

### 1. Statut de la divergence

Le rang 14 est une **première divergence structurée** au sens de l'ADR-013 §3 :
`rang`, triplet de l'émulateur (`pc_emulateur`, `mnemonique_emulateur`,
`cycles_emulateur`) et triplet de la référence (`pc_reference`,
`mnemonique_reference`, `cycles_reference`). Sa classification reste
`unclassified` au sens de l'ADR-015 : ni cause matérielle sourcée, ni contrat QA
RED portant cette cause. Les rangs supérieurs ne sont pas interprétés ; l'écart
n'est ni sommé ni compensé ni converti en verdict.

L'écart structurel entre le BIOS HLE de `gba-cpu`/`gba-mem` et le BIOS
interprété de mGBA est une qualification de la divergence, constatée par la
continuation des deux traces après le rang 14. Cette qualification ne fournit
ni la troisième preuve de l'ADR-015 ni la quatrième : elle n'autorise aucun code
de cycles et ne départage pas les deux modèles sur le plan matériel. GBATEK
reste la source de vérité matérielle.

### 2. Investigation distincte, sans ticket de cycles

L'investigation porte sur le chemin exécuté du `swi 0x20000` : le fast-forward
`Halt` de `gba-cpu` (`exec_swi`, `tick_during_instruction`, `wake_pending`), la
fenêtre IRQ imbriquée et le descripteur `IrqWindow` de `gba-mem`, face au chemin
décrit par les sources mGBA épinglées (`GBASwi16`, vecteur `08h`, `hle-bios.s`,
`GBATestIRQ`) et par GBATEK. Son objet est une cause matérielle sourcée décrivant
ce chemin, puis un contrat RED portant cette cause ; elle ne modifie aucun modèle
de cycles.

Sont hors objet : tout ticket de cycles, tout correctif de cycles, tout calage
ou offset, la table `1S+nI`, `tests/cpu_halt_irq.rs`, le verdict de référence, la
colonne `expected`, un `+22`, une ancre de score et tout special-casing de suite,
de PC ou de touche. Aucune lecture de `roms/` n'a lieu à l'exécution des tests
(ADR-003). Les artefacts de mesure et le rapport restent hors dépôt ; aucun
fichier de `crates/*`, de `tests/`, de scripts, de manifeste ni de CI n'est touché
par l'investigation. Un contrat `#[ignore = "WIP"]` éventuel relève du périmètre
de `@qa-reviewer`, avec un seul écrivain par fichier.

Le contrat `Machine: Savestate` (ADR-001), le trait `Bus`, le `Scheduler` tenant
l'unique horloge (ADR-004) et le dispatch statique `<B: Bus>` restent en place,
sans `dyn Bus` ni `Arc<Mutex<...>>`. Aucune extension de `gba-core` ne découle de
cette décision : elle relève d'une décision architecturale distincte sur `arch/*`.

### 3. Quatre preuves cumulatives et porte humaine dédiée

Les quatre preuves de l'ADR-015 §1 sont toutes requises ; aucune ne se
substitue à une autre. Leur état à la date de cette décision est le suivant.

1. **Trace mGBA instrumentée reproductible.** Présente : deux rejeux intégraux
   de la même exécution produisent des traces octet pour octet identiques, avec
   image ROM locale non versionnée, même séquence d'entrées, même frontière
   d'arrêt et identifiant de source épinglée consigné (ADR-014). Un outil absent
   ou un rejeu divergent reste un état d'environnement ou une mesure invalide.
2. **Première divergence structurée.** Présente : le plus petit rang où les
   traces diffèrent est qualifié par le rang et par les deux triplets de
   l'ADR-013 §3. PC et mnémonique sont des contrôles d'alignement, jamais un
   décalage appliqué aux cycles.
3. **Cause matérielle localisée par source.** Absente : la qualification
   structurelle n'est ni une entrée GBATEK ni un fichier source épinglé
   localisant le chemin exécuté. La mesure reste ouverte et aucun ticket n'est
   ouvert.
4. **Contrat QA RED.** Absent : aucun contrat `#[ignore = "WIP"]` portant cette
   cause ni journal `--ignored --nocapture` (code 101) correspondant n'existe.
   Aucune assertion existante n'est modifiée et aucun `#[ignore]` n'est ajouté
   hors WIP.

L'absence des preuves 3 et 4 maintient le NO-GO pour un ticket de cycles : aucun
cycle n'est modifié, aucun calage n'est appliqué et aucun code n'est écrit dans
`crates/gba-cpu/` ou `crates/gba-mem/`. Si l'investigation ne produit pas de
cause sourcée, l'écart reste une dette documentée, sans correctif.

La porte humaine dédiée est distincte de la validation et de la fusion des
contrats TDD sur `main` et de la fusion finale en merge-commit. L'orchestrateur
la porte avant l'ouverture d'un ticket et avant tout code dans `crates/gba-cpu/`
ou `crates/gba-mem/` ; aucun sous-agent ne la franchit et un gate vert ne la
remplace pas. En cas d'échec identique répété trois fois, la règle d'escalade de
`docs/AGENTS.md` s'applique : arrêt des contournements, documentation du
symptôme exact et de l'hypothèse d'origine, escalade vers `@architect` pour un
contrat `gba-core` ou vers le Chef de Projet. Aucun quatrième contournement ni
calage n'est admis.

Cette décision s'arrête avant la porte humaine : elle ne pousse pas, n'ouvre pas
de PR et ne fusionne pas.

### 4. Invariants conservés

La table `1S+nI` et `tests/cpu_halt_irq.rs` restent immuables ; elles sont des
contraintes déjà dérivées, pas des valeurs ajustables. Le verdict de référence
reste rejoué par l'orchestrateur seul, sans recopiage dans une assertion ni dans
une prose, sans offset plat, sans `+22`, sans ancre de score et sans
special-casing de suite, de PC ou de touche. Aucune valeur de `expected`
n'alimente le modèle de cycles. Les libellés et décomptes des contrôles
appartiennent aux scripts, jamais à cette décision.

Aucun `.unwrap()`, `.expect()`, `panic!`, `unsafe`, accès à l'horloge système ni
tirage aléatoire n'est introduit dans `crates/*`. La source de vérité matérielle
reste GBATEK, et les décisions des ADR-001, ADR-003, ADR-013 et ADR-015 sont
inchangées.

## État factuel postérieur à la décision (réévaluation W30)

Les sections précédentes décrivent l'état à la date de l'ADR : divergence
structurée classée `unclassified` et investigation sans droit de correctif.
Cette section consigne une mesure postérieure sans réécrire la décision, sans
modifier le statut **Accepté** et sans ouvrir de ticket de cycles.

Après la fusion de PR #191, le rejeu W30 qualifie la cause au sens des quatre
critères cumulatifs de l'ADR-017 : rubrique GBATEK précise (`Halt`, retour
d'IRQ et épilogue BIOS), fichier source épinglé avec ligne décrivant le chemin
exécuté, appariement instruction par instruction reproductible ×2, et absence
de calage, d'offset, d'ancre ou de valeur d'oracle. La cause est localisée au
retour d'IRQ dans la routine BIOS `Halt`, facturé en agrégé par le modèle HLE ;
elle n'est ni un waitstate, ni une échéance SIO, ni une faute de décodage.

Deux réserves explicites accompagnent cette qualification :

- l'artefact W18 original est perdu ; la fenêtre mesurée a été reconstruite
  depuis `roms/suite.gba`, sans rejeu bit à bit identique à l'artefact perdu ni
  rapprochement numérique avec ce dernier ;
- l'instrumentation étiquette différemment la même opération aux rangs 12 et
  13 (`STRH` côté référence, `str` côté émulateur) ; PC et cycles coïncident,
  et aucun décalage n'est appliqué.

Au rang 14 de cette fenêtre reconstruite, la référence mesure 3 cycles tandis
que l'émulateur mesure 625 cycles après #191, contre 607 avant #191. Ces valeurs
sont des observations de la même entrée reconstruite ; elles ne constituent ni
une cible, ni une ancre, ni un résultat à atteindre.

Le résidu structurel — une observation agrégée face aux instructions de BIOS
interprétées — demeure. La situation est donc celle d'une **cause qualifiée,
arbitrage en attente** : aucun ticket de cycles n'est ouvert, aucune porte
humaine dédiée n'est franchie, aucun NO-GO n'est levé et aucun correctif ni
cycle nouveau n'est proposé. Le statut de la présente ADR et les critères de
l'ADR-015 restent inchangés.

## Conséquences

- **Avantages :** l'écart reproductible est distingué de la cause matérielle ;
  l'investigation est cadrée sur le chemin du BIOS sans exposer le modèle de
  cycles à un calage ; la porte garde séparés mesure, contrat QA, décision
  humaine et implémentation.
- **Contraintes :** `@qa-reviewer` porte la trace, la qualification par rang et
  le contrat RED éventuel ; `@dev-core` n'écrit aucun cycle avant la porte
  dédiée ; `@architect` porte cette décision et toute évolution de `gba-core`
  par une décision distincte ; l'orchestrateur garde le verdict et la porte
  humaine.
- **Inertie :** cette décision ne modifie ni ADR antérieure, ni signature, ni
  champ, ni test, ni script, ni manifeste, ni comportement observable. Elle
  n'annonce aucun gain et ne change ni les contrôles du dépôt ni le verdict de
  référence.
- **Qualification :** la qualification d'une cause matérielle éventuelle relève
  de l'ADR-017 ; cette décision ne la devance pas.

## Croisements

- [ADR-001 : contrat d'entrée machine](./001-contrat-machine.md) — état
  sérialisable et généricité statique ; le contrat `Machine` est inchangé.
- [ADR-003 : ROMs de référence et bus mémoire](./003-roms-et-bus.md) — aucune ROM
  versionnée, aucune lecture de `roms/` à l'exécution, verdict rejoué par
  l'orchestrateur ; cette règle est inchangée.
- [ADR-004 : propriété du `Scheduler`](./004-scheduler-open-bus-waitstates.md)
  — l'horloge reste unique et le fast-forward `Halt` ne crée pas de cycle propre
  à l'observation.
- [ADR-009 : fenêtre d'IRQ matérielle](./009-fenetre-irq-halt.md) — table `1S+nI`
  immuable et descripteur `IrqWindow` inchangés.
- [ADR-012 : observation matérielle consignable](./012-observation-materielle-consignable.md)
  — la trace de mesure n'injecte ni observation ni cycle ; le vocabulaire
  consignable / alimenté est inchangé.
- [ADR-013 : mesure différentielle instruction par instruction](./013-mesure-differentielle-instruction.md)
  — appariement par rang et première divergence structurée conservés ; aucune
  décision de cette ADR n'est modifiée.
- [ADR-014 : environnement reproductible de mesure](./014-environnement-reproductible-de-mesure.md)
  — sources épinglées et outillage hors dépôt ; la sonde constate
  l'environnement sans produire de cause matérielle.
- [ADR-015 : ticket de cycles conditionnel](./015-ticket-cycles-conditionnel.md)
  — quatre preuves cumulatives et porte humaine dédiée conservées ; la mesure
  n'ouvre aucun ticket et cette décision ne modifie pas la précédente.
- [ADR-017 : qualification de la cause matérielle](./017-qualification-cause-materielle.md)
  — la qualification d'une cause matérielle éventuelle relève de cette décision
  distincte, sans effet sur la présente décision.
