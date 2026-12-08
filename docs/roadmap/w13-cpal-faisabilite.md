# Étude de faisabilité — blocage `cpal` (W13 #9)

- **Date :** 2026-12-08
- **Statut :** étude en lecture seule ; aucune dépendance, aucun manifeste et aucun code modifiés
- **Auteur :** `@architect`
- **Base :** `origin/main = c76f013` ; worktree `arch/w13-cpal-faisabilite`
- **Objet :** trancher la sortie audio système de `gba-app` sans contourner les garde-fous du dépôt

## 1. Constat matériel

`cpal` n'est déclaré ni dans le workspace (`Cargo.toml`) ni dans `gba-app/Cargo.toml`, et n'apparaît dans `Cargo.lock` ni comme paquet ni comme dépendance. Seul `eframe 0.29` est déclaré pour la fenêtre (S3-06/W6). Les documents de vague W5 à W12 mentionnent déjà le report de `cpal` ; cette étude ne fait que le requalifier à partir de l'environnement courant.

État de l'environnement mesuré dans le worktree (commandes en lecture seule) :

| Sonde | Résultat |
| :--- | :--- |
| `command -v pkg-config` | absente |
| `pkg-config --modversion alsa` | échec : commande introuvable |
| `/usr/include/alsa/asoundlib.h`, `/usr/include/alsa/` | absents |
| `/usr/lib/x86_64-linux-gnu/pkgconfig/alsa.pc` | absent |
| `/usr/lib/x86_64-linux-gnu/libasound.so` (lien de développement) | absent |
| `/usr/lib/x86_64-linux-gnu/libasound.so.2` (bibliothèque d'exécution) | présent |
| `/usr/include/jack/`, `jack.pc` | absents |
| `cc` (Debian 12.2.0) | présent |

Les sources en cache ne sont **pas** en cause : `cpal-0.15.3` et `alsa-sys-0.3.1` sont présents dans le registre Cargo local. Le blocage est donc systémique, pas un problème de réseau ni de cache.

Chaîne exacte de l'échec, vérifiée dans les sources mises en cache :

1. `cpal 0.15.3` déclare `alsa = "0.9"` comme dépendance **non optionnelle** sur Linux (`Cargo.toml`, cible `cfg(target_os = "linux")`), en plus de `libc` ; le backend JACK est, lui, optionnel (`feature = "jack"`).
2. `alsa-sys 0.3.1` appelle `pkg_config::probe_library("alsa")` dans son `build.rs`, et panique sur toute erreur de sonde.
3. Sans binaire `pkg-config` ni `alsa.pc`/en-têtes, la compilation de la dépendance échoue **avant** tout code de `gba-app` : c'est un échec de script de build, pas un échec d'exécution ni un simple « aucun périphérique audio ».

Conséquence importante pour les options : `cpal` compile un hôte `null` sur toutes les plateformes, mais cet hôte ne supprime pas la dépendance ALSA de la cible Linux. Choisir l'hôte silencieux de `cpal` **ne lève pas** l'échec de compilation.

## 2. Options envisagées

| Option | Ce qu'elle apporte | Coût / risque | Verdict |
| :--- | :--- | :--- | :--- |
| **A. Installer les dépendances système** (`pkg-config` + en-têtes ALSA de développement, par exemple `libasound2-dev` sur Debian) | Débloque le chemin Linux standard de `cpal`, sans nouveau backend à écrire. | Nécessite les droits administrateur et un changement d'image CI ; non reproductible par les autres agents dans l'environnement courant ; les manifestes ne doivent pas être modifiés dans cette étude ; en CI sans carte son, il faut quand même gérer l'absence de périphérique sans panique. | Viable à long terme **si** le provisionnement est assumé et documenté ; hors de cette étude et de cette vague. |
| **B. Backend alternatif** (JACK, `rodio`, SDL2/miniaudio, WebAudio, CoreAudio/WASAPI) | Théoriquement évite ALSA. | JACK exige `libjack` de développement et `pkg-config`, absents ici ; `rodio` repose sur `cpal` donc sur ALSA ; SDL2/miniaudio ajoutent des bibliothèques natives, un outil C et une nouvelle surface de supply chain ; WebAudio ne cible que `wasm32`, CoreAudio/WASAPI ne ciblent pas Linux. Aucun backend natif Linux ne supprime le prérequis système. | Rejeté : aucun gain de portabilité dans l'environnement cible. |
| **C. Sortie silencieuse / adaptation no-op** | Aucune dépendance ajoutée, aucun script de build natif, déterminisme et Time-Travel préservés ; `gba-app` continue à ouvrir sa fenêtre et à faire avancer le noyau par cycles injectés. | Audio non audible : la fonctionnalité reste à livrer plus tard ; l'adaptateur doit rester clairement isolé du noyau pour ne pas geler une API naïve. | **Recommandé** pour W13 et jusqu'à ce que le provisionnement système soit décidé. |

La nuance entre « sortie silencieuse maison » et « hôte `null` de `cpal` » est décisive : seule la première évite la compilation d'`alsa-sys`.

## 3. Impact sur `gba-app`

- L'état actuel est cohérent : `App::run(&mut self)` est livré avec `eframe`, le module `gui` possède le noyau pendant la boucle d'événements, et l'horloge réelle n'entre que dans cet adaptateur. `App` ne contient pas d'état APU et le code source de `gba-app` n'appelle pas `gba-apu` ; la dépendance est déclarée mais inutilisée.
- Une sortie réelle nécessiterait, en plus de la dépendance : un état APU sérialisable dans `App`, le point de drain déterministe défini par l'ADR-007 (`drain_audio_writes(&mut apu)` avant `Apu::step(cycles)`), un adaptateur qui possède le flux et le callback audio, et un traitement explicite de l'absence de périphérique sans `.unwrap()`/`.expect()`/`panic!()`. Aucun de ces éléments n'est livré aujourd'hui et aucun ne doit être improvisé dans cette phase de cadrage.
- Trois verrous QA s'opposent à l'ajout de la dépendance dans l'état courant : `tests/app_gui.rs` (`run_est_declare_et_eframe_sans_cpal`) exige l'absence de `cpal` dans les deux manifestes ; `tests/app_desktop.rs` (`app_garde_dependances_et_code_sans_horloge_ni_panique`) interdit également `cpal` dans ces manifestes ; `tests/cli_audio_loop.rs` interdit `cpal` dans la CLI. Toute levée passerait par un contrat QA nouveau, jamais par la modification d'assertions existantes.
- Le périmètre est croisé : `Cargo.toml` et `Cargo.lock` relèvent de `@architect`, `crates/gba-app/` de `@dev-media`, `tests/` de `@qa-reviewer`. Un ticket d'audio réel ne peut donc pas être mené par un seul agent.
- Le modèle de cycles n'est pas concerné : le noyau reste cadencé par `advance_cycles`, l'adaptateur audio ne doit jamais avancer le `Scheduler` ni injecter de temps. La voie silencieuse ne change ni le verdict matériel ni les suites de référence.

## 4. Recommandation

1. **Ne pas introduire `cpal` dans W13** : ne pas installer de paquets, ne pas toucher aux manifestes ni au verrou, ne pas chercher de contournement de build. Le report documenté depuis W6 reste valide et est ici confirmé par sonde.
2. **Conserver la sortie silencieuse** comme comportement explicite de `gba-app` : `eframe` et le noyau déterministe fonctionnent sans audio système ; l'absence de son est une limitation connue, pas un bug de compilation.
3. **Conditionner un futur ticket audio réel** à trois préalables : provisionnement CI documenté (`pkg-config` + en-têtes ALSA), contrats QA remplaçant les verrous d'absence, et découpage explicite des trois périmètres (contrat, implémentation, QA). Le câblage suivra l'ADR-007 et restera côté adaptateur ; aucune valeur d'oracle ni aucun ajustement empirique ne doit entrer dans le code.
4. **Contrat à étudier plus tard, sans code ici :** un puits d'échantillons générique dans `gba-core`, à dispatch statique (`<S: ...>`), avec implémentation neutre, permettrait à `gba-app` de brancher un adaptateur futur sans `dyn` ni `Arc<Mutex<...>>` croisés et sans formatter l'état Time-Travel. Cette piste n'est pas une décision prise dans cette étude.

**Phrase de cadrage :** `cpal` est bloqué par l'environnement système, pas par le code Rust ; la voie courte est le no-op isolé, la voie longue est un ticket distinct de provisionnement et de contrats, sans modification des manifestes dans W13.
