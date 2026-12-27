//! Simplified UART serial port wrapper (allocates UART1/UART2, keeping UART0 for monitor).

use std::collections::VecDeque;

use anyhow::{Context, Result};
use esp_idf_svc::hal::delay::TickType;
use esp_idf_svc::hal::gpio::{AnyIOPin, InputPin, OutputPin};
#[cfg(any(esp32, esp32s3, esp32p4, esp32s31))]
use esp_idf_svc::hal::uart::UART2;
use esp_idf_svc::hal::uart::{config::Config as UartConfig, UartDriver, UART1};
use esp_idf_svc::hal::units::Hertz;

enum UartToken {
    Uart1(UART1<'static>),
    #[cfg(any(esp32, esp32s3, esp32p4, esp32s31))]
    Uart2(UART2<'static>),
}

pub(crate) struct UartPool {
    ports: VecDeque<UartToken>,
}

impl UartPool {
    pub(crate) fn new(
        uart1: UART1<'static>,
        #[cfg(any(esp32, esp32s3, esp32p4, esp32s31))] uart2: UART2<'static>,
    ) -> Self {
        let mut ports = VecDeque::with_capacity(2);
        ports.push_back(UartToken::Uart1(uart1));
        #[cfg(any(esp32, esp32s3, esp32p4, esp32s31))]
        ports.push_back(UartToken::Uart2(uart2));
        Self { ports }
    }

    pub(crate) fn create(
        &mut self,
        tx: impl OutputPin + 'static,
        rx: impl InputPin + 'static,
        baud: u32,
    ) -> Result<Uart> {
        let token = self
            .ports
            .pop_front()
            .context("no free UART peripherals remaining")?;
        let config = UartConfig::new().baudrate(Hertz(baud));
        let driver = match token {
            UartToken::Uart1(uart) => UartDriver::new(
                uart,
                tx,
                rx,
                Option::<AnyIOPin>::None,
                Option::<AnyIOPin>::None,
                &config,
            )?,
            #[cfg(any(esp32, esp32s3, esp32p4, esp32s31))]
            UartToken::Uart2(uart) => UartDriver::new(
                uart,
                tx,
                rx,
                Option::<AnyIOPin>::None,
                Option::<AnyIOPin>::None,
                &config,
            )?,
        };
        Ok(Uart { driver })
    }
}

/// UART serial wrapper with string and line-reading helpers.
pub struct Uart {
    driver: UartDriver<'static>,
}

impl Uart {
    /// Writes `bytes` and returns the number of bytes queued/written.
    pub fn write(&self, bytes: &[u8]) -> Result<usize> {
        Ok(self.driver.write(bytes)?)
    }

    /// Writes the entire `bytes` slice.
    pub fn write_all(&self, bytes: &[u8]) -> Result<()> {
        let mut offset = 0;
        while offset < bytes.len() {
            let written = self.driver.write(&bytes[offset..])?;
            offset += written;
        }
        Ok(())
    }

    /// Writes a UTF-8 string slice.
    pub fn write_str(&self, s: &str) -> Result<()> {
        self.write_all(s.as_bytes())
    }

    /// Writes a UTF-8 string followed by `\r\n`.
    pub fn writeln(&self, s: &str) -> Result<()> {
        self.write_str(s)?;
        self.write_all(b"\r\n")
    }

    /// Reads up to `buf.len()` bytes, waiting at most `timeout_ms` ms.
    pub fn read(&self, buf: &mut [u8], timeout_ms: u32) -> Result<usize> {
        let ticks = TickType::new_millis(timeout_ms as u64).ticks();
        Ok(self.driver.read(buf, ticks)?)
    }

    /// Reads a `\n`-terminated line (stripping `\r\n`), returning `Ok(None)` if no bytes arrive.
    pub fn read_line(&self, timeout_ms: u32) -> Result<Option<String>> {
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        let ticks = TickType::new_millis(timeout_ms as u64).ticks();

        loop {
            let n = self.driver.read(&mut byte, ticks)?;
            if n == 0 {
                break;
            }
            if byte[0] == b'\n' {
                break;
            }
            if byte[0] != b'\r' {
                line.push(byte[0]);
            }
        }

        if line.is_empty() {
            Ok(None)
        } else {
            Ok(Some(String::from_utf8_lossy(&line).into_owned()))
        }
    }

    /// Clears any unread bytes in the RX ring buffer.
    pub fn clear_rx(&self) -> Result<()> {
        Ok(self.driver.clear_rx()?)
    }

    /// Returns the number of unread bytes currently buffered.
    pub fn available(&self) -> Result<usize> {
        Ok(self.driver.remaining_read()?)
    }

    /// Borrows the underlying `esp-idf-hal` [`UartDriver`].
    pub fn inner(&self) -> &UartDriver<'static> {
        &self.driver
    }

    /// Unwraps and returns the underlying [`UartDriver`].
    pub fn into_inner(self) -> UartDriver<'static> {
        self.driver
    }
}
