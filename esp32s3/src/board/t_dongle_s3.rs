//! LilyGO T-Dongle-S3. M1 exposes wiring and the released BOOT input.
use super::BoardModel;

#[derive(Debug, Clone, Copy)]
pub struct DonglePins {
    pub boot: u8,
    pub tft_reset: u8, pub tft_dc: u8, pub tft_mosi: u8, pub tft_cs: u8, pub tft_sclk: u8,
    pub backlight: u8, pub led_clock: u8, pub led_data: u8,
}

pub struct TDongleS3 {
    key: &'static str,
    pins: DonglePins,
}

impl TDongleS3 {
    pub(super) fn new(key: &'static str, pins: DonglePins) -> Self { Self { key, pins } }
}

impl BoardModel for TDongleS3 {
    fn name(&self) -> &'static str { self.key }
    fn input_levels(&self) -> Vec<(u8, bool)> { vec![(self.pins.boot, true)] }
    fn named_pin(&self, name: &str) -> Option<u8> {
        let p = self.pins;
        Some(match name {
            "boot" => p.boot, "tft_reset" => p.tft_reset, "tft_dc" => p.tft_dc,
            "tft_mosi" => p.tft_mosi, "tft_cs" => p.tft_cs, "tft_sclk" => p.tft_sclk,
            "backlight" => p.backlight, "led_clock" => p.led_clock, "led_data" => p.led_data,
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
