use esp32_wrapper::prelude::*;

fn main() -> Result<()> {
    esp32_wrapper::run(|mut esp, p| {
        // PWM (LED fade or motor control)
        let mut pwm = esp.pwm(p.gpio4, 1_000)?;

        // I2C (400 kHz fast mode) + bus scanner
        let mut i2c = esp.i2c_400k(p.gpio21, p.gpio22)?;
        let devices = i2c.scan_and_log();
        info!("Detected I2C addresses: {devices:?}");

        // ADC1 (0–3.3V calibrated, averaged)
        let mut pot = esp.adc(p.gpio34)?;

        // UART1 (keeping UART0 free for USB serial monitor)
        let uart = esp.uart(p.gpio17, p.gpio16, 115_200)?;
        uart.writeln("esp32_wrapper UART1 ready")?;

        let mut log_tick = Every::secs(1);
        let mut pct = 0.0f32;
        let mut step = 5.0f32;

        loop {
            pwm.set_percent(pct)?;
            pct += step;
            if pct >= 100.0 || pct <= 0.0 {
                step = -step;
            }

            if log_tick.ready() {
                let mv = pot.read_avg_mv(8)?;
                info!("ADC(GPIO34) = {mv} mV | PWM = {pct:.0}%");
            }

            sleep_ms(30);
        }
    })
}
