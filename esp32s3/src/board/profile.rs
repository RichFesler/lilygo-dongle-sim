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
    TDongleS3(DonglePins),
}

impl HardwareProfile {
    pub fn make_board(&self) -> Board {
        match self.wiring {
            Wiring::Atech14 => Box::new(super::Atech14::new()),
            Wiring::TDongleS3(pins) => Box::new(TDongleS3::new(self.key, pins)),
        }
    }
}

/// Source and revision caveat in docs/assessment.md. Memory sizes are provisional.
pub static PROFILES: &[HardwareProfile] = &[
    HardwareProfile {
        key: "atech14", model: "Atech14", revision: "upstream",
        flash_mb: 8, psram_mb: 2, wiring: Wiring::Atech14,
    },
    HardwareProfile {
        key: "t-dongle-s3", model: "LilyGO T-Dongle-S3", revision: "unverified",
        flash_mb: 16, psram_mb: 0,
        wiring: Wiring::TDongleS3(DonglePins {
            boot: 0, tft_reset: 1, tft_dc: 2, tft_mosi: 3, tft_cs: 4, tft_sclk: 5,
            backlight: 38, led_clock: 39, led_data: 40,
        }),
    },
];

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
