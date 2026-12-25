#![no_main]
#![no_std]

mod led;

use embassy_rp::bind_interrupts;
use embassy_rp::dma;
use embassy_rp::peripherals::DMA_CH0;
use rmk::macros::rmk_peripheral;

// El macro del periférico no enlaza DMA_IRQ_0 (no usa flash ni DMA); el LED sí necesita el canal 0.
bind_interrupts!(struct DmaIrqs {
    DMA_IRQ_0 => dma::InterruptHandler<DMA_CH0>;
});

#[rmk_peripheral(id = 0)]
mod keyboard_peripheral {
    #[register_processor]
    fn layer_led() -> crate::led::LayerLed {
        crate::led::LayerLed::new(crate::led::Half::Peripheral, p.PIO0, p.DMA_CH0, p.PIN_16, crate::DmaIrqs)
    }
}
