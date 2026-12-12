# Synthèse finale du programme — vagues W1–W21

Ce document clôt formellement le programme des vagues W1–W21. Il ne modifie
aucun contrôle, aucun contrat et aucune décision : il consigne l'état livré et
les invariants conservés. GBATEK reste la source de vérité matérielle. Aucune
valeur de verdict, de score, de PC ni d'ancre n'est recopiée ici ; la section
LEDGER générée dans `tests/README.md` est l'unique artefact canonique du
verdict des suites de référence.

## 1. Vue d'ensemble

Les vagues W1–W21 sont livrées. Le mode de fusion retenu est le même du début
à la fin du programme : une **Pull request** fusionnée en **merge-commit**.
Chaque vague comporte deux portes humaines — la validation et la fusion des
contrats TDD sur `main`, puis la fusion de la PR d'intégration — et aucune
d'elles n'est franchie par un sous-agent. Aucun sous-agent n'a poussé, ouvert
de PR ni fusionné : chacun s'arrête avant la porte humaine. Les tickets de
périmètres disjoints ont pu avancer en parallèle, avec un sous-agent propre et
un brief prescriptif par ticket, et un seul écrivain par fichier ou par crate.

## 2. Tableau des vagues

| Vague | Thème court | Statut |
| :--- | :--- | :--- |
| W1 | Rendu PPU mode 3 et RingBuffer MCP | Livré |
| W2 | Prefetch `S = 1` et benchmarks mémoire | Livré |
| W3 | Mode 0 PPU, désassembleur MCP et PSG APU | Livré |
| W4 | Serveur MCP, sprites OAM et FIFO Direct Sound | Livré |
| W5 | Corrections MCP/PPU et noyau applicatif déterministe | Livré |
| W6 | Fenêtre desktop et lectures/écritures SIO | Livré |
| W7 | Câblage APU, finition GUI et carry ADC/SBC/RSC | Livré |
| W8 | Boucle audio hôte, timing SIO et hygiène QA | Livré |
| W9 | Événement SIO, achèvement matériel et hygiène QA | Livré |
| W10 | Fenêtre IRQ `Halt` et timing SIO par voie matérielle | Livré |
| W11 | Attribution du cycle de lecture I/O et chemin SIO Normal | Livré |
| W12 | Chemin SIO Normal, infirmation `IntrRet` et contrats de support | Livré |
| W13 | Bus mémoire partagé, dettes ciblées et contrats de support | Livré |
| W14 | Contrats de support, dettes W13 et préparation SIO Normal | Livré |
| W15 | Observation et traçabilité | Livré |
| W16 | Mesure différentielle et traçabilité bout en bout | Livré |
| W17 | Environnement de mesure et garde-fous de performance | Livré |
| W18 | Boucle de mesure SIO sous provisionnement contrôlé | Livré |
| W19 | Investigation BIOS HLE et traçabilité de la divergence SIO | Livré |
| W20 | Qualification d'une cause matérielle sourcée et cohérence documentaire | Livré |
| W21 | Appariement L3 par événements matériels datés | Livré |

## 3. Décisions structurantes

Les décisions ci-dessous sont rappelées à titre de synthèse ; aucune n'est
rouverte ni amendée par ce document.

- **GBATEK** : source de vérité matérielle. Aucune valeur d'oracle ni aucun
  ajustement empirique ne la remplace.
- **ADR-001** : contrat d'entrée unique `Machine: Savestate`, état matériel
  sérialisable pour le Time-Travel et généricité statique plutôt que dispatch
  dynamique.
- **ADR-003** : ROM de référence non versionnées, harnais local et verdict non
  recopié dans la prose.
- **ADR-005** : boucle `/goal` rejetée par décision explicite ; le mécanisme de
  référence reste le sous-agent propre avec brief prescriptif.
- **ADR-006** : vagues sur branche `integ/<vague>`, périmètres disjoints, un
  seul écrivain par fichier ou crate et au plus un ticket de cycles par vague.
- **ADR-007** : pont d'écritures audio du bus vers l'APU sous forme de valeur
  sérialisable, sans horloge propre et sans cycle ajouté.
- **ADR-013** : mesure différentielle par rang d'instruction, première
  divergence structurée, jamais écart agrégé ni score.
- **ADR-014** : environnement de mesure reproductible, sources épinglées et
  outillage provisionné hors dépôt ; un outil absent est un état consigné, non
  une cause matérielle.
- **ADR-015** : ouverture conditionnelle d'un ticket de cycles après quatre
  preuves cumulatives et une porte humaine dédiée.
- **ADR-016** : divergence structurelle du modèle BIOS HLE classée
  `unclassified`, investigation distincte sans droit de correctif.
- **ADR-017** : qualification d'une cause matérielle sourcée par rubrique
  GBATEK et source épinglée avec ligne, portée par un contrat QA RED ; défaut
  de qualification maintenu à `unclassified`.
- **ADR-018** : appariement L3 par identité d'événement matériel daté et temps
  relatif reconstruit, sans instruction fabriquée ni cycle inventé.

## 4. État final

- Le verdict des suites de référence est rejoué par l'orchestrateur et
  consigné uniquement dans la section LEDGER générée dans `tests/README.md`.
  Aucune valeur n'est recopiée dans la prose ni dans ce document.
- `scripts/release_check.sh` est dans son état nominal arbitré : le contrôle
  rouge porte sur les sondes WIP résiduelles des contrats RED W20 et W21, sans
  assouplissement ni liste d'exceptions. La release **n'est pas déclarée
  prête** ; un contrôle vert, même répété, ne vaut pas autorisation de fusion.
- L'audit global de convergence conclut à des tests et contrats **CONFORMES**,
  à des crates et un déterminisme **CONFORMES**, et à une documentation soldée
  pour les findings D1–D3, sans effet sur les contrôles, les contrats ni la
  release.
- Les dettes SIO et HLE sont conservées : le chemin SIO Normal reste en NO-GO
  pour sa clôture et la divergence HLE a une cause qualifiée au sens de
  l'ADR-017, avec arbitrage en attente, sans ticket de cycles ni levée de porte.
  L'arbitrage humain du 2026-12-09 reste borné aux contrats RED W20/W21 ; les
  sondes WIP de ces contrats et celles des contrats de l'issue #193 restent
  maintenues par construction. La porte G1, désormais ouverte et consignée dans
  cette synthèse finale, active par défaut la dépendance optionnelle `cpal`
  derrière la feature `audio`, avec repli strict sur
  `RecepteurApuSilencieux` si la sonde ALSA échoue.

## 5. Critères de réouverture HLE

La levée du NO-GO HLE exige, dans l'ordre, sans raccourci ni substitution :

1. une cause matérielle localisée par source : une rubrique GBATEK précise et
   un fichier source épinglé avec ligne décrivant le chemin réellement exécuté
   (ADR-017) ;
2. un contrat QA RED portant cette cause, avec une preuve d'échec sur la cause
   elle-même, compilation intacte et aucune assertion existante modifiée ;
3. les quatre preuves cumulatives de l'ADR-015 réunies et présentées ensemble :
   rejeux reproductibles, première divergence structurée, cause sourcée et
   contrat RED ;
4. une porte humaine dédiée, distincte des deux portes de fusion de la vague,
   prise avant tout code dans `gba-cpu` ou `gba-mem`.

Aucun ajustement empirique, aucune ancre, aucun offset plat, aucun calage,
aucun special-casing de suite, de PC ou de touche, aucune modification de la
table `1S+nI` ni recopiage de verdict ne constituent une preuve. Ce document
ne rouvre pas l'investigation HLE et ne modifie aucune décision.

## 6. Invariants conservés

- Aucun ticket de cycles n'est ouvert dans l'état final ; les vagues de mesure
  et de clôture n'écrivent aucun code dans `gba-cpu` ni `gba-mem`.
- Aucune assertion n'est supprimée ni reformulée ; aucun `#[ignore]` n'est
  ajouté hors des sondes RED délibérées.
- `gba-core` est intact ; les échanges entre crates restent des contrats
  publics, sans dépendance circulaire.
- Déterminisme strict : le `Scheduler` demeure l'unique horloge, sans accès à
  l'horloge système ni génération aléatoire, avec dispatch statique dans les
  boucles critiques.
- Le mode de fusion Pull request / merge-commit et les deux portes humaines
  par vague restent inchangés.

## 7. Mise à jour factuelle W30/W31 — sans décision nouvelle

Cette section ne modifie ni l'état final des vagues W1–W21, ni les décisions
rappelées plus haut, ni les portes. Elle consigne l'état postérieur des suites,
sans valeur de verdict, de score, de PC ni d'ancre recopiée.

### SIO Normal

Le NO-GO de clôture est maintenu. La divergence historique du `subs pc,lr,#4`
a disparu après PR #191 : le préfixe commun, du vecteur IRQ au `subs` inclus,
est de 80 instructions / 160 cycles des deux côtés. La première divergence
s'est déplacée vers l'épilogue BIOS agrégé, non appariable en HLE ; aucune
cause matérielle nouvelle n'est qualifiée et aucun cycle n'est ajouté.
L'écart final `r6` passe de 7 à 13, non attribué, sans compensation. La preuve
de conformité sur toute la fenêtre mesurée fait défaut : classement
`unclassified` conservé, aucun ticket de cycles ni contrat QA sollicité.
L'[ADR-019](../architecture/adr/019-reouverture-sio-normal.md) reste au statut
**Proposé** : ses critères de levée ne sont pas promus unilatéralement.

### HLE `swi 0x20000`

La cause est qualifiée au sens des quatre critères de l'ADR-017, avec deux
réserves : artefact W18 original perdu (fenêtre reconstruite depuis
`roms/suite.gba`) et étiquetage `STRH` / `str` différent aux rangs 12–13 de
l'instrumentation. Au rang 14, la référence mesure 3 cycles contre 625 après
#191 (607 avant #191). Le résidu d'appariement entre observation agrégée et
BIOS interprétée demeure. La situation est celle d'une **cause qualifiée,
arbitrage en attente** : aucun ticket de cycles, aucun cycle nouveau, aucune
levée de NO-GO et aucune porte humaine dédiée franchie ; voir
[l'ADR-016](../architecture/adr/016-modele-bios-hle.md).

### VBlank et issue #193

Sur `roms/sky.gba`, le comportement est **CONFORME** : un appel `SWI 0x05` par
frame active, retour calé sur le VBlank suivant, une itération de boucle par
frame. L'affirmation « ~4 600 cycles / 1–4 itérations » de l'issue #193 n'est
pas reproduite. Deux écarts résiduels sont documentés, sans correctif proposé :
dépassement d'une instruction du budget `step_frames` et environ 14 frames
d'amorçage sans appel SWI.

Pour le reste de l'issue #193, les contrats multi-BG P0 sont fusionnés (#197)
et l'implémentation est lancée, non livrée ; les contrats `tap_keys` /
`read_bg_tile` sont fusionnés (#196) avec implémentation lancée, non livrée.
L'alias de capture est livré (#195) et le cadrage `load_rom` est livré (#194) au
statut **Proposé** : aucune implémentation de chargement en session n'est
annoncée. Un contrat fusionné ne vaut ni implémentation livrée ni porte de
fusion.

## 8. Mise à jour factuelle W33/W34/W27 — sans décision nouvelle

Registre factuel : [`docs/roadmap/statut-livraisons.md`](./statut-livraisons.md) — renvoi unique aux livraisons déjà consignées, sans décision nouvelle.

Cette section complète la section 7, qui date un état antérieur et demeure
inchangée. Elle ne supprime ni ne reformule aucun constat historique, ne rouvre
aucune décision, ne lève aucune porte et ne recopie aucune valeur de verdict,
de score, de PC, de cycle, d'ancre ni de compteur de contrôle. Le NO-GO /
ESCALADE W14-03, le classement `unclassified`, l'arbitrage HLE en attente et
les six sondes WIP restent maintenus. La release n'est pas déclarée prête.

- **Issue #193 — fermée le 2026-12-11.** Les paragraphes précédents décrivent
  l'état des travaux à leur date ; les livraisons ci-dessous sont postérieures
  et ne les réécrivent pas.
- **Multi-BG P0 — livré.** Contrats #197, puis implémentation #198 fusionnés.
- **`tap_keys` / `read_bg_tile` — livré.** Contrats #196, puis implémentation
  #199 fusionnés.
- **`load_rom(path)` — livré.** Cadrage #194, contrat T2 #203 et
  implémentation #204 fusionnés : capacité fournie par un `ChargeurRom`
  injecté, avec refus par défaut hors capacité. Le code réside dans
  `crates/gba-mcp/src/lib.rs` et la résolution de chemin dans
  `crates/gba-app/src/main.rs`. Le document `docs/proposition/load-rom-hote.md`
  conserve son statut historique **Proposé**.
- **Vague W34 — livré.** Contrats #206, investigation HLE #207 et intégration
  #208 : reset effectif de l'App hôte, chemin ROM refusé vide et lecture
  bornée. L'investigation HLE ne lève pas l'arbitrage en attente et n'ouvre
  aucun ticket de cycles.
- **Vague W27 — synthèse des artefacts de mesure livrée.** La synthèse #209 est
  fusionnée ; le classement demeure `unclassified` et le NO-GO est maintenu.
  Aucune levée de porte, aucun droit de correctif et aucune valeur de mesure
  recopiée ici.
- **Convention des worktrees — #205.** Les worktrees sont sous
  `.worktree/<nom>` ; cette convention ne réécrit pas les cheminements
  historiques hors dépôt déjà consignés.
