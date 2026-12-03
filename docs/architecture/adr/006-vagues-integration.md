# ADR-006 : Vagues de tickets sur branche d'intégration

- **Date :** 2026-12-03
- **Statut :** Accepté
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

Une **vague** regroupe deux ou trois tickets indépendants déclarés dans le
backlog par une colonne `Vague`. Une vague produit deux PR :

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
- **Contraintes :** les branches de ticket ne passent pas par la CI, donc
  l'orchestrateur doit exécuter localement les deux scripts et en laisser la
  trace ; `release_check.sh`, qui exige la branche `main`, s'exécute après la
  fusion humaine ; toute documentation normative doit conserver la mention du
  mode de fusion retenu, contrôlée par `check-doc-drift.sh`.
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
