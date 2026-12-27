//! Simplified SPI master device wrapper.

use std::collections::VecDeque;

use anyhow::{Context, Result};
use esp_idf_svc::hal::gpio::{InputPin, OutputPin};
#[cfg(any(esp32, esp32s2, esp32s3, esp32p4, esp32s31))]
use esp_idf_svc::hal::spi::SPI3;
use esp_idf_svc::hal::spi::{
    config::{Config as SpiConfig, DriverConfig},
    SpiDeviceDriver, SpiDriver, SPI2,
};
use esp_idf_svc::hal::units::Hertz;

enum SpiToken {
    Spi2(SPI2<'static>),
    #[cfg(any(esp32, esp32s2, esp32s3, esp32p4, esp32s31))]
    Spi3(SPI3<'static>),
}

pub(crate) struct SpiPool {
    buses: VecDeque<SpiToken>,
}

impl SpiPool {
    pub(crate) fn new(
        spi2: SPI2<'static>,
        #[cfg(any(esp32, esp32s2, esp32s3, esp32p4, esp32s31))] spi3: SPI3<'static>,
    ) -> Self {
        let mut buses = VecDeque::with_capacity(2);
        buses.push_back(SpiToken::Spi2(spi2));
        #[cfg(any(esp32, esp32s2, esp32s3, esp32p4, esp32s31))]
        buses.push_back(SpiToken::Spi3(spi3));
        Self { buses }
    }

    pub(crate) fn create_device(
        &mut self,
        sclk: impl OutputPin + 'static,
        mosi: impl OutputPin + 'static,
        miso: Option<impl InputPin + 'static>,
        cs: Option<impl OutputPin + 'static>,
        freq_hz: u32,
    ) -> Result<SpiDevice> {
        let token = self
            .buses
            .pop_front()
            .context("no free SPI peripherals remaining")?;
        let bus_config = DriverConfig::new();
        let dev_config = SpiConfig::new().baudrate(Hertz(freq_hz));
        let driver = match token {
            SpiToken::Spi2(spi) => {
                SpiDeviceDriver::new_single(spi, sclk, mosi, miso, cs, &bus_config, &dev_config)?
            }
            #[cfg(any(esp32, esp32s2, esp32s3, esp32p4, esp32s31))]
            SpiToken::Spi3(spi) => {
                SpiDeviceDriver::new_single(spi, sclk, mosi, miso, cs, &bus_config, &dev_config)?
            }
        };
        Ok(SpiDevice { driver })
    }
}

/// Single-device SPI bus wrapper.
pub struct SpiDevice {
    driver: SpiDeviceDriver<'static, SpiDriver<'static>>,
}

impl SpiDevice {
    /// Writes `data` over SPI.
    pub fn write(&mut self, data: &[u8]) -> Result<()> {
        Ok(self.driver.write(data)?)
    }

    /// Reads into `buf` over SPI.
    pub fn read(&mut self, buf: &mut [u8]) -> Result<()> {
        Ok(self.driver.read(buf)?)
    }

    /// Full-duplex transfer: writes `write` while reading into `read`.
    pub fn transfer(&mut self, read: &mut [u8], write: &[u8]) -> Result<()> {
        Ok(self.driver.transfer(read, write)?)
    }

    /// Full-duplex in-place transfer.
    pub fn transfer_in_place(&mut self, buf: &mut [u8]) -> Result<()> {
        Ok(self.driver.transfer_in_place(buf)?)
    }

    /// Borrows the underlying `esp-idf-hal` [`SpiDeviceDriver`].
    pub fn inner(&mut self) -> &mut SpiDeviceDriver<'static, SpiDriver<'static>> {
        &mut self.driver
    }

    /// Unwraps and returns the underlying [`SpiDeviceDriver`].
    pub fn into_inner(self) -> SpiDeviceDriver<'static, SpiDriver<'static>> {
        self.driver
    }
}
