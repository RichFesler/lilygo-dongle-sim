//! LilyGO T-Dongle-S3. Fixed landscape glass, ST7735 and active-low backlight.
use super::{atech14, apa102::Apa102, BoardModel};
use esp_soc::board::SpiPins;
use esp_soc::devices::{DcsPanel, SpiBitBang};

const WIDTH: usize = 160;
const HEIGHT: usize = 80;

#[derive(Debug, Clone, Copy)]
pub struct DonglePins {
    pub boot: u8,
    pub tft_reset: u8, pub tft_dc: u8, pub tft_mosi: u8, pub tft_cs: u8, pub tft_sclk: u8,
    pub backlight: u8, pub led_clock: u8, pub led_data: u8,
}

pub struct TDongleS3 {
    key: &'static str,
    pins: DonglePins,
    lcd: bool,
    plus: bool,
    legacy_tft: bool,
    led: Apa102,
    boot_down: bool,
    panel: DcsPanel,
    spi: SpiBitBang,
    reset: bool,
    gpio_light: u16,
    pwm_light: Option<u16>,
    version: u64,
}

impl TDongleS3 {
    pub(super) fn new(key: &'static str, pins: DonglePins, lcd: bool, plus: bool) -> Self {
        Self { key, pins, lcd, plus, legacy_tft: false, led: Apa102::default(), boot_down: false, panel: DcsPanel::st7735(),
            spi: SpiBitBang::new(pins.tft_sclk, pins.tft_mosi, pins.tft_cs),
            reset: false, gpio_light: 0, pwm_light: None, version: 0 }
    }

    /// Legacy simulation images bit-bang an Atech14 LCD without reset or PWM.
    /// GPIO40 is D/C in this mode, so it cannot also carry APA102 data.
    pub(super) fn with_atech14_tft(mut self) -> Self {
        self.legacy_tft = true;
        self.pins.tft_sclk = atech14::PIN_TFT_SCLK;
        self.pins.tft_mosi = atech14::PIN_TFT_MOSI;
        self.pins.tft_dc = atech14::PIN_TFT_DC;
        self.pins.tft_cs = atech14::PIN_TFT_CS;
        self.spi = SpiBitBang::new(self.pins.tft_sclk, self.pins.tft_mosi, self.pins.tft_cs);
        self.gpio_light = u16::MAX;
        self
    }

    fn light(&self) -> u16 { self.pwm_light.unwrap_or(self.gpio_light) }

    fn byte(&mut self, b: u8) {
        if self.reset { return; }
        self.panel.byte(b);
        // The panel's own pixel count resets and misses non-pixel state changes.
        self.version = self.version.wrapping_add(1);
    }

    fn frame(&self) -> Vec<u16> {
        let p = &self.panel;
        if self.legacy_tft { return atech14::tft_frame_160x80(p); }
        let light = u32::from(self.light());
        let mut pixels = vec![0; WIDTH * HEIGHT];
        if self.reset || !p.on || p.sleeping || light == 0 { return pixels; }
        // Factory landscape MADCTL MY|MV|BGR. Axis changes already happened
        // on write. Glass spans GRAM cols 26..106 and rows 1..161.
        let scale = |v: u16| ((u32::from(v) * light + 32767) / 65535) as u16;
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let mut c = p.gram[(WIDTH - x) * p.cols + 26 + y];
                // This module needs INVON and BGR for standard RGB565 colours.
                if !p.inverted { c = !c; }
                if p.madctl & 8 == 0 { c = (c << 11) | (c & 0x07e0) | (c >> 11); }
                pixels[y * WIDTH + x] = if light == 65535 { c } else {
                    (scale(c >> 11) << 11) | (scale((c >> 5) & 63) << 5) | scale(c & 31)
                };
            }
        }
        pixels
    }
}

impl BoardModel for TDongleS3 {
    fn name(&self) -> &'static str { self.key }
    fn input_levels(&self) -> Vec<(u8, bool)> { vec![(self.pins.boot, !self.boot_down)] }
    fn boot_button(&self) -> Option<(u8, bool)> { Some((self.pins.boot, self.boot_down)) }
    fn host_gpio_input(&mut self, pin: u8, high: bool) {
        if pin == self.pins.boot { self.boot_down = !high; }
    }
    fn leds(&self) -> Option<(&[[u8; 3]], u64)> { (!self.legacy_tft).then_some((&self.led.effective, self.led.updates)) }
    fn apa102(&self) -> Option<([u8; 3], u8)> { (!self.legacy_tft).then_some((self.led.rgb, self.led.brightness)) }
    fn uses_spi_pins(&self) -> bool { true }
    fn spi_transfer_pins(&mut self, _: u8, routes: SpiPins, tx: &[u8], n: usize) -> Vec<u8> {
        let p = self.pins;
        if self.lcd && routes.sclk & (1 << p.tft_sclk) != 0 && routes.mosi & (1 << p.tft_mosi) != 0 && routes.cs & (1 << p.tft_cs) != 0 {
            for &b in tx { self.byte(b); }
        }
        if !self.legacy_tft && routes.sclk & (1 << p.led_clock) != 0 && routes.mosi & (1 << p.led_data) != 0 {
            self.led.spi(tx);
        }
        vec![0xff; n]
    }

    fn gpio_changes(&mut self, changes: &[(u8, bool)]) {
        for &(pin, high) in changes {
            let p = self.pins;
            if self.legacy_tft {
                if pin == p.tft_dc { self.panel.dc = high; }
                else if let Some(b) = self.spi.pin(pin, high) { self.byte(b); }
                continue;
            }
            if pin == p.led_data { self.led.data(high); }
            if pin == p.led_clock { self.led.clock(high); }
            if !self.lcd { continue; }
            if pin == p.tft_dc { self.panel.dc = high; }
            if pin == p.tft_reset {
                if self.reset != high { continue; }
                self.reset = !high;
                if self.reset {
                    self.panel.reset();
                    self.spi.pin(p.tft_cs, true);
                    self.version = self.version.wrapping_add(1);
                }
            }
            if pin == p.backlight {
                let level = if high { 0 } else { u16::MAX };
                if level == self.gpio_light { continue; }
                self.gpio_light = level;
                self.version = self.version.wrapping_add(1);
            }
            if let Some(b) = self.spi.pin(pin, high) { self.byte(b); }
        }
    }

    fn gpio_output_at(&mut self, _: u64, changes: &[(u8, bool)], enabled: u64, output: u64) {
        if self.legacy_tft { return self.gpio_changes(changes); }
        // Enabling an already-low output produces no edge. Treat undriven
        // active-low controls as released, including when a driver detaches.
        let p = self.pins;
        let high = |pin: u8| (output | !enabled) & (1u64 << pin) != 0;
        self.gpio_changes(&[(p.tft_reset, high(p.tft_reset)), (p.backlight, high(p.backlight)),
            (p.tft_cs, self.reset || high(p.tft_cs))]);
        // GPIO changes are sorted by number. Sample the new data value if
        // clock and data were driven by a single register write.
        self.led.data(enabled & output & (1 << p.led_data) != 0);
        for &(pin, level) in changes {
            if pin != p.tft_reset && pin != p.backlight && pin != p.tft_cs {
                self.gpio_changes(&[(pin, level)]);
            }
        }
    }

    fn advance_inputs_with_clock(&mut self, _: u64, clock: &dyn Fn(u8) -> Option<(f64, u32)>) {
        if !self.lcd || self.legacy_tft { return; }
        let old = self.light();
        self.pwm_light = clock(self.pins.backlight).map(|(_, duty)| u16::MAX - duty.min(65535) as u16);
        if self.light() != old { self.version = self.version.wrapping_add(1); }
    }

    fn display(&self) -> Option<(u32, u32, Vec<u16>, u64)> {
        if !self.lcd { return None; }
        Some((WIDTH as u32, HEIGHT as u32, self.frame(), self.version))
    }
    fn display_version(&self) -> u64 { self.version }
    fn display_frames(&self) -> u64 { self.panel.frames }
    fn display_quiet_push(&self) -> bool { true }
    fn gram(&self) -> Option<(Vec<u16>, usize, usize)> {
        if !self.lcd { return None; }
        Some((self.panel.gram.clone(), self.panel.cols, self.panel.rows))
    }
    fn report(&self) -> String {
        let p = &self.panel;
        let screen = if self.lcd { format!("[emu] ST7735 pixels={} madctl={:#04x} on={} inverted={} resets={} light={}/65535",
                p.pixels_written, p.madctl, p.on, p.inverted, p.resets, self.light()) } else { "[emu] No LCD".into() };
        if self.legacy_tft { return screen + " (legacy Atech14 viewport)"; }
        screen + &format!("\n[emu] APA102 rgb={:?} brightness={}/31 effective={:?} updates={} BOOT={}",
                self.led.rgb, self.led.brightness, self.led.effective[0], self.led.updates,
                if self.boot_down { "pressed" } else { "released" })
    }
    fn named_pin(&self, name: &str) -> Option<u8> {
        let p = self.pins;
        if self.legacy_tft && matches!(name, "led_data" | "led_clock" | "backlight" | "tft_reset") {
            return None;
        }
        Some(match name {
            "boot" => p.boot, "led_clock" => p.led_clock, "led_data" => p.led_data,
            "sd_clk" => 12, "sd_cmd" => 16, "sd_d0" => 14, "sd_d1" => 17,
            "sd_d2" => 21, "sd_d3" => 18,
            "pdm_clk" if self.plus => 9, "pdm_data" if self.plus => 8,
            "ir_tx" if self.plus => 7,
            _ if !self.lcd => return None,
            "qwiic_tx" => 43, "qwiic_rx" => 44,
            "tft_reset" => p.tft_reset, "tft_dc" => p.tft_dc,
            "tft_mosi" => p.tft_mosi, "tft_cs" => p.tft_cs, "tft_sclk" => p.tft_sclk,
            "backlight" => p.backlight,
            _ => return None,
        })
    }
}

#[test]
fn dongle_wiring_and_idle_levels() {
    let board = super::make_board("t-dongle-s3").unwrap();
    for (name, pin) in [("boot", 0), ("tft_reset", 1), ("tft_dc", 2), ("tft_mosi", 3),
        ("tft_cs", 4), ("tft_sclk", 5), ("backlight", 38), ("led_clock", 39), ("led_data", 40)] {
        assert_eq!(board.named_pin(name), Some(pin));
    }
    assert_eq!(board.named_pin("knob"), None);
    assert_eq!(board.input_levels(), [(0, true)]);
}
