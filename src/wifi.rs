//! One-call Wi-Fi station connection helper.

use anyhow::{Context, Result};
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::modem::Modem;
use esp_idf_svc::ipv4::IpInfo;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::wifi::{AuthMethod, BlockingWifi, ClientConfiguration, Configuration, EspWifi};

/// Active Wi-Fi station connection. Keep this value alive while using networking.
pub struct WifiConnection {
    wifi: BlockingWifi<EspWifi<'static>>,
}

impl WifiConnection {
    pub(crate) fn connect(modem: Modem<'static>, ssid: &str, password: &str) -> Result<Self> {
        let sys_loop = EspSystemEventLoop::take().context("failed to take system event loop")?;
        let nvs = EspDefaultNvsPartition::take().ok();

        let esp_wifi =
            EspWifi::new(modem, sys_loop.clone(), nvs).context("failed to initialize EspWifi")?;
        let mut wifi =
            BlockingWifi::wrap(esp_wifi, sys_loop).context("failed to wrap BlockingWifi")?;

        let auth_method = if password.is_empty() {
            AuthMethod::None
        } else {
            AuthMethod::WPA2Personal
        };

        let config = Configuration::Client(ClientConfiguration {
            ssid: ssid
                .try_into()
                .map_err(|_| anyhow::anyhow!("Wi-Fi SSID exceeds 32 bytes"))?,
            password: password
                .try_into()
                .map_err(|_| anyhow::anyhow!("Wi-Fi password exceeds 64 bytes"))?,
            auth_method,
            ..Default::default()
        });

        wifi.set_configuration(&config)
            .context("failed to set Wi-Fi configuration")?;
        wifi.start().context("failed to start Wi-Fi")?;
        log::info!("Connecting to Wi-Fi SSID '{ssid}'...");
        wifi.connect().context("failed to connect to Wi-Fi")?;
        wifi.wait_netif_up()
            .context("Wi-Fi connected, but DHCP/netif did not come up")?;

        let ip_info = wifi.wifi().sta_netif().get_ip_info()?;
        log::info!("Wi-Fi connected! IP: {}", ip_info.ip);

        Ok(Self { wifi })
    }

    /// Returns `true` if Wi-Fi is currently associated and netif is up.
    pub fn is_connected(&self) -> Result<bool> {
        Ok(self.wifi.is_connected()? && self.wifi.is_up()?)
    }

    /// Returns the assigned IPv4 configuration (IP, subnet, gateway, DNS).
    pub fn ip_info(&self) -> Result<IpInfo> {
        Ok(self.wifi.wifi().sta_netif().get_ip_info()?)
    }

    /// Attempts to reconnect and wait for DHCP if disconnected.
    pub fn reconnect(&mut self) -> Result<()> {
        if !self.wifi.is_connected()? {
            self.wifi.connect()?;
        }
        self.wifi.wait_netif_up()?;
        Ok(())
    }

    /// Borrows the underlying [`BlockingWifi`].
    pub fn inner(&mut self) -> &mut BlockingWifi<EspWifi<'static>> {
        &mut self.wifi
    }

    /// Unwraps and returns the underlying [`BlockingWifi`].
    pub fn into_inner(self) -> BlockingWifi<EspWifi<'static>> {
        self.wifi
    }
}
