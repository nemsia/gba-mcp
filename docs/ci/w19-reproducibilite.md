# Reproductibilité CI — W19

Épinglage descriptif de l'outillage externe provisionné hors dépôt. Ce document ne modifie aucun workflow, manifeste, script ni paquet ; il ne crée aucun job.

## Image devkitARM

- Image : `devkitpro/devkitarm:latest` (chaîne croisée ARM, devkitARM 16.1.0).
- Digest SHA-256 : `116afba8df8453961de2936ffab20dd441edf4d682856c1ec8b0e53d7ed0bbf5`
- Origine : image provisionnée et relevée hors dépôt ; sa présence s'établit par sonde avant tout emploi.

## mGBA

- Révision : `c0cc8c24d12c43e1a5b36ff1aee52de10ba0dcc0`
- Portée : sources épinglées utilisées hors dépôt pour la chaîne de trace instrumentée ; aucune révision n'est supposée sur l'image du runner.

## Sysroot ALSA

- Sysroot : `/tmp/opencode/w18-alsa-tools/sysroot`
- Variables : `PKG_CONFIG_SYSROOT_DIR=/tmp/opencode/w18-alsa-tools/sysroot`, `PKG_CONFIG_PATH=/tmp/opencode/w18-alsa-tools/sysroot/usr/lib/x86_64-linux-gnu/pkgconfig`
- Portée : répertoire isolé de métadonnées et d'en-têtes pour la sonde `pkg-config` ; preuve de faisabilité hors dépôt de W18, aucun paquet n'est installé par ce document.
- Provisionnement CI : les jobs `gate` (avant `./scripts/gate.sh`, la feature `audio` étant active par défaut depuis G1) et `audio-build` installent `pkg-config` et `libasound2-dev` sur le runner via APT ; ils n'empruntent ni ce sysroot local ni ses variables `PKG_CONFIG_*`, et s'appuient sur le `alsa.pc` système.

## Job bench

- Rôle : mesure de performance du chemin hôte, distincte des contrôles de garde-fou.
- Politique : job non bloquant, `continue-on-error: true` ; son état ne conditionne aucun contrôle de garde-fou.
- Portée : ce document n'ajoute aucun job à la CI ; les jobs `audio-build` et `bench-build` y sont inscrits, sous `continue-on-error: true`, donc non bloquants.
