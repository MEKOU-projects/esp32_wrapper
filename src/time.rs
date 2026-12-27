//! Time, delay, and periodic task helpers.

use std::time::{Duration, Instant};

use esp_idf_svc::hal::delay::Delay;
use esp_idf_svc::systime::EspSystemTime;

/// Sleeps for `ms` milliseconds.
///
/// Uses `Ets` busy-wait below 1 ms and `FreeRtos` task delay at or above 1 ms
/// so the FreeRTOS watchdog is never starved.
#[inline]
pub fn sleep_ms(ms: u32) {
    Delay::new_default().delay_ms(ms);
}

/// Sleeps for `us` microseconds.
#[inline]
pub fn sleep_us(us: u32) {
    Delay::new_default().delay_us(us);
}

/// Sleeps for `secs` seconds (clamped to >= 0).
#[inline]
pub fn sleep_secs(secs: f32) {
    if secs.is_finite() && secs > 0.0 {
        let ms = (secs * 1000.0).min(u32::MAX as f32) as u32;
        sleep_ms(ms);
    }
}

/// Sleeps for the given [`Duration`].
#[inline]
pub fn sleep(duration: Duration) {
    let ms = duration.as_millis().min(u32::MAX as u128) as u32;
    if ms > 0 {
        sleep_ms(ms);
    } else {
        let us = duration.as_micros().min(u32::MAX as u128) as u32;
        if us > 0 {
            sleep_us(us);
        }
    }
}

/// Returns milliseconds elapsed since boot (or epoch if SNTP was synced).
#[inline]
pub fn uptime_ms() -> u64 {
    EspSystemTime.now().as_millis() as u64
}

/// Simple non-blocking periodic timer for main loops.
///
/// # Example
/// ```ignore
/// let mut tick = Every::millis(500);
/// loop {
///     if tick.ready() {
///         led.toggle()?;
///     }
///     sleep_ms(10);
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Every {
    interval: Duration,
    last: Option<Instant>,
}

impl Every {
    /// Creates a timer that fires immediately on the first [`Self::ready`] call,
    /// then every `interval` thereafter.
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: None,
        }
    }

    /// Creates a timer firing every `ms` milliseconds.
    pub fn millis(ms: u64) -> Self {
        Self::new(Duration::from_millis(ms))
    }

    /// Creates a timer firing every `secs` seconds.
    pub fn secs(secs: u64) -> Self {
        Self::new(Duration::from_secs(secs))
    }

    /// Returns `true` if `interval` has elapsed since the last trigger and resets it.
    pub fn ready(&mut self) -> bool {
        let now = Instant::now();
        match self.last {
            None => {
                self.last = Some(now);
                true
            }
            Some(prev) if now.duration_since(prev) >= self.interval => {
                self.last = Some(now);
                true
            }
            _ => false,
        }
    }

    /// Resets the timer countdown from now.
    pub fn reset(&mut self) {
        self.last = Some(Instant::now());
    }
}
