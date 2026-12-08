# ADR-010 : Attribution du cycle de lecture des compteurs `TMxCNT_L` (W11 / S5-04)

- **Date :** 2026-12-07
- **Statut :** Accepté — livré
- **Auteur :** `@architect`
- **Crates impactés :** `gba-core` (contrat S5-04 de cette PR, livré), `gba-mem` (surcharge et lecture pure livrées en W11 par S2-27, hors de cette PR), `tests/` (contrat TDD de `@qa-reviewer`)

## Contexte

La dette W10 porte sur l'échantillonnage des compteurs `TMxCNT_L`
(`0x0400_0100 + 4n`, GBATEK « Timers ») au moment d'une lecture I/O. Trois
itérations ont échoué : un ajout de cycles au `Scheduler` double-compte avec
`Bus::take_access_cycles` (`N+2` sur la fenêtre I/O), et un décalage de la
seule valeur lue régresse les suites `Timing` et `Timer IRQ`. Le retrait a été
accepté et le contrat révisé par porte humaine (PR #123) ; le cadrage est
désormais consigné dans `docs/roadmap/backlog-vague-w11.md` §S5-04, qui n'est
pas modifié ici. Le contrat S5-04 a été livré par la PR A #125 ; la lecture
pure a été livrée en W11 par S2-27, sans gain de score annoncé.

Le problème n'est pas un manque de cycles, mais une **confusion de fronts** :
la facturation de l'accès et l'échantillonnage de la valeur ont été traités
comme un même événement. mGBA sépare les deux dans `src/gba/io.c` L776-L788 :
`GBAIORead` facture l'accès I/O (`1N + 1I`) puis appelle
`GBATimerUpdateRegister(gba, n, 2, …)`, qui échantillonne le compteur à la
frontière de fin d'accès. Ajouter du temps au `Scheduler` du bus puis laisser
`take_access_cycles` recompter le même accès avance deux fois l'horloge ;
décaler la valeur sans distinguer les deux fronts déplace l'échantillon au
mauvais cycle et casse les suites de timing et d'IRQ.

## Décision

### 1. Séparer facturation de l'accès et échantillonnage de la valeur

- **Facturation :** `Bus::take_access_cycles` reste l'unique consommateur des
  waitstates de l'instruction. Le coût `1N + 1I` de l'accès I/O est compté
  **une seule fois**, à la frontière de fin d'accès, conformément à mGBA
  `io.c` L776-L788 (`GBAIORead` / `GBATimerUpdateRegister(gba, n, 2, …)`).
- **Échantillonnage :** la valeur du compteur `TMxCNT_L` est lue à cette même
  frontière, **sans mutation**. Aucun appel lié à la lecture ne doit avancer
  le `Scheduler`, appeler `advance_time`, déplacer une échéance ou prélever à
  nouveau `take_access_cycles` : il n'y a qu'un seul temps, avancé une seule
  fois par l'accès.

Le contrat n'encode aucun cycle propre à la lecture : il n'ajoute ni constante
de durée, ni table, ni offset, ni ajustement destiné à reconstituer un
résultat observé. GBATEK « Timers » reste la source de vérité matérielle.

### 2. Une seule méthode pure sur `Bus`, à défaut neutre

```rust
pub trait Bus {
    // ... lectures/écritures et méthodes de timing inchangées ...

    fn timer_read_elapsed_cycles(&self, addr: u32) -> u64 {
        let _ = addr;
        0
    }
}
```

La méthode est réceptrice de `&self` : elle est pure par signature et par
contrat. Elle retourne les cycles déjà écoulés **dans l'instruction courante
au point de lecture** du compteur, **hors** les `1N + 1I` de l'accès I/O déjà
facturés une seule fois par `Bus::take_access_cycles`. Le défaut `0` est neutre
: `FlatBus`, `TraceBus` et les bus de test gardent leur comportement ; aucun
type d'état matériel nouveau n'est introduit, donc aucune contrainte
`Serialize + Deserialize` supplémentaire n'est à satisfaire (ADR-001). Le
contrat S5-04 est livré ici ; la surcharge de `gba-mem` et l'appel de lecture
ont été livrés en W11 par le ticket S2-27 : `io_read8` emploie le helper
partagé `cycles_lecture_compteur`, sans second `advance_time` ni mutation des
timers/IRQ. La généricité statique `<B: Bus>` reste respectée — aucun `dyn Bus`,
aucun `Arc<Mutex<…>>`.

### 3. Frontières de responsabilité

- **`@dev-core` (`gba-mem`, ticket S2-27, livré en W11)** possède le câblage :
  la surcharge lit l'état du timer tel qu'il est à la frontière de fin d'accès,
  sans toucher au `Scheduler`, aux compteurs d'accès ni aux échéances. Aucun
  autre crate n'a été modifié par la vague W11.
- **`@qa-reviewer`** possède le contrat TDD, livré : la valeur lue n'est pas
  décalée d'un cycle supplémentaire et le total de cycles de l'instruction
  reste identique.
- Le contrat `gba-core` ne contient aucun décompte d'oracle : les assertions
  restent dans `tests/`, sans `#[ignore]` ajouté ni assertion modifiée.

### 4. Inertie et invariants

Cette PR de contrat n'exécutait aucune lecture de timer, n'armait aucune
échéance et ne modifiait aucun bus existant : `gate.sh`,
`check-doc-drift.sh` et le verdict de référence sont restés inchangés. La
livraison W11 (S2-27) a câblé la lecture pure sans annoncer de gain de verdict.
Le ticket S2-28 (W12) ne concerne pas cette lecture I/O : il visait l'épilogue
de la fenêtre IRQ et est arrêté / escaladé, sans modification de ce contrat.
Aucun `.unwrap()`, `.expect()`,
`panic!()` ou `unsafe`, aucun accès à l'horloge système ni aléatoire : tout
est cadencé par les cycles du `Scheduler`.

## Conséquences

- **Avantages :** la double comptabilité est rendue impossible par la
  signature même de l'accesseur (`&self`, valeur pure) ; la facturation reste
  centralisée dans `take_access_cycles` ; les implémentations existantes
  n'ont aucune surcharge à écrire ; le découplage inter-crates et le
  Time-Travel sont préservés.
- **Livraison :** `@dev-core` a surchargé la méthode dans `gba-mem` (S2-27,
  W11) et câblé l'appel au point de lecture sans jamais faire avancer le temps
  à cet endroit ; `@qa-reviewer` a verrouillé par TDD que l'accès I/O est
  facturé une seule fois et que l'échantillon est pris à la frontière de fin
  d'accès. Le verdict est inchangé, sans gain annoncé. Toute nouvelle
  tentative d'offset de cycles ou de décalage de valeur est hors contrat et
  doit être escaladée avant implémentation.
