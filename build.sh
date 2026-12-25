#!/usr/bin/env bash
# Compila ambas mitades y genera los UF2.
#
#   ./build.sh                    build "patched": RMK parchado (vendor/rmk): Caps Word, one-shot, inactividad y aviso de desconexión en el LED
#   ./build.sh --vanilla          build "vanilla": RMK oficial sin parche (capas y Caps Lock)
#   ./build.sh [--vanilla] sufijo añade un sufijo al nombre (p. ej. la versión de RMK)
#
# Nombres: silakka54_rmk_LED_PATCHED[_sufijo]_{central,peripheral}.uf2   (patched)
#          silakka54_rmk_LED_VANILLA[_sufijo]_{central,peripheral}.uf2    (vanilla)
set -euo pipefail
cd "$(dirname "$0")"

MODE=patched
if [[ "${1:-}" == "--vanilla" ]]; then MODE=vanilla; shift; fi
SUFFIX="${1:+_$1}"

# Un target dir por modo: evita mezclar artefactos y recompilar todo al alternar.
export CARGO_TARGET_DIR="target/$MODE"

if [[ "$MODE" == patched ]]; then
  TAG="LED_PATCHED$SUFFIX"
  cargo build --release --config .cargo/patched.toml --features patched
else
  TAG="LED_VANILLA$SUFFIX"
  cargo build --release
fi

mkdir -p uf2
for half in central peripheral; do
  out="uf2/silakka54_rmk_${TAG}_${half}.uf2"
  elf2uf2-rs "$CARGO_TARGET_DIR/thumbv6m-none-eabi/release/$half" "$out"
  echo "-> $out"
done
