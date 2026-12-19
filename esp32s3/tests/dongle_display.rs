//! Exercise the board through its public pin interface, without a firmware dependency.
use esp_soc::board::{Board, BoardModel, SpiPins};

fn routes() -> SpiPins {
    SpiPins { sclk: 1 << 5, mosi: 1 << 3, cs: 1 << 4, miso: None }
}

fn send(b: &mut dyn BoardModel, op: u8, data: &[u8]) {
    b.gpio_changes(&[(2, false)]);
    b.spi_transfer_pins(2, routes(), &[op], 0);
    b.gpio_changes(&[(2, true)]);
    b.spi_transfer_pins(2, routes(), data, 0);
}

fn start(mad: u8) -> Board {
    let mut b = esp32s3::board::make_board("t-dongle-s3").unwrap();
    b.gpio_changes(&[(1, false), (1, true), (38, false)]);
    for op in [0x11, 0x21, 0x29] { send(&mut *b, op, &[]); }
    send(&mut *b, 0x36, &[mad]);
    b
}

fn window(b: &mut dyn BoardModel, x: u8, y: u8, w: u8, h: u8, data: &[u8]) {
    send(b, 0x2a, &[0, x, 0, x+w-1]);
    send(b, 0x2b, &[0, y, 0, y+h-1]);
    send(b, 0x2c, data);
}

#[test]
fn rotations_and_inclusive_window_bounds() {
    for (mad, x, y, w, h, corners) in [
        (0xa8, 1, 26, 160, 80, [1,2,3,4]), (0x08, 26, 1, 80, 160, [4,1,2,3]),
        (0x68, 1, 26, 160, 80, [3,4,1,2]), (0xcc, 26, 1, 80, 160, [2,3,4,1]),
    ] {
        let mut b = start(mad);
        for (i,(a,c)) in [(x,y),(x+w-1,y),(x+w-1,y+h-1),(x,y+h-1)].into_iter().enumerate() {
            window(&mut *b, a,c,1,1,&[0,i as u8+1]);
        }
        for (a,c) in [(x-1,y),(x+w,y),(x,y-1),(x,y+h)] {
            window(&mut *b, a,c,1,1,&[0xff,0xff]);
        }
        let (width,height,px,_) = b.display().unwrap();
        assert_eq!((width,height,px.len()),(160,80,12800));
        assert_eq!([px[0],px[159],px[12799],px[12640]],corners);
        assert_eq!(px.iter().filter(|&&v| v!=0).count(),4);
    }
}

#[test]
fn spi_selection_split_pixels_colour_and_inversion() {
    let mut b = start(0xa8);
    window(&mut *b, 1,26,2,2,&[0xf8]);
    for bad in [SpiPins { cs: 0, ..routes() }, SpiPins { sclk: 4, ..routes() }, SpiPins { mosi: 2, ..routes() }] {
        assert_eq!(b.spi_transfer_pins(2,bad,&[0xff],1),[0xff]);
    }
    b.spi_transfer_pins(2,routes(),&[0,7,224,0,31,255,255],0);
    let px = b.display().unwrap().2;
    assert_eq!([px[0],px[1],px[160],px[161]],[0xf800,0x07e0,0x001f,0xffff]);
    send(&mut *b,0x36,&[0xa0]);
    assert_eq!(b.display().unwrap().2[0],0x001f);
    send(&mut *b,0x20,&[]);
    assert_eq!(b.display().unwrap().2[0],0xffe0);
}

#[test]
fn blanking_pwm_and_reset_preserve_gram() {
    let mut b = start(0xa8);
    window(&mut *b,1,26,1,1,&[255,255]);
    for (off,on) in [(0x10,0x11),(0x28,0x29)] {
        send(&mut *b,off,&[]);
        assert_eq!(b.display().unwrap().2[0],0);
        send(&mut *b,on,&[]);
        assert_eq!(b.display().unwrap().2[0],0xffff);
    }
    b.gpio_changes(&[(38,true)]);
    assert_eq!(b.display().unwrap().2[0],0);
    for (duty,expected) in [(0,0xffff),(32768,0x7bef),(65535,0),(0,0xffff)] {
        let old = b.display_version();
        b.advance_inputs_with_clock(1,&|pin| { assert_eq!(pin,38); Some((1000.,duty)) });
        assert_ne!(old,b.display_version());
        assert_eq!(b.display().unwrap().2[0],expected);
    }
    let ram = b.gram().unwrap();
    b.gpio_output_at(2,&[],1<<1,0);
    for cmd in [0x11,0x29,0x21] { send(&mut *b,cmd,&[]); }
    b.gpio_changes(&[(1,true)]);
    assert!(b.display().unwrap().2.iter().all(|&v| v==0));
    assert_eq!(ram,b.gram().unwrap());
    for cmd in [0x11,0x29,0x21] { send(&mut *b,cmd,&[]); }
    assert_eq!(b.display().unwrap().2[0],0xffff);
    send(&mut *b,0x01,&[]);
    assert_eq!(b.display().unwrap().2[0],0);
    assert_eq!(ram,b.gram().unwrap());
}

#[test]
fn software_spi_clocks_msb_first() {
    let mut b = start(0xa8);
    window(&mut *b,1,26,1,1,&[]);
    b.gpio_changes(&[(4,false)]);
    for bit in (0..16).rev() {
        b.gpio_changes(&[(3,0x1234 & (1<<bit) != 0),(5,true),(5,false)]);
    }
    assert_eq!(b.display().unwrap().2[0],0x1234);
}

#[test]
fn legacy_tft_adapter_matches_surrogate_without_remapping_native_gpio() {
    let mut legacy = esp32s3::board::profile::legacy_tft_board();
    let mut reference = esp32s3::board::make_board("atech14").unwrap();
    let native = esp32s3::board::make_board("t-dongle-s3").unwrap();
    assert_eq!(legacy.name(), native.name());
    assert_eq!(legacy.named_pin("tft_mosi"), Some(1));
    assert_eq!(native.named_pin("tft_mosi"), Some(3));
    assert_eq!(legacy.named_pin("backlight"), None);
    assert_eq!(legacy.named_pin("tft_reset"), None);
    assert_eq!(legacy.named_pin("led_data"), None);
    assert_eq!(legacy.boot_button(), Some((0, false)));
    for board in [&mut legacy, &mut reference] {
        let mut byte = |dc: bool, value: u8| {
            board.gpio_output_at(0, &[(41, false), (40, dc)], !0, 0);
            for bit in (0..8).rev() {
                board.gpio_output_at(0, &[(1, value & (1 << bit) != 0), (2, true), (2, false)], !0, 0);
            }
            board.gpio_output_at(0, &[(41, true)], !0, 0);
        };
        byte(false, 0x11);
        byte(false, 0x29);
        byte(false, 0x36);
        byte(true, 0x60);
        for (op, data) in [(0x2a, [0, 1, 0, 2]), (0x2b, [0, 26, 0, 26]), (0x2c, [0xf8, 0, 7, 0xe0])] {
            byte(false, op);
            for v in data { byte(true, v); }
        }
    }
    legacy.advance_inputs_with_clock(0, &|_| Some((1000.0, 65535)));
    let pixels = legacy.display().unwrap().2;
    assert_eq!(&pixels[..2], &[0xf800, 0x07e0]);
    assert_eq!(pixels, reference.display().unwrap().2);
}
