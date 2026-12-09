# ADR-017 : Qualification d'une cause matérielle sourcée (W20)

- **Date :** 2026-12-09
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** aucun ; `gba-core`, `gba-cpu`, `gba-mem`, `gba-ppu`,
  `gba-apu`, `tests/`, scripts, manifestes, CI et verdict restent inchangés.
  Artefacts hors dépôt : rubrique GBATEK identifiée, référence de source
  épinglée, journaux de rejeu et de contrat RED, décision de porte humaine.

## Contexte

L'ADR-013 retient la mesure différentielle instruction par instruction : la
trace de l'émulateur est `InstructionObservation`, la trace de référence est
produite hors dépôt par instrumentation de mGBA sur sources épinglées, et le
résultat est une première divergence par rang, jamais un écart agrégé ni un
score. L'ADR-014 fixe le provisionnement et la sonde de cette mesure : un outil
absent ou une source non épinglée est un état d'environnement consigné, jamais
une cause matérielle. L'ADR-015 subordonne l'ouverture d'un ticket de cycles à
quatre preuves cumulatives, puis à une porte humaine dédiée prise avant tout
code. L'ADR-001 verrouille le contrat `Machine: Savestate` et la généricité
statique sur `dyn` ; l'ADR-003 interdit de versionner les ROM, de lire `roms/`
à l'exécution des tests et de recopier le verdict. Aucune de ces décisions
n'est modifiée ici.

L'ADR-016 constate un écart structurel entre deux chemins d'exécution
comparés, le classe `unclassified` et ouvre une investigation distincte sans
ticket de cycles. Elle établit qu'une divergence reproductible, même qualifiée
sur le plan structurel, n'est pas encore une cause matérielle localisée.
Entre la constatation d'une divergence et l'ouverture d'un ticket subsiste
une étape non formalisée : la qualification de la cause elle-même. Sans barre
explicite, une explication plausible, une ressemblance avec un comportement
connu ou une corrélation avec un résultat agrégé peut être prise pour une
cause sourcée, puis servir de fondement à un correctif. La décision CP S2-17
interdit tout ajustement empirique destiné à reconstituer un score ; les
garde-fous bloquent les définitions de calibration, les ancres connues et la
suppression d'assertions, sans remplacer l'audit humain.

Cette décision énonce uniquement la forme de la preuve qui qualifie une cause
matérielle sourcée, le contrat QA qui la porte, la porte humaine qui la suit
et le classement par défaut lorsqu'elle fait défaut. Elle n'annonce aucune
cause, n'ouvre aucun ticket, ne suggère aucun correctif, n'annonce aucun gain
et n'ajoute ni cycle, ni signature, ni champ, ni test, ni valeur d'oracle.
GBATEK reste la source de vérité matérielle.

## Décision

### 1. Critères cumulatifs de qualification d'une cause

Une cause matérielle n'est dite **sourcée et qualifiée** que lorsque les
quatre critères ci-dessous sont réunis sur la même investigation. Aucun ne se
substitue à un autre ; leur énoncé décrit la forme d'une preuve à produire,
il ne désigne aucune cause.

1. **Rubrique GBATEK précise.** Le comportement matériel invoqué est décrit
   par une rubrique GBATEK précise, identifiée de la spécification GBATEK, pas par une
   famille de comportements, une intuition ni une déduction à partir d'un
   résultat observé. Une rubrique invoquée sans énoncer le comportement
   qu'elle établit ne qualifie rien. GBATEK reste la source de vérité
   matérielle ; aucun autre document ne la remplace sur ce point.
2. **Fichier source épinglé avec ligne décrivant le chemin exécuté.** Une
   référence de source épinglée, un fichier et une ligne des sources utilisées
   pour la mesure (ADR-014) décrivent le chemin réellement exécuté par le
   programme comparé. La référence porte sur un chemin d'exécution, pas sur
   un point d'entrée supposé ni sur un comportement analogue. Un identifiant
   de source absent, non épinglé ou sans ligne correspondante laisse la
   cause non qualifiée.
3. **L'appariement instruction par instruction reproductible.** La mesure est
   appariée par rang d'instruction exécutée (ADR-013) sur une exécution
   déterministe : même état sérialisable, même image ROM locale non
   versionnée, même séquence d'entrées, même frontière d'arrêt. Deux rejeux
   intégraux de cette exécution produisent des appariements identiques et la
   même première divergence structurée. PC et mnémonique sont des contrôles
   d'alignement, jamais des valeurs à décaler. Un rejeu divergent, une
   mesure incomplète ou un appariement non reproductible ne qualifient aucune
   cause.
4. **Absence de calage, d'offset et d'ancre.** La provenance de la cause ne
   contient aucun ajustement empirique, aucun offset plat, aucune ancre de
   score, aucune valeur d'oracle, aucune colonne `expected` de harnais, aucun
   recopiage de verdict et aucun special-casing de suite, de PC ou de touche.
   Ces éléments ne constituent pas une source matérielle : ils décrivent un
   résultat à atteindre, pas un chemin exécuté. Leur présence invalide la
   qualification même si les trois autres critères sont réunis.

Ces critères ne produisent aucun droit de correctif. Ils qualifient une cause
et rien d'autre : la quatrième preuve de l'ADR-015, le contrat QA RED, reste
requise séparément, puis la porte humaine dédiée. Aucune cause n'est annoncée
par cette décision, aucune valeur de cycles, d'adresse, de score, de verdict
ni de contrôle n'est attachée à ces critères.

### 2. Contrat QA RED portant cette cause

La cause qualifiée est portée par un contrat `#[ignore = "WIP"]` dans
`tests/`, sous la responsabilité de `@qa-reviewer`, seul écrivain du fichier.
Le contrat désigne la cause par sa rubrique GBATEK et sa référence de source
épinglée, jamais par un écart agrégé, une adresse ni une valeur attendue.
Aucune assertion existante n'est modifiée ni supprimée, et aucun `#[ignore]`
n'est ajouté hors WIP.

La preuve est un journal `--ignored --nocapture` (code 101) montrant l'échec
sur cette cause, avec compilation intacte et fixture présente. Un échec de
compilation, une fixture absente ou un échec sans rapport avec la cause
qualifiée ne constituent pas cette preuve. Aucune ROM n'est lue à l'exécution
du test (ADR-003), et aucune valeur du verdict de référence n'entre dans le
contrat : l'orchestrateur rejoue ce verdict seul. Le contrat reste WIP jusqu'à
la porte humaine dédiée ; cette décision ne retire aucun `#[ignore]`.

### 3. Porte humaine dédiée, avant tout ticket et tout code

La qualification et le contrat RED sont présentés à la porte humaine avec
les deux autres preuves de l'ADR-015, toutes réunies en un seul dossier.
Cette porte est distincte de la validation et de la fusion des contrats TDD
sur `main`, ainsi que de la fusion finale en merge-commit. L'orchestrateur la
porte avant l'ouverture d'un ticket et avant tout code dans
`crates/gba-cpu/` ou `crates/gba-mem/` ; aucun sous-agent ne la franchit, et
un gate vert ne la remplace pas. La qualification d'une cause n'ouvre donc
aucun ticket par elle-même.

Après cette porte uniquement, le ticket reçoit un brief prescriptif qui borne
le crate, la branche, les tests ciblés, les preuves exigées et le
hors-objectif, avec un seul agent écrivain par fichier et les contraintes de
vague de l'ADR-006. En cas d'échec identique répété, la règle d'escalade de
`docs/AGENTS.md` s'applique : arrêt des contournements, documentation du
symptôme exact et de l'hypothèse d'origine, escalade vers `@architect` pour
un contrat `gba-core` ou vers le Chef de Projet. Aucun contournement
supplémentaire ni calage n'est admis. Cette décision s'arrête avant la porte :
elle ne pousse pas, n'ouvre pas de PR et ne fusionne pas.

### 4. Défaut : cause non localisée

Si un seul critère de qualification fait défaut, la divergence reste classée
`unclassified` au sens de l'ADR-015 et fait l'objet d'une dette documentée.
Aucun correctif n'est proposé, aucun ticket n'est ouvert et aucun code
n'est écrit dans `crates/gba-cpu/` ou `crates/gba-mem/`. Une divergence
structurelle, un écart agrégé, un alignement non expliqué ou une
ressemblance avec un comportement connu ne changent pas ce classement.
L'investigation peut se poursuivre : elle ne crée aucun droit de correctif
tant que la cause n'est pas qualifiée au sens de cette décision.

### 5. Invariants conservés

Le contrat `Machine: Savestate` (ADR-001), le trait `Bus`, le `Scheduler`
comme unique horloge (ADR-004) et le dispatch statique `<B: Bus>` restent en
place, sans `dyn Bus` ni `Arc<Mutex<...>>`. La table `1S+nI` reste immuable
(ADR-009) : elle est une contrainte déjà dérivée, pas une valeur ajustable.
Le verdict de référence est rejoué par l'orchestrateur seul, sans recopiage
dans une assertion ni dans une prose, et il ne dépend d'aucune qualification
de cause. Aucun `.unwrap()`, `.expect()`, `panic!`, `unsafe`, accès à
l'horloge système ni tirage aléatoire n'est introduit dans `crates/*`. Aucune
extension de `gba-core` ne découle de cette décision : elle relève d'une
décision architecturale distincte sur `arch/*`. Les libellés et décomptes des
contrôles appartiennent aux scripts, jamais à cette décision.

## Conséquences

- **Avantages :** la frontière entre divergence constatée et cause matérielle
  sourcée est explicite et vérifiable ; ni un écart structurel ni une
  corrélation avec un résultat agrégé ne peuvent être pris pour une cause ;
  la mesure, le contrat QA, la porte humaine et l'implémentation restent
  séparés.
- **Contraintes :** `@qa-reviewer` porte les rejeux, la qualification par
  rubrique GBATEK et source épinglée, ainsi que le contrat RED ;
  l'orchestrateur porte le verdict indépendant et la porte humaine dédiée ;
  `@dev-core` n'écrit aucun code de cycles avant cette porte ; `@architect`
  porte cette décision et toute évolution de `gba-core` par une décision
  distincte.
- **Inertie :** cette décision ne modifie ni ADR antérieure, ni signature,
  ni champ, ni test, ni script, ni manifeste, ni comportement observable.
  Elle n'annonce ni cause ni gain et ne change ni les contrôles du dépôt ni
  le verdict de référence. La mesure L3 relève de l'ADR-018 ; cette décision
  ne la définit pas.

## Croisements

- [ADR-001 : contrat d'entrée machine](./001-contrat-machine.md) — état
  sérialisable et généricité statique conservés ; le contrat `Machine` est
  inchangé.
- [ADR-003 : ROMs de référence et bus mémoire](./003-roms-et-bus.md) — aucune
  ROM versionnée, aucune lecture de `roms/` à l'exécution, verdict rejoué par
  l'orchestrateur ; cette règle est inchangée.
- [ADR-004 : propriété du `Scheduler`](./004-scheduler-open-bus-waitstates.md)
  — horloge unique et aucun cycle propre à l'observation ; cette décision
  n'introduit aucun chemin de mesure cadencé à part.
- [ADR-009 : fenêtre d'IRQ matérielle](./009-fenetre-irq-halt.md) — table
  `1S+nI` immuable ; aucune qualification ne la rend ajustable.
- [ADR-013 : mesure différentielle instruction par instruction](./013-mesure-differentielle-instruction.md)
  — appariement par rang et première divergence structurée conservés ; la
  qualification porte sur la provenance de la cause, pas sur un total.
- [ADR-014 : environnement reproductible de mesure](./014-environnement-reproductible-de-mesure.md)
  — sources épinglées et outillage hors dépôt ; la sonde constate
  l'environnement et ne qualifie aucune cause.
- [ADR-015 : ticket de cycles conditionnel](./015-ticket-cycles-conditionnel.md)
  — quatre preuves cumulatives et porte humaine dédiée conservées ; la
  qualification ne les remplace pas et n'ouvre aucun ticket.
- [ADR-016 : modèle BIOS HLE](./016-modele-bios-hle.md) — l'écart structurel
  constaté reste `unclassified` ; l'investigation distincte porte sur la
  qualification d'une cause sourcée, sans correctif ni annonce de cause.
- [ADR-018 : appariement des événements matériels](./018-appariement-evenements-materiels.md)
  — la mesure L3 relève de cette décision distincte.
