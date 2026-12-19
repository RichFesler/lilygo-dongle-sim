//! M3 hardware checks using the public board and S3 bus interfaces.
use esp_soc::{board::{Board, BoardModel, SpiPins}, SocBus};

fn dongle() -> Board { esp32s3::board::make_board("t-dongle-s3").unwrap() }

fn routes() -> SpiPins {
    SpiPins { sclk: 1 << 39, mosi: 1 << 40, ..SpiPins::default() }
}

fn write(b: &mut dyn BoardModel, bytes: &[u8]) {
    b.spi_transfer_pins(3, routes(), bytes, 0);
}

#[test]
fn fragmented_spi_bgr_and_all_brightness_levels() {
    let mut b = dongle();
    for level in 0..32 {
        for bytes in [[0,0,0], [0,0xe0|level,255], [62,31,255], [255,255,255]] {
            write(&mut *b, &bytes);
        }
        assert_eq!(b.apa102(), Some(([31,62,255],level)));
        let (leds, updates) = b.leds().unwrap();
        assert_eq!(updates, u64::from(level)+1);
        assert_eq!(leds, &[[level,level*2,(255.0*f32::from(level)/31.0).round() as u8]]);
    }
}

#[test]
fn gpio_rising_edges_start_sync_and_latch() {
    let mut b = dongle();
    for byte in [0xffu8,0,0,0,0,0xff,0x12,0x34,0x56] {
        for i in (0..8).rev() {
            b.gpio_changes(&[(40, byte & (1<<i) != 0), (39,true), (39,true), (39,false)]);
        }
    }
    assert_eq!(b.leds().unwrap(), (&[[0x56,0x34,0x12]][..],1));
    // Neither trailing clocks nor a second LED word change this single pixel.
    write(&mut *b,&[255;12]);
    assert_eq!(b.leds().unwrap().1,1);
}

#[test]
fn invalid_frames_wrong_pins_and_display_isolation() {
    let mut b = dongle();
    let good = [0,0,0,0,0xff,0x01,0x02,0x03];
    for pins in [SpiPins { mosi: 8, ..routes() }, SpiPins { sclk: 32, ..routes() }] {
        b.spi_transfer_pins(2,pins,&good,0);
    }
    write(&mut *b,&[0,0,0,0,0xbf,1,2,3]);
    write(&mut *b,&good[..7]);
    assert_eq!(b.leds().unwrap().1,0);
    // With no CS, the first zero byte of the next start completes the
    // interrupted word. The entire 32-zero run then resynchronizes the LED.
    write(&mut *b,&good[..1]);
    assert_eq!(b.leds().unwrap(), (&[[0,2,1]][..],1));
    write(&mut *b,&good[1..]);
    assert_eq!(b.leds().unwrap(), (&[[3,2,1]][..],2));
    assert_eq!(b.display_version(),0);
    let panel = SpiPins { sclk: 32, mosi: 8, cs: 16, miso: None };
    b.spi_transfer_pins(2,panel,&good,0);
    assert_eq!(b.leds().unwrap().1,2);
}

#[test]
fn boot_straps_are_latched_at_hardware_reset_only() {
    let mut m = esp32s3::machine([0;6]);
    let b = &mut m.bus;
    b.board = dongle();
    b.attach_board_devices();
    assert_eq!((b.gpio_input()&1,b.periph.gpio.strap),(1,0xb));
    b.cycles = 100;
    b.gpio_set_input(0,false);
    assert_eq!((b.gpio_input()&1,b.periph.gpio.strap),(0,0xb));
    b.request_reset(esp_periph::RST_SW_SYS);
    b.reboot([0;6]);
    assert_eq!((b.gpio_input()&1,b.periph.gpio.strap),(0,0xb));
    b.request_reset(esp_periph::RST_POWERON);
    b.reboot([0;6]);
    assert_eq!((b.gpio_input()&1,b.periph.gpio.strap),(0,3));
    b.gpio_release_input(0);
    assert_eq!((b.gpio_input()&1,b.periph.gpio.strap),(1,3));
    b.request_reset(esp_periph::RST_POWERON);
    b.reboot([0;6]);
    assert_eq!(b.periph.gpio.strap,0xb);
}

#[test]
fn queued_release_after_reset_and_manual_strap_override() {
    let mut m = esp32s3::machine([0;6]);
    let b = &mut m.bus;
    b.board = dongle();
    b.attach_board_devices();
    b.set_strap(0x1f);
    b.request_reset(esp_periph::RST_POWERON);
    b.reboot([0;6]);
    assert_eq!(b.periph.gpio.strap,0x1f);
    b.gpio_set_input(0,false);
    b.request_reset(esp_periph::RST_POWERON);
    b.gpio_set_input(0,true);
    b.reboot([0;6]);
    assert_eq!((b.gpio_input()&1,b.periph.gpio.strap),(1,0x13));
}

#[test]
fn atech_retains_original_straps_and_ring() {
    let mut m = esp32s3::machine([0;6]);
    m.bus.attach_board_devices();
    m.bus.gpio_set_input(0,false);
    m.bus.request_reset(esp_periph::RST_POWERON);
    m.reboot();
    assert_eq!(m.bus.periph.gpio.strap,0xf);
    assert_eq!(m.bus.board.leds().unwrap().0.len(),12);
    assert_eq!(m.bus.board.boot_button(),None);
    assert_eq!(m.bus.board.apa102(),None);
}
