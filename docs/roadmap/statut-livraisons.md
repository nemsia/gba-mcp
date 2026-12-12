# Registre factuel des livraisons déjà consignées

- **Nature :** point de consultation unique pour les livraisons qui figurent déjà
  dans plusieurs documents. Ce registre ne décide rien, ne rouvre aucune décision,
  ne lève aucune porte et ne déclare aucune release prête.
- **Portée :** uniquement des états livrés, des références de Pull request et des
  renvois vers les documents d'origine. Aucune valeur de verdict, de score, de PC,
  de cycle, d'ancre ni de compteur de contrôle n'est recopiée ici.
- **Invariants conservés :** NO-GO / ESCALADE W14-03, classement `unclassified`,
  arbitrage HLE en attente et six sondes WIP maintenus. Les sections
  « Mise à jour factuelle » des documents cités datent un état antérieur et ne
  sont ni supprimées ni reformulées.

## Livraisons consignées

| Livraison | État | Référence PR | Document d'origine |
| :--- | :--- | :--- | :--- |
| Issue `#193` | Fermée le 2026-12-11 ; les états antérieurs « lancée, non livrée » sont conservés tels quels | Clôture de l'issue `#193`, consignée en PR #210 | [Synthèse finale, §8](./synthese-programme.md) ; [backlog W27, « Mise à jour factuelle »](./backlog-vague-w27.md) ; [encart factuel de `load_rom`](../proposition/load-rom-hote.md) |
| Multi-BG P0 | Livré | #197 (contrats), #198 (implémentation) | [Synthèse finale, §8](./synthese-programme.md) ; [backlog W27](./backlog-vague-w27.md) ; [encart `load_rom`](../proposition/load-rom-hote.md) |
| `tap_keys` / `read_bg_tile` | Livré | #196 (contrats), #199 (implémentation) | [Synthèse finale, §8](./synthese-programme.md) ; [backlog W27](./backlog-vague-w27.md) ; [encart `load_rom`](../proposition/load-rom-hote.md) |
| `load_rom(path)` | Livré : capacité fournie par un `ChargeurRom` injecté, refus par défaut hors capacité ; statut historique **Proposé** du cadrage conservé | #194 (cadrage), #203 (contrat T2), #204 (implémentation) | [Proposition `load_rom`](../proposition/load-rom-hote.md) ; [synthèse finale, §8](./synthese-programme.md) ; [backlog W27](./backlog-vague-w27.md) |
| Convention des worktrees | Livré : les worktrees sont sous `.worktree/<nom>` ; les cheminements historiques hors dépôt ne sont pas réécrits | #205 | [Flux Git](../workflow/git-workflow.md) ; commandes `.opencode/commands/ticket.md` et `.opencode/commands/wave.md` ; [synthèse finale, §8](./synthese-programme.md) |
| Vague W34 | Livré : reset de l'App hôte, chemin ROM refusé vide et lecture bornée ; arbitrage HLE en attente | #206 (contrats), #207 (investigation HLE), #208 (intégration) | [Investigation HLE W34](../proposition/investigation-hle-w34.md) ; [synthèse finale, §8](./synthese-programme.md) ; [backlog W27](./backlog-vague-w27.md) |
| Vague W27 — synthèse des artefacts de mesure | Livré : synthèse des artefacts SIO Normal, sans levée de porte ni droit de correctif | #209 | [Synthèse des mesures W27](../proposition/synthese-mesure-sio-w27.md) ; [synthèse finale, §8](./synthese-programme.md) ; [backlog W27](./backlog-vague-w27.md) |
| Mise à jour factuelle W33/W34/W27 | Livré : trois ajouts factuels sans décision nouvelle, sans réécriture des sections antérieures | #210 | [Synthèse finale, §8](./synthese-programme.md) ; [backlog W27, « Mise à jour factuelle »](./backlog-vague-w27.md) ; [encart factuel de `load_rom`](../proposition/load-rom-hote.md) |
| Dossier d'arbitrage HLE | Livré : dossier de lecture pour le Chef de Projet, aucune option retenue ni exécutée | #212 | [Dossier d'arbitrage HLE](../proposition/arbitrage-hle-classification.md) |
| Outillage d'orchestration du verdict | Livré : script d'orchestration des journaux du verdict de référence, sans modifier les garde-fous ni déclarer la release prête | #213 | `scripts/verdict_run.sh` ; [dossier d'arbitrage HLE](../proposition/arbitrage-hle-classification.md) |

## Lecture du registre

- Une référence de Pull request identifie une livraison déjà fusionnée ; elle ne
  constitue ni une décision structurante supplémentaire ni une porte franchie.
- Un contrat fusionné n'est pas une preuve de livraison supplémentaire ; les états
  ci-dessus reprennent ceux des documents d'origine, sans extrapolation.
- Le nettoyage des artefacts hors dépôt du 2026-12-12 est consigné séparément dans
  [la note de nettoyage](../proposition/nettoyage-artefacts-w27-w34.md) : les
  empreintes qui y figurent sont des provenances, non des mesures.
- Toute divergence entre ce registre et un document d'origine se résout en faveur
  du document d'origine ; ce registre ne le modifie pas et ne le remplace pas.
