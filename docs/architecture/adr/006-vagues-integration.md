# ADR-006 : Vagues de tickets sur branche d'intégration

- **Date :** 2026-12-03
- **Statut :** Accepté — amendé le 2026-12-08 (concurrence des tickets, voir §« Amendement du 2026-12-08 »)
- **Auteur :** `@architect`
- **Crates impactés :** aucun — outillage (`scripts/`), commandes OpenCode et documentation

## Contexte

Le pipeline en 5 étapes produit environ cinq Pull Requests et deux portes
humaines par ticket : cadrage, contrats TDD, éventuel contrat d'architecture,
implémentation, livraison du backlog et rafraîchissement du ledger. Sur une
période de six jours, le dépôt a vu 92 PR, dont 37 en une seule journée, et la
moitié des PR de documentation modifiaient dix lignes ou moins. La médiane
entre ouverture et fusion est de quelques minutes : la PR n'est plus le lieu de
la revue, elle en est la cérémonie. Parallèlement, une cinquantaine de worktrees
restaient présents après fusion, pour 48 Go de répertoires de compilation.

Le cloisonnement par rôle (`dev-core`, `dev-media`, `dev-mcp`) permet
pourtant de faire travailler plusieurs agents sur des crates disjoints. Le mode
par ticket en file unique n'exploite pas cette propriété. En revanche, les
tickets de cycles du CPU et du bus partagent un score global — le verdict
14 suites — et les mêmes fichiers chauds : deux réglages de timing dans la même
vague rendraient une régression difficile à attribuer.

## Décision

Une **vague** regroupe plusieurs tickets indépendants déclarés dans le backlog
par une colonne `Vague`. Une vague produit deux PR ; une PR de contrats
complémentaire peut s'ajouter en cas d'escalade (voir l'amendement du
2026-12-08) :

1. `test/<vague>-contracts` — cadrage du backlog et contrats TDD de tous les
   tickets, annotés `#[ignore = "WIP"]`, fusionnés sur `main` par le Chef de
   Projet avant tout code ;
2. `integ/<vague>` — toutes les implémentations, fusionnées ticket par ticket
   dans la branche d'intégration, puis fusionnées sur `main` par le Chef de
   Projet en **merge-commit**.

Chaque ticket garde son worktree, sa branche `feat/*` ou `fix/*` créée depuis
`integ/<vague>`, un sous-agent neuf et un brief prescriptif. L'orchestrateur
relance `gate.sh`, exécute `check-perimeter.sh` et mesure le verdict 14 suites
avant chaque fusion dans la branche d'intégration, qu'il effectue avec un
commit de fusion (`--no-ff`) en consignant le tableau avant/après dans le
message. Le verdict reste donc mesuré par ticket et `git bisect` reste
utilisable sur la branche d'intégration. Le worktree du ticket est supprimé
juste après sa fusion.

### Amendement du 2026-12-08 — concurrence des tickets d'une vague

Le mode par vague n'impose **pas** une file unique d'exécution. Plusieurs
tickets de la même vague peuvent travailler **simultanément** dès lors que
leurs périmètres d'écriture sont disjoints : un fichier ou un crate donné
n'a qu'un seul agent écrivain à la fois, conformément au champ `perimeter:`
de sa fiche et au brief prescriptif du ticket. La concurrence ne dispense
ni du worktree propre, ni du sous-agent neuf par ticket, ni du brief, ni du
re-run des contrôles, ni des portes humaines. Deux agents ne doivent jamais
écrire le même fichier ou le même crate, y compris en lecture-écriture
différée sur la même branche.

Invariant conservé : **au plus un ticket par vague modifie le modèle de
cycles de `gba-cpu` ou `gba-mem`**, sauf décision explicite et documentée du
Chef de Projet. Un ticket qui ne touche pas aux cycles (documentation, tests,
garde-fous, MCP) peut donc avancer en parallèle du ticket de cycles, à
condition de rester hors de ses fichiers. Si la dérivation d'un déficit de
cycles est infirmée, le ticket de cycles est arrêté et aucun autre ticket ne
peut ouvrir une branche de cycles tant que la dérivation n'a pas été
refaite.

L'attribution reste **par ticket**, malgré la concurrence : chaque ticket
est fusionné séparément dans `integ/<vague>` par un commit de fusion dédié
(`--no-ff`), précédé du re-run de `gate.sh`, du contrôle de périmètre et du
verdict 14 suites avant/après, consignés dans le message de fusion. Les
fusions successives sont donc attribuables, `git bisect` reste utilisable et
le verdict n'est jamais agrégé en un lot indifférencié. Le Chef de Projet
fusionne ensuite la PR d'intégration en **Pull request / merge-commit** ;
les deux portes humaines ne changent pas.

Quand une escalade révèle une surface contractuelle non couverte, une PR de
contrats complémentaire (`test/<vague>-support-contracts`, dite PR A2) peut
être ouverte : elle est fusionnée par le Chef de Projet avant toute
implémentation de ces tickets, au même titre que la PR de contrats initiale.
Ce mécanisme n'ajoute pas de troisième porte ordinaire à la vague : il ne
se déclenche que sur escalade documentée.

**Code Mode :** la règle de concurrence peut être mise en œuvre avec les
agents Code Mode lorsque la configuration de l'opérateur active
`experimental.codemode_agents`. C'est un outil **possible**, pas une
obligation de configuration, et aucun nombre d'agents simultanés n'est codé
en dur : le degré de parallélisme découle des périmètres réellement disjoints
et de l'invariant du ticket de cycles unique.

`scripts/check-perimeter.sh` et `scripts/check-branch-integrity.sh` acceptent
le préfixe `integ/*` et lisent leur base de diff dans `GBA_DIFF_BASE` (défaut
`origin/main`). Sur une branche de ticket, l'orchestrateur positionne cette
variable à `integ/<vague>` pour que le diff ne contienne que le ticket courant.
Sur `integ/*`, la déduction de rôle depuis le nom de branche est remplacée par
les contrôles globaux ; le périmètre par crate est vérifié localement sur
chaque ticket avant sa fusion dans la vague.

Règle d'admissibilité : les dépendances sont livrées ou intra-vague, et au plus
un ticket par vague modifie le modèle de cycles de `gba-cpu` ou `gba-mem`.
`tests/README.md` est régénéré une seule fois par vague depuis les deux
journaux de verdict réels, jamais édité à la main.

## Conséquences

- **Avantages :** deux PR et deux portes humaines pour plusieurs tickets, au
  lieu de deux par ticket ; la revue humaine se déplace vers les deux endroits
  où elle apporte une décision (spécification et livraison) ; aucune dérive de
  worktrees ; traçabilité du verdict conservée ticket par ticket.
- **Concurrence bornée :** les tickets de périmètres disjoints peuvent être
  exécutés en parallèle, mais l'attribution reste unitaire — un commit de
  fusion et un verdict rejoué par ticket, un seul écrivain par fichier.
- **Contraintes :** les branches de ticket ne passent pas par la CI, donc
  l'orchestrateur doit exécuter localement les deux scripts et en laisser la
  trace, y compris quand plusieurs tickets avancent en parallèle ;
  `release_check.sh`, qui exige la branche `main`, s'exécute après la fusion
  humaine ; toute documentation normative doit conserver la mention du mode
  de fusion retenu, contrôlée par `check-doc-drift.sh`.
- **Invariants conservés :** TDD avant le code, assertions QA intouchables,
  sous-agent propre par ticket, brief prescriptif, garde-fous anti-calibration,
  escalade après trois échecs identiques, continuité dans git plutôt que dans
  l'état d'une session (ADR-005), portes humaines de fusion.

## Alternatives écartées

- **Une PR par ticket inchangée :** le coût mesuré vient du nombre de
  cérémonies par ticket, pas du nombre de tickets ; garder ce rythme ne corrige
  ni les fusions rapides ni les worktrees résiduels.
- **Un gros merge sans mesure intermédiaire :** un verdict global en fin de
  vague ne permet plus d'attribuer une régression à un ticket ; l'historique
  récent montre des interactions entre tickets de timing, dont l'une a fait
  gagner des cycles à une suite en en perdant à une autre.
- **Une boucle de reviewer automatique :** le pilote ADR-005 a mesuré une
  augmentation de coût sans gain de prompts humains ; la vague reste une
  enveloppe fine autour de `/ticket`.

## Vérification

Contrats QA ajoutés dans `tests/vague_workflow.rs` : base de diff configurable
dans les deux scripts, acceptation de `integ/*`, et nombre d'étapes de
`gate.sh` inchangé. `gate.sh`, `check-perimeter.sh`, `check-doc-drift.sh` et la
CI doivent être verts ; un contrôle manuel sur une branche `integ/*` fictive
contenant un `#[ignore]` ajouté doit échouer. La première vague pilote doit
montrer deux PR, un verdict par ticket, aucun worktree résiduel et un ledger
régénéré depuis les journaux réels.
