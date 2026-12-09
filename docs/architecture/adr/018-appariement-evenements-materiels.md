# ADR-018 : Appariement par événements matériels datés (W21)

- **Date :** 2026-12-10
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** aucun ; `gba-core`, `gba-cpu`, `gba-mem`, `gba-ppu`,
  `gba-apu`, `tests/`, scripts, manifestes, CI et verdict restent inchangés.
  Artefacts hors dépôt : protocole d'instrumentation de niveau L3, journaux de
  rejeu, contrat QA RED et décision de porte humaine.

## Contexte

L'ADR-013 retient la mesure différentielle instruction par instruction : la
trace de l'émulateur est `InstructionObservation`, la trace de référence est
produite hors dépôt par instrumentation de mGBA sur une source épinglée, et le
résultat est une première divergence par rang, jamais un écart agrégé. L'ADR-014
fixe le provisionnement et la sonde de cette mesure ; l'ADR-015 subordonne tout
ticket de cycles à quatre preuves cumulatives puis à une porte humaine dédiée.
L'ADR-016 constate l'écart structurel entre le BIOS HLE de l'émulateur et le BIOS
interprété de mGBA et le classe `unclassified`. L'ADR-017 définit la forme de
preuve qui qualifie une cause matérielle sourcée. Aucune de ces décisions n'est
modifiée ici ; GBATEK reste la source de vérité matérielle.

W20 a rejoué les niveaux L1 et L2 deux fois sur la même exécution déterministe.
Quatre frontières ont pu être appariées, tandis que l'entrée du vecteur `08h` et
l'écriture `HALTCNT` sont restées non appariables : le chemin HLE n'émet ni
instruction BIOS ni écriture de ce registre, et la trace canonique n'échantillonne
pas la boucle BIOS. Le décorateur de journalisation passif a été prouvé sans
effet matériel, la trace sous décorateur étant identique à la trace sur bus nu.
L'appariement par rang a néanmoins couplé deux programmes machines différents :
le champ `cycles_cumulative` de la référence ne peut servir ni d'horloge ni de
clé, et aucune recherche de décalage ne peut transformer cette différence de
granularité en preuve. Une divergence reproductible n'est pas pour autant une
cause matérielle localisée.

Il manque un niveau d'appariement qui compare les deux chemins sur ce qui est
commun, sans fabriquer d'instruction, sans inventer de cycle et sans imposer de
valeur : un événement matériel daté, reconnu des deux côtés. Cette décision
énonce l'identité de cet événement, la règle d'appariement et les conditions de
validité du rejeu. Elle n'annonce aucune cause, n'impose aucun cycle ni PC,
n'introduit aucun score, aucune ancre, aucun offset ni gain et ne suggère aucun
correctif.

## Décision

### 1. Identité d'événement partagée

L'unité d'appariement du niveau L3 est un **événement matériel daté** portant
une identité partagée, reconnue des deux côtés sans instruction fabriquée. Les
identités retenues sont : l'écriture `0x04000301`, la levée `IF`, l'entrée du
vecteur `08h`, l'entrée IRQ du vecteur `18h`, le retour `movs pc, lr` et le
retour applicatif. Chaque identité est journalisée sur les deux chemins : côté
émulateur, au point où le chemin HLE exécute réellement l'écriture, la levée, la
distribution ou le retour ; côté référence, au point où l'instrumentation
l'observe dans la trace. Un événement non observé d'un côté est consigné comme
absent ou non appariable, jamais reconstitué.

Chaque entrée de journal porte l'identité de l'événement, le côté qui
l'observe et un temps relatif reconstruit depuis une origine de fenêtre commune.
Le temps relatif émulateur est issu de l'unique horloge du `Scheduler` ; le temps
relatif de la référence est reconstruit depuis les marqueurs de la trace sur la
même fenêtre. Aucun cycle n'est ajouté au modèle, aucune date n'est interpolée
et aucun événement n'est déduit d'un PC ou d'un mnémonique seuls : PC et
mnémonique restent des contrôles d'alignement, pas des identités à fabriquer ni
des valeurs à décaler. Le libellé d'identité est le même des deux côtés ; il ne
dépend d'aucune mnémonique normalisée ni d'aucun classement de suite.

### 2. Appariement par identité et temps relatif reconstruit

L'appariement par identité d'événement associe les entrées des deux journaux par
identité partagée et par temps relatif reconstruit. Il ne procède jamais par
index de trace, par champ `cycles_cumulative`, par somme d'écarts ni par
recherche de décalage. Le champ `cycles_cumulative` de la référence n'est ni une
horloge ni une clé ; l'index d'exécution ne peut pas apparier deux chemins qui
n'ont pas la même granularité ; un décalage recherché après coup ne constitue
pas une preuve matérielle.

Un événement absent d'un côté reste non appariable et n'entre dans aucun
appariement. Aucune instruction BIOS n'est fabriquée côté émulateur pour
combler une frontière, aucun cycle de BIOS n'est additionné, aucune date n'est
réécrite et aucun total n'est calculé. Le résultat est une liste d'appariements
d'événements, avec leur temps relatif reconstruit, et non une mesure agrégée ni
une valeur attendue. La rubrique GBATEK précise qui décrit un comportement
matériel peut cadrer l'identité d'un événement ; elle ne fournit aucun coût,
aucune date imposée et aucune cause.

### 3. Rejeu ×2 et invalidité

Le protocole est exécuté en deux rejeux intégraux de la même exécution
déterministe : même état sérialisable, même image ROM locale non versionnée,
même séquence d'entrées, même frontière d'arrêt et même source épinglée. Les
deux rejeux doivent produire des journaux octet pour octet identiques, les mêmes
appariements d'événements et la même première divergence structurée. Un tel
appariement est dit reproductible ; cette propriété porte sur la forme de la
mesure, pas sur une qualification de cause.

Une divergence de hash entre les deux rejeux est classée `mesure invalide`.
Dans ce cas, aucun appariement n'est recevable, aucune cause n'est qualifiée et
aucun correctif n'est envisageable ; la mesure est réexécutée dans les mêmes
conditions, sans offset, sans ancre et sans recherche de décalage. Le rejeu ×2
est une condition de la mesure L3, pas une preuve de l'ADR-015 et pas une
substitution aux critères de l'ADR-017.

### 4. Qualification de cause, preuves et NO-GO

La qualification d'une cause matérielle reste intégralement régie par l'ADR-017 :
elle exige une rubrique GBATEK précise, une source épinglée décrivant le chemin exécuté,
un appariement reproductible et l'absence de calage. L'identité
d'événement définie ici rend certaines frontières comparables ; elle ne désigne
aucune cause, ne localise aucun écart et ne produit aucune valeur. Les preuves 3
et 4 de l'ADR-015 restent absentes : aucune cause matérielle localisée par
source n'est revendiquée et aucun contrat QA RED portant cette cause n'est armé.

Le NO-GO pour un ticket de cycles est donc maintenu. Aucun cycle n'est modifié,
aucun correctif n'est proposé et aucun code n'est écrit dans `crates/gba-cpu/`
ou `crates/gba-mem/`. La porte humaine dédiée reste requise avant tout ticket et
avant tout code ; aucun sous-agent ne la franchit et un gate vert ne la remplace
pas. Le verdict de référence est rejoué par l'orchestrateur seul, sans recopiage
dans une assertion ni dans une prose. Cette décision s'arrête avant la porte
humaine : elle ne pousse pas, n'ouvre pas de PR et ne fusionne pas.

### 5. Invariants conservés

Le `Scheduler` reste l'unique horloge, le dispatch statique `<B: Bus>` reste en
place sans `dyn Bus` ni `Arc<Mutex<...>>`, et la table `1S+nI` reste immuable :
elle est une contrainte déjà dérivée, pas une valeur ajustable. Aucun
`.unwrap()`, `.expect()`, `panic!`, `unsafe`, accès à l'horloge système ni tirage
aléatoire n'est introduit dans `crates/*`. Aucune extension de `gba-core` ne
découle de cette décision : elle relève d'une décision architecturale distincte
sur `arch/*`. Les libellés et décomptes des contrôles appartiennent aux scripts,
jamais à cette décision. Aucun fichier de `crates/*`, de `tests/`, de scripts,
de manifeste ni de CI n'est touché.

## Conséquences

- **Avantages :** les deux chemins sont comparés sur des événements communs
  plutôt que sur des rangs d'instructions hétérogènes ; les frontières non
  appariables restent explicites au lieu d'être comblées par une invention ; le
  rejeu ×2 donne une condition de validité vérifiable avant toute qualification.
- **Contraintes :** l'instrumentation L3 relève d'un protocole hors dépôt sur
  source épinglée ; `@qa-reviewer` porte le contrat QA RED et ses journaux ;
  l'orchestrateur porte le rejeu du verdict et la porte humaine dédiée ;
  `@dev-core` n'écrit aucun cycle avant cette porte ; `@architect` porte cette
  décision et toute évolution de `gba-core` par une décision distincte.
- **Inertie :** cette décision ne modifie ni ADR antérieure, ni signature, ni
  champ, ni test, ni script, ni manifeste, ni comportement observable. Elle
  n'annonce ni cause ni gain, n'impose ni cycle ni PC et ne change ni les
  contrôles du dépôt ni le verdict de référence.
- **NO-GO :** l'absence des preuves 3 et 4 et l'absence de porte humaine dédiée
  maintiennent le classement `unclassified` et interdisent tout ticket de
  cycles. Une investigation peut se poursuivre sans créer de droit de correctif.

## Croisements

- [ADR-013 : mesure différentielle instruction par instruction](./013-mesure-differentielle-instruction.md)
  — l'appariement par rang et la première divergence structurée sont conservés
  pour les niveaux antérieurs ; le niveau L3 s'y ajoute sans les remplacer.
- [ADR-014 : environnement reproductible de mesure](./014-environnement-reproductible-de-mesure.md)
  — sources épinglées et outillage hors dépôt ; la sonde constate
  l'environnement et ne qualifie aucune cause.
- [ADR-015 : ticket de cycles conditionnel](./015-ticket-cycles-conditionnel.md)
  — quatre preuves cumulatives et porte humaine dédiée conservées ; le rejeu ×2
  n'en remplace aucune et le NO-GO reste entier.
- [ADR-016 : modèle BIOS HLE](./016-modele-bios-hle.md) — l'écart structurel
  constaté reste `unclassified` ; l'appariement par événements ne départage pas
  les deux modèles sur le plan matériel.
- [ADR-017 : qualification de la cause matérielle](./017-qualification-cause-materielle.md)
  — la qualification d'une cause éventuelle relève de cette décision distincte ;
  la présente ADR fournit une identité d'événement, pas une cause.
