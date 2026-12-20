//! @file flash_capacity.rs
//! @brief Exercise every byte through the S3 SPI1 command registers.
//! No guest images or live devices are involved.
use esp_periph::SpiMem;

fn command(spi: &mut SpiMem, flash: &mut [u8], address: usize, bit: u32) {
    spi.write(4, address as u32);
    assert!(spi.write(0, 1 << bit));
    spi.execute(flash, &mut []);
    spi.dirty.clear();
}

fn pattern(address: usize) -> [u32; 16] {
    std::array::from_fn(|i| ((address / 4 + i) as u32).wrapping_mul(0x9e3779b9) ^ 0xa55a33cc)
}

#[test]
fn program_read_and_sector_erase_all_s3_snapshot_capacities() {
    for mib in [1, 2, 4, 8, 16] {
        let mut flash = vec![0xff; mib << 20];
        let mut spi = SpiMem::new(true);
        spi.write(0x24, 511);
        spi.write(0x28, 511);
        // Complete the write pass before reading to catch address aliasing.
        for addr in (0..flash.len()).step_by(64) {
            spi.w = pattern(addr);
            command(&mut spi, &mut flash, addr, 25);
        }
        for addr in (0..flash.len()).step_by(64) {
            command(&mut spi, &mut flash, addr, 31);
            assert_eq!(spi.w, pattern(addr), "read {addr:#x}");
        }
        for sector in (0..flash.len()).step_by(4096) {
            command(&mut spi, &mut flash, sector, 24);
            for addr in (sector..sector + 4096).step_by(64) {
                command(&mut spi, &mut flash, addr, 31);
                assert_eq!(spi.w, [u32::MAX; 16], "erase {addr:#x}");
            }
            if sector + 4096 < flash.len() {
                command(&mut spi, &mut flash, sector + 4096, 31);
                assert_eq!(spi.w, pattern(sector + 4096));
            }
        }
    }
}
