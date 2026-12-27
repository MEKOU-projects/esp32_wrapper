//! Simplified GPIO input, output, and bidirectional pin wrappers.

use anyhow::{Context, Result};
use esp_idf_svc::hal::gpio::{Input, InputOutput, InputPin, Output, OutputPin, PinDriver, Pull};

use crate::time::sleep_ms;

/// Digital output pin with simple `on` / `off` / `toggle` helpers.
pub struct OutPin {
    driver: PinDriver<'static, Output>,
    state: bool,
}

impl OutPin {
    /// Configures `pin` as push-pull output, initialized LOW.
    pub fn new(pin: impl OutputPin + 'static) -> Result<Self> {
        let mut driver = PinDriver::output(pin).context("failed to init output pin")?;
        driver.set_low().context("failed to set initial LOW")?;
        Ok(Self {
            driver,
            state: false,
        })
    }

    /// Configures `pin` as push-pull output, initialized HIGH.
    pub fn new_high(pin: impl OutputPin + 'static) -> Result<Self> {
        let mut driver = PinDriver::output(pin).context("failed to init output pin")?;
        driver.set_high().context("failed to set initial HIGH")?;
        Ok(Self {
            driver,
            state: true,
        })
    }

    /// Drives the pin HIGH (`true`) or LOW (`false`).
    #[inline]
    pub fn set(&mut self, high: bool) -> Result<()> {
        if high {
            self.driver.set_high()?;
        } else {
            self.driver.set_low()?;
        }
        self.state = high;
        Ok(())
    }

    /// Drives the pin HIGH.
    #[inline]
    pub fn on(&mut self) -> Result<()> {
        self.set(true)
    }

    /// Drives the pin LOW.
    #[inline]
    pub fn off(&mut self) -> Result<()> {
        self.set(false)
    }

    /// Toggles the current output state.
    #[inline]
    pub fn toggle(&mut self) -> Result<()> {
        self.set(!self.state)
    }

    /// Returns `true` if the pin is currently driven HIGH.
    #[inline]
    pub fn is_on(&self) -> bool {
        self.state
    }

    /// Drives the pin HIGH for `ms` milliseconds, then returns it LOW.
    pub fn pulse_ms(&mut self, ms: u32) -> Result<()> {
        self.on()?;
        sleep_ms(ms);
        self.off()
    }

    /// Borrows the underlying `esp-idf-hal` [`PinDriver`].
    pub fn inner(&mut self) -> &mut PinDriver<'static, Output> {
        &mut self.driver
    }

    /// Unwraps and returns the underlying `esp-idf-hal` [`PinDriver`].
    pub fn into_inner(self) -> PinDriver<'static, Output> {
        self.driver
    }
}

/// Digital input pin wrapper.
pub struct InPin {
    driver: PinDriver<'static, Input>,
}

impl InPin {
    /// Configures `pin` as a floating digital input.
    pub fn new(pin: impl InputPin + 'static) -> Result<Self> {
        Self::with_pull(pin, Pull::Floating)
    }

    /// Configures `pin` as a digital input with internal pull-up enabled.
    pub fn pull_up(pin: impl InputPin + 'static) -> Result<Self> {
        Self::with_pull(pin, Pull::Up)
    }

    /// Configures `pin` as a digital input with internal pull-down enabled.
    pub fn pull_down(pin: impl InputPin + 'static) -> Result<Self> {
        Self::with_pull(pin, Pull::Down)
    }

    /// Configures `pin` as a digital input with an explicit [`Pull`] mode.
    pub fn with_pull(pin: impl InputPin + 'static, pull: Pull) -> Result<Self> {
        let driver = PinDriver::input(pin, pull).context("failed to init input pin")?;
        Ok(Self { driver })
    }

    /// Returns `true` if the pin reads HIGH.
    #[inline]
    pub fn is_high(&self) -> bool {
        self.driver.is_high()
    }

    /// Returns `true` if the pin reads LOW.
    #[inline]
    pub fn is_low(&self) -> bool {
        self.driver.is_low()
    }

    /// Alias for [`Self::is_high`].
    #[inline]
    pub fn read(&self) -> bool {
        self.is_high()
    }

    /// Blocks until the pin reads LOW, polling every `poll_ms` ms.
    pub fn wait_low(&self, poll_ms: u32) {
        while self.is_high() {
            sleep_ms(poll_ms.max(1));
        }
    }

    /// Blocks until the pin reads HIGH, polling every `poll_ms` ms.
    pub fn wait_high(&self, poll_ms: u32) {
        while self.is_low() {
            sleep_ms(poll_ms.max(1));
        }
    }

    /// Borrows the underlying `esp-idf-hal` [`PinDriver`].
    pub fn inner(&mut self) -> &mut PinDriver<'static, Input> {
        &mut self.driver
    }

    /// Unwraps and returns the underlying `esp-idf-hal` [`PinDriver`].
    pub fn into_inner(self) -> PinDriver<'static, Input> {
        self.driver
    }
}

/// Bidirectional (push-pull or open-drain) GPIO wrapper.
pub struct IoPin {
    driver: PinDriver<'static, InputOutput>,
}

impl IoPin {
    /// Configures `pin` as bidirectional push-pull input/output.
    pub fn new(pin: impl InputPin + OutputPin + 'static, pull: Pull) -> Result<Self> {
        let driver =
            PinDriver::input_output(pin, pull).context("failed to init input/output pin")?;
        Ok(Self { driver })
    }

    /// Configures `pin` as open-drain input/output (ideal for 1-Wire / bit-bang buses).
    pub fn open_drain(pin: impl InputPin + OutputPin + 'static, pull: Pull) -> Result<Self> {
        let driver =
            PinDriver::input_output_od(pin, pull).context("failed to init open-drain pin")?;
        Ok(Self { driver })
    }

    #[inline]
    pub fn set_high(&mut self) -> Result<()> {
        Ok(self.driver.set_high()?)
    }

    #[inline]
    pub fn set_low(&mut self) -> Result<()> {
        Ok(self.driver.set_low()?)
    }

    #[inline]
    pub fn toggle(&mut self) -> Result<()> {
        Ok(self.driver.toggle()?)
    }

    #[inline]
    pub fn is_high(&self) -> bool {
        self.driver.is_high()
    }

    #[inline]
    pub fn is_low(&self) -> bool {
        self.driver.is_low()
    }

    pub fn inner(&mut self) -> &mut PinDriver<'static, InputOutput> {
        &mut self.driver
    }

    pub fn into_inner(self) -> PinDriver<'static, InputOutput> {
        self.driver
    }
}
