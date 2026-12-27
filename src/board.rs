//! High-level board context (`Esp32`) managing peripheral pools cleanly.

use anyhow::{Context, Result};
use esp_idf_svc::hal::adc::{AdcChannel, ADCU1};
use esp_idf_svc::hal::gpio::{ADCPin, InputPin, OutputPin, Pins, Pull};
use esp_idf_svc::hal::ledc::Resolution;
#[cfg(all(
    feature = "wifi",
    esp_idf_comp_esp_netif_enabled,
    any(not(esp32p4), esp_idf_comp_espressif__esp_wifi_remote_enabled)
))]
use esp_idf_svc::hal::modem::Modem;
use esp_idf_svc::hal::peripherals::Peripherals;

use crate::adc::{AdcPin, AdcPool};
use crate::gpio::{InPin, IoPin, OutPin};
use crate::i2c::{I2c, I2cPool};
use crate::pwm::{LedcPool, Pwm};
use crate::spi::{SpiDevice, SpiPool};
use crate::uart::{Uart, UartPool};
#[cfg(all(
    feature = "wifi",
    esp_idf_comp_esp_netif_enabled,
    any(not(esp32p4), esp_idf_comp_espressif__esp_wifi_remote_enabled)
))]
use crate::wifi::WifiConnection;

/// Board peripheral manager returned by [`crate::run`] or [`Esp32::init`].
///
/// Automatically allocates hardware blocks (`LEDC`, `I2C`, `UART`, `SPI`, `ADC1`, `Modem`)
/// on demand so you don't have to manually track `timer0`/`channel0`/`i2c0`/`uart1`.
pub struct Esp32 {
    ledc: LedcPool,
    i2c: I2cPool,
    uart: UartPool,
    spi: SpiPool,
    adc: AdcPool,
    #[cfg(all(
        feature = "wifi",
        esp_idf_comp_esp_netif_enabled,
        any(not(esp32p4), esp_idf_comp_espressif__esp_wifi_remote_enabled)
    ))]
    modem: Option<Modem<'static>>,
}

impl Esp32 {
    /// Initializes ESP-IDF runtime patches & logger (idempotent) and takes all peripherals.
    pub fn init() -> Result<(Self, Pins)> {
        crate::init_runtime();
        Self::take()
    }

    /// Takes `Peripherals` without re-initializing logging/patches.
    pub fn take() -> Result<(Self, Pins)> {
        let p = Peripherals::take().context("Peripherals already taken")?;
        let pins = p.pins;

        let board = Self {
            ledc: LedcPool::new(p.ledc),
            i2c: I2cPool::new(
                p.i2c0,
                #[cfg(not(any(esp32c3, esp32c2, esp32c5, esp32c6, esp32c61)))]
                p.i2c1,
            ),
            uart: UartPool::new(
                p.uart1,
                #[cfg(any(esp32, esp32s3, esp32p4, esp32s31))]
                p.uart2,
            ),
            spi: SpiPool::new(
                p.spi2,
                #[cfg(any(esp32, esp32s2, esp32s3, esp32p4, esp32s31))]
                p.spi3,
            ),
            adc: AdcPool::new(p.adc1),
            #[cfg(all(
                feature = "wifi",
                esp_idf_comp_esp_netif_enabled,
                any(not(esp32p4), esp_idf_comp_espressif__esp_wifi_remote_enabled)
            ))]
            modem: Some(p.modem),
        };

        Ok((board, pins))
    }

    /// Creates a push-pull digital output pin (initialized LOW).
    #[inline]
    pub fn out(&self, pin: impl OutputPin + 'static) -> Result<OutPin> {
        OutPin::new(pin)
    }

    /// Creates a push-pull digital output pin (initialized HIGH).
    #[inline]
    pub fn out_high(&self, pin: impl OutputPin + 'static) -> Result<OutPin> {
        OutPin::new_high(pin)
    }

    /// Creates a floating digital input pin.
    #[inline]
    pub fn input(&self, pin: impl InputPin + 'static) -> Result<InPin> {
        InPin::new(pin)
    }

    /// Creates a digital input pin with internal pull-up.
    #[inline]
    pub fn input_pull_up(&self, pin: impl InputPin + 'static) -> Result<InPin> {
        InPin::pull_up(pin)
    }

    /// Creates a digital input pin with internal pull-down.
    #[inline]
    pub fn input_pull_down(&self, pin: impl InputPin + 'static) -> Result<InPin> {
        InPin::pull_down(pin)
    }

    /// Creates a bidirectional push-pull GPIO pin.
    #[inline]
    pub fn io(&self, pin: impl InputPin + OutputPin + 'static, pull: Pull) -> Result<IoPin> {
        IoPin::new(pin, pull)
    }

    /// Creates a PWM output on `pin` at `freq_hz` Hz (resolution auto-selected).
    ///
    /// Automatically reuses an existing LEDC timer if one already matches `freq_hz`.
    pub fn pwm(&mut self, pin: impl OutputPin + 'static, freq_hz: u32) -> Result<Pwm> {
        self.ledc.create_pwm(pin, freq_hz, None)
    }

    /// Creates a 50 Hz PWM output ready for RC servos (use [`Pwm::set_servo_us`]).
    pub fn servo(&mut self, pin: impl OutputPin + 'static) -> Result<Pwm> {
        self.ledc.create_pwm(pin, 50, Some(Resolution::Bits14))
    }

    /// Creates a PWM output with an explicit LEDC [`Resolution`].
    pub fn pwm_with_resolution(
        &mut self,
        pin: impl OutputPin + 'static,
        freq_hz: u32,
        resolution: Resolution,
    ) -> Result<Pwm> {
        self.ledc.create_pwm(pin, freq_hz, Some(resolution))
    }

    /// Creates an I2C master bus on `(sda, scl)` at `freq_hz` Hz.
    pub fn i2c(
        &mut self,
        sda: impl InputPin + OutputPin + 'static,
        scl: impl InputPin + OutputPin + 'static,
        freq_hz: u32,
    ) -> Result<I2c> {
        self.i2c.create(sda, scl, freq_hz)
    }

    /// Creates a 100 kHz standard-mode I2C master bus.
    pub fn i2c_100k(
        &mut self,
        sda: impl InputPin + OutputPin + 'static,
        scl: impl InputPin + OutputPin + 'static,
    ) -> Result<I2c> {
        self.i2c(sda, scl, 100_000)
    }

    /// Creates a 400 kHz fast-mode I2C master bus.
    pub fn i2c_400k(
        &mut self,
        sda: impl InputPin + OutputPin + 'static,
        scl: impl InputPin + OutputPin + 'static,
    ) -> Result<I2c> {
        self.i2c(sda, scl, 400_000)
    }

    /// Creates a UART port (`UART1` then `UART2`) at `baud` bps (e.g. `115_200`).
    pub fn uart(
        &mut self,
        tx: impl OutputPin + 'static,
        rx: impl InputPin + 'static,
        baud: u32,
    ) -> Result<Uart> {
        self.uart.create(tx, rx, baud)
    }

    /// Creates a single-device SPI master bus (`SPI2` then `SPI3`) at `freq_hz` Hz.
    pub fn spi(
        &mut self,
        sclk: impl OutputPin + 'static,
        mosi: impl OutputPin + 'static,
        miso: Option<impl InputPin + 'static>,
        cs: Option<impl OutputPin + 'static>,
        freq_hz: u32,
    ) -> Result<SpiDevice> {
        self.spi.create_device(sclk, mosi, miso, cs, freq_hz)
    }

    /// Configures an ADC1 analog input pin (0–3.3V range, 12-bit, calibrated).
    pub fn adc<P>(&mut self, pin: P) -> Result<AdcPin<P::AdcChannel>>
    where
        P: ADCPin + 'static,
        P::AdcChannel: AdcChannel<AdcUnit = ADCU1>,
    {
        self.adc.create_pin(pin)
    }

    /// Connects to a Wi-Fi network in station mode and waits for an IP address.
    #[cfg(all(
        feature = "wifi",
        esp_idf_comp_esp_netif_enabled,
        any(not(esp32p4), esp_idf_comp_espressif__esp_wifi_remote_enabled)
    ))]
    pub fn wifi_connect(&mut self, ssid: &str, password: &str) -> Result<WifiConnection> {
        let modem = self.modem.take().context("Wi-Fi modem already taken")?;
        WifiConnection::connect(modem, ssid, password)
    }
}
