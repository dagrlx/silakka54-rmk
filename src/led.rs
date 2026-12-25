//! LED WS2812 integrado de la RP2040 Zero (GP16).
//!
//! Prioridad (la primera que aplica gana):
//! 1. Destello blanco de arranque (`BOOT_FLASH_MS`).
//! 2. Mitad derecha desconectada: rojo parpadeo rápido. Solo en la izquierda (central),
//!    porque la derecha se alimenta por el TRRS y sin él está apagada.
//! 3. Inactividad (5 min sin teclas, ver `INDICATOR_IDLE_TIMEOUT` en el parche): apagado.
//! 4. Caps Lock o Caps Word: rojo fijo.
//! 5. One-shot pendiente (OSM/OSL esperando tecla): ámbar parpadeo lento alternando con el color de capa.
//! 6. Color de la capa (QMK `rgblight_layers` del repo original).
//!
//! 2, 3, Caps Word y 5 dependen de `IndicatorStateEvent` y del heartbeat del split, que añade
//! patches/0001-rmk-led-indicators.patch. Sin el parche (build "vanilla", sin la feature `patched`)
//! solo hay destello, capas y Caps Lock.

use embassy_rp::Peri;
use embassy_rp::bind_interrupts;
use embassy_rp::dma;
use embassy_rp::interrupt::typelevel::Binding;
use embassy_rp::peripherals::{DMA_CH0, PIN_16, PIO0};
use embassy_rp::pio::{self, Common, Pio};
use embassy_rp::pio_programs::ws2812::{Grb, PioWs2812, PioWs2812Program};
#[cfg(feature = "patched")]
use rmk::event::IndicatorStateEvent;
use rmk::event::{LayerChangeEvent, LedIndicatorEvent};
use rmk::macros::processor;
use smart_leds::RGB8;

bind_interrupts!(pub struct PioIrqs {
    PIO0_IRQ_0 => pio::InterruptHandler<PIO0>;
});

/// Brillo máximo por canal; el LED de la Zero deslumbra a 255.
const BRIGHTNESS: u16 = 40;

/// `POLL_MS` debe coincidir con `poll_interval` de `#[processor]`. También marca el ritmo de los parpadeos.
const POLL_MS: u64 = 250;
const BOOT_FLASH_MS: u64 = 1000;
/// Ticks de `poll` que dura el destello.
const BOOT_TICKS: u8 = (BOOT_FLASH_MS / POLL_MS) as u8;

type Rgb = (u8, u8, u8);
const OFF: Rgb = (0, 0, 0);
const BOOT_WHITE: Rgb = (255, 255, 255);
const CAPS: Rgb = (255, 0, 0);
#[cfg(feature = "patched")]
const ONE_SHOT: Rgb = (255, 90, 0);
/// Capa 0 apagado, resto como en QMK: azul, verde, morado, amarillo, cian, rosa, blanco.
const LAYER_COLORS: [Rgb; 8] = [
    OFF,
    (0, 0, 255),
    (0, 255, 0),
    (128, 0, 128),
    (255, 255, 0),
    (0, 255, 255),
    (255, 105, 180),
    (255, 255, 255),
];

const fn scale((r, g, b): Rgb) -> RGB8 {
    const fn s(c: u8) -> u8 {
        ((c as u16 * BRIGHTNESS) / 255) as u8
    }
    RGB8 { r: s(r), g: s(g), b: s(b) }
}

/// Qué mitad ejecuta el LED (cada binario construye solo una variante).
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Half {
    Central,
    Peripheral,
}

#[cfg_attr(feature = "patched", processor(subscribe = [LayerChangeEvent, LedIndicatorEvent, IndicatorStateEvent], poll_interval = 250))]
#[cfg_attr(not(feature = "patched"), processor(subscribe = [LayerChangeEvent, LedIndicatorEvent], poll_interval = 250))]
pub struct LayerLed {
    ws: PioWs2812<'static, PIO0, 0, 1, Grb>,
    // Mantiene el programa PIO cargado mientras viva el LED.
    _common: Common<'static, PIO0>,
    layer: u8,
    caps_lock: bool,
    caps_word: bool,
    one_shot: bool,
    idle: bool,
    #[cfg_attr(not(feature = "patched"), allow(dead_code))]
    half: Half,
    /// Mitad derecha conectada. En el central se lee en cada `poll` del estado que mantiene el
    /// heartbeat del parche; en el periférico (o sin parche) siempre `true`.
    peripheral_ok: bool,
    /// Ticks de destello pendientes; 0 = destello terminado.
    boot_ticks: u8,
    /// Contador de `poll` para los parpadeos.
    tick: u8,
    /// Último color enviado, para no reescribir el LED si no cambia.
    shown: Option<Rgb>,
}

impl LayerLed {
    pub fn new(
        half: Half,
        pio0: Peri<'static, PIO0>,
        dma_ch: Peri<'static, DMA_CH0>,
        pin: Peri<'static, PIN_16>,
        dma_irq: impl Binding<<DMA_CH0 as dma::ChannelInstance>::Interrupt, dma::InterruptHandler<DMA_CH0>> + 'static,
    ) -> Self {
        let Pio { mut common, sm0, .. } = Pio::new(pio0, PioIrqs);
        let program = PioWs2812Program::new(&mut common);
        let ws = PioWs2812::new(&mut common, sm0, dma_ch, dma_irq, pin, &program);
        Self {
            ws,
            _common: common,
            layer: 0,
            caps_lock: false,
            caps_word: false,
            one_shot: false,
            idle: false,
            half,
            peripheral_ok: true,
            boot_ticks: BOOT_TICKS,
            tick: 0,
            shown: None,
        }
    }

    fn target(&self) -> Rgb {
        let fast_blink = self.tick % 2 == 0;
        let slow_blink = (self.tick / 2) % 2 == 0;
        let layer = LAYER_COLORS[(self.layer as usize).min(LAYER_COLORS.len() - 1)];
        if !self.peripheral_ok {
            if fast_blink { CAPS } else { OFF }
        } else if self.idle {
            OFF
        } else if self.caps_lock || self.caps_word {
            CAPS
        } else if self.one_shot && slow_blink {
            #[cfg(feature = "patched")]
            {
                ONE_SHOT
            }
            #[cfg(not(feature = "patched"))]
            {
                layer
            }
        } else {
            layer
        }
    }

    async fn show(&mut self, color: Rgb) {
        if self.shown != Some(color) {
            self.shown = Some(color);
            self.ws.write(&[scale(color)]).await;
        }
    }

    async fn render(&mut self) {
        // Durante el destello los eventos solo actualizan el estado; el color se pinta al terminar.
        if self.boot_ticks == 0 {
            self.show(self.target()).await;
        }
    }

    async fn poll(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        #[cfg(feature = "patched")]
        if self.half == Half::Central {
            self.peripheral_ok = rmk::split::current_peripheral_connected(0);
        }
        if self.boot_ticks > 0 {
            self.show(BOOT_WHITE).await;
            self.boot_ticks -= 1;
        }
        // Cada tick: termina el destello y avanza los parpadeos (sin cambios no se escribe el LED).
        self.render().await;
    }

    async fn on_layer_change_event(&mut self, event: LayerChangeEvent) {
        self.layer = event.0;
        self.render().await;
    }

    async fn on_led_indicator_event(&mut self, event: LedIndicatorEvent) {
        self.caps_lock = event.0.caps_lock();
        self.render().await;
    }

    #[cfg(feature = "patched")]
    async fn on_indicator_state_event(&mut self, event: IndicatorStateEvent) {
        self.caps_word = event.caps_word;
        self.one_shot = event.one_shot;
        self.idle = event.idle;
        self.render().await;
    }
}
