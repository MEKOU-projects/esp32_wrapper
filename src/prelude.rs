//! Common imports for low-boilerplate ESP32 applications.
//!
//! ```ignore
//! use esp32_wrapper::prelude::*;
//! ```

pub use anyhow::{bail, ensure, Context, Result};
pub use esp_idf_svc::hal::gpio::{AnyIOPin, Pins, Pull};
pub use esp_idf_svc::hal::units::FromValueType;
pub use log::{debug, error, info, warn};

pub use crate::adc::AdcPin;
pub use crate::board::Esp32;
pub use crate::gpio::{InPin, IoPin, OutPin};
pub use crate::i2c::I2c;
pub use crate::pwm::Pwm;
pub use crate::spi::SpiDevice;
pub use crate::time::{sleep, sleep_ms, sleep_secs, sleep_us, uptime_ms, Every};
pub use crate::uart::Uart;

#[cfg(all(
    feature = "wifi",
    esp_idf_comp_esp_netif_enabled,
    any(not(esp32p4), esp_idf_comp_espressif__esp_wifi_remote_enabled)
))]
pub use crate::wifi::WifiConnection;
