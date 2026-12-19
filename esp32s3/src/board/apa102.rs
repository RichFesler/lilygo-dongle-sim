//! Single APA102, sampled MSB first on rising clocks. No chip select.
//! LilyGO T-Dongle-S3 examples/led/led.ino and APA102-2020 data sheet.
#[derive(Default)]
pub(super) struct Apa102 {
    clock: bool,
    data: bool,
    zeros: u8,
    armed: bool,
    bits: u8,
    word: u32,
    pub rgb: [u8; 3],
    pub brightness: u8,
    pub effective: [[u8; 3]; 1],
    pub updates: u64,
}

impl Apa102 {
    pub fn data(&mut self, high: bool) { self.data = high; }

    pub fn clock(&mut self, high: bool) {
        if high && !self.clock { self.bit(self.data); }
        self.clock = high;
    }

    pub fn spi(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            for n in (0..8).rev() { self.bit(byte & (1 << n) != 0); }
        }
    }

    fn bit(&mut self, high: bool) {
        self.zeros = if high { 0 } else { (self.zeros + 1).min(32) };
        if self.zeros == 32 {
            self.armed = true;
            self.bits = 0;
            return;
        }
        if !self.armed { return; }
        self.word = (self.word << 1) | u32::from(high);
        self.bits += 1;
        if self.bits == 3 && self.word & 7 != 7 { self.armed = false; }
        if self.bits != 32 { return; }

        // The first LED consumes its own word immediately. End clocks forward
        // data to downstream devices, of which this board has none.
        self.armed = false;
        let [header, b, g, r] = self.word.to_be_bytes();
        self.rgb = [r, g, b];
        self.brightness = header & 31;
        self.effective[0] = self.rgb.map(|v| ((u16::from(v) * u16::from(self.brightness) + 15) / 31) as u8);
        self.updates = self.updates.wrapping_add(1);
    }
}
