# Provisionnement `cpal` — prérequis système et changements CI/QA (W14 #9)

- **Date :** 2026-12-08
- **Statut :** cadrage en lecture seule ; aucun manifeste, verrou, paquet, code, test ni installation modifié
- **Auteur :** `@architect`
- **Base :** `origin/main = 1e6e8ca` ; worktree `arch/w14-cpal-provision`, branche `arch/w14-cpal-provision`
- **Objet :** rendre reproductible un futur ticket de sortie audio réelle, sans anticiper son implémentation
- **Références :** [`w13-cpal-faisabilite.md`](./w13-cpal-faisabilite.md) (option A mise à l'écart), [ADR-007](../architecture/adr/007-pont-ecritures-audio.md), [ADR-006](../architecture/adr/006-vagues-integration.md)

## 1. Pourquoi un cadrage distinct

L'étude W13 a montré que `cpal` est bloqué **avant** tout code de `gba-app` : sur Linux, `cpal 0.15.3` dépend de `alsa` de manière non optionnelle et le script de build de `alsa-sys 0.3.1` appelle `pkg_config::probe_library("alsa")`, qui échoue sans binaire `pkg-config` ni `alsa.pc`/en-têtes. Le choix de l'hôte silencieux de `cpal` ne supprime pas cette dépendance de compilation. Les sources `cpal-0.15.3` et `alsa-sys-0.3.1` sont déjà en cache local : le problème est systémique, pas réseau.

Ce document ne lève aucun verrou : il recense ce qu'un futur ticket devra **provisionner** (système) et **recontracter** (QA). La sortie silencieuse isolée reste le comportement courant jusqu'à la décision d'ouvrir ce ticket.

## 2. Prérequis système à provisionner (cible Linux)

| Prérequis | Rôle exact | État relevé en W13 | Critère de présence |
| :--- | :--- | :--- | :--- |
| Binaire `pkg-config` | Outil appelé par le `build.rs` de `alsa-sys` | Absent | `command -v pkg-config` renvoie un chemin |
| Fichier `alsa.pc` + en-têtes de développement (`/usr/include/alsa/asoundlib.h`) | Données de sonde et prototypes utilisés par la compilation native | Absents | `pkg-config --modversion alsa` réussit ; l'en-tête est lisible |
| Lien de développement `libasound.so` | Édition du lien par le compilateur | Absent | Résolu par `pkg-config --libs alsa` |
| Compilateur C (`cc`) | Nécessaire à la compilation des dépendances natives | Présent | Inchangé |
| Bibliothèque d'exécution `libasound.so.2` | Chargement à l'exécution | Présente | **Insuffisante seule** : elle ne remplace ni les en-têtes ni `alsa.pc` |

Sur Debian/Ubuntu, le provisionnement usuel est le paquet `libasound2-dev` (qui fournit en-têtes, `alsa.pc` et le lien de développement) avec `pkg-config`. Le nom exact du paquet et sa disponibilité doivent être vérifiés sur l'image CI retenue ; aucun paquet n'est installé dans ce livrable, la commande ci-dessous est uniquement la forme à inscrire dans une étape CI future :

```bash
sudo apt-get update
sudo apt-get install -y --no-install-recommends pkg-config libasound2-dev
pkg-config --modversion alsa
```

Le backend JACK reste optionnel dans `cpal` et nécessiterait ses propres paquets de développement : ne pas l'activer pour le premier ticket audio. Les backend WebAudio (`wasm32`), CoreAudio et WASAPI ne ciblent pas Linux et ne constituent pas une échappatoire (W13 §2, option B rejetée).

## 3. Changements de CI à prévoir (futur ticket, hors de ce livrable)

1. **Étape d'approvisionnement explicite** dans `.github/workflows/ci.yml`, sur le runner Ubuntu, **avant** l'étape `scripts/gate.sh` : installer `pkg-config` + en-têtes ALSA de développement, puis sonder `pkg-config --modversion alsa` en échec rapide. Ne pas supposer que l'image du runner fournit ces paquets : l'environnement local mesuré en W13 ne les fournit pas.
2. **Non-caching des bibliothèques natives** : `Swatinem/rust-cache@v2` met en cache les artefacts Cargo, pas les paquets système ni les fichiers `.pc`. L'installation doit donc rester une étape de CI reproductible à chaque job, pas une dépendance implicite d'un cache.
3. **Séparation compilation / exécution** : le provisionnement lève l'échec de *build* de `alsa-sys`, pas l'absence de carte son au runtime. Un job CI sans périphérique doit avoir une politique explicite et sans panique (`Result`/ repli silencieux côté adaptateur, jamais `.unwrap()`, `.expect()` ou `panic!()`). Cette politique relève du contrat QA et de l'adaptateur, pas du noyau.
4. **Périmètres et portes** : le ticket d'audio réel croisera `.github/workflows/ci.yml`, les manifestes et `Cargo.lock` (`@architect`), `crates/gba-app/` (`@dev-media`) et `tests/` (`@qa-reviewer`). Aucun agent seul ne peut le porter ; l'intégration suivra ADR-006 avec un brief prescriptif, contrôle de périmètre et verdict 14 suites ajouté à la vérification de l'orchestrateur. Le gate courant ne lance pas la suite de référence : un gate vert ne prouve pas l'absence de régression matérielle.
5. **Aucun ajustement empirique** : pas d'ancre de score, de valeur d'oracle, de repli câblé sur une suite, de cycle injecté hors du `Scheduler`, ni d'horloge système ou d'aléa dans les crates d'émulation. Le provisionnement ne modifie ni le modèle de cycles ni le verdict.

## 4. Changements de contrats QA à prévoir

Les verrous actuels interdisent explicitement `cpal` ; ils ne peuvent pas être modifiés ni reformulés ici (interdiction projet sur `tests/`). Le remplacement doit être écrit par `@qa-reviewer` sous forme de **nouveaux contrats**, puis arbitré à la porte humaine.

| Verrou existant | Portée exacte | Contrat futur à écrire par `@qa-reviewer` |
| :--- | :--- | :--- |
| `tests/app_gui.rs` · `run_est_declare_et_eframe_sans_cpal` | Exige l'absence de `cpal` dans `Cargo.toml` et `crates/gba-app/Cargo.toml` ; vérifie `App::run` | Nouveau contrat d'autorisation : `cpal` déclaré au workspace et dans `gba-app`, signature `App::run(&mut self)` conservée, adaptateur isolé du noyau |
| `tests/app_desktop.rs` · `app_garde_dependances_et_code_sans_horloge_ni_panique` | Interdit `cpal` et `egui` dans les deux manifestes ; interdit `.unwrap(`, `.expect(`, `panic!`, `unsafe`, `Instant`, `rand::`… dans `gba-app` | Contrat de périmètre : présence de `cpal` uniquement dans l'adaptateur, interdictions maintenues dans `gba-app` et a fortiori dans le noyau ; zéro panique, zéro horloge système |
| `tests/cli_audio_loop.rs` · `harnais_cli_porte_un_apu_et_draine_avant_le_step` | Interdit `cpal`/`rodio` dans la CLI, vérifie le drain avant `Apu::step(cycles)` | Aucune levée : reconduire le contrat tel quel ; la CLI reste headless, le flux audio n'appartient qu'à `gba-app` |

Points à couvrir par les nouveaux contrats, sans toucher aux assertions existantes :

- état APU sérialisable dans `App` et aller-retour Time-Travel préservé (ADR-001) ;
- point de drain déterministe `bus.drain_audio_writes(&mut apu)` avant `Apu::step(cycles)` (ADR-007 §3), sans cycle propre ni avancement du `Scheduler` ;
- puits d'échantillons éventuel dans `gba-core` à dispatch statique (`<S: ...>`), avec implémentation neutre, sans `dyn` dans la boucle ni `Arc<Mutex<...>>` croisé — piste à décider par ADR dédiée sur `arch/*`, pas une décision prise ici ;
- absence de périphérique et erreurs de flux traitées par des types explicites, sans panique, avec un journal de preuve RED (`#[ignore = "WIP"]` puis retrait de cet attribut uniquement) ;
- non-régression du verdict matériel : aucune valeur de score recopiée, aucun réglage destiné à reconstituer un résultat.

## 5. Séquence proposée pour le futur ticket

1. `@architect` — contrat `gba-core` si nécessaire et ADR dédiée, sur branche `arch/*` : aucun changement de modèle de cycles.
2. `@architect` — provisionnement CI documenté et déclaration des dépendances (`Cargo.toml`, `Cargo.lock`), sur branche dédiée, après validation du paquet sur l'image CI.
3. `@dev-media` — adaptateur audio dans `gba-app`, câblage ADR-007 côté hôte uniquement, gestion explicite de l'absence de périphérique.
4. `@qa-reviewer` — nouveaux contrats RED, sans modifier les assertions existantes ; arbitrage des verrous d'absence en porte humaine.
5. Orchestrateur — re-run de `scripts/gate.sh`, contrôle de périmètre, verdict 14 suites ; fusion en *merge-commit* par l'humain.

Aucune de ces étapes n'est exécutée dans ce livrable : la sortie silencieuse de `gba-app` demeure le comportement livré.

**Phrase de cadrage :** le futur audio réel exige un provisionnement système explicite (`pkg-config` + en-têtes ALSA de développement) et de nouveaux contrats QA remplaçant les verrous d'absence ; ce document les inventorie sans installer de paquet, sans ajouter de dépendance et sans toucher au code.
