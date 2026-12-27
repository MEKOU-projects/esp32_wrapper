# esp32_wrapper

`esp-idf-svc` / `esp-idf-hal`（`std` 環境）の定型ボイラープレートをなくし、人間が素直に書けるようにする ESP32 ラッパーライブラリです。

## Before / After

**素の `esp-idf-svc`:**
- `link_patches()` / `EspLogger::initialize_default()` / `Peripherals::take()` を毎回書く
- `LedcTimerDriver` と `LedcDriver` と `max_duty` 計算を毎回組む
- `I2cConfig::new().baudrate(400.kHz().into())` や `TickType` 変換を毎回書く
- `UartDriver::new(..., Option::<AnyIOPin>::None, Option::<AnyIOPin>::None, ...)` の 6 引数を書く
- `AdcDriver` + `AdcChannelDriver` + `AdcChannelConfig` + `attenuation` を毎回書く

**`esp32_wrapper` を使うと:**

```rust
use esp32_wrapper::prelude::*;

esp32_wrapper::app!(|mut esp, p| {
    let mut led = esp.out(p.gpio2)?;
    let mut pwm = esp.pwm(p.gpio4, 1_000)?;
    let mut i2c = esp.i2c_400k(p.gpio21, p.gpio22)?;
    let mut adc = esp.adc(p.gpio34)?;

    i2c.scan_and_log();

    loop {
        led.toggle()?;
        pwm.set_percent(50.0)?;
        info!("ADC: {} mV", adc.read_avg_mv(8)?);
        sleep_ms(500);
    }
});
```

## 提供する機能

- **起動・ログ・時間 (`esp32_wrapper::run`, `app!`, `time`)**:
  - `link_patches()`, `EspLogger`, `Peripherals::take()` を一括初期化
  - `sleep_ms()`, `sleep_us()`, `sleep_secs()`, `uptime_ms()`, `Every::millis(...)`
- **GPIO (`OutPin`, `InPin`, `IoPin`)**:
  - `esp.out(p.gpio2)` -> `.on()`, `.off()`, `.toggle()`, `.pulse_ms(100)`
  - `esp.input_pull_up(p.gpio0)` -> `.is_low()`, `.is_high()`, `.wait_low(10)`
- **PWM (`Pwm`)**:
  - `esp.pwm(p.gpio4, 1_000)`（タイマーとチャンネルを自動割り当て・同一周波数のタイマーは共有）
  - `.set_percent(0.0..=100.0)`, `.set_duty_ratio(0.0..=1.0)`, `.set_u8(0..=255)`
  - `esp.servo(p.gpio13)` -> `.set_servo_us(1500)`
- **I2C (`I2c`)**:
  - `esp.i2c_400k(p.gpio21, p.gpio22)` / `esp.i2c_100k(...)` / `esp.i2c(sda, scl, freq)`
  - `.write()`, `.read()`, `.write_read()`, `.write_reg()`, `.read_reg()`, `.scan_and_log()`
- **UART (`Uart`)**:
  - `esp.uart(p.gpio17, p.gpio16, 115_200)`（モニタ用の `UART0` を避けて `UART1`/`UART2` を自動割当）
  - `.writeln("...")`, `.read_line(1000)`
- **ADC (`AdcPin`)**:
  - `esp.adc(p.gpio34)`（0–3.3V `DB_12`・12bit・キャリブレーション自動設定）
  - `.read_mv()`, `.read_volts()`, `.read_avg_mv(8)`, `.read_raw()`
- **SPI (`SpiDevice`)**:
  - `esp.spi(sclk, mosi, Some(miso), Some(cs), 1_000_000)`
- **Wi-Fi (`WifiConnection`, feature = `"wifi"` デフォルト有効)**:
  - `let _wifi = esp.wifi_connect("SSID", "PASS")?;`（NVS・イベントループ・DHCP 待機・IP ログ出力まで 1 行）

## 自分のプロジェクトから使う

自分の ESP32 アプリの `Cargo.toml` に追加します（`[patch.crates-io]` がアプリ側にある前提）：

```toml
[dependencies]
esp32_wrapper = { path = "../esp32_wrapper" }
```

## サンプルを実機で実行する

ESP32-WROOM-32E（無印 ESP32 と同じ `xtensa-esp32-espidf` ターゲット）向けに設定済みです。

```powershell
cargo run --example blink
# または
cargo run --example peripherals
```

> **Windows のパス長制限について (`esp-idf-sys`):**
> Windows 環境では `target/.../esp-idf-sys-.../out` のパスが 88 文字を超えると `esp-idf-sys` がエラーを出します。
> ビルド時に短いターゲットディレクトリを指定すると回避できます：
> ```powershell
> $env:CARGO_TARGET_DIR = "C:\t"
> cargo run --example blink
> ```
