//! Ergonomic, low-boilerplate wrapper over `esp-idf-svc` and `esp-idf-hal` for ESP32.
//!
//! # Quick Start
//! ```ignore
//! use esp32_wrapper::prelude::*;
//!
//! fn main() -> Result<()> {
//!     esp32_wrapper::run(|mut esp, p| {
//!         let mut led = esp.out(p.gpio2)?;
//!         loop {
//!             led.toggle()?;
//!             info!("blink! uptime={} ms", uptime_ms());
//!             sleep_ms(500);
//!         }
//!     })
//! }
//! ```

#![allow(unexpected_cfgs)]

use std::sync::Once;

pub use anyhow;
pub use esp_idf_svc;
pub use esp_idf_svc::hal;
pub use log;

pub mod adc;
pub mod board;
pub mod gpio;
pub mod i2c;
pub mod prelude;
pub mod pwm;
pub mod spi;
pub mod time;
pub mod uart;

#[cfg(all(
    feature = "wifi",
    esp_idf_comp_esp_netif_enabled,
    any(not(esp32p4), esp_idf_comp_espressif__esp_wifi_remote_enabled)
))]
pub mod wifi;

pub use board::Esp32;
pub use esp_idf_svc::hal::gpio::Pins;

static RUNTIME_INIT: Once = Once::new();

/// Applies ESP-IDF link patches and initializes the default logger (idempotent).
pub fn init_runtime() {
    RUNTIME_INIT.call_once(|| {
        esp_idf_svc::sys::link_patches();
        esp_idf_svc::log::EspLogger::initialize_default();
    });
}

/// Initializes the ESP32 runtime, takes peripherals, and runs `f(esp, pins)`.
///
/// Any returned `Err` is logged via `log::error!` before propagating.
pub fn run<F>(f: F) -> anyhow::Result<()>
where
    F: FnOnce(Esp32, Pins) -> anyhow::Result<()>,
{
    init_runtime();
    let (esp, pins) = Esp32::take()?;
    if let Err(err) = f(esp, pins) {
        log::error!("Application error: {err:?}");
        return Err(err);
    }
    Ok(())
}

/// Declares `fn main() -> anyhow::Result<()>` wrapped with [`run`].
///
/// # Example
/// ```ignore
/// use esp32_wrapper::prelude::*;
///
/// esp32_wrapper::app!(|mut esp, p| {
///     let mut led = esp.out(p.gpio2)?;
///     loop {
///         led.toggle()?;
///         sleep_ms(500);
///     }
/// });
/// ```
#[macro_export]
macro_rules! app {
    (|$esp:pat_param, $pins:pat_param| $body:block) => {
        fn main() -> $crate::anyhow::Result<()> {
            $crate::run(|$esp, $pins| $body)
        }
    };
}
