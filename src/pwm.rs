//! Ergonomic LEDC PWM wrapper with automatic timer and channel allocation.

use std::collections::VecDeque;
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use esp_idf_svc::hal::gpio::OutputPin;
use esp_idf_svc::hal::ledc::config::TimerConfig;
use esp_idf_svc::hal::ledc::{
    LedcDriver, LedcTimer, LedcTimerDriver, LowSpeed, Resolution, CHANNEL0, CHANNEL1, CHANNEL2,
    CHANNEL3, CHANNEL4, CHANNEL5, LEDC, TIMER0, TIMER1, TIMER2, TIMER3,
};
#[cfg(any(esp32, esp32s2, esp32s3, esp8684))]
use esp_idf_svc::hal::ledc::{CHANNEL6, CHANNEL7};
use esp_idf_svc::hal::units::Hertz;

struct TimerSlot<T> {
    raw: Option<T>,
    active: Option<(u32, Resolution, Arc<LedcTimerDriver<'static, LowSpeed>>)>,
}

impl<T: LedcTimer<SpeedMode = LowSpeed> + 'static> TimerSlot<T> {
    fn new(raw: T) -> Self {
        Self {
            raw: Some(raw),
            active: None,
        }
    }

    fn get_or_init(
        &mut self,
        freq_hz: u32,
        resolution: Resolution,
    ) -> Result<Option<Arc<LedcTimerDriver<'static, LowSpeed>>>> {
        if let Some((f, r, ref timer)) = self.active {
            if f == freq_hz && r == resolution {
                return Ok(Some(Arc::clone(timer)));
            }
            return Ok(None);
        }

        if let Some(raw) = self.raw.take() {
            let config = TimerConfig::new()
                .frequency(Hertz(freq_hz))
                .resolution(resolution);
            let timer = Arc::new(
                LedcTimerDriver::new(raw, &config)
                    .with_context(|| format!("failed to configure LEDC timer at {freq_hz} Hz"))?,
            );
            self.active = Some((freq_hz, resolution, Arc::clone(&timer)));
            return Ok(Some(timer));
        }

        Ok(None)
    }
}

enum ChannelToken {
    C0(CHANNEL0<'static>),
    C1(CHANNEL1<'static>),
    C2(CHANNEL2<'static>),
    C3(CHANNEL3<'static>),
    C4(CHANNEL4<'static>),
    C5(CHANNEL5<'static>),
    #[cfg(any(esp32, esp32s2, esp32s3, esp8684))]
    C6(CHANNEL6<'static>),
    #[cfg(any(esp32, esp32s2, esp32s3, esp8684))]
    C7(CHANNEL7<'static>),
}

impl ChannelToken {
    fn into_driver(
        self,
        timer: Arc<LedcTimerDriver<'static, LowSpeed>>,
        pin: impl OutputPin + 'static,
    ) -> Result<LedcDriver<'static>> {
        let driver = match self {
            Self::C0(ch) => LedcDriver::new(ch, timer, pin)?,
            Self::C1(ch) => LedcDriver::new(ch, timer, pin)?,
            Self::C2(ch) => LedcDriver::new(ch, timer, pin)?,
            Self::C3(ch) => LedcDriver::new(ch, timer, pin)?,
            Self::C4(ch) => LedcDriver::new(ch, timer, pin)?,
            Self::C5(ch) => LedcDriver::new(ch, timer, pin)?,
            #[cfg(any(esp32, esp32s2, esp32s3, esp8684))]
            Self::C6(ch) => LedcDriver::new(ch, timer, pin)?,
            #[cfg(any(esp32, esp32s2, esp32s3, esp8684))]
            Self::C7(ch) => LedcDriver::new(ch, timer, pin)?,
        };
        Ok(driver)
    }
}

pub(crate) struct LedcPool {
    timer0: TimerSlot<TIMER0<'static>>,
    timer1: TimerSlot<TIMER1<'static>>,
    timer2: TimerSlot<TIMER2<'static>>,
    timer3: TimerSlot<TIMER3<'static>>,
    channels: VecDeque<ChannelToken>,
}

impl LedcPool {
    pub(crate) fn new(ledc: LEDC) -> Self {
        let mut channels = VecDeque::with_capacity(8);
        channels.push_back(ChannelToken::C0(ledc.channel0));
        channels.push_back(ChannelToken::C1(ledc.channel1));
        channels.push_back(ChannelToken::C2(ledc.channel2));
        channels.push_back(ChannelToken::C3(ledc.channel3));
        channels.push_back(ChannelToken::C4(ledc.channel4));
        channels.push_back(ChannelToken::C5(ledc.channel5));
        #[cfg(any(esp32, esp32s2, esp32s3, esp8684))]
        {
            channels.push_back(ChannelToken::C6(ledc.channel6));
            channels.push_back(ChannelToken::C7(ledc.channel7));
        }

        Self {
            timer0: TimerSlot::new(ledc.timer0),
            timer1: TimerSlot::new(ledc.timer1),
            timer2: TimerSlot::new(ledc.timer2),
            timer3: TimerSlot::new(ledc.timer3),
            channels,
        }
    }

    pub(crate) fn create_pwm(
        &mut self,
        pin: impl OutputPin + 'static,
        freq_hz: u32,
        resolution: Option<Resolution>,
    ) -> Result<Pwm> {
        let resolution = resolution.unwrap_or_else(|| pick_resolution(freq_hz));
        let timer = self.acquire_timer(freq_hz, resolution)?;
        let channel = self
            .channels
            .pop_front()
            .context("no free LEDC PWM channels remaining")?;

        let driver = channel
            .into_driver(Arc::clone(&timer), pin)
            .context("failed to bind LEDC channel to pin")?;

        Ok(Pwm {
            driver,
            _timer: timer,
            freq_hz,
        })
    }

    fn acquire_timer(
        &mut self,
        freq_hz: u32,
        resolution: Resolution,
    ) -> Result<Arc<LedcTimerDriver<'static, LowSpeed>>> {
        if let Some(t) = self.timer0.get_or_init(freq_hz, resolution)? {
            return Ok(t);
        }
        if let Some(t) = self.timer1.get_or_init(freq_hz, resolution)? {
            return Ok(t);
        }
        if let Some(t) = self.timer2.get_or_init(freq_hz, resolution)? {
            return Ok(t);
        }
        if let Some(t) = self.timer3.get_or_init(freq_hz, resolution)? {
            return Ok(t);
        }
        bail!("no free LEDC timers available for {freq_hz} Hz")
    }
}

fn pick_resolution(freq_hz: u32) -> Resolution {
    if freq_hz <= 4_000 {
        Resolution::Bits12
    } else if freq_hz <= 40_000 {
        Resolution::Bits10
    } else if freq_hz <= 200_000 {
        Resolution::Bits8
    } else {
        Resolution::Bits6
    }
}

/// PWM output driver with percentage, ratio, byte, and servo pulse helpers.
pub struct Pwm {
    driver: LedcDriver<'static>,
    _timer: Arc<LedcTimerDriver<'static, LowSpeed>>,
    freq_hz: u32,
}

impl Pwm {
    /// Sets duty cycle from a normalized ratio in `0.0..=1.0`.
    pub fn set_duty_ratio(&mut self, ratio: f32) -> Result<()> {
        let clamped = if ratio.is_nan() {
            0.0
        } else {
            ratio.clamp(0.0, 1.0)
        };
        let max = self.driver.get_max_duty();
        let duty = (max as f32 * clamped).round() as u32;
        self.driver.set_duty(duty.min(max))?;
        Ok(())
    }

    /// Sets duty cycle as a percentage in `0.0..=100.0`.
    pub fn set_percent(&mut self, percent: f32) -> Result<()> {
        self.set_duty_ratio(percent / 100.0)
    }

    /// Sets duty cycle using an 8-bit value (`0..=255`, Arduino `analogWrite` style).
    pub fn set_u8(&mut self, value: u8) -> Result<()> {
        let max = self.driver.get_max_duty();
        let duty = (max as u64 * value as u64 / 255) as u32;
        self.driver.set_duty(duty.min(max))?;
        Ok(())
    }

    /// Sets pulse width in microseconds (useful for RC servos at 50 Hz, e.g. `500..=2500` us).
    pub fn set_servo_us(&mut self, pulse_us: u32) -> Result<()> {
        let period_us = 1_000_000.0 / (self.freq_hz.max(1) as f32);
        self.set_duty_ratio(pulse_us as f32 / period_us)
    }

    /// Sets duty cycle to 0%.
    pub fn off(&mut self) -> Result<()> {
        self.driver.set_duty(0)?;
        Ok(())
    }

    /// Returns the configured PWM frequency in Hz.
    #[inline]
    pub fn freq_hz(&self) -> u32 {
        self.freq_hz
    }

    /// Returns the raw maximum duty value for the timer's resolution.
    #[inline]
    pub fn max_duty(&self) -> u32 {
        self.driver.get_max_duty()
    }

    /// Borrows the underlying `esp-idf-hal` [`LedcDriver`].
    pub fn inner(&mut self) -> &mut LedcDriver<'static> {
        &mut self.driver
    }
}
