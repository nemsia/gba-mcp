#!/usr/bin/env bash
# Récupère les suites de référence redistribuables et vérifie leurs SHA-256.
#
# Politique (docs/architecture/adr/003-roms-et-bus.md) :
#   - seules les suites dont la licence le permet sont téléchargées
#     (jsmolka/gba-tests = MIT) ;
#   - `roms/` n'est jamais versionné, seule `roms/checksums.txt` l'est ;
#   - `armwrestler-gba` (homebrew sans licence explicite) reste un
#     téléchargement MANUEL : ce script ne le touche pas.
#
# Usage :
#   scripts/fetch-roms.sh            # vérifie les ROMs déjà présentes
#   scripts/fetch-roms.sh --yes      # télécharge les ROMs manquantes puis vérifie
set -euo pipefail

ROM_DIR="roms"
CHECKSUMS="$ROM_DIR/checksums.txt"
BASE="https://raw.githubusercontent.com/jsmolka/gba-tests/master"

DOWNLOAD=0
for arg in "$@"; do
  case "$arg" in
    -y|--yes) DOWNLOAD=1 ;;
    -h|--help)
      sed -n '2,15p' "$0"
      exit 0
      ;;
    *) echo "Argument inconnu : $arg (voir --help)" >&2; exit 2 ;;
  esac
done

[[ -f "$CHECKSUMS" ]] || { echo "ERREUR : $CHECKSUMS introuvable." >&2; exit 1; }

mkdir -p "$ROM_DIR"

while read -r sum name; do
  [[ -n "${name:-}" ]] || continue
  file="$ROM_DIR/$name"

  if [[ ! -f "$file" ]]; then
    if [[ "$DOWNLOAD" -eq 1 ]]; then
      # Emplacement de la ROM dans le dépôt upstream (déduit du nom).
      case "$name" in
        arm.gba)   upstream="arm/arm.gba" ;;
        thumb.gba) upstream="thumb/thumb.gba" ;;
        *) echo "ERREUR : origine inconnue pour $name" >&2; exit 1 ;;
      esac
      echo "Téléchargement de $name ..."
      curl -fsSL -o "$file" "$BASE/$upstream"
    else
      echo "MANQUANTE : $name (lancer : scripts/fetch-roms.sh --yes)"
      continue
    fi
  fi

  actual="$(sha256sum "$file" | cut -d' ' -f1)"
  if [[ "$actual" == "$sum" ]]; then
    echo "OK       $name  sha256=$actual"
  else
    echo "ERREUR   $name  somme invalide" >&2
    echo "  attendu : $sum" >&2
    echo "  obtenu  : $actual" >&2
    rm -f "$file"
    exit 1
  fi
done < "$CHECKSUMS"

cat <<'NOTE'

Note armwrestler-gba : homebrew SANS licence explicite — téléchargement manuel
sur votre machine uniquement (jamais automatisé, jamais committé). Placez-le
ensuite dans roms/armwrestler.gba ; les suites de référence s'exécutent avec :

  GBA_REF_ROMS=1 cargo test --workspace -- --include-ignored ref_
NOTE
