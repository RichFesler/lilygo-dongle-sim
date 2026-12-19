//! Static S3 hardware descriptions. Each PCB revision has a unique CLI key.
//! Wiring variants select a model so unrelated boards need no dummy GPIOs.
use super::{Board, t_dongle_s3::{DonglePins, TDongleS3}};

#[derive(Debug, Clone, Copy)]
pub struct HardwareProfile {
    pub key: &'static str,
    pub model: &'static str,
    pub revision: &'static str,
    pub flash_mb: usize,
    pub psram_mb: usize,
    pub wiring: Wiring,
}

#[derive(Debug, Clone, Copy)]
pub enum Wiring {
    Atech14,
    TDongleS3 { lcd: bool, plus: bool },
}

impl HardwareProfile {
    pub fn make_board(&self) -> Board {
        match self.wiring {
            Wiring::Atech14 => Box::new(super::Atech14::new()),
            Wiring::TDongleS3 { lcd, plus } => Box::new(TDongleS3::new(self.key, PINS, lcd, plus)),
        }
    }
}

const PINS: DonglePins = DonglePins {
    boot: 0, tft_reset: 1, tft_dc: 2, tft_mosi: 3, tft_cs: 4, tft_sclk: 5,
    backlight: 38, led_clock: 39, led_data: 40,
};

/// Manufacturer sources and limits of peripheral coverage in docs/hardware.md.
pub static PROFILES: &[HardwareProfile] = &[
    HardwareProfile {
        key: "atech14", model: "Atech14", revision: "upstream",
        flash_mb: 8, psram_mb: 2, wiring: Wiring::Atech14,
    },
    HardwareProfile {
        key: "t-dongle-s3", model: "LilyGO T-Dongle-S3", revision: "QWIIC V1.5",
        flash_mb: 16, psram_mb: 0,
        wiring: Wiring::TDongleS3 { lcd: true, plus: false },
    },
    HardwareProfile {
        key: "t-dongle-s3-no-lcd", model: "LilyGO T-Dongle-S3 (no LCD)", revision: "without LCD, PCB unspecified",
        flash_mb: 16, psram_mb: 0,
        wiring: Wiring::TDongleS3 { lcd: false, plus: false },
    },
    HardwareProfile {
        key: "t-dongle-s3-plus", model: "LilyGO T-Dongle-S3 Plus", revision: "V1.0",
        flash_mb: 16, psram_mb: 8,
        wiring: Wiring::TDongleS3 { lcd: true, plus: true },
    },
];

/// Opt-in display adapter, never advertised as a hardware revision.
pub fn legacy_tft_board() -> Board {
    Box::new(TDongleS3::new("t-dongle-s3", PINS, true, false).with_atech14_tft())
}

pub fn lookup(key: &str) -> Option<&'static HardwareProfile> {
    PROFILES.iter().find(|p| p.key == key)
}

#[test]
fn profile_keys_are_unique_and_reachable() {
    for (i, profile) in PROFILES.iter().enumerate() {
        assert!(!PROFILES[..i].iter().any(|p| p.key == profile.key));
        assert_eq!(super::make_board(profile.key).unwrap().name(), profile.key);
    }
    assert!(super::make_board("unknown-board").is_none());
}

#[test]
fn dongle_assemblies_expose_only_fitted_devices() {
    for (key, lcd, plus) in [
        ("t-dongle-s3", true, false),
        ("t-dongle-s3-no-lcd", false, false),
        ("t-dongle-s3-plus", true, true),
    ] {
        let p = lookup(key).unwrap();
        assert_eq!((p.flash_mb, p.psram_mb), (16, if plus { 8 } else { 0 }));
        let mut b = p.make_board();
        b.gpio_changes(&[(38, false), (1, false), (1, true)]);
        assert_eq!(b.display().is_some(), lcd);
        assert_eq!(b.gram().is_some(), lcd);
        assert_eq!(b.named_pin("backlight"), lcd.then_some(38));
        assert_eq!(b.named_pin("pdm_data"), plus.then_some(8));
        assert_eq!(b.named_pin("pdm_clk"), plus.then_some(9));
        assert_eq!(b.named_pin("ir_tx"), plus.then_some(7));
        assert_eq!(b.boot_button(), Some((0, false)));
        assert_eq!(b.named_pin("led_clock"), Some(39));
        assert_eq!(b.named_pin("led_data"), Some(40));
    }
}
