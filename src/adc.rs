//! Simplified oneshot ADC wrapper (defaults to 0–3.3V / DB_12 attenuation and 12-bit).

use std::sync::Arc;

use anyhow::{Context, Result};
use esp_idf_svc::hal::adc::attenuation;
use esp_idf_svc::hal::adc::oneshot::config::{AdcChannelConfig, Calibration, Resolution};
use esp_idf_svc::hal::adc::oneshot::{AdcChannelDriver, AdcDriver};
use esp_idf_svc::hal::adc::{AdcChannel, ADC1, ADCU1};
use esp_idf_svc::hal::gpio::ADCPin;

pub(crate) struct AdcPool {
    raw: Option<ADC1<'static>>,
    driver: Option<Arc<AdcDriver<'static, ADCU1>>>,
}

impl AdcPool {
    pub(crate) fn new(adc1: ADC1<'static>) -> Self {
        Self {
            raw: Some(adc1),
            driver: None,
        }
    }

    pub(crate) fn create_pin<P>(&mut self, pin: P) -> Result<AdcPin<P::AdcChannel>>
    where
        P: ADCPin + 'static,
        P::AdcChannel: AdcChannel<AdcUnit = ADCU1>,
    {
        let driver = if let Some(ref driver) = self.driver {
            Arc::clone(driver)
        } else {
            let raw = self.raw.take().context("ADC1 peripheral unavailable")?;
            let created = Arc::new(AdcDriver::new(raw).context("failed to init ADC1")?);
            self.driver = Some(Arc::clone(&created));
            created
        };

        let config = AdcChannelConfig {
            attenuation: attenuation::DB_12,
            resolution: Resolution::Resolution12Bit,
            calibration: default_calibration(),
        };
        let channel = AdcChannelDriver::new(driver, pin, &config)
            .context("failed to configure ADC channel")?;

        Ok(AdcPin { channel })
    }
}

const fn default_calibration() -> Calibration {
    #[cfg(all(
        any(esp_idf_comp_esp_adc_cal_enabled, esp_idf_comp_esp_adc_enabled),
        any(esp32, esp32c2, esp32s2)
    ))]
    {
        Calibration::Line
    }
    #[cfg(all(
        any(esp_idf_comp_esp_adc_cal_enabled, esp_idf_comp_esp_adc_enabled),
        any(
            esp32c3,
            all(
                esp32c6,
                not(all(esp_idf_version_major = "5", esp_idf_version_minor = "0")),
                not(esp_idf_version_full = "5.1.0")
            ),
            esp32s3,
        )
    ))]
    {
        Calibration::Curve
    }
    #[cfg(not(any(
        all(
            any(esp_idf_comp_esp_adc_cal_enabled, esp_idf_comp_esp_adc_enabled),
            any(esp32, esp32c2, esp32s2)
        ),
        all(
            any(esp_idf_comp_esp_adc_cal_enabled, esp_idf_comp_esp_adc_enabled),
            any(
                esp32c3,
                all(
                    esp32c6,
                    not(all(esp_idf_version_major = "5", esp_idf_version_minor = "0")),
                    not(esp_idf_version_full = "5.1.0")
                ),
                esp32s3,
            )
        )
    )))]
    {
        Calibration::None
    }
}

/// Analog input pin wrapper for ADC1 channels.
pub struct AdcPin<C>
where
    C: AdcChannel<AdcUnit = ADCU1>,
{
    channel: AdcChannelDriver<'static, C, Arc<AdcDriver<'static, ADCU1>>>,
}

impl<C> AdcPin<C>
where
    C: AdcChannel<AdcUnit = ADCU1>,
{
    /// Reads the raw ADC count (typically `0..=4095` at 12-bit).
    #[inline]
    pub fn read_raw(&mut self) -> Result<u16> {
        Ok(self.channel.read_raw()?)
    }

    /// Reads the calibrated voltage in millivolts.
    #[inline]
    pub fn read_mv(&mut self) -> Result<u16> {
        Ok(self.channel.read()?)
    }

    /// Reads the calibrated voltage in volts.
    #[inline]
    pub fn read_volts(&mut self) -> Result<f32> {
        Ok(self.read_mv()? as f32 / 1000.0)
    }

    /// Averages `samples` consecutive readings in millivolts to reduce SAR ADC noise.
    pub fn read_avg_mv(&mut self, samples: usize) -> Result<u16> {
        let count = samples.max(1);
        let mut sum: u32 = 0;
        for _ in 0..count {
            sum += self.read_mv()? as u32;
        }
        Ok((sum / count as u32) as u16)
    }
}
