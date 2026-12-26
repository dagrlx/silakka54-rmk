#!/usr/bin/env bash
# Actualiza RMK a otra versión (tag, rama o commit).
#
#   tools/update_rmk.sh <ref>              actualiza vanilla (rev en Cargo.toml) y vendor/rmk + parche
#   tools/update_rmk.sh <ref> --no-patch   solo vanilla: cambia el rev en Cargo.toml
#
# Si el parche no aplica limpio, el script se detiene SIN tocar vendor/rmk ni Cargo.toml.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="${1:?uso: tools/update_rmk.sh <tag|rama|commit> [--no-patch]}"
APPLY_PATCH=1; [[ "${2:-}" == "--no-patch" ]] && APPLY_PATCH=0
PATCH="$ROOT/patches/0001-rmk-led-indicators.patch"

WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
git clone --quiet https://github.com/rmk-rs/rmk.git "$WORK/rmk"
cd "$WORK/rmk"
git checkout --quiet "$REF"
HASH="$(git rev-parse HEAD)"
echo "RMK $REF -> $HASH"

if [[ $APPLY_PATCH == 1 ]]; then
  if ! git apply --check "$PATCH"; then
    echo "El parche NO aplica limpio sobre $REF. No se cambió nada." >&2
    echo "Aplícalo a mano (ver COMPILAR_Y_PARCHAR.md, apartado 7) y regenera el parche." >&2
    exit 1
  fi
  git apply "$PATCH"
  NEW="$ROOT/vendor/rmk.new"; rm -rf "$NEW"; mkdir -p "$NEW"
  for c in rmk rmk-types rmk-macro rmk-config; do
    rsync -a --exclude target --exclude tests "$c" "$NEW/"
  done
  # El README del crate rmk es un enlace a la raíz del repo: copiarlo como archivo real.
  rm -f "$NEW/rmk/README.md"; cp README.md "$NEW/rmk/README.md"
  find "$NEW" -type l -exec test ! -e {} \; -delete
  rm -rf "$ROOT/vendor/rmk"; mv "$NEW" "$ROOT/vendor/rmk"
  echo "vendor/rmk actualizado y parcheado."
fi

sed -i '' -E "s/(git = \"https:\/\/github.com\/rmk-rs\/rmk\", rev = \")[0-9a-f]+/\1$HASH/" "$ROOT/Cargo.toml"
echo "Cargo.toml: rev = $HASH"
echo "Siguiente: mise run build <sufijo>   y/o   mise run build --vanilla <sufijo>"
