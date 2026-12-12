# Note de nettoyage des artefacts hors dépôt — 2026-12-12

- **Objet :** consigner la suppression d'artefacts de mesure qui étaient hors
  dépôt par décision, et l'absence de chemins désormais cités par les synthèses
  versionnées.
- **Nature :** constat factuel d'environnement. Aucune décision n'est prise,
  aucune porte n'est franchie, aucune release n'est déclarée prête. Aucun fichier
  du dépôt, aucune assertion, aucun test, aucun script ni aucune ROM n'est modifié
  par ce nettoyage.
- **Portée :** les synthèses versionnées citent des chemins désormais absents ;
  ces références sont conservées telles quelles comme provenance historique, sans
  reconstitution des rapports et sans conclusion matérielle.

## Répertoires supprimés

Le 2026-12-12, les répertoires hors dépôt suivants ont été supprimés :

- `/home/nemsia/opencode/w27-tools` ;
- `/home/nemsia/opencode/w34-tools` ;
- `/tmp/opencode/w27-sio-derivation`.

Les synthèses versionnées qui citent ces chemins les désignent désormais comme
absents : [synthèse des mesures W27](./synthese-mesure-sio-w27.md),
[investigation HLE W34](./investigation-hle-w34.md), [synthèse finale, §8](../roadmap/synthese-programme.md),
[backlog W27](../roadmap/backlog-vague-w27.md) et
[encart factuel de `load_rom`](./load-rom-hote.md). Le
[registre factuel des livraisons](../roadmap/statut-livraisons.md) renvoie à ces
documents d'origine.

## Empreintes des rapports supprimés

Les empreintes ci-dessous reproduisent celles consignées le 2026-12-12 dans la
note de nettoyage. Elles identifient des fichiers supprimés hors dépôt : ce sont
des provenances autorisées, pas des contenus de mesure, ni des PC, cycles,
scores, verdicts, ancres ou compteurs de contrôle.

```text
6a2bdb273f4085d671740632eeb46b298cafc8b1ddcd1a8338757319fadb6c76  /home/nemsia/opencode/w27-tools/artifacts/mesure-w27-sio.md
35930d9b1256f2e0be786fa07ea6030388e96d7f05194790e761d74321cf362e  /home/nemsia/opencode/w27-tools/artifacts/emu/trace-emulateur-w27.md
e9fcba3e90fed69f7a20267972c15066d3b54d85cc7743706a52628254509a2b  /home/nemsia/opencode/w34-tools/artifacts/rapport-hle-w34.md
a8353688da739e174b714738f032e3111dee7d48eacbc349a47bcde09b45dd40  /tmp/opencode/w27-sio-derivation/rapport-w27-02.md
```

## Invariants conservés

- Aucune valeur de mesure, aucun PC, cycle, score, verdict, aucune ancre ni aucun
  compteur de contrôle n'est recopié dans cette note ; les faits chiffrés restent
  dans les pièces citées, et les rapports supprimés ne sont pas reconstitués.
- L'absence des artefacts est un état d'environnement documenté, jamais une cause
  matérielle ni une preuve de divergence.
- Le NO-GO / ESCALADE W14-03, le classement `unclassified`, l'arbitrage HLE en
  attente et les six sondes WIP sont maintenus ; aucune porte humaine n'est
  franchie et la release n'est pas déclarée prête.
