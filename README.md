# Silakka54 en RMK (con LED por capa)

Proyecto RMK (rmk-rs/rmk @ 3f460b0) para el Silakka54: RP2040 Zero, split por cable (UART0 GP0/GP1).
Keymap, tap dances y combos portados de `../silakka54_21-10-26.vil`. Matriz tomada de `firmware/keyboard.json` del repo original.

- Central = mitad **izquierda** (la del USB). Periférico = derecha.
- LED WS2812 (GP16) en ambas mitades: apagado capa 0, azul/verde/morado/amarillo/cian/rosa/blanco capas 1-7, rojo con Caps Lock o Caps Word, ámbar con one-shot pendiente, apagado tras 5 min sin teclas y rojo parpadeando en la izquierda si se desconecta la derecha (todo salvo Caps Lock requiere el parche de `patches/`). Brillo en `src/led.rs` (`BRIGHTNESS`).
- Compilar: `mise run build <sufijo>` (requiere `flip-link` y `elf2uf2-rs`; el target de la RP2040 lo instala la tarea).
- Flashear: mantener BOOT al conectar (o `Esc`/bootmagic si el firmware arranca) y copiar cada UF2 a su mitad. RMK no tiene el doble reset de QMK.
- `keyboard.toml` y `vial.json` se editan a mano.

**Guía completa (compilar, parchar, flashear, actualizar RMK): `COMPILAR_Y_PARCHAR.md`.** Compilar: `mise run build <sufijo>` (parcheado) o `mise run build --vanilla <sufijo>` (RMK oficial sin parche).

## Licencia

Este proyecto se distribuye bajo `MIT OR Apache-2.0`, igual que RMK. `vendor/rmk/` es una copia de [RMK](https://github.com/rmk-rs/rmk) (commit `3f460b0`) modificada con el parche de `patches/`; sus licencias están en `licenses/rmk/`.
