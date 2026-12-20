# LilyGO Dongle Sim

Develop and test LilyGO T-Dongle-S3 firmware on your desktop. The native emulator runs ESP32-S3 firmware. Watch the APA102 RGB LED and serial output in your browser, along with the live 160 × 80 TFT on display-equipped models. Hold BOOT, reset the board or cycle power to see how your code responds.

**Unofficial project.** LilyGO Dongle Sim is independent of LilyGO and Espressif Systems. Neither company sponsors, endorses or maintains this project.

![Live T-Dongle-S3 display, APA102 and UART0 in Chrome](docs/evidence/dongle-m4/desktop.png)

[Mobile view](docs/evidence/dongle-m4/mobile.png) · [Controls, profile switching and verification](docs/m4.md)

| S3 without LCD · BOOT events in UART0 | S3 Plus · BOOT held, display rotated |
| --- | --- |
| [![Screenless S3 running the LED and button diagnostic](docs/evidence/dongle-m4/no-lcd.png)](docs/evidence/dongle-m4/no-lcd.png) | [![S3 Plus with amber LED and rotated test pattern](docs/evidence/dongle-m4/plus.png)](docs/evidence/dongle-m4/plus.png) |

The standard S3 and Plus screenshots show the same demo at different points in the button sequence. The screenless S3 runs the [LED and BOOT diagnostic](docs/m3.md).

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

## Try the interactive firmware demo

Install PlatformIO Core to build the demo. Provide a local ESP32-S3 ROM directory through `ESP32SIM_ROM_DIR` or use the included download script, which verifies the Espressif archive and file hashes. The script requires curl and a SHA-256 utility.

```sh
tools/fetch-rom-elfs.sh roms
export ESP32SIM_ROM_DIR="$PWD/roms"
pio run -d examples/dongle-display -e gui
F=examples/dongle-display/.pio/build/gui
./target/release/lilygo-dongle-sim --board t-dongle-s3 --boot rom \
  --bootloader "$F/bootloader.bin" --ptable "$F/partitions.bin" \
  --app "$F/firmware.bin" --console uart0 --no-dump --web 8080 --web-dir web \
  --web-compatible t-dongle-s3-plus --web-compatible t-dongle-s3-no-lcd
```

Open [http://127.0.0.1:8080](http://127.0.0.1:8080/). Press BOOT to rotate the live test pattern. The LED turns amber while held and returns to green on release. Stop with Ctrl+C. Profile changes require [explicit firmware compatibility and matching flash capacity](docs/m4.md).

## Develop with your own firmware

Build a trusted ESP32-S3 application for the selected board. The simulator supports host networking. For a standard layout with the application at 0x10000, set `F` to your build output directory and adjust the filenames as needed.

```sh
F=/path/to/your/build
./target/release/lilygo-dongle-sim --board t-dongle-s3 --boot rom \
  --bootloader "$F/bootloader.bin" --ptable "$F/partitions.bin" \
  --app "$F/firmware.bin" --console uart0 --no-dump --web 8080 --web-dir web
```

1. Open [the device interface](http://127.0.0.1:8080/) and follow startup messages in the serial console. Select USB if your firmware logs there.
2. Exercise short and long BOOT presses. Enlarge the display to inspect rotation, clipping and backlight changes. Compare LED colors with your firmware's log messages.
3. Use Reset to repeat startup with the loaded image. After editing your code, stop the process, rebuild and rerun the command to load the new image. The browser reconnects automatically.

### LilyGO hardware profiles

| Board | `--board` key | Flash | PSRAM | Display |
| --- | --- | --- | --- | --- |
| T-Dongle-S3 | `t-dongle-s3` | 16 MiB | None | ST7735 |
| T-Dongle-S3 without LCD | `t-dongle-s3-no-lcd` | 16 MiB | None | None |
| T-Dongle-S3 Plus | `t-dongle-s3-plus` | 16 MiB | 8 MiB | ST7735 |

The browser selector lists only these [LilyGO profiles](docs/hardware.md). Atech14 remains available through the CLI. Add `--web-compatible KEY` only for additional boards your firmware supports. Switching restarts the guest and retains its current flash and NVS in memory. By default, stopping the process discards in-memory writes.

### Native peripheral support

- **Interactive** — All three profiles support BOOT press, hold and release, APA102 color and brightness, and serial output. The two LCD models also support four display orientations and backlight PWM.
- **Pin assignments only** — The TF slot has no simulated card. QWIIC has no attached sensor. The Plus exposes microphone and IR pins without microphone samples or infrared transmission.
- **Outside this release** — The optional ATECC508A security chip and antenna behavior are unmodeled. BLE compatibility remains unverified.

See the [peripheral support table](docs/hardware.md#peripheral-support-in-m41) for test boundaries and GPIO details.

### Optional legacy TFT adapter

Selecting `--board t-dongle-s3` uses native LilyGO GPIO assignments by default. Add `--atech14-tft` only for simulation binaries compiled for the Atech14 display pins. Omit `--web-compatible` in this mode. BOOT and serial output remain available. Brightness is fixed, and the adapter reserves GPIO40 for display data/command selection, disabling APA102 output.

M5 verified Wi-Fi association, clock synchronization, HTTPS and forwarded HTTP with prebuilt simulation images. See the [wiring comparison, forwarding fixes and test limits](docs/m5.md). The network fixes apply independently of the display adapter.

## Optional PNG diagnostics and regression tests

Use `--tft-png` to save the display at a repeatable point in simulated time for a visual comparison or automated test. This example runs the display diagnostic for one simulated second without opening a browser.

```sh
pio run -d examples/dongle-display
F=examples/dongle-display/.pio/build/dongle
./target/release/lilygo-dongle-sim --board t-dongle-s3 --boot rom \
  --bootloader "$F/bootloader.bin" --ptable "$F/partitions.bin" \
  --app "$F/firmware.bin" --max-seconds 1 --console uart0 \
  --tft-png target/display.png --no-dump
```

## Persistent flash and NVS

For one S3 device, add `--flash-store "$HOME/.local/share/lilygo-sim" --instance bench`
to the firmware command without profile switching. Firmware images seed a new
or erased instance. Subsequent launches resume its entire flash. Stop with
a time limit or Ctrl+C on Unix. Keep snapshots private because they include NVS.

See [M6.1 storage](docs/m6-1.md) for offline NVS reset, full flash erase,
shutdown guarantees and the independent firmware diagnostic.

## OTA updates and rollback

Use `--boot rom` with a rollback-enabled bootloader, an OTA partition table
and a [persistent device](docs/m6-1.md). The guest selects and validates
each update. The simulator can route one TCP port on the guest gateway to a
local test server with `--net nat,loopback=PORT`. Use only trusted firmware.

Run `python3 examples/dongle-ota/verify.py` to build the independent
[Arduino and ESP-IDF diagnostic](docs/m6-2.md). It uses disposable devices,
a temporary certificate authority and loopback HTTP and HTTPS servers.
Keep real credentials and snapshots outside the web root.

## Verify

Run the [browser interaction suite](docs/m4.md#reproduce-the-browser-checks) to check live device controls and profile changes. The optional Python regression test below uses the display diagnostic built in the preceding section.

```sh
cargo test --locked --workspace
python3 examples/dongle-display/verify.py
doxygen Doxyfile
```

The Python verifier needs ImageMagick's `convert`, the built firmware and ROM directory. It checks four rotations, intermediate brightness, darkness, restoration and reset. Doxygen generates `target/doxygen/index.html`.

See the [hardware assessment](docs/assessment.md), [memory profile](docs/m1.md), [display captures](docs/m2.md), [roadmap](ROADMAP.md) and [publication notes](docs/publication.md). See [APA102 and BOOT](docs/m3.md) for the independent firmware, WebSocket protocol and download-mode checks.

## License and attribution

Based on [mikroverk/esp32sim v0.4.0](https://github.com/mikroverk/esp32sim/tree/v0.4.0) by Joakim Eriksson, Alice, Mattia Fiumara and [contributors](https://github.com/mikroverk/esp32sim/graphs/contributors). The [MIT license](LICENSE) and upstream copyright notice remain intact. Espressif ADC calibration data retains its [Apache 2.0 terms](esp-periph/LICENSE-ADC). Third-party firmware and hardware references retain their respective licenses.
