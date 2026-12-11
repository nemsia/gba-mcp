# Investigation W34 — état nominal des sondes WIP HLE, en amont de l'ADR-017

- **Objet :** investigation architecturale, sans ticket de cycles, portant sur
  l'état nominal des deux familles de sondes `#[ignore = "WIP"]` maintenues
  depuis les vagues W20 et W21.
- **Périmètre :** un seul document nouveau sous `docs/proposition/` ; aucun
  fichier de `crates/`, `tests/`, `scripts/`, manifeste, ADR existant, document
  d'accueil, LEDGER ni journal versionné n'est modifié. Aucun attribut
  `#[ignore]` n'est ajouté ni retiré, aucune assertion n'est touchée, aucun
  verdict de référence n'est rejoué, aucune ROM n'est lue à l'exécution d'un
  test, aucun commit, push, ticket, pull request ni fusion n'est effectué.
- **Référence de cadrage :** la section d'arbitrage humain du document
  `docs/workflow/quality-gates.md` enregistre le maintien des six sondes WIP
  par construction tant que la divergence HLE reste `unclassified` et qu'aucune
  cause sourcée n'est constatée au sens de l'ADR-017. La release n'est pas
  déclarée prête. Cet arbitrage n'est ni une exception acceptée ni une porte
  franchie.

## 1. Méthode et pièces examinées

Pièces lues dans le worktree, sans modification :

- les deux fichiers de contrats et leurs en-têtes :
  `tests/w20_cause_sourcee.rs` et `tests/w21_evenements_hle.rs` ;
- les décisions `docs/architecture/adr/013`, `014`, `015`, `016`, `017` et
  `018`, ainsi que les backlogs des vagues W20 et W21 ;
- les journaux effectivement présents dans le dépôt :
  `tests/w18_sio_report/report.txt` et `tests/w19_hle_report/report.txt` ;
- l'épinglage d'outillage de `docs/ci/w19-reproducibilite.md` ;
- les mentions de provenance dans les commentaires de `crates/gba-core/`
  (`irq.rs`, `scheduler.rs`, `bus.rs`) et de l'ADR-009, en lecture seule.

Constat d'absence, vérifié sans lecture de contenu : les rapports attendus
`tests/w20_cause_sourcee/report.txt` et `tests/w21_evenements_hle/report.txt`
n'existent pas dans le worktree. Les artefacts décrits comme hors dépôt par les
backlogs — plans d'investigation, traces, harnais, image GBATEK locale,
inventaires et répertoires de mesure sous le dossier temporaire partagé — ne
sont pas présents localement. Le dossier des ROM du worktree ne contient que la
liste de sommes de contrôle ; aucune source mGBA ni image BIOS n'y est
disponible. Ces absences sont des états d'environnement documentés, jamais des
divergences matérielles.

## 2. Famille W20 — `tests/w20_cause_sourcee.rs`

### 2.1 Divergence visée

L'en-tête du contrat fixe la forme d'un rapport de cause matérielle sourcée,
sans produire cette cause : rubrique GBATEK, fichier et ligne sources, chemin
exécuté, classification, deux rejeux identiques et nom du contrat RED portant
la cause. Les trois sondes WIP concernées exigent respectivement la
localisation par provenance (`cause_materielle_sourcee_sans_oracle`), la
reproductibilité des deux rejeux
(`reproductibilite_deux_rejeux_sans_valeur_attendue`) et le nom du contrat RED
avant armement (`contrat_red_porte_la_cause_avant_armement`) ; une garde verte
interdit les marqueurs de calage et l'encastrement de document à la compilation.

La divergence que cette famille vise est la divergence structurelle décrite
par l'ADR-016 et consignée dans `tests/w19_hle_report/report.txt` : sur le chemin
de l'appel logiciel `Halt`, l'émulateur substitue un chemin HLE abrégé cadencé
par l'ordonnanceur, tandis que la référence entre dans le vecteur d'exception
BIOS et exécute la routine interprétée. Les deux traces comparent donc deux
programmes machine différents au même point d'appariement, non le coût d'une
instruction isolée. Le journal présent classe explicitement cet écart
`unclassified` et conclut à l'absence de cause matérielle localisée.

### 2.2 Application des quatre critères de l'ADR-017

1. **Rubrique GBATEK précise avec comportement énoncé — non qualifiante.**
   Une rubrique est effectivement consignée dans le journal présent :
   `GBATEK BIOS — Halt (SWI 0x02), HLE contre BIOS interprété`. Son explication
   énonce un changement de granularité et répète qu'aucune cause matérielle
   n'est localisée. Le backlog W21-10 inventorie également des rubriques
   `SWI 02h — Halt`, `4000301h HALTCNT`, `4000200h IE`, `4000202h IF`,
   `4000208h IME` et les vecteurs d'exception ARM, mais les classe comme
   contexte. Ces mentions ne désignent pas le comportement d'un chemin exécuté
   rattaché à une cause sur une même investigation : au sens de l'ADR-017 §1,
   une rubrique invoquée sans énoncer le comportement qu'elle établit ne
   qualifie rien. Critère absent pour la qualification.

2. **Fichier source épinglé avec ligne décrivant le chemin réellement exécuté
   — absent.** Le document `docs/ci/w19-reproducibilite.md` épingle une
   révision mGBA et un digest d'image de chaîne croisée ; ce sont des
   identifiants d'outillage, sans fichier ni ligne de chemin exécuté. Les
   commentaires et l'ADR-016 nomment `GBASwi16`, `hle-bios.s`, `hle-bios.s::irqBase`,
   `GBATestIRQ` et des plages de lignes dans `gba.c` : ce sont des références
   descriptives présentes dans le dépôt, pas une référence de source épinglée
   avec ligne vérifiée dans un journal de mesure. Le chemin d'image GBATEK
   mentionné par le backlog W21-10 est absent localement, et le rapport W20
   attendu n'existe pas. Critère absent.

3. **Appariement instruction par instruction reproductible — absent
   localement.** Le seul journal d'appariement présent,
   `tests/w18_sio_report/report.txt`, consigne deux passes identiques et une
   empreinte de trace hors dépôt ; la trace elle-même n'est pas disponible
   localement. Ce journal porte sur la mesure SIO antérieure, pas sur le
   rapport de cause W20. Le journal HLE présent ne consigne aucun rejeu. Les
   deux rejeux exigés par le contrat W20 ne peuvent donc être ni lus ni
   comparés ici. Critère absent.

4. **Absence de calage, de décalage plat, d'ancre, de valeur d'oracle et de
   special-casing — respecté sur les surfaces examinées, mais non décisif.**
   Aucun marqueur de ce type n'a été introduit par la présente investigation ;
   la garde verte du contrat interdit ces marqueurs dans son propre texte et
   dans son rapport éventuel. L'ADR-016 exclut expressément toute résorption
   de l'écart par calage ou ancre. Ce critère d'absence ne fournit toutefois
   aucune provenance de cause et ne remplace pas les trois autres.

### 2.3 Classement

**`unclassified`.** Critères manquants : le critère 1 au sens qualifiant
(rubrique invoquée comme contexte, sans comportement établissant la cause),
le critère 2 (source épinglée avec ligne décrivant le chemin exécuté) et le
critère 3 (deux rejeux d'appariement disponibles et identiques). Le critère 4
est respecté mais ne qualifie rien à lui seul. Aucun correctif, offset, ancre,
gain ni valeur de cycle n'est proposé.

## 3. Famille W21 — `tests/w21_evenements_hle.rs`

### 3.1 Divergence visée

L'en-tête du contrat fixe la forme d'un rapport d'événements appariés : un
événement matériel nommé, une grandeur mesurée côté émulateur, une grandeur
mesurée côté référence et une frontière partagée, avec deux rejeux identiques
et le nom du contrat RED avant armement. Les trois sondes WIP concernées
exigent respectivement l'appariement sans invention
(`evenements_materiels_apparies_sans_invention`), la reproductibilité des deux
rejeux (`reproductibilite_deux_rejeux_sans_valeur_attendue`) et le nom du
contrat RED (`contrat_red_porte_la_cause_avant_armement`) ; une garde verte
interdit les marqueurs de calage et l'encastrement de document.

La divergence visée est celle que l'ADR-018 isole au niveau d'appariement L3 :
deux frontières restent non appariables entre le chemin HLE et le chemin
interprété — l'entrée du vecteur d'exception BIOS et l'écriture du registre
`HALTCNT` — parce que le chemin HLE n'émet ni instruction BIOS ni écriture de
ce registre. L'ADR-018 retient comme identités partagées l'écriture `HALTCNT`,
la levée `IF`, l'entrée du vecteur d'exception, l'entrée IRQ, le retour
`movs pc, lr` et le retour applicatif. Le synthèse du backlog W21 consigne un
appariement par identité et temps relatif reconstruit, sans instruction
inventée ni index de trace, mais précise qu'aucune rubrique GBATEK ni ligne
source épinglée ne localise un écart sur une frontière partagée.

### 3.2 Application des quatre critères de l'ADR-017

1. **Rubrique GBATEK précise avec comportement énoncé — non qualifiante.**
   L'inventaire W21-10 énonce les rubriques `SWI 02h — Halt`, `4000301h HALTCNT`,
   `4000200h IE`, `4000202h IF`, `4000208h IME` et les vecteurs d'exception ARM,
   en les classant comme contexte et sans les rattacher à une cause mesurée sur
   une frontière partagée. Aucune rubrique qualifiante n'est consignée dans un
   rapport W21 présent, qui n'existe pas. Critère absent pour la qualification.

2. **Fichier source épinglé avec ligne décrivant le chemin réellement exécuté
   — absent.** L'ADR-016 et le backlog W21 nomment `GBASwi16`, `hle-bios.s`,
   `GBATestIRQ` et l'image BIOS épinglée ; le backlog W21-07 écarte
   explicitement `hle-bios.s` comme analogue structurel, l'image interprétée
   étant une image BIOS épinglée distincte. La révision mGBA est bien épinglée
   dans `docs/ci/w19-reproducibilite.md`, mais aucun fichier avec ligne
   décrivant le chemin exécuté n'est fourni dans un journal présent. Les plans,
   traces et inventaires hors dépôt mentionnés par le backlog ne sont pas
   disponibles localement. Critère absent.

3. **Appariement reproductible — affirmé dans la documentation de vague, non
   vérifiable ici.** L'ADR-018 et le backlog W21 décrivent un protocole de
   rejeu deux fois sur la même exécution déterministe et une règle de classement
   `mesure invalide` en cas de divergence de journaux ; le backlog consigne un
   rejeu réussi et le maintien de `unclassified`. Ces affirmations ne sont
   accompagnées d'aucun journal de rejeu présent dans le worktree : le rapport
   W21 attendu n'existe pas et les répertoires de mesure hors dépôt sont
   absents localement. La preuve d'appariement reproductible n'est donc pas
   disponible pour cette investigation. Critère absent au titre de la
   qualification.

4. **Absence de calage, de décalage plat, d'ancre, de valeur d'oracle et de
   special-casing — respecté sur les surfaces examinées, mais non décisif.**
   L'ADR-018 interdit l'appariement par index, par champ cumulatif, par somme
   d'écarts ou par recherche de décalage ; la garde verte du contrat W21
   interdit les marqueurs de calage. Aucune invention d'événement, aucun
   correctif et aucune valeur d'oracle n'est introduit ici. Ce critère ne
   remplace pas les trois premiers.

### 3.3 Classement

**`unclassified`.** Critères manquants : le critère 1 au sens qualifiant
(rubriques classées contexte, sans cause localisée sur une frontière partagée),
le critère 2 (source épinglée avec ligne décrivant le chemin exécuté) et le
critère 3 (journaux de rejeu disponibles localement pour vérifier
l'appariement). Le critère 4 est respecté mais ne qualifie rien à lui seul.
Aucun correctif, offset, ancre, gain ni valeur de cycle n'est proposé.

## 4. Synthèse

| Famille | Classement | Critères manquants |
| :--- | :--- | :--- |
| W20 — cause matérielle sourcée | `unclassified` | 1 (rubrique qualifiante), 2 (source épinglée avec ligne), 3 (deux rejeux disponibles) |
| W21 — événements matériels appariés | `unclassified` | 1 (rubrique qualifiante), 2 (source épinglée avec ligne), 3 (journaux de rejeu disponibles) |

Dans les deux familles, le critère 4 est respecté sur les surfaces examinées
mais reste un critère d'absence : il ne peut pas suppléer la provenance. Aucune
cause n'est qualifiée, aucun droit de correctif n'est créé et le NO-GO HLE est
maintenu.

Une section postérieure de l'ADR-016 relate une réévaluation comme cause
qualifiée avec arbitrage en attente ; elle ne met pas à disposition locale les
artefacts exigés par l'ADR-017 pour la présente investigation — rapports W20 et
W21, source épinglée avec ligne décrivant le chemin exécuté, journaux de deux
rejeux — et ne remplace ni le contrat RED armé sur la cause, ni la porte
humaine dédiée, ni l'arbitrage enregistré. Le corps de la décision et l'ADR-018,
postérieure, maintiennent le classement `unclassified` et le NO-GO. Le présent
rapport ne tranche pas cette réévaluation : il constate l'état nominal des
sondes et s'arrête avant la porte.

## 5. Porte humaine

Si une cause venait à être qualifiée au sens de l'ADR-017, la qualification et
le contrat RED seraient présentés avec les autres preuves cumulatives à une
porte humaine dédiée, distincte des portes de vague et de la fusion finale.
L'orchestrateur la porterait avant l'ouverture d'un ticket et avant tout code
dans `crates/gba-cpu/` ou `crates/gba-mem/` ; aucun sous-agent ne la franchit et
un contrôle vert ne la remplace pas. La levée de l'état nominal relève du Chef
de Projet, pas d'un automatisme de script ni d'un effet de documentation. Ce
rapport s'arrête avant cette porte : il ne pousse pas, n'ouvre pas de ticket,
n'ouvre pas de pull request et ne fusionne pas.
