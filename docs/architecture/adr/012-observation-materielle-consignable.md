# ADR-012 : Observation matérielle consignable

- **Date :** 2026-12-08
- **Statut :** Accepté
- **Auteur :** `@architect`
- **Crates impactés :** `gba-core` (contrats existants, inchangés), `gba-mcp` (`Session`/`Snapshot`, consignation livrée W14), `gba-cpu`/`gba-mem`/`gba-ppu`/`gba-apu` (chemins de production des observations), `tests/` (contrats de restauration)

## Contexte

L'ADR-001 impose que tout état matériel soit `Serialize + Deserialize`
pour le *Time-Travel* : une frame consignée doit restaurer la machine
complète, pas seulement PC, mémoire et clavier. L'ADR-004 ajoute que
le `Scheduler` appartient au bus et que le temps n'avance que par les
cycles déjà comptés : une observation ne peut pas être prétexte à faire
avancer l'horloge.

Trois décisions antérieures ont ouvert des canaux d'observation sans
modifier ce modèle : la fenêtre d'IRQ (`IrqWindow`, `Bus::irq_window`,
ADR-009), la lecture vidéo pure (`Bus::raw_read16`, ADR-011) et le pont
d'écritures audio (`AudioRegisterWrite`, `note_audio_write` /
`drain_audio_writes`, ADR-007). W14 a rendu ces trois états *consignables*
dans `Session` et `Snapshot` : champs `irq_window`, `video_raw_read` et
`pending_audio_writes`, tous `#[serde(default)]`, copiés à la
consignation et réaffectés à la restauration. Les contrats armés de W14
ont démontré l'aller-retour de sérialisation en injectant les valeurs par
JSON ; ils ne démontrent pas qu'un chemin d'exécution les produit.

L'audit de W14 a donc laissé une dette ouverte : aucun producteur
automatique n'alimente ces champs pendant l'exécution. Un rembobinage
restitue aujourd'hui fidèlement des valeurs par défaut, pas une
observation matérielle. Confondre les deux états reviendrait à faire
passer une preuve de sérialisation pour une preuve d'émulation. Cette
décision fixe le vocabulaire et la règle de production, sans changer les
décisions des ADR citées.

## Décision

### 1. « Consignable » et « alimenté » sont deux propriétés distinctes

- **Consignable :** la valeur possède un champ sérialisable dans `Session`
  et dans `Snapshot`, avec `#[serde(default)]` pour les sessions
  antérieures, et ce champ est copié à la consignation puis restauré tel
  quel. Cette propriété est **acquise en W14** pour les trois canaux ;
  elle garantit le transport et le rejeu de la valeur, pas son origine.
- **Alimenté :** un chemin d'exécution réel a écrit la valeur observée
  dans le champ avant la consignation. Cette propriété est **absente**
  des trois canaux à cette date ; la dette correspondante est ouverte en
  W15. Tant qu'elle est absente, le champ conserve sa valeur par défaut
  et ne doit pas être interprété comme une observation.

Un état consignable non alimenté reste déterministe et rejouable ; il ne
constitue pas une preuve matérielle.

### 2. Règle de production

Tout état matériel observé pendant l'exécution est **produit par un
chemin d'exécution** utilisant les contrats `gba-core`, puis consigné dans
`Session`/`Snapshot` à une frontière déterministe (frontière
d'instruction ou de frame). Les sources admissibles sont exactement :

| Canal | Chemin de production (`gba-core`) | Champ consigné |
| :--- | :--- | :--- |
| Fenêtre IRQ (ADR-009) | lecture de `Bus::irq_window` par le CPU sur la fenêtre imbriquée exécutée ; descripteur, profondeur et miroir IF décrivent cette fenêtre | `irq_window` (`IrqWindowState`) |
| Observation vidéo (ADR-011) | `Bus::raw_read16(addr)` appelé par le PPU au point de rendu ; adresse alignée et demi-mot effectivement renvoyé | `video_raw_read` (`VideoRawRead`) |
| Écritures audio (ADR-007) | `Bus::note_audio_write` à l'écriture I/O puis `drain_audio_writes` au point de drain ; seules les écritures émises et non encore livrées sont en attente | `pending_audio_writes` (`Vec<AudioRegisterWrite>`) |

La consignation ne crée pas l'observation : elle enregistre une valeur
déjà produite. Les contrats de W14, qui injectent les valeurs par
sérialisation, vérifient le transport ; un producteur doit les faire
apparaître par le chemin d'exécution correspondant, jamais par injection.

### 3. Invariants

- **Aucun cycle ajouté :** le `Scheduler` reste l'unique horloge (ADR-004).
  Aucun producteur n'appelle `Bus::tick`, `Bus::read16` ou
  `Bus::take_access_cycles` pour fabriquer une observation, ne décale une
  échéance et ne modifie le verdict de référence.
- **Aucun détournement de lecture :** `Bus::raw_read16` reste réservé à
  l'observation PPU/APU (ADR-011) ; le CPU et le DMA n'y recourent pas.
  `Bus::irq_window` reste purement descriptif (ADR-009) et le pont audio
  reste un miroir d'écriture sans cycle propre (ADR-007).
- **Aucune dépendance circulaire :** le sens de dépendance reste
  `gba-cpu`/`gba-mem`/`gba-ppu`/`gba-apu`/`gba-mcp` → `gba-core`, avec
  généricité statique `<B: Bus>` ; ni `dyn Bus`, ni
  `Arc<Mutex<...>>`, ni pointeur non sérialisable dans une structure
  d'état.
- **Aucune valeur d'oracle :** aucune constante issue d'un score, aucune
  ancre de verdict, aucun special-casing de ROM, de PC ou de touche, aucun
  ajustement empirique. Toute extension du contrat `gba-core` sort du
  périmètre de cette décision et relève d'une décision architecturale
  distincte.
- **Sérialisation universelle conservée (ADR-001) :** les trois champs
  restent intégralement sérialisables, avec leurs défauts pour les
  sessions antérieures ; `Snapshot` continue de copier et restaurer
  l'état machine sans toucher aux historiques.

### 4. État des canaux à la date de la décision

| Canal | Consignable | Alimenté |
| :--- | :--- | :--- |
| Fenêtre IRQ (ADR-009) | Oui — W14 | Non — dette ouverte W15 |
| Observation vidéo `raw_read16` (ADR-011) | Oui — W14 | Non — dette ouverte W15 |
| Écritures audio en attente (ADR-007) | Oui — W14 | Non — dette ouverte W15 |

Cette décision est normative : elle n'ajoute ni signature, ni champ, ni
implémentation, ne modifie aucun test et ne change aucun comportement
observable.

## Conséquences

- **Avantages :** la consignation et la production sont nommées
  séparément, ce qui empêche de prendre une preuve de rejeu pour une
  preuve matérielle ; le *Time-Travel* reste déterministe ; le modèle de
  cycles, la propriété du `Scheduler` et le découplage inter-crates sont
  inchangés.
- **Contraintes :** un producteur appartient au crate qui exécute le
  chemin matériel ; la consignation et la sérialisation passent par les
  contrats `gba-core`, tandis que les types concrets entre crates restent
  autorisés par la matrice du `Cargo.toml`, sans dépendance circulaire ;
  les contrats de restauration doivent observer la valeur produite par
  ce chemin, sans injecter d'attendu calculé ; tant qu'un canal n'est pas
  alimenté, sa valeur restaurée reste une valeur par défaut et doit être
  décrite comme telle, sans annonce de gain ni recopiage de verdict.
- **Inertie :** aucun crate, aucun script et aucune assertion ne sont
  modifiés par cette ADR ; les portes et le verdict de référence restent
  inchangés.
- **Croisement :** ADR-013 : mesure différentielle instruction par
  instruction — l'observation consignable devient mesurable, mais aucun
  cycle n'en découle automatiquement : le `Scheduler` reste l'unique avancement
  du temps, sans modifier la décision, le statut ni les invariants de la
  présente ADR.
