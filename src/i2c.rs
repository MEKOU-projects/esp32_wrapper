//! Simplified I2C master wrapper with register helpers and bus scanner.

use std::collections::VecDeque;

use anyhow::{Context, Result};
use esp_idf_svc::hal::delay::TickType;
use esp_idf_svc::hal::gpio::{InputPin, OutputPin};
#[cfg(not(any(esp32c3, esp32c2, esp32c5, esp32c6, esp32c61)))]
use esp_idf_svc::hal::i2c::I2C1;
use esp_idf_svc::hal::i2c::{I2cConfig, I2cDriver, I2C0};
use esp_idf_svc::hal::units::Hertz;

enum I2cToken {
    Bus0(I2C0<'static>),
    #[cfg(not(any(esp32c3, esp32c2, esp32c5, esp32c6, esp32c61)))]
    Bus1(I2C1<'static>),
}

pub(crate) struct I2cPool {
    buses: VecDeque<I2cToken>,
}

impl I2cPool {
    pub(crate) fn new(
        i2c0: I2C0<'static>,
        #[cfg(not(any(esp32c3, esp32c2, esp32c5, esp32c6, esp32c61)))] i2c1: I2C1<'static>,
    ) -> Self {
        let mut buses = VecDeque::with_capacity(2);
        buses.push_back(I2cToken::Bus0(i2c0));
        #[cfg(not(any(esp32c3, esp32c2, esp32c5, esp32c6, esp32c61)))]
        buses.push_back(I2cToken::Bus1(i2c1));
        Self { buses }
    }

    pub(crate) fn create(
        &mut self,
        sda: impl InputPin + OutputPin + 'static,
        scl: impl InputPin + OutputPin + 'static,
        freq_hz: u32,
    ) -> Result<I2c> {
        let token = self
            .buses
            .pop_front()
            .context("no free I2C peripherals remaining")?;
        let config = I2cConfig::new().baudrate(Hertz(freq_hz));
        let driver = match token {
            I2cToken::Bus0(bus) => I2cDriver::new(bus, sda, scl, &config)?,
            #[cfg(not(any(esp32c3, esp32c2, esp32c5, esp32c6, esp32c61)))]
            I2cToken::Bus1(bus) => I2cDriver::new(bus, sda, scl, &config)?,
        };
        Ok(I2c {
            driver,
            timeout_ms: 100,
        })
    }
}

/// I2C master bus wrapper with sensible default timeouts and register helpers.
pub struct I2c {
    driver: I2cDriver<'static>,
    timeout_ms: u64,
}

impl I2c {
    /// Sets the transaction timeout in milliseconds (default: 100 ms).
    pub fn with_timeout_ms(mut self, timeout_ms: u64) -> Self {
        self.timeout_ms = timeout_ms;
        self
    }

    #[inline]
    fn ticks(&self) -> u32 {
        TickType::new_millis(self.timeout_ms).ticks()
    }

    /// Writes `bytes` to 7-bit I2C `addr`.
    pub fn write(&mut self, addr: u8, bytes: &[u8]) -> Result<()> {
        self.driver
            .write(addr, bytes, self.ticks())
            .with_context(|| format!("I2C write failed for addr 0x{addr:02X}"))
    }

    /// Reads into `buf` from 7-bit I2C `addr`.
    pub fn read(&mut self, addr: u8, buf: &mut [u8]) -> Result<()> {
        self.driver
            .read(addr, buf, self.ticks())
            .with_context(|| format!("I2C read failed for addr 0x{addr:02X}"))
    }

    /// Writes `write` then performs a repeated-start read into `read`.
    pub fn write_read(&mut self, addr: u8, write: &[u8], read: &mut [u8]) -> Result<()> {
        self.driver
            .write_read(addr, write, read, self.ticks())
            .with_context(|| format!("I2C write_read failed for addr 0x{addr:02X}"))
    }

    /// Writes a single byte `value` to register `reg`.
    pub fn write_reg(&mut self, addr: u8, reg: u8, value: u8) -> Result<()> {
        self.write(addr, &[reg, value])
    }

    /// Reads a single byte from register `reg`.
    pub fn read_reg(&mut self, addr: u8, reg: u8) -> Result<u8> {
        let mut buf = [0u8; 1];
        self.write_read(addr, &[reg], &mut buf)?;
        Ok(buf[0])
    }

    /// Reads `buf.len()` consecutive bytes starting at register `reg`.
    pub fn read_regs(&mut self, addr: u8, reg: u8, buf: &mut [u8]) -> Result<()> {
        self.write_read(addr, &[reg], buf)
    }

    /// Returns `true` if a device acknowledges at 7-bit address `addr`.
    pub fn probe(&mut self, addr: u8) -> bool {
        self.driver.write(addr, &[], self.ticks()).is_ok()
    }

    /// Scans standard 7-bit I2C addresses (`0x08..=0x77`) and returns responding addresses.
    pub fn scan(&mut self) -> Vec<u8> {
        (0x08..=0x77).filter(|&addr| self.probe(addr)).collect()
    }

    /// Scans the I2C bus and logs all responding addresses via `log::info!`.
    pub fn scan_and_log(&mut self) -> Vec<u8> {
        let found = self.scan();
        if found.is_empty() {
            log::info!("I2C scan: no devices found");
        } else {
            let formatted: Vec<String> = found.iter().map(|a| format!("0x{a:02X}")).collect();
            log::info!(
                "I2C scan found {} device(s): {}",
                found.len(),
                formatted.join(", ")
            );
        }
        found
    }

    /// Borrows the underlying `esp-idf-hal` [`I2cDriver`] (implements `embedded-hal` `I2c`).
    pub fn inner(&mut self) -> &mut I2cDriver<'static> {
        &mut self.driver
    }

    /// Unwraps and returns the underlying [`I2cDriver`].
    pub fn into_inner(self) -> I2cDriver<'static> {
        self.driver
    }
}
