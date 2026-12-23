# LilyGO Dongle Sim technical assessment

The native emulator runs firmware and streams device state to the [browser development interface](m4.md). Use the [M4.1 hardware profiles](hardware.md) to select a target and [optional display diagnostics](m2.md) to compare rendered pixels.

See [M1 hardware profiles and native boot](m1.md) for the implemented profile and verification procedure. The assessment below records the original design.

The smallest native change is a new S3 board module plus one factory entry. Include CLI help and error text for discoverability. Keep Atech14 as the default. The dedicated browser view and durable storage can ship independently.

## Native path in ESP32Sim v0.4.0

1. In `esp32s3/src/board/mod.rs`, register `t-dongle-s3` in `make_board`. Implement `esp_soc::board::BoardModel` in a sibling module. Keep constants scoped to avoid the Atech14 wildcard exports. Update both board lists in `cli/src/lib.rs`. The native S3 launcher already calls the factory. Leave the initial board in `esp32s3/src/bus.rs` alone.
2. Use GPIO changes for D/C, reset, backlight and software SPI. Reuse `SpiBitBang` for the TFT. Enable `uses_spi_pins` and route hardware transfers through `spi_transfer_pins`. Check actual route and CS behavior with a trace before enforcing it. Atech14 accepts all SPI2 bytes, which can misroute unrelated traffic and mask wiring errors.
3. Reuse `esp-soc/src/devices/dcs_panel.rs`. Its ST7735 has 132 × 162 GRAM and applies MADCTL axis swap and mirrors during writes. Read a fixed physical window, starting with the centered hypothesis x=26..105 and y=1..160. Atech14's non-MV path clamps half the landscape columns. Avoid copying that crop or applying MADCTL twice. Verify RGB/BGR and inversion against a known pattern. Keep the physical glass fixed and rotate the browser housing separately if desired.
4. Return RGB565 via `display`, expose `gram` for diagnostics and advance `display_version` on visible changes including backlight, sleep, reset and display enable even without pixel writes. Preserve GRAM across backlight toggles. Test binary enable before modeling PWM.
5. Decode the clocked LED separately from Atech14's RMT WS2812 chain. Test start bits, global brightness, BGR bytes, end clocks and fragmented writes. Export one effective RGB triple and update count via `leds`.
6. Provide `named_pin("boot")` and verify idle pull-up on attachment and reset. In `esp-soc/src/machine/web.rs`, the existing btn message drives active-low input. Test runtime presses separately from reset-time strapping.

## Browser and network boundary

Start with the native process and an isolated `--web-dir` served via `--web`. Reuse the WebSocket display stream, ring message with one LED, and `{"t":"btn","pin":0,"v":1}` for press, 0 for release. Release on pointer cancellation and focus loss. Check disconnect recovery. Add explicit backlight telemetry only if the UI needs to distinguish a black frame from an unlit panel. A standalone WASM build would require separate review of `wasm/src/lib.rs`, the web board selectors and memory presets.

Keep the guest Wi-Fi stack, virtual AP, NAT, DNS, SNTP and TCP forwarding unchanged. Compare identical copied firmware and sanitized network settings in separate runs. Record association, DHCP, time sync, a certificate-validated HTTPS request and an HTTP response via loopback `--hostfwd`. The emulator UI port and forwarded guest HTTP port must differ. Previous application compatibility was reported by the developer. No runtime parity claim yet.

## M6.1 storage assessment

The [persistent flash diagnostic](m6-1.md) exercised the standard S3 ROM,
Arduino Preferences and the final word of a 16 MiB chip in separate processes.
The SPI1 regression covered all bytes of each supported snapshot size.
A forced process kill retained the previous checkpoint. Offline reset cleared
NVS while preserving every other byte. Flash wear, physical power loss,
encrypted flash and hardware provisioning remain unverified.

## M6.2 OTA assessment

The [OTA diagnostic](m6-2.md) runs guest Arduino Update and ESP-IDF
esp_https_ota with the S3 ROM and second-stage bootloader. Firmware
selection, trial confirmation and rollback use the two on-flash OTA
records. The native NAT can route a selected gateway port to a local
test server. Interrupted and corrupt downloads left the confirmed slot
selected. Both failed self-test and reset before confirmation returned
to that slot. The guest recovered its synthetic configuration on restart.
Physical power loss, secure boot and anti-rollback eFuses remain unverified.

## M6.3 Wi-Fi MAC reset assessment

The [M6.3 MAC reset correction](m6-3.md) wires `APB_CTRL`/`SYSCON_WIFI_RST_EN_REG`
(`0x60026018`) bit 2 (`SYSTEM_WIFIMAC_RST`) to `WifiMac::reset_mac()` on
ESP32-S3, matching ESP32-C3's two-write read-modify-write behavior. Three new
S3 regression tests failed before the fix and pass afterward, alongside the
full workspace test suite and a 12-cycle recovery probe confirming clean RX ring
resets with zero resets or bus faults. Whether an earlier non-resetting
reconnection retry loop had the same root cause remains unconfirmed, and
physical ESP32-S3 hardware validation remains pending.

## Hardware evidence and launch defaults

Target the single ESP32-S3 with display. The [manufacturer guide](https://github.com/Xinyuan-LilyGO/T-Dongle-S3/blob/6fecd40f85932b16801742b4344a41e76c60a06b/docs/en/t-dongle-s3/REAMDE.MD) specifies 512 KB SRAM, 16 MB quad flash, no PSRAM and a 0.96-inch ST7735. It links the [QWIIC schematic](https://github.com/Xinyuan-LilyGO/T-Dongle-S3/blob/6fecd40f85932b16801742b4344a41e76c60a06b/schematic/T-Dongle-S3-QWIIC.pdf) with W25Q128. The [other schematic](https://github.com/Xinyuan-LilyGO/T-Dongle-S3/blob/6fecd40f85932b16801742b4344a41e76c60a06b/schematic/T-Dongle-S3.pdf) labels W25Q32. Confirm the actual product revision before hardware sign-off.

| Function | GPIO | Factory configuration |
|---|---|---|
| TFT MOSI, clock, select | 3, 5, 4 | SPI2, no MISO |
| TFT D/C, reset | 2, 1 | separate control lines |
| Backlight | 38 | active low, LEDC 1 kHz, 8 bits |
| APA102 data, clock | 40, 39 | one LED, BGR |
| BOOT | 0 | pressed low |

The [factory sketch](https://github.com/Xinyuan-LilyGO/T-Dongle-S3/blob/6fecd40f85932b16801742b4344a41e76c60a06b/examples/factory_screen/factory_screen.ino) sets landscape gaps (1,26), swapped axes, Y mirror and inversion enabled. Its portrait example gives (26,1). Test visible colors independently of the inversion flag. For PWM investigate S3 SocBus::pwm_output and whether duty reaches the display consumer. GPIO changes alone may miss LEDC updates.

Add board-specific defaults in the S3 launcher's flash_mb and psram_mb fallback expressions (16 and 0 instead of 8 and 2). Preserve explicit overrides. Verify reported capacity and absent PSRAM with a guest probe.

## Baseline

[Upstream v0.4.0](https://github.com/mikroverk/esp32sim/tree/v0.4.0) resolves to commit 357b0e542dfe97d4c62ec4a15c01c4969164448c. A recursive file comparison excluding .git found no differences with the local source tree. This does not establish provenance of the installed binary. The local Rust 1.90 compiler rejected atomic_try_update in the NAT transport. All four standalone DcsPanel tests passed using rustc --edition 2021 --test on the panel module. These tests cover controller behavior only.

With isolated Rust 1.100.1, `cargo test --locked --offline -p esp-soc --lib` passed all 204 tests including the four panel tests with local sockets available. The restricted sandbox run had 16 failures. Doxygen 1.9.1 generated target/doxygen/index.html from the repository root using `doxygen Doxyfile`.

## Browser verification

The [M4 browser checks](m4.md) use the native server and independent diagnostics. The public workspace passed 1,074 release tests, including the default Atech14 configuration, rejected profile changes and a guest flash marker retained across two resets. Matching flash capacity and a declared [LilyGO target](hardware.md) are required for switching. A successful reboot does not establish product firmware compatibility.

## Firmware integration

The [M5 comparison](m5.md) verified the prebuilt simulation images using an explicit legacy display adapter. Native GPIO assignments remain the default. Passing these guest tests does not validate production wiring, BLE or persistent storage.
