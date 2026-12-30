# Silakka54 con RMK: compilar, parchar y flashear

Guía completa para repetir todo el proceso tú solo. Está pensada para leerla de arriba abajo la primera vez y usar los apartados 3, 4 y 6 como receta después.

> Estado de verificación: ambos builds (parcheado y vanilla) compilan y el parche aplica limpio sobre `3f460b0`.
> Probado en el teclado con el par `LED_PATCHED` (nov 2026): colores de capa, Caps Lock y Caps Word en rojo,
> one-shot en ámbar, apagado por inactividad, aviso de desconexión (rojo parpadeando en la izquierda mientras la
> derecha aún no estaba flasheada) y recuperación del estado al reconectar la derecha.

## 1. Qué hay en esta carpeta

| Ruta | Para qué sirve |
|---|---|
| `keyboard.toml` | Hardware (matriz, pines, serial entre mitades), keymap de 8 capas, tap dances, combos y tiempos. |
| `vial.json` | Definición del teclado que lee Vial (matriz 5x12, UID igual al de tu QMK). |
| `src/central.rs`, `src/peripheral.rs` | Puntos de entrada de cada mitad. Registran el procesador del LED. |
| `src/led.rs` | LED WS2812 de la RP2040 Zero (GP16): destello blanco al arrancar, color por capa, rojo con Caps Lock; en el build parcheado también Caps Word, one-shot, inactividad y desconexión (prioridades en la cabecera del archivo). |
| `vendor/rmk/` | Copia de RMK (commit `3f460b0`) **ya con el parche aplicado**. Solo la usa el build `patched`. |
| `patches/0001-rmk-led-indicators.patch` | El parche: añade `IndicatorStateEvent` (Caps Word, one-shot, inactividad) y un heartbeat en el split serie. |
| `.cargo/patched.toml` | Le dice a cargo que, en el build `patched`, use `vendor/rmk` en vez de RMK desde git. |
| `Cargo.toml` | Fija el commit de RMK (`rev`) que usa el build `vanilla`, y define la feature `patched`. |
| `mise.toml` | Usa el Rust más reciente y define la tarea `build` (`mise run build`): instala el target de la RP2040 si falta y ejecuta `build.sh`. |
| `build.sh` | Compila y genera los UF2. Dos modos: parcheado (por defecto) y `--vanilla`. Lo llama la tarea `build`. |
| `tools/update_rmk.sh` | Actualiza RMK a otra versión: cambia el `rev` y rehace `vendor/rmk` con el parche. |
| `uf2/` | Firmwares compilados. |

Central = mitad **izquierda** (la del cable USB). Periférico = derecha. La derecha se conecta a la izquierda por el cable TRRS.

### Dos versiones del firmware

| | `patched` (por defecto) | `vanilla` |
|---|---|---|
| RMK que usa | `vendor/rmk` (con parche) | RMK oficial desde git, al commit de `Cargo.toml` |
| Rojo con Caps Lock | sí | sí |
| Rojo con Caps Word | **sí** | no |
| Ámbar con one-shot pendiente | **sí** | no |
| LED apagado tras 5 min sin teclas | **sí** | no |
| Aviso (rojo parpadeando) si se desconecta la derecha | **sí** | no |
| La derecha recupera capa/Caps al reconectar | **sí** | no |
| Nombre del UF2 | `silakka54_rmk_LED_PATCHED_*` | `silakka54_rmk_LED_VANILLA_*` |
| Cuándo usarla | uso diario | para probar una versión nueva de RMK sin depender del parche, o si el parche deja de aplicar |

Los dos comparten tu `keyboard.toml`, `vial.json` y `src/`. Cada modo compila en su propia carpeta (`target/patched`, `target/vanilla`) para no mezclar artefactos.
## 2. Requisitos (una sola vez)

```sh
rustup component add rust-src llvm-tools
cargo install flip-link                   # linker que detecta desbordes de pila
cargo install elf2uf2-rs                  # convierte el binario a UF2
```

Comprueba con `rustc --version` y `which flip-link elf2uf2-rs`. El target de la RP2040 (`thumbv6m-none-eabi`) no hace falta instalarlo a mano: lo hace `mise run build`.

## 3. Compilar

```sh
cd /Users/dgarciar/Silakka54/rmk-silakka54-led
mise run build 26-12-26             # parcheado: uf2/silakka54_rmk_LED_PATCHED_26-12-26_{central,peripheral}.uf2
mise run build --vanilla 26-12-26   # sin parche: uf2/silakka54_rmk_LED_VANILLA_26-12-26_{central,peripheral}.uf2
```

- El sufijo (fecha, versión de RMK...) es opcional, pero ponlo siempre: sin él se sobrescriben los UF2 que no llevan sufijo.
- Usa la tarea y no `./build.sh` directamente: cada versión nueva de Rust se instala sin el target de la RP2040, y la tarea lo añade. Tampoco uses `cargo build` a mano: `build.sh` pasa a cargo el modo, la feature `patched` y la carpeta de compilación.
- Si una versión nueva de Rust no compila, pon `rust = "1.101.0"` (la última probada) en `mise.toml`, ejecuta `mise install` y repite.
- La primera compilación de cada modo tarda varios minutos (baja y compila dependencias). Las siguientes, segundos.
- En `uf2/` también quedan versiones anteriores para volver atrás (ver apartado 9).
- Si solo cambias el keymap, hazlo en **Vial** (no hace falta compilar). Compila solo si cambias `keyboard.toml`, `src/` o RMK.
## 4. Flashear

1. Desconecta el teclado. Mantén pulsado **BOOT** en la RP2040 Zero y conéctalo (el doble reset es de QMK: con RMK ya flasheado no funciona). Aparece una unidad `RPI-RP2`.
2. Copia el UF2 `..._central.uf2` a la mitad **izquierda** y espera a que se reinicie sola.
3. Repite con `..._peripheral.uf2` en la mitad **derecha**.
4. Conecta el cable USB a la izquierda y el TRRS entre mitades.

**Recuperación si algo sale mal:** el botón físico BOOT siempre funciona, aunque el firmware no arranque. El `bootmagic` del toml (mantener `Esc` al conectar) solo sirve si el firmware llega a arrancar.

Antes de flashear algo nuevo, guarda tu layout desde Vial: *File → Save current layout*.

## 5. Probar después de flashear

Flashea **siempre las dos mitades con la misma versión**: el parche cambia los mensajes entre mitades.

0. Destello de arranque: al conectar, cada LED se enciende en blanco tenue cerca de 1 s y luego pasa al color de la capa (o se apaga en la capa 0). Si la izquierda parpadea en rojo justo después, la derecha tardó en arrancar: debe parar solo en menos de 1 s.
1. Caps Word (`TD(2)` tap) enciende el LED **rojo fijo en ambas mitades**. Se apaga a los 5 s sin teclear o con espacio/puntuación.
2. Caps Lock real (una tecla `CapsLock` asignada en Vial) también enciende el rojo.
3. One-shot: pulsa `TD(3)` (Shift one-shot) o `TD(4)` (Hyper; sin tecla asignada por defecto, ponla en Vial). Ambos LEDs parpadean lento en **ámbar** hasta que pulses la siguiente tecla o pasen 5 s.
4. Inactividad: deja el teclado 5 min sin tocar con Caps Lock activo (o en una capa con color). Los LEDs se apagan; al pulsar cualquier tecla vuelven.
5. Desconexión: con el teclado conectado, desconecta el TRRS. La izquierda parpadea **rojo rápido** (la derecha se apaga, no tiene alimentación). Al reconectar deja de parpadear y la derecha muestra la capa y el Caps actuales.
   **Ojo:** conectar/desconectar el TRRS con el USB enchufado puede dañar la RP2040 (corto momentáneo en los pines). Si prefieres no arriesgar, sáltate esta prueba o hazla una sola vez.
6. Reinicio de la derecha (sin tocar el TRRS): con Caps Lock activo, pulsa y suelta RESET en la placa derecha; su LED vuelve a rojo tras el destello blanco. Tecla pegada: mantén una letra de la derecha en un editor de texto y deja RESET pulsado; la letra deja de repetirse en ~1,5 s.
7. Los colores de capa siguen igual: capa 0 apagado, 1 azul, 2 verde, 3 morado, 4 amarillo, 5 cian, 6 rosa, 7 blanco.
8. Si el teclado queda "congelado" o se reinicia, vuelve a los UF2 `LED_CAPSWORD` (apartado 9) y revisa el apartado 8.

## 6. Qué hace el parche (para entenderlo y para reaplicarlo a mano)

RMK oficial no expone el estado de Caps Word ni de los one-shot, y en el split **por cable** no detecta si la mitad derecha se desconecta (solo lo hace en Bluetooth). Además, el estado de capa/Caps solo se envía a la derecha una vez al arrancar, y la derecha se alimenta por el TRRS: si se reconecta, arranca de cero y no se entera. El parche resuelve las dos cosas. Toca 7 archivos del crate `rmk`:

| Archivo | Cambio |
|---|---|
| `rmk/src/event/state.rs` | Define `IndicatorStateEvent { caps_word, one_shot, idle }` con `#[event(channel_size = 2, pubs = 2, subs = 4)]`. |
| `rmk/src/event/mod.rs` | Lo reexporta. |
| `rmk/src/keyboard.rs` | (a) `CapsWordState::deadline()` y `expire()`. (b) Campos `indicator_published`, `last_activity`, `idle` y la constante `INDICATOR_IDLE_TIMEOUT` (5 min). (c) `next_deadline()` incluye el plazo de Caps Word y el de inactividad; `fire_expired()` los cumple. (d) `sync_indicator_state()` publica el evento si cambió; se llama al final de cada vuelta de `run()`. |
| `rmk/src/split/mod.rs` | Variantes `SplitMessage::IndicatorState`, `SplitMessage::Heartbeat` y `SplitMessage::Hello` **al final** del enum, y las constantes `HEARTBEAT_INTERVAL` (500 ms), `HELLO_ATTEMPTS` (4) y `PERIPHERAL_TIMEOUT` (1,5 s). |
| `rmk/src/split/peripheral.rs` | El periférico envía `Hello` al arrancar (lo repite hasta 4 veces si el central no contesta) y después `Heartbeat` cada 500 ms, y publica el `IndicatorStateEvent` que recibe. |
| `rmk/src/split/driver.rs` | El central reenvía `IndicatorStateEvent`; recuerda la última capa y estado enviados; si no recibe nada en 1,5 s marca la derecha como desconectada, y cuando vuelve a recibir la marca conectada y reenvía todo (`send_snapshot`). El LED lee ese estado con `rmk::split::current_peripheral_connected(0)` (nuevo, en `split/mod.rs`). También apunta las teclas pulsadas en la derecha (`held_keys`) y las suelta (`release_held_keys`) si se desconecta o si llega un `Hello` (se reinició); con `Hello` reenvía además todo el estado. Pruebas en `reconnect_tests`, al final del archivo. |
| `rmk/src/split/serial/mod.rs` | Ya no marca la derecha como conectada para siempre al arrancar: lo decide el heartbeat. |

Por qué hacen falta los plazos (`deadline`/`expire`, inactividad): en RMK oficial Caps Word caduca "en perezoso" (solo se comprueba al pulsar una tecla). Sin un despertador, el LED quedaría rojo hasta la siguiente pulsación. Si añades un plazo sin la parte de `fire_expired()` que lo cumple, el bucle de `run()` despierta sin parar: las dos piezas van juntas.

Tiempos ajustables: inactividad en `keyboard.rs` (`INDICATOR_IDLE_TIMEOUT`), heartbeat en `split/mod.rs`. Colores, brillo y ritmo de parpadeo en `src/led.rs`.

## 7. Actualizar a una versión nueva de RMK

El proyecto **no se actualiza solo**: queda fijo en el commit de `Cargo.toml` (build `vanilla`) y en `vendor/rmk` (build `patched`). Solo haces esto cuando quieras una función o un arreglo nuevo.

### Camino rápido (script)

```sh
cd /Users/dgarciar/Silakka54/rmk-silakka54-led
tools/update_rmk.sh <tag-rama-o-commit>              # actualiza vanilla y vendor/rmk + parche
tools/update_rmk.sh <tag-rama-o-commit> --no-patch   # solo vanilla (cambia el rev de Cargo.toml)

mise run build --vanilla <version>   # primero prueba esta: es la más sencilla
mise run build <version>             # y luego la parcheada
```

El script clona RMK, comprueba que el parche aplica (`git apply --check`) y solo entonces cambia `vendor/rmk` y el `rev`. Si el parche no aplica, **se detiene sin tocar nada** y debes seguir el camino manual.

Recomendación: la primera vez que pruebes una versión nueva, compila `--vanilla` y flashea esa. Si funciona y quieres los indicadores del parche, usa el script sin `--no-patch`. Para ver qué cambió entre versiones, revisa el changelog de RMK: <https://github.com/rmk-rs/rmk/blob/main/rmk/CHANGELOG.md>.

### Camino manual (si el parche no aplica)

```sh
cd /tmp && git clone https://github.com/rmk-rs/rmk.git rmk-nuevo && cd rmk-nuevo
git checkout <tag-o-commit>
git apply --3way /Users/dgarciar/Silakka54/rmk-silakka54-led/patches/0001-rmk-led-indicators.patch
# o: git apply --reject ...   (deja los trozos fallidos en archivos .rej)
```

Resuelve los conflictos con la tabla del apartado 6 (qué cambiar y dónde). Si el código se reorganizó, busca: `CapsWordState`, `fn next_deadline`, `fn fire_expired`, `fn run` de `PeripheralManager` en `split/driver.rs`, `SplitMessage::SleepState` en `split/peripheral.rs` y `set_peripheral_connected` en `split/serial/mod.rs`. Cuando compile, guarda el nuevo parche:

```sh
git diff > /Users/dgarciar/Silakka54/rmk-silakka54-led/patches/0002-rmk-led-indicators-<version>.patch
```

Luego copia los crates y limpia (esto es lo que hace el script):

```sh
P=/Users/dgarciar/Silakka54/rmk-silakka54-led
rm -rf $P/vendor/rmk && mkdir -p $P/vendor/rmk
for c in rmk rmk-types rmk-macro rmk-config; do
  rsync -a --exclude target --exclude tests $c $P/vendor/rmk/
done
rm $P/vendor/rmk/rmk/README.md && cp README.md $P/vendor/rmk/rmk/README.md
find $P/vendor/rmk -type l -exec test ! -e {} \; -delete
```

Y cambia a mano el `rev` de `rmk` en `Cargo.toml` por el hash completo del commit (`git rev-parse HEAD`).

### Después de actualizar

- Compila los dos modos y revisa `cargo tree -d | grep rmk` (no debe haber dos copias de `rmk-types` o `rmk-macro`).
- Copia las versiones de `embassy-*` de `Cargo.toml` desde `examples/use_config/rp2040_split/Cargo.toml` de la nueva versión de RMK.
- Si `keyboard.toml` falla, mira la documentación de RMK de esa versión: pueden cambiar nombres de campos (`[behavior.morse]`, `[split]`) o de teclas.
- Si `src/led.rs` falla, revisa la API de `#[processor]` y de los eventos `LayerChangeEvent`/`LedIndicatorEvent`/`PeripheralConnectedEvent`.
- Actualiza este documento (commit base).

## 8. Problemas frecuentes

| Síntoma | Causa y solución |
|---|---|
| `can't find crate for core` / falta el target `thumbv6m-none-eabi` | Rust se actualizó y compilaste con `./build.sh`. Usa `mise run build`. |
| `couldn't read .../README.md` al compilar | Enlace simbólico roto en `vendor/rmk`. Ver paso 4 del apartado 7. |
| Dos copias de `rmk-types` en `cargo tree -d` | Mezclaste el repositorio git de RMK con `vendor/`. Deja solo `path = "vendor/rmk/rmk"` en `Cargo.toml`. |
| Pánico al arrancar ("Failed to create subscriber for ...") | Demasiados suscriptores de un evento. `IndicatorStateEvent` admite 4 (usa 2: LED + reenvío). Si añades otro procesador que se suscriba a él, revisa su `subs`. Solo el botón BOOT recupera el teclado. |
| La izquierda parpadea rojo con todo conectado | No llegan heartbeats: las mitades tienen versiones distintas (flashea las dos con el mismo par de UF2) o el TRRS hace mal contacto. |
| Rojo no se apaga a los 5 s | Falta `deadline()`/`expire()` en `keyboard.rs` (ver apartado 6). |
| `cannot find value Irqs` en `peripheral.rs` | El macro de RMK no enlaza `DMA_IRQ_0` en el periférico: por eso `src/peripheral.rs` define `DmaIrqs` a mano. Si RMK cambia, revisa ese archivo. |
| Un nombre de tecla del toml no compila | Mira la tabla de teclas en la documentación de RMK (`keycodes`). Los nombres no distinguen mayúsculas. |
| El teclado no entra en modo BOOT con `Esc` | `bootmagic` solo funciona si el firmware arranca. Usa el botón BOOT físico. |
| `patch location ... does not contain packages matching rmk` | `.cargo/patched.toml` usa rutas relativas a la carpeta del proyecto. Compila con `mise run build` desde esta carpeta. |
| `cannot find ... IndicatorStateEvent` en el build vanilla | Ese evento solo existe con el parche. Revisa los `#[cfg(feature = "patched")]` de `src/led.rs`. |
| El destello de arranque no se ve o dura más/menos | Ajusta `BOOT_FLASH_MS` en `src/led.rs`. `POLL_MS` y el `poll_interval = 250` del atributo `#[processor]` deben coincidir. |

## 9. Volver al firmware anterior

- **Versión buena actual** (dic 2026): `uf2/silakka54_rmk_LED_PATCHED_25-12-26b_{central,peripheral}.uf2`.
- La misma sin los arreglos de reconexión de la derecha: `uf2/silakka54_rmk_LED_PATCHED_25-12-26_{central,peripheral}.uf2`.
- Parche anterior (solo Caps Word en rojo): `uf2/silakka54_rmk_LED_CAPSWORD_{central,peripheral}.uf2`.
- RMK oficial sin parche, con destello de arranque: `uf2/silakka54_rmk_LED_VANILLA_{central,peripheral}.uf2`.
- Primera versión con LED (sin parche ni destello): `uf2/silakka54_rmk_led_{central,peripheral}.uf2`.
- QMK/Vial con LED: `/Users/dgarciar/Silakka54/firmware_led-oficial/silakka54_vial_led_{LEFT,RIGHT}.uf2`.
- Tu layout de Vial: `/Users/dgarciar/Silakka54/silakka54_21-10-26.vil`.

## 10. Control de versiones

Este proyecto usa **jj** y está publicado en <https://github.com/dagrlx/silakka54-rmk>. Nada se sube solo. Para guardar un cambio en local:

```sh
jj describe -m "Qué cambia"
jj new
```

Y para publicarlo:

```sh
jj bookmark move main --to @-
jj git push --bookmark main
```

- Lo ya publicado no se reescribe: para corregir algo, haz un cambio nuevo.
- No conviertas el repo en *colocated* (sin carpeta `.git` visible): RMK incluye en el firmware el commit que lee con `git`, y si cambia, el teclado borra lo guardado en Vial. Por lo mismo, compilar desde un clon hecho con `git clone` puede borrarlo una vez.
- `target/` está en `.gitignore`; `vendor/` sí debe versionarse porque contiene el RMK parchado.
- Compilar con `--vanilla` modifica `Cargo.lock`. Es normal: `jj restore Cargo.lock` lo deja como estaba.
