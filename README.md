# LilyGO Dongle Sim

Run ESP32-S3 firmware for a LilyGO T-Dongle-S3 on a desktop and capture the ST7735 display as a PNG. The native Rust emulator models a 160 × 80 display, four orientations, active-low backlight PWM on GPIO38, an APA102 RGB LED and active-low BOOT on GPIO0. The provisional hardware profile uses 16 MiB flash and no PSRAM.

**Unofficial project.** LilyGO Dongle Sim is independent of LilyGO and Espressif Systems. Neither company sponsors, endorses or maintains this project.

![Live T-Dongle-S3 display, APA102 and UART0 in Chrome](docs/evidence/dongle-m4/desktop.png)

[Mobile view](docs/evidence/dongle-m4/mobile.png) · [Controls, profile switching and verification](docs/m4.md)

## Build

Use current stable Rust with Cargo. The verified toolchain was Rust 1.100.1 on Linux x86-64. Run these commands from a terminal.

```sh
git clone https://github.com/RichFesler/lilygo-dongle-sim.git
cd lilygo-dongle-sim
cargo build --release --locked --bin lilygo-dongle-sim
./target/release/lilygo-dongle-sim --version
./target/release/lilygo-dongle-sim --help
```

The executable retains upstream chip and board defaults. Pass `--board t-dongle-s3` to select the dongle. Omitting it selects Atech14. Use `--flash-mb` and `--psram-mb` to override either memory size.

## Run the browser interface

Install PlatformIO Core. Provide a local ESP32-S3 ROM directory through `ESP32SIM_ROM_DIR` or use the included download script, which verifies the Espressif archive and file hashes. The script requires curl and a SHA-256 utility.

```sh
tools/fetch-rom-elfs.sh roms
export ESP32SIM_ROM_DIR="$PWD/roms"
pio run -d examples/dongle-display -e gui
F=examples/dongle-display/.pio/build/gui
./target/release/lilygo-dongle-sim --board t-dongle-s3 --boot rom \
  --bootloader "$F/bootloader.bin" --ptable "$F/partitions.bin" \
  --app "$F/firmware.bin" --console uart0 --no-dump --web 8080 --web-dir web
```

Open [http://127.0.0.1:8080](http://127.0.0.1:8080/). Press BOOT to rotate the live test pattern. The LED turns amber while held and returns to green on release. Stop with Ctrl+C. Profile changes require [explicit firmware compatibility and matching memory](docs/m4.md).

## Capture a display diagnostic

```sh
pio run -d examples/dongle-display
F=examples/dongle-display/.pio/build/dongle
./target/release/lilygo-dongle-sim --board t-dongle-s3 --boot rom \
  --bootloader "$F/bootloader.bin" --ptable "$F/partitions.bin" \
  --app "$F/firmware.bin" --max-seconds 1 --console uart0 \
  --tft-png target/display.png --no-dump
```

Use your own bootloader, partition table and application in the same command for a compatible firmware layout. Run only firmware you trust. The simulator supports host networking.

## Verify

```sh
cargo test --locked --workspace
python3 examples/dongle-display/verify.py
doxygen Doxyfile
```

The Python verifier needs ImageMagick's `convert`, the built firmware and ROM directory. It checks four rotations, intermediate brightness, darkness, restoration and reset. Doxygen generates `target/doxygen/index.html`.

See the [hardware assessment](docs/assessment.md), [memory profile](docs/m1.md), [display captures](docs/m2.md), [roadmap](ROADMAP.md) and [publication notes](docs/publication.md). See [APA102 and BOOT](docs/m3.md) for the independent firmware, WebSocket protocol and download-mode checks.

## License and attribution

Based on [mikroverk/esp32sim v0.4.0](https://github.com/mikroverk/esp32sim/tree/v0.4.0) by Joakim Eriksson, Alice, Mattia Fiumara and [contributors](https://github.com/mikroverk/esp32sim/graphs/contributors). The [MIT license](LICENSE) and upstream copyright notice remain intact. Espressif ADC calibration data retains its [Apache 2.0 terms](esp-periph/LICENSE-ADC). Third-party firmware and hardware references retain their respective licenses.
