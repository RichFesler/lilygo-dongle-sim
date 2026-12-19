//! Native S3 profile policy. A chip header cannot certify GPIO compatibility.
use super::Opts;
use esp32s3::board::profile::{lookup, Wiring, PROFILES};
use esp_soc::machine::WebProfiles;

fn check_app(image: &[u8], flash_mb: usize) -> Result<(), &'static str> {
    if image.len() < 24 || image[0] != 0xe9 || image[12..14] != [9, 0] || !(1..=16).contains(&image[1]) {
        return Err("Expected an ESP32-S3 application at 0x10000.");
    }
    if (1usize << (image[3] >> 4)) > flash_mb {
        return Err("The firmware requires more flash.");
    }
    Ok(())
}

pub(super) fn configure_profiles(m: &mut esp32s3::Machine, o: &Opts, flash: usize) {
    let mut allowed = o.web_compatible.clone();
    allowed.push(m.bus.board.name().to_string());
    let items = PROFILES.iter().filter_map(|p| {
        if o.atech14_tft && p.key != o.board { return None; }
        let Wiring::TDongleS3 { lcd, .. } = p.wiring else { return None };
        Some(format!(r#"{{"key":"{}","model":"{}","lcd":{}}}"#, p.key, esp_soc::web::json_escape(p.model), lcd))
    }).collect::<Vec<_>>().join(",");
    let shared_storage = o.sd.is_some();
    let sizes = (o.flash_mb, o.psram_mb);
    let standalone = o.app.is_some() && o.flash_image.is_none() && o.flash_at.is_empty();
    m.web_profiles = Some(WebProfiles {
        registry: format!(r#"{{"t":"profiles","items":[{}]}}"#, items),
        switch: Box::new(move |bus, key| {
            let target = lookup(key).ok_or("Unregistered hardware profile.")?;
            if !matches!(target.wiring, Wiring::TDongleS3 { .. }) {
                return Err("Select a LilyGO profile.");
            }
            if !allowed.iter().any(|k| k == key) {
                return Err("Firmware compatibility was not declared with --web-compatible.");
            }
            if shared_storage || !standalone {
                return Err("Switching requires a standalone --app without SD or flash overlays.");
            }
            if sizes.0.unwrap_or(target.flash_mb) != flash {
                return Err("Switching cannot change flash capacity.");
            }
            check_app(bus.flash.get(0x10000..).unwrap_or_default(), flash)?;
            if bus.board.boot_button().is_some_and(|(_, down)| down) {
                return Err("Release BOOT before switching.");
            }
            // Only volatile memory may change during the upcoming power-on reset.
            let bytes = sizes.1.unwrap_or(target.psram_mb) << 20;
            if bytes != bus.psram.len() {
                esp_soc::SocBus::set_psram_size(bus, bytes).map_err(|_| "Unsupported PSRAM size.")?;
            }
            // Retain the existing flash allocation, including guest writes and NVS.
            // The normal power-on reset path reattaches the new board's devices.
            bus.board = target.make_board();
            Ok(())
        }),
    });
}

#[test]
fn switch_checks_chip_and_capacity() {
    let mut image = [0; 24];
    image[..4].copy_from_slice(&[0xe9, 5, 2, 0x40]);
    assert!(check_app(&image, 16).is_err());
    image[12] = 9;
    assert!(check_app(&image, 8).is_err());
    assert!(check_app(&image, 16).is_ok());
    assert!(check_app(&image[..22], 16).is_err());
}
