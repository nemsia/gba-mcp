#!/usr/bin/env bash
# Récupère/vérifie les suites de référence et construit mgba-emu/suite.
#
# Politique (docs/architecture/adr/003-roms-et-bus.md) :
#   - seules les suites dont la licence le permet sont traitées
#     (jsmolka/gba-tests = MIT, mgba-emu/suite = MIT) ;
#   - `roms/` n'est jamais versionné, seules les sommes de contrôle le sont ;
#   - `armwrestler-gba` (homebrew sans licence explicite) reste un
#     téléchargement MANUEL : ce script ne le touche pas.
#
# Usage :
#   scripts/fetch-roms.sh              # vérifie les ROMs déjà présentes
#   scripts/fetch-roms.sh --yes        # télécharge les ROMs manquantes puis vérifie
#   scripts/fetch-roms.sh --suite      # construit mgba-emu/suite (DMA/Timer/IRQ...)
set -euo pipefail

ROM_DIR="roms"
CHECKSUMS="$ROM_DIR/checksums.txt"
SUITE_DIR="$ROM_DIR/mgba-suite"
BASE="https://raw.githubusercontent.com/jsmolka/gba-tests/master"
SUITE_REPO="https://github.com/mgba-emu/suite.git"

MODE="verify"
for arg in "$@"; do
  case "$arg" in
    -y|--yes) MODE="download" ;;
    --suite) MODE="suite" ;;
    -h|--help) sed -n '2,17p' "$0"; exit 0 ;;
    *) echo "Argument inconnu : $arg (voir --help)" >&2; exit 2 ;;
  esac
done

[[ -f "$CHECKSUMS" ]] || { echo "ERREUR : $CHECKSUMS introuvable." >&2; exit 1; }
mkdir -p "$ROM_DIR"

verify() { # $1 = chemin
  local file="$1" name expected actual
  name="$(basename "$file")"
  expected="$(awk -v n="$name" '$2 == n {print $1}' "$CHECKSUMS")"
  if [[ -z "$expected" ]]; then
    echo "ENREGISTRÉ  $name (somme inconnue : committez roms/checksums.txt)"
    return 0
  fi
  actual="$(sha256sum "$file" | cut -d' ' -f1)"
  if [[ "$actual" == "$expected" ]]; then
    echo "OK          $name  sha256=$actual"
  else
    echo "ERREUR      $name : somme invalide" >&2
    echo "  attendu : $expected" >&2
    echo "  obtenu  : $actual" >&2
    return 1
  fi
}

build_suite() {
  if [[ ! -d "$SUITE_DIR/.git" ]]; then
    echo "Clonage de mgba-emu/suite (MIT) dans $SUITE_DIR ..."
    git clone --quiet "$SUITE_REPO" "$SUITE_DIR"
  fi

  if [[ -n "${DEVKITARM:-}" ]]; then
    echo "Construction avec DEVKITARM=$DEVKITARM ..."
    make -C "$SUITE_DIR" -j"$(nproc)"
  elif command -v docker >/dev/null 2>&1 && docker ps >/dev/null 2>&1; then
    echo "Construction avec l'image devkitpro/devkitarm (Docker) ..."
    docker run --rm -v "$(realpath "$SUITE_DIR")":/root/suite -w /root/suite \
      devkitpro/devkitarm make
  else
    cat >&2 <<'MSG'
ERREUR : impossible de construire mgba-emu/suite.
  Deux voies (ADR-003 / backlog S2-10) :
   1. devkitPro : installer devkitPro pacman puis
        export DEVKITARM=/opt/devkitpro/devkitARM
   2. Docker :   installer Docker (démon actif), puis relancer
        scripts/fetch-roms.sh --suite
MSG
    return 1
  fi

  local built
  built="$(find "$SUITE_DIR" -name '*.gba' -type f | head -1)"
  [[ -n "$built" ]] || { echo "ERREUR : aucune ROM produite par le build." >&2; return 1; }
  cp "$built" "$ROM_DIR/suite.gba"
  echo "ROM construite : roms/suite.gba (source : ${built#"$SUITE_DIR"/})"
}

if [[ "$MODE" == "suite" ]]; then
  build_suite
fi

# ROMs pré-construites (Jsmolka, MIT) : téléchargement opt-in.
if [[ "$MODE" == "download" || "$MODE" == "suite" ]]; then
  while read -r _sum name; do
    [[ -n "${name:-}" ]] || continue
    file="$ROM_DIR/$name"
    [[ -f "$file" ]] && continue
    case "$name" in
      arm.gba)   upstream="arm/arm.gba" ;;
      thumb.gba) upstream="thumb/thumb.gba" ;;
      bios.gba)  upstream="bios/bios.gba" ;;
      unsafe.gba) upstream="unsafe/unsafe.gba" ;;
      suite.gba) continue ;; # construite, jamais téléchargée
      *) echo "origine inconnue : $name" >&2; exit 1 ;;
    esac
    echo "Téléchargement de $name ..."
    curl -fsSL -o "$file" "$BASE/$upstream"
  done < "$CHECKSUMS"
fi

status=0
while read -r _sum name; do
  [[ -n "${name:-}" ]] || continue
  file="$ROM_DIR/$name"
  if [[ -f "$file" ]]; then
    verify "$file" || status=1
  else
    echo "MANQUANTE : $name (lancer : scripts/fetch-roms.sh --yes$([[ "$name" == "suite.gba" ]] && echo ' et --suite'))"
  fi
done < "$CHECKSUMS"

if [[ ! -f "$ROM_DIR/suite.gba" ]]; then
  echo "suite.gba : non construite (scripts/fetch-roms.sh --suite — build devkitARM ou Docker)"
fi

cat <<'NOTE'

Note armwrestler-gba : homebrew SANS licence explicite — téléchargement manuel
sur votre machine uniquement (jamais automatisé, jamais committé). Placez-le
ensuite dans roms/armwrestler.gba ; les suites de référence s'exécutent avec :

  GBA_REF_ROMS=1 cargo test --workspace -- --include-ignored ref_
NOTE

exit $status
