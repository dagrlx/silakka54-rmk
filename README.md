<h1 align="center">Silakka54 con RMK</h1>

<p align="center">
  <img src="docs/silakka54.jpg" alt="Teclado Silakka54: dos mitades unidas por un cable TRRS" width="720">
</p>

<p align="center">
  <a href="https://rmk.rs"><img src="docs/rmk-logo.svg" alt="Logo de RMK" width="160"></a>
  <br>
  <b>Funciona con <a href="https://github.com/rmk-rs/rmk">RMK</a></b>, firmware para teclados escrito en Rust
</p>

<p align="center">
  <sub>Foto: <a href="https://github.com/Squalius-cephalus/silakka54">Squalius-cephalus</a> (MIT); las letras de las teclas no son las de este keymap.<br>
  Proyecto personal, no oficial de RMK ni de Silakka54.</sub>
</p>

Firmware [RMK](https://github.com/rmk-rs/rmk) (Rust) para el teclado split [Silakka54](https://github.com/Squalius-cephalus/silakka54) con dos RP2040 Zero, unidas por cable TRRS. Se configura en vivo con [Vial](https://get.vial.today) y usa el LED de cada placa para mostrar la capa y el estado.

*English: RMK (Rust) firmware for the wired Silakka54 split keyboard (2x RP2040 Zero), with Vial support and per-layer status LEDs. The keymap targets a Spanish (ISO) layout on macOS. Ready-to-flash UF2 files are in [`uf2/`](uf2/); docs are in Spanish.*

## Qué incluye

- **Vial:** cambia teclas, combos, tap dances y tiempos sin recompilar. Para desbloquearlo, mantén `Esc` + `1`.
- **Modificadores en la fila central** (Shift, Ctrl, Option y Cmd en `A S D F` y `J K L Ñ`), ajustados para que no salten al escribir rápido.
- **8 capas**, 4 con contenido: letras; F1-F12, flechas y multimedia; símbolos; teclado numérico.
- **LED de estado en las dos mitades.**
- **Reconexión:** si la mitad derecha se desconecta o se reinicia, se sueltan sus teclas y recupera su estado al volver.

El keymap está pensado para **teclado español en macOS**. Con otra distribución los símbolos no coincidirán: cámbialos en Vial.

### Colores del LED

| LED | Significado |
|---|---|
| Apagado | Capa 0, o 5 minutos sin teclear |
| Azul / verde / morado / amarillo / cian / rosa / blanco | Capas 1 a 7 |
| Rojo fijo | Caps Lock o Caps Word |
| Ámbar, parpadeo lento | One-shot esperando la siguiente tecla |
| Rojo, parpadeo rápido (izquierda) | La mitad derecha no responde |

## ¿Sirve para tu teclado?

Solo lo he probado en el mío. Comprueba que el tuyo coincide:

- Dos **RP2040 Zero** (o compatibles) con LED WS2812 en `GP16`.
- Mitades unidas por UART: TX en `GP0` y RX en `GP1`.
- Filas en `GP2`-`GP6` y columnas en `GP7`-`GP12`.
- El USB se conecta a la mitad **izquierda**.

Si cambia algún pin, edita `keyboard.toml` y recompila.

## Instalar sin compilar

Antes, guarda tu configuración actual de Vial (*File > Save current layout*) y ten a mano el firmware que usas ahora, por si quieres volver.

1. Desconecta el USB y **después** el cable TRRS. No conectes ni desconectes el TRRS con el USB puesto: puede dañar las placas.
2. Mantén pulsado **BOOT** en la placa izquierda y conéctala por USB. Aparece la unidad `RPI-RP2`.
3. Copia en ella [`silakka54_rmk_LED_PATCHED_25-12-26b_central.uf2`](uf2/silakka54_rmk_LED_PATCHED_25-12-26b_central.uf2).
4. Repite con la placa derecha y [`silakka54_rmk_LED_PATCHED_25-12-26b_peripheral.uf2`](uf2/silakka54_rmk_LED_PATCHED_25-12-26b_peripheral.uf2).
5. Desconecta el USB, une las mitades con el TRRS y conecta la izquierda.

Flashea siempre las dos mitades con la misma versión. Los demás UF2 de la carpeta son versiones anteriores.

> Los `.vil` del repositorio son copias de seguridad. No los cargues: quitarían un ajuste de las teclas de pulgar que Vial no sabe guardar.

## Compilar

Necesitas [mise](https://mise.jdx.dev), `flip-link` y `elf2uf2-rs`:

```sh
mise run build <sufijo>             # con el parche de este proyecto
mise run build --vanilla <sufijo>   # RMK oficial: solo LED de capa y Caps Lock
```

El keymap y el hardware están en `keyboard.toml`. Los colores y el brillo del LED, en `src/led.rs`.

**Guía completa** (compilar, flashear, qué hace el parche, actualizar RMK, problemas frecuentes): [`COMPILAR_Y_PARCHAR.md`](COMPILAR_Y_PARCHAR.md).

## Créditos

- [RMK](https://github.com/rmk-rs/rmk), de HaoboGu y colaboradores: firmware y logo.
- [Silakka54](https://github.com/Squalius-cephalus/silakka54), de Squalius-cephalus: diseño del teclado y foto.
- [Vial](https://get.vial.today).

## Licencia

Este proyecto se distribuye bajo `MIT OR Apache-2.0`, igual que RMK. `vendor/rmk/` es una copia de RMK (commit `3f460b0`) modificada con el parche de `patches/`; sus licencias están en [`licenses/rmk/`](licenses/rmk/). La foto `docs/silakka54.jpg` es de Squalius-cephalus, con licencia MIT ([`licenses/silakka54/`](licenses/silakka54/)).
