#![no_main]
#![no_std]

mod led;

use rmk::macros::rmk_central;

#[rmk_central]
mod keyboard_central {
    #[register_processor]
    fn layer_led() -> crate::led::LayerLed {
        crate::led::LayerLed::new(crate::led::Half::Central, p.PIO0, p.DMA_CH0, p.PIN_16, Irqs)
    }
}
