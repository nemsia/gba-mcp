# ADR-019 : Réouverture cadrée du dossier SIO Normal — phase A sans modification de cycles (W27)

- **Date :** 2026-12-11
- **Statut :** **Proposé** — aucune décision normative nouvelle, aucune porte franchie
- **Auteur :** `@architect`
- **Crates impactés :** aucun ; `gba-core`, `gba-cpu`, `gba-mem`, `tests/`, scripts,
  manifestes, CI, ROM et verdict restent inchangés. Deux documents nouveaux
  seulement, sous `docs/`.

## Contexte

La dette SIO Normal est ouverte depuis W11. Le ticket W14-03, seul ticket de
cycles de la vague W14, reste **NO-GO / ESCALADE au Chef de Projet** : aucune
dérive, aucun contrat et aucun code n'ont été livrés pour ce ticket, et le
rapport d'infirmation est conservé hors dépôt. Aucune vague ultérieure n'a levé
ce NO-GO ; les niveaux de mesure successifs n'ont produit ni cause qualifiée au
sens de l'ADR-017 ni contrat RED portant une cause au sens de l'ADR-015.

L'hypothèse W12 d'un déficit uniforme causé par `IntrRet` non exécuté sur le
chemin sans handler a été **infirmée** : la ROM épinglée montre que `no_handler`
retourne au stub BIOS sans traverser `IntrRet`, joignable seulement depuis
`got_handler`, et l'amendement de l'ADR-009 interdit de facturer cet épilogue sur
ce chemin. Le sous-agent S2-28 a été arrêté avant tout code ; la re-dérivation
S9-06 a verrouillé l'infirmation sans proposer de correctif.

L'infirmation W14-03 est du même ordre : la fenêtre tracée du chemin SIO Normal
sans handler a été alignée mot pour mot sur la table `1S+nI` immuable de
`tests/cpu_halt_irq.rs`, y compris sur le chemin sans handler. L'écart uniforme
du journal SRAM reste la différence entre la colonne « Got » du harnais et la
colonne `expected` de `roms/mgba-suite/src/sio-timing.c` : c'est un diagnostic,
non une somme d'étapes matérielles manquantes. Le miroir IWRAM et l'offset plat
sont également infirmés. Aucune assertion n'a été modifiée, aucun `#[ignore]`
ajouté et aucun résultat de mesure n'a été converti en valeur d'implémentation.

Le Chef de Projet a **explicitement autorisé la réouverture du dossier**, en
choisissant la « phase A » : une dérivation neuve, sans modification de cycles.
À la date du cadrage, la dérive `@dev-core` lancée en parallèle n'avait pas
encore rendu de conclusion.
Cette ADR enregistre le cadre de la réouverture ; elle ne préjuge ni la cause,
ni le correctif, ni le résultat de cette dérive en cours. GBATEK reste la source
de vérité matérielle, et aucune mesure n'injecte de cycle, d'instruction ou de
valeur attendue dans le modèle.

## Décision du Chef de Projet — cadre de réouverture, non une qualification

Cette section consigne l'autorisation de réouvrir le dossier et les conditions
qui bornent la phase A. Elle ne modifie aucune décision antérieure et ne crée
aucun droit de correctif.

### 1. Dérive neuve, sans reprise des hypothèses infirmées

La phase A est une dérivation matérielle sans modification de cycles. Aucune
reprise de l'hypothèse infirmée n'est admise : ni `IntrRet` sur le chemin sans
handler, ni miroir IWRAM, ni offset plat, ni reconstitution d'un coût depuis la
colonne `expected` du harnais ou depuis un écart agrégé. Une hypothèse déjà
infirmée ne redevient pas recevable par proximité avec une nouvelle mesure.

La dérive repart de **GBATEK** — rubrique précise, avec énoncé du comportement
qu'elle établit — et des **sources mGBA épinglées**, notamment
`roms/mgba-suite/src/sio-timing.c` pour la fenêtre SIO. La source épinglée doit
décrire le chemin réellement exécuté, pas un analogue structurel ; sa ligne est
citée avec son identifiant de source. Conformément à l'ADR-003, `roms/` n'est
jamais lu à l'exécution des tests, et la colonne `expected` n'est jamais une
provenance matérielle : elle décrit un résultat à atteindre, pas un chemin
exécuté.

La table `1S+nI` et `tests/cpu_halt_irq.rs` restent **immuables**. Elles sont
une contrainte déjà dérivée, pas une valeur ajustable : un appariement qui les
contredirait serait une mesure invalide ou une hypothèse à infirmer, jamais une
invitation à modifier la table.

### 2. Critères de levée du NO-GO, dans l'ordre

Aucun critère ne se substitue à un autre et aucun n'est franchi par anticipation.
Le NO-GO reste entier tant que la séquence complète n'est pas réunie.

1. **Cause matérielle sourcée GBATEK et reproductible ×2.** La cause est
   rattachée à une rubrique GBATEK précise qui énonce le comportement matériel
   invoqué, et à une ligne de source épinglée décrivant le chemin exécuté. Deux
   rejeux intégraux de la même exécution déterministe produisent le même
   appariement d'événements et la même première divergence structurée (ADR-013,
   ADR-014, ADR-017, ADR-018). PC et mnémonique sont des contrôles d'alignement,
   jamais des valeurs à décaler. Un rejeu divergent, une mesure incomplète ou
   une cause seulement plausible laisse le dossier `unclassified`.
2. **Contrat QA RED portant cette cause, fusionné par le Chef de Projet.** Le
   contrat est armé dans `tests/` par `@qa-reviewer`, sous la responsabilité
   d'un seul écrivain, et porte la cause qualifiée par sa rubrique GBATEK et sa
   source épinglée, non par un écart agrégé. Sa preuve est un journal
   `--ignored --nocapture` (code 101) montrant l'échec sur cette cause, avec
   compilation intacte et fixture présente. Aucune assertion existante n'est
   modifiée ni supprimée ; aucun `#[ignore]` n'est ajouté hors WIP. La fusion de
   ce contrat est une décision humaine distincte, prise par le Chef de Projet.
3. **Un seul ticket de cycles `gba-cpu`/`gba-mem` (ADR-006).** Après cette
   fusion seulement, un ticket neuf est ouvert à `@dev-core` avec un sous-agent
   propre et un brief prescriptif qui borne crate, branche, tests ciblés,
   preuves exigées et hors-objectif. Aucun autre ticket de la vague n'écrit le
   modèle de cycles ; un seul agent écrit un fichier ou un crate donné.
4. **Verdict 14 suites rejoué avant/après avec attribution par ticket.**
   L'orchestrateur rejoue seul le verdict de référence et consigne les deux
   journaux dans la section LEDGER générée, sans recopier de valeur dans une
   assertion ni dans une prose. Le verdict est attribué par ticket ; un gate
   vert ne constate pas un verdict et ne remplace ni une preuve ni une porte.
5. **Porte humaine de fusion.** La fusion finale de la PR en *merge-commit*
   reste humaine. Aucun sous-agent ne pousse, n'ouvre de PR ni ne fusionne ; le
   sous-agent s'arrête avant la porte. Un verdict rejoué ne vaut pas autorisation
   de fusion.

### 3. Interdictions rappelées

Aucun calage, aucun offset plat, aucune ancre de score, aucune valeur de verdict,
de score ou de cycle d'oracle, aucune colonne `expected` comme provenance, aucun
special-case de suite, de PC ou de touche, aucun ajustement empirique destiné à
reconstituer un score (décision CP S2-17). Un écart brut n'est pas une cause et
une ressemblance avec un comportement connu n'est pas une preuve.

`gba-core` reste intact : aucun trait, champ, variante, signature, constante
d'adressage ni commentaire normatif n'est modifié par cette réouverture. Le
`Scheduler` reste l'unique horloge, le dispatch reste statique `<B: Bus>` sans
`dyn Bus` ni `Arc<Mutex<...>>`, et le sens de dépendance reste
`gba-cpu`/`gba-mem`/`gba-ppu`/`gba-apu`/`gba-mcp` → `gba-core`. Aucun
`.unwrap()`, `.expect()`, `panic!`, `unsafe`, accès à l'horloge système ni
tirage aléatoire n'est introduit dans `crates/*`.

### 4. Statut et effets immédiats

Le statut reste **Proposé** tant que la cause n'est pas sourcée et que le
contrat RED n'est pas fusionné par le Chef de Projet. Cette ADR n'ouvre aucun
ticket de cycles, n'arme aucun contrat, n'autorise aucun code dans `gba-cpu` ou
`gba-mem`, ne touche ni à une assertion ni à un `#[ignore]`, et n'annonce aucun
gain. Le NO-GO / ESCALADE W14-03 est conservé jusqu'à la levée complète des
critères ci-dessus. La présente PR est limitée aux deux documents W27 et ne
franchit aucune porte humaine.

## État factuel des suites — W30/W31 (sans changement de statut)

Cette section consigne des constats postérieurs au cadrage. Elle ne modifie
ni le statut **Proposé**, ni les cinq critères de la section 2, ni le
NO-GO / ESCALADE W14-03, et ne franchit aucune porte.

### SIO Normal — NO-GO maintenu pour la clôture

La réévaluation en lecture seule conduite après la fusion de PR #191 constate
que la divergence historique du `subs pc,lr,#4` a disparu : du vecteur IRQ au
`subs` inclus, le préfixe commun est de 80 instructions / 160 cycles des deux
côtés. La première divergence s'est déplacée vers l'épilogue BIOS agrégé, qui
n'est pas appariable en HLE (ADR-016/018) : il s'agit d'un écart de
granularité d'observation déjà documenté, non d'une cause matérielle nouvelle
au sens de l'ADR-017. L'écart final du registre `r6` au point de frontière
passe de 7 à 13 ; il reste non attribué, sans compensation ni cycle ajouté.

La preuve de conformité sur toute la fenêtre mesurée fait donc toujours défaut.
Le résidu reste `unclassified`, le NO-GO / ESCALADE W14-03 est maintenu pour la
clôture du dossier, et aucun ticket de cycles ni contrat QA nouveau n'est
sollicité. Toute levée resterait soumise à la séquence cumulative de la
section 2 et à une porte humaine dédiée.

### Autres suites consultées

La cause de la divergence HLE du `swi 0x20000` est qualifiée au sens de
l'ADR-017, avec deux réserves de provenance consignées dans l'ADR-016 ; elle
n'ouvre aucun ticket et ne lève aucune porte. La mesure VBlank sur
`roms/sky.gba` est conforme, sans correctif proposé. Ces points sont consignés
dans la [synthèse du programme](../../roadmap/synthese-programme.md).

## Conséquences

- **Avantages :** la réouverture est cadrée sans préjuger de la cause ; la
  dérive parallèle peut aboutir ou échouer sans créer de droit de correctif ;
  l'ordre des preuves et des portes reste vérifiable par l'orchestrateur.
- **Contraintes :** `@dev-core` dérive hors dépôt et ne modifie aucun cycle en
  phase A ; `@qa-reviewer` n'arme le contrat RED qu'après une cause qualifiée ;
  l'orchestrateur porte le verdict, l'attribution par ticket et les portes ;
  `@architect` se limite au cadrage documentaire et à toute évolution
  ultérieure de `gba-core` par une décision distincte.
- **Inertie :** aucune valeur numérique de cycle, de verdict, de score ou
  d'oracle n'est recopiée ici ; aucun comportement observable, aucun script,
  aucun manifeste, aucune ROM, aucune assertion et aucun test n'est modifié.

## Croisements

- [ADR-003 : ROMs de référence et bus mémoire](./003-roms-et-bus.md) — sources
  épinglées hors dépôt, aucune lecture de `roms/` à l'exécution, verdict non
  recopié.
- [ADR-006 : vagues d'intégration](./006-vagues-integration.md) — au plus un
  ticket de cycles `gba-cpu`/`gba-mem` par vague et un seul écrivain par fichier.
- [ADR-008 : événement `SioComplete`](./008-evenement-sio-complete.md) —
  frontière d'achèvement série inchangée.
- [ADR-009 : fenêtre d'IRQ matérielle pour `Halt`](./009-fenetre-irq-halt.md) —
  infirmation `IntrRet`, table `1S+nI` immuable.
- [ADR-013 : mesure différentielle instruction par instruction](./013-mesure-differentielle-instruction.md),
  [ADR-014 : environnement reproductible de mesure](./014-environnement-reproductible-de-mesure.md)
  et [ADR-018 : appariement par événements matériels datés](./018-appariement-evenements-materiels.md)
  — forme de la mesure et reproductibilité, sans cycle fabriqué.
- [ADR-015 : ticket de cycles conditionnel](./015-ticket-cycles-conditionnel.md)
  et [ADR-017 : qualification d'une cause matérielle sourcée](./017-qualification-cause-materielle.md)
  — quatre preuves cumulatives, contrat RED et porte humaine dédiée conservés.
- [ADR-016 : modèle BIOS HLE](./016-modele-bios-hle.md) — l'écart structurel
  reste `unclassified` ; cette réouverture ne le départage pas sur le plan
  matériel.
