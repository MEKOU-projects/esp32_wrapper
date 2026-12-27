use esp32_wrapper::prelude::*;

esp32_wrapper::app!(|esp, p| {
    let mut led = esp.out(p.gpio2)?;
    let button = esp.input_pull_up(p.gpio0)?; // BOOT button on most ESP32 DevKits

    info!("Blink started! Press BOOT (GPIO0) to speed up.");

    loop {
        led.toggle()?;
        let delay = if button.is_low() { 100 } else { 500 };
        sleep_ms(delay);
    }
});
