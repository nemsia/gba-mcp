# Synthèse W27 — consolidation des artefacts de mesure SIO Normal (phase A)

- **Objet :** PR documentaire de consolidation de la vague W27 (phase A de la
  réouverture SIO Normal, sans modification de cycles). Le document ne crée
  aucune décision normative : il rapproche fidèlement trois rapports produits
  hors dépôt pendant la vague.
- **Périmètre :** un seul document nouveau sous `docs/proposition/`. Aucun ADR
  existant, backlog, test, crate, script, manifeste, CI, LEDGER ou document
  d'accueil n'est modifié. Aucune assertion n'est touchée, aucun attribut
  `#[ignore]` n'est ajouté ni retiré, aucun correctif n'est annoncé et aucune
  porte humaine n'est franchie : aucun commit, push, pull request ni fusion.
- **Branche :** `docs/w27-reports`, créée depuis `origin/main` dont le HEAD est
  `58cc9a0`. Le document s'arrête avant la porte humaine de fusion.
- **Classement :** `unclassified` au sens de l'ADR-017 §4. Le NO-GO / ESCALADE
  W14-03 reste maintenu ; aucun ticket de cycles n'est ouvert.
- **Règle de lecture :** ne sont reproduites ici que des révisions, des
  empreintes et le décompte d'appariement demandé. Aucune valeur de PC, de
  cycle, de score, de verdict, d'ancre ni de rang de divergence n'est recopiée :
  ces chiffres demeurent exclusivement dans les artefacts hors dépôt cités par
  chemin ci-dessous. La divergence est décrite qualitativement.

## 1. Pièces consolidées

Les trois rapports hors dépôt sont les seules sources de cette synthèse ; aucun
n'est modifié, déplacé ou versionné :

| Rapport | Contenu |
| :--- | :--- |
| `/tmp/opencode/w27-sio-derivation/rapport-w27-02.md` | Dérive GBATEK neuve de la fenêtre SIO Normal et source épinglée lue sur le chemin réellement exécuté ; conclusion `unclassified`, sans rejeu disponible à ce stade. |
| `/home/nemsia/opencode/w27-tools/artifacts/mesure-w27-sio.md` | Mesure L3 de référence sur mGBA instrumenté : deux rejeux identiques, appariement interne complet de la trace de référence, fenêtre ARM bit à bit identique à la ROM épinglée. |
| `/home/nemsia/opencode/w27-tools/artifacts/emu/trace-emulateur-w27.md` | Trace côté émulateur : deux rejeux identiques, appariement inter-implémentations partiel, divergence structurelle mesurée mais non qualifiée. |

Les relevés bruts, harnais, journaux de navigation, tables d'appariement et
fichiers d'empreintes auxquels ces rapports renvoient restent dans les mêmes
répertoires hors dépôt.

## 2. Rubrique GBATEK et comportement matériel rappelé

La dérive W27-02 a retrouvé la spécification GBATEK par voie HTTP et épinglé la
copie texte correspondante. La rubrique citée appartient au chapitre
« GBA Communication Ports », section « SIO Normal Mode », avec la sous-rubrique
consacrée au registre `SIOCNT` en mode Normal.

L'énoncé matériel pertinent est le suivant : le bit de démarrage est remis à zéro
automatiquement à la fin du transfert, lorsque la totalité des bits a été
transmise (8 ou 32 bits selon le mode), et une IRQ peut être générée à ce
moment. La même rubrique prescrit la séquence d'initialisation : écrire d'abord
`RCNT`, puis configurer les bits de mode et d'horloge de `SIOCNT` avec le bit de
démarrage effacé, puis poser ce bit sans modifier les bits de mode et d'horloge.

Cette rubrique est rapportée comme **contexte matériel de la fenêtre**. Elle
n'établit ni coût en cycles, ni valeur de registre attendue par un harnais, ni
cause d'un écart entre deux implémentations : invoquée seule, elle ne qualifie
aucune cause au sens de l'ADR-017 §1.

## 3. Révisions épinglées et chemin réellement exécuté

| Élément | Révision épinglée |
| :--- | :--- |
| mGBA de référence | `c0cc8c24…` |
| Suite mGBA (`roms/mgba-suite`, lecture seule) | `e6942030…` |
| HEAD du dépôt, base des trois worktrees | `58cc9a0` |

La dérive a identifié, dans la suite épinglée, le fichier `sio-timing.c` et la
fonction `runTest` effectivement appelée par la suite : la lecture de la
séquence d'écriture de `RCNT` puis de `SIOCNT`, avec pose du bit de démarrage,
puis de l'appel SWI d'attente de la fin de transfert, correspond au chemin décrit
par la rubrique GBATEK du §2. L'appel SWI d'attente se trouve à
`sio-timing.c:79`. La colonne d'attendu de la suite n'a servi ni d'oracle ni de
provenance matérielle dans les trois rapports.

La mesure de référence a utilisé une variante instrumentée de la ROM épinglée,
dont la fenêtre ARM est **bit à bit identique** à celle de la ROM épinglée :
l'empreinte de ce bloc de code est la même des deux côtés. Les différences de la
variante instrumentée sont confinées au stub d'entrée, hors de la fenêtre
comparée.

## 4. Empreintes des artefacts

Les empreintes ci-dessous sont celles consignées par les rapports. Elles
identifieront les artefacts par leurs producteurs, sans substituer une valeur
de mesure à une provenance.

| Artefact | Empreinte SHA-256 |
| :--- | :--- |
| Texte GBATEK récupéré | `24cdf022c201eada5613232e7d5b26afaa06081fdc118638342e039eee20cd26` |
| Bibliothèque mGBA compilée pour la mesure | `1dabadffa7497cff3967dba2f7b3b9f6503268e4980cbdd85128a74c3c7aee1d` |
| ROM de suite épinglée | `8cf68cd31c5468a70aca8a1c5b63dc372fe755c40b446cf6aa6d0fc6e3a1f035` |
| BIOS officiel utilisé des deux côtés | `fd2547724b505f487e6dcb29ec2ecff3af35a841a77ab2e85fd87350abd36570` |
| Harnais mGBA `harness/sio_trace.c` | `bd9b47987ff2d966dcee449a78d166b8dd782fc6e63df59c4be6d5a8993f96d8` |
| Fenêtre ARM épinglée et instrumentée | `32e2c9b21ccdb7e5fb54fc991ecdeecbafe8aba846db4fb577ce3647cc52fd0e` |
| ROM instrumentée (globale) | `fafb6078ea382ba37732e2551b0e67a82f2c0b5b5b5c9f454406adb97ec9ea6a` |
| Traces des deux rejeux mGBA | `fecb7d5c98597aab33d23c3a4a6510335e48eed92ef3065416da861f6f45d319` |
| Journaux de navigation des deux rejeux mGBA | `68c0b344e9bdb1154f14b8a349eddadfbd751f6219f3fadba9b3aba7453bce8b` |
| Harnais émulateur `harness/src/main.rs` | `a53fcd9bd1918b33e62decc462291c08b1d20c8d1fcb91b810420f0166378fd3` |
| Manifeste du harnais émulateur | `7dc15d09ee49df9bffa257eb3b15fcd5166176f3a8554160a110c5196e60abae` |
| Script d'appariement inter-implémentations | `438ffc08979351392ec5622a6c2af20322a5e4d108e850f465edc4e25b13a0f7` |
| Traces des deux rejeux émulateur | `33e304b32550877bad1d809b383502b7c4c7809a6fd755d5e6af32a8d7165618` |
| Journaux des deux rejeux émulateur | `e4b4f5877cca1f21cf8628bae80a2218d042b5f9927193a1635641760be32106` |

## 5. Reproductibilité des deux côtés

- **Côté référence mGBA :** deux rejeux intégraux, chacun en processus neuf,
  avec le même BIOS officiel, la même ROM instrumentée, aucune touche injectée
  et la même frontière d'arrêt. Les traces d'événements et les journaux de
  navigation sont octet pour octet identiques ; huit fenêtres ARM ont été
  observées des deux côtés, avec les mêmes marqueurs d'entrée, d'origine et
  d'arrêt. La classe « mesure invalide » n'a pas été déclenchée.
- **Côté émulateur :** deux rejeux intégraux, chacun en processus neuf avec un
  cœur et une carte mémoire neufs, mêmes entrées vides et même frontière
  d'arrêt dérivée du bus (écriture d'identité observée, avec une borne de
  secours documentée). Les traces et les journaux sont octet pour octet
  identiques ; huit fenêtres ARM ont été observées, et la première divergence
  intervient au même endroit dans les deux rejeux. La classe « mesure invalide »
  n'a pas été déclenchée.

L'instrumentation est passive des deux côtés : elle observe les écritures bus et
les opcodes réellement préfetched, sans injecter d'instruction ni fabriquer
d'identité manquante. Sur le chemin HLE, les identités BIOS non exécutées sont
consignées comme absentes, jamais reconstituées depuis un PC ou un mnémonique.

## 6. Appariement partiel et divergence structurelle

Côté référence, l'appariement interne des événements de la trace est complet,
par identité et temps relatif reconstruit depuis l'origine de la fenêtre, sans
index de trace ni recherche de décalage.

L'appariement inter-implémentations, effectué sur la même clé et sans rebase,
est **partiel** : 17 lignes appariées sur 255 lignes de la trace de référence.
Le PC est aligné sur les lignes appariées ; les mnémoniques ne sont pas
normalisés, le désassembleur de mGBA et le décodeur du dépôt ne les écrivant pas
de la même manière. Les identités communes couvrent les écritures série,
l'entrée dans la fenêtre ARM et les marqueurs d'IRQ partagés. Certaines
identités ne subsistent que dans la référence, d'autres que dans l'émulateur ;
elles sont enregistrées comme présentes ou absentes, sans inférence.

La divergence se manifeste à l'appel SWI d'attente de `sio-timing.c:79`.
Jusqu'à cet appel, les deux chemins coïncident sur les événements partagés.
Au-delà, l'émulateur emprunte le chemin HLE abrégé cadencé par l'ordonnanceur,
tandis que la référence entre dans le vecteur BIOS et exécute la routine
interprétée, avec ses écritures et son retour d'exception. Il en résulte une
différence de granularité d'observation qui interdit tout appariement
instruction par instruction sur la suite du chemin, sans qu'aucune valeur
attendue, aucun décalage et aucune reconstitution d'instruction BIOS n'inter-
viennent.

Cet écart est de même nature que la différence structurelle entre le modèle
BIOS HLE et le BIOS interprété, déjà constatée et classée par l'ADR-016. Il est
**mesuré mais non qualifié** : aucune rubrique GBATEK n'est invoquée pour
l'ériger en cause matérielle localisée, aucun contrat QA RED ne le porte et
aucune porte humaine n'est franchie. Il ne constitue donc pas une cause
matérielle nouvelle au sens de l'ADR-017.

## 7. Conclusion — `unclassified`

Au sens des quatre critères cumulatifs de l'ADR-017 :

1. **Rubrique GBATEK précise avec énoncé du comportement :** renseignée comme
   contexte (§2) ; elle ne qualifie aucune cause à elle seule.
2. **Fichier source épinglé avec ligne décrivant le chemin exécuté :** renseigné
   (`sio-timing.c`, révision `e6942030…`, appel SWI à la ligne 79), avec une
   fenêtre ARM bit à bit identique dans les deux ROM ; il n'est pas rattaché à
   une cause qualifiée.
3. **Appariement instruction par instruction reproductible entre les deux
   chemins : partiel.** La reproductibilité par rejeux est établie des deux
   côtés, mais l'appariement inter-implémentations s'arrête à la divergence de
   l'appel SWI ; un seul critère manquant suffit au classement.
4. **Absence de calage, d'offset et d'ancre :** respectée dans les trois
   rapports ; ce critère ne supplée pas le précédent.

**Classement : `unclassified`** (ADR-017 §4). Demeurent manquants :

- un appariement instruction par instruction complet sur les deux chemins au-delà
  de l'appel SWI, sans reconstitution d'instructions BIOS ;
- une cause matérielle localisée par rubrique GBATEK et source épinglée sur la
  divergence mesurée (ADR-017 §1, ADR-015 preuve 3) ;
- un contrat QA RED `#[ignore = "WIP"]` portant cette cause avec son journal
  `--ignored --nocapture`, relevant de `@qa-reviewer` (ADR-017 §2) ;
- le rejeu du verdict de référence par l'orchestrateur et la porte humaine
  dédiée d'ouverture de ticket (ADR-017 §3, ADR-019 §2).

Le **NO-GO / ESCALADE W14-03 est maintenu** : la séquence cumulative de
l'ADR-019 §2 n'est pas réunie. Aucun correctif n'est proposé, aucun cycle n'est
modifié, aucun contrat n'est armé et aucun ticket de cycles n'est ouvert. Aucune
affirmation de release prête n'est émise ; un contrôle vert ne remplacerait ni
une preuve ni une porte. Le document s'arrête avant la porte humaine de fusion.

## 8. Croisements

- [ADR-016 : modèle BIOS HLE](./../architecture/adr/016-modele-bios-hle.md) —
  la divergence structurelle décrite au §6 est celle que cette décision a déjà
  constatée et classée, sans droit de correctif.
- [ADR-017 : qualification de la cause matérielle](./../architecture/adr/017-qualification-cause-materielle.md)
  — les quatre critères cumulatifs et le défaut `unclassified` (§4) cadrent la
  conclusion du §7.
- [ADR-018 : appariement des événements matériels](./../architecture/adr/018-appariement-evenements-materiels.md)
  — la clé d'appariement par identité et temps relatif reconstruit est celle
  employée des deux côtés.
- [ADR-019 : réouverture cadrée du dossier SIO Normal](./../architecture/adr/019-reouverture-sio-normal.md)
  — la phase A reste sans modification de cycles et le NO-GO est conservé
  jusqu'à la levée complète des critères.
