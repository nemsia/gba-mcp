# Dossier d'arbitrage humain — classification de la divergence HLE

- **Objet :** mettre en regard, de façon factuelle et sans trancher, deux états
  documentaires concernant la classification de la divergence HLE.
- **Nature :** dossier de lecture pour le Chef de Projet. Aucune décision n'est
  prise, aucune option n'est retenue ni exécutée, aucun arbitrage n'est enregistré.
- **Périmètre :** un seul document nouveau sous `docs/proposition/`. Aucun ADR
  existant, backlog, synthèse, test, crate, script, manifeste, CI, LEDGER ni
  document d'accueil n'est modifié. Aucun attribut `#[ignore]` n'est ajouté ni
  retiré, aucune assertion n'est touchée.
- **Branche :** `docs/arbitrage-hle`, créée depuis `origin/main`. Le document
  s'arrête avant la porte humaine : aucun commit, push, pull request ni fusion.
- **Règle de lecture :** aucune valeur de PC, de cycle, de score, de verdict,
  aucune ancre ni aucun compteur de mesure n'est recopié ici. Les références sont
  des chemins et des titres de sections ; les faits chiffrés demeurent dans les
  pièces citées. Les absences d'artefacts sont des états d'environnement
  documentés, jamais des divergences matérielles.

## 1. Les deux états documentaires en regard

### 1.1 Section postérieure de l'ADR-016 — « cause qualifiée, arbitrage en attente »

Source : `docs/architecture/adr/016-modele-bios-hle.md`, section « État factuel
postérieur à la décision (réévaluation W30) ».

- La section est explicitement postérieure à la décision : elle consigne une
  réévaluation sans réécrire le corps de l'ADR, sans modifier le statut de celui-ci
  et sans ouvrir de ticket de cycles.
- Elle rapporte que le rejeu de la réévaluation W30 qualifie la cause au sens des
  critères cumulatifs de l'ADR-017. La cause y est désignée comme le retour d'IRQ
  dans la routine BIOS `Halt`, facturé en agrégé par le modèle HLE, à l'exclusion
  d'un waitstate, d'une échéance SIO et d'une faute de décodage.
- Elle assortit cette qualification de deux réserves explicites : l'artefact
  original est perdu et la fenêtre a été reconstruite depuis la suite locale,
  sans rejeu bit à bit identique à l'artefact perdu ni rapprochement numérique
  avec lui ; l'instrumentation étiquette différemment la même opération sur deux
  rangs voisins, sans qu'aucun décalage ne soit appliqué.
- Elle conclut à une **cause qualifiée, arbitrage en attente** : aucun ticket de
  cycles ouvert, aucune porte humaine dédiée franchie, aucun NO-GO levé, aucun
  correctif ni cycle nouveau proposé. Le résidu structurel — une observation
  agrégée face aux instructions BIOS interprétées — demeure.

### 1.2 Investigations W34 et W27 — classement `unclassified`

Sources : `docs/proposition/investigation-hle-w34.md` §4 (avec §2.2, §3.2 et §5) ;
`docs/proposition/synthese-mesure-sio-w27.md` §6-7.

- W34 classe `unclassified` les deux familles de sondes WIP examinées. Son §4
  constate que la section postérieure de l'ADR-016 ne met pas à disposition locale
  les artefacts exigés par l'ADR-017 pour cette investigation : rapports
  d'investigation attendus, source épinglée avec ligne décrivant le chemin
  exécuté, journaux de deux rejeux. Il ajoute que cette section ne remplace ni le
  contrat RED armé sur la cause, ni la porte humaine dédiée, ni l'arbitrage
  enregistré.
- W34 précise que le corps de l'ADR-016 et l'ADR-018, postérieure, maintiennent le
  classement `unclassified` et le NO-GO ; le rapport ne tranche pas la
  réévaluation et s'arrête avant la porte.
- W27 classe également `unclassified` au terme de l'ADR-017 : la rubrique GBATEK
  est rapportée comme contexte, le chemin HLE abrégé et le chemin BIOS interprété
  divergent à l'appel SWI d'attente, et l'appariement inter-implémentations reste
  partiel au-delà de cette frontière. La divergence y est décrite comme mesurée
  mais non qualifiée, sans contrat RED porteur ni porte franchie.
- Les deux rapports s'arrêtent avant la porte humaine et n'émettent aucune
  affirmation de release prête.

### 1.3 Ce que les deux récits partagent et ce qui les distingue

Les deux récits décrivent la même structure d'écart : un chemin HLE abrégé
cadencé par l'ordonnanceur face à un chemin BIOS interprété, avec une différence
de granularité d'observation sur le retour d'IRQ. Ils divergent sur l'état
procédural : l'un énonce une qualification avec arbitrage en attente, l'autre
constate l'absence locale des pièces exigées pour prononcer cette qualification
et maintient le classement `unclassified`.

Le présent dossier ne les départage pas. Il ne modifie ni l'un ni l'autre et ne
convertit ni réserve en preuve, ni absence d'artefact en divergence matérielle.

## 2. Preuves ADR-017 encore manquantes — inventaire de l'investigation W34

Inventaire dressé par W34 (§2.2, §3.2 et §4), recoupé avec la synthèse W27 (§7).
Il s'agit de pièces à produire sur une même investigation, pas de causes
annoncées.

1. **Rubrique GBATEK qualifiante avec énoncé du comportement.** W34 §2.2 et §3.2
   constatent que les rubriques consignées sont du contexte ou des inventaires,
   sans comportement rattaché à une cause sur une même investigation. Au sens de
   l'ADR-017 §1, une rubrique invoquée sans énoncer le comportement qu'elle
   établit ne qualifie rien. W27 §2 et §7 confirment que sa propre rubrique est
   rapportée comme contexte.
2. **Fichier source épinglé avec ligne décrivant le chemin réellement exécuté.**
   W34 §2.2 et §3.2 distinguent les identifiants d'outillage et les références
   descriptives présentes dans le dépôt d'une référence de source épinglée avec
   ligne vérifiée dans un journal de mesure : seule la dernière qualifie.
   L'image GBATEK mentionnée par le backlog et les rapports attendus ne sont pas
   disponibles localement.
3. **Deux rejeux disponibles et appariement instruction par instruction complet.**
   W34 §2.2 et §3.2 constatent que les journaux de rejeux exigés ne peuvent être
   ni lus ni comparés dans le worktree et que la trace citée par le journal
   antérieur est hors dépôt. W27 §6-7 établit la reproductibilité des deux côtés,
   mais un appariement inter-implémentations partiel au-delà de l'appel SWI : un
   appariement complet sur les deux chemins reste à produire, sans reconstitution
   d'instructions BIOS.
4. **Contrat QA RED portant la cause.** W34 §4 et W27 §7 constatent l'absence de
   contrat RED armé sur la cause sous la responsabilité de `@qa-reviewer`, avec
   son journal dédié ; les sondes concernées demeurent WIP.
5. **Porte humaine dédiée.** W34 §4-5 et W27 §7 constatent qu'aucune porte
   humaine n'est franchie et qu'aucun arbitrage n'est enregistré ; le rejeu du
   verdict de référence par l'orchestrateur et la porte d'ouverture de ticket
   restent à venir.

Le critère d'absence de calage, de décalage plat, d'ancre, de valeur d'oracle et
de special-casing est respecté sur les surfaces examinées par W34 (§2.2, §3.2),
mais il ne fournit aucune provenance de cause et ne supplée pas les pièces
ci-dessus. Les rapports attendus et les artefacts décrits comme hors dépôt par
les backlogs ne sont pas présents dans le worktree : ces absences sont des états
d'environnement, non des divergences matérielles.

## 3. État maintenu

- L'investigation W34 **ne tranche pas** la réévaluation relatée par l'ADR-016 :
  elle constate l'état nominal des sondes et s'arrête avant la porte (W34 §4).
- Le **NO-GO / ESCALADE W14-03 est maintenu** (W27 §7 ; ADR-019, contexte ;
  `docs/workflow/quality-gates.md` §4.1 pour le NO-GO HLE). Aucune vague
  ultérieure ne l'a levé.
- Les **six sondes WIP restent maintenues** par construction, réparties entre les
  contrats W20 et W21 (`docs/workflow/quality-gates.md` §4.1 ; W34 en-tête et
  §2-§3). Le rouge constate un état matériel documenté ; il n'est ni un défaut de
  script ni un signal à masquer.
- Aucun correctif, calage, ancre, offset ni gain n'est proposé ; aucune release
  n'est déclarée prête ; aucun ticket de cycles n'est ouvert et aucune assertion
  n'est modifiée.

## 4. Options soumises au Chef de Projet — sans décision

Les trois voies ci-dessous sont présentées sans ordre de préférence et sans
recommandation. Le choix, s'il a lieu, appartient au Chef de Projet ; le présent
dossier n'en déclenche aucune.

### Option (a) — maintenir le statu quo et le NO-GO

- **Portée :** laisser inchangés les deux récits du §1, le classement
  `unclassified`, le NO-GO / ESCALADE W14-03 et l'état nominal des six sondes WIP.
- **Effet documentaire :** aucune preuve ajoutée, aucune porte franchie, aucun
  ticket ni code ; la condition de sortie de l'état nominal reste celle décrite
  au §4.1 de `docs/workflow/quality-gates.md`.
- **Ce que l'option ne fait pas :** elle ne qualifie pas la cause, n'arme pas de
  contrat RED et ne lève pas le NO-GO.

### Option (b) — reprovisionner les preuves manquantes hors dépôt avant tout arbitrage

- **Portée :** faire produire hors dépôt les pièces inventoriées au §2 : rapport
  d'investigation, rubrique GBATEK qualifiante avec énoncé du comportement,
  source épinglée avec ligne du chemin exécuté, journaux de deux rejeux et
  appariement complet, puis contrat RED portant la cause.
- **Effet documentaire :** l'arbitrage resterait en attente de ces pièces ; le
  présent dossier ne les contient pas et ne les crée pas.
- **Ce que l'option ne fait pas :** elle ne modifie ni le dépôt, ni les ADR, ni
  les sondes, et ne franchit aucune porte.

### Option (c) — arbitrer formellement la section postérieure de l'ADR-016 par une décision humaine distincte

- **Portée :** soumettre à une décision humaine distincte le statut de la section
  « État factuel postérieur à la décision (réévaluation W30) ». L'issue — maintien
  tel quel, qualification enregistrée séparément ou révision de la section —
  n'appartient qu'au Chef de Projet.
- **Effet documentaire :** une telle décision serait enregistrée séparément ; le
  présent dossier ne réécrit pas l'ADR-016 et ne devance pas cette décision.
- **Ce que l'option ne fait pas :** elle ne tient pas lieu des preuves ADR-017
  manquantes, n'arme pas de contrat RED, n'ouvre pas de ticket et ne lève pas le
  NO-GO par elle-même.

Aucune de ces options n'est exécutée ici : le dossier ne choisit pas, n'écrit
aucune décision, ne modifie aucun ADR et s'arrête avant la porte humaine.

## 5. Porte humaine

- Toute levée de NO-GO, tout contrat RED armé sur une cause et tout ticket de
  cycles restent soumis aux séquences cumulatives des ADR-015, ADR-017 et
  ADR-019, puis à une porte humaine dédiée.
- Cette porte est portée par l'orchestrateur avant l'ouverture d'un ticket et
  avant tout code dans `crates/gba-cpu/` ou `crates/gba-mem/` ; aucun sous-agent
  ne la franchit, et un contrôle vert ne la remplace pas (ADR-017 §3).
- La levée de l'état nominal relève du Chef de Projet, pas d'un automatisme de
  script ni d'un effet de documentation (`docs/workflow/quality-gates.md` §4.1).
- Le présent dossier s'arrête avant cette porte : aucun commit, push, pull
  request, fusion, retrait d'attribut WIP ni modification d'assertion.

## 6. Croisements

- [ADR-015 : ticket de cycles conditionnel](../architecture/adr/015-ticket-cycles-conditionnel.md)
  — les preuves cumulatives et la porte préalable à tout ticket.
- [ADR-016 : modèle BIOS HLE](../architecture/adr/016-modele-bios-hle.md) — le
  corps de la décision et sa section postérieure de réévaluation, en regard au §1.
- [ADR-017 : qualification de la cause matérielle](../architecture/adr/017-qualification-cause-materielle.md)
  — les critères cumulatifs, le contrat RED et la porte humaine, inventoriés au §2.
- [ADR-018 : appariement des événements matériels](../architecture/adr/018-appariement-evenements-materiels.md)
  — la clé d'appariement par identité et temps relatif reconstruit.
- [ADR-019 : réouverture cadrée du dossier SIO Normal](../architecture/adr/019-reouverture-sio-normal.md)
  — le maintien du NO-GO / ESCALADE W14-03 et la séquence de réouverture.
- [`quality-gates.md`](../workflow/quality-gates.md) §4.1 — état nominal de la
  gate de release W20 et condition de sortie de cet état.
- [`investigation-hle-w34.md`](./investigation-hle-w34.md) §4-5 — classement
  `unclassified`, absence de décision sur la réévaluation ADR-016 et porte
  humaine.
- [`synthese-mesure-sio-w27.md`](./synthese-mesure-sio-w27.md) §6-7 — appariement
  partiel, conclusion `unclassified` et NO-GO maintenu.
