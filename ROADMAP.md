# LilyGO Dongle Sim milestones

- [x] M0. Compare upstream sources, document the board boundary and vendor pinout, and exercise the existing panel tests. See [assessment](docs/assessment.md).
- [x] M1. Register the native t-dongle-s3 hardware profile, GPIOs and memory overrides. Verify idle BOOT, ROM boot, Hello World and reboot. See [M1 checks](docs/m1.md).
- [x] M2. Render the ST7735 in all four orientations and model active-low GPIO38 PWM. See [display diagnostics and captures](docs/m2.md).
- [x] M2.1. Rename the executable and prepare the [audited public source history](docs/publication.md) with separate M1 and M2 tags.
- [x] M3. Verify [APA102 and BOOT](docs/m3.md), WebSocket state, long presses, held reset, UART download SYNC and flash recovery.
- [x] M4. Exercise the [native browser view](docs/m4.md), including backlight, profile restart, power, reconnect and input cancellation.
- [x] M4.1. Expand the [LilyGO selector](docs/hardware.md) to standard, screenless and Plus S3 boards. Preserve Atech14 in the CLI. Lead with interactive firmware development and keep PNG capture available for diagnostics and regression tests.
- [x] M5. Compare [authorized firmware copies](docs/m5.md) with the surrogate for rendering, Wi-Fi, HTTPS, NTP and forwarded HTTP. Record checksums and redacted results.
- [x] M6.1. [Persistent S3 flash and NVS](docs/m6-1.md), per-instance isolation, clean shutdown, factory reset, flash erase and independent diagnostics.
- [x] M6.2. [OTA updates and rollback](docs/m6-2.md) with native guest APIs, HTTP and HTTPS, persistent boot selection and failure recovery. Provisioning remains a separate integration check.
- [x] M6.3. [ESP32-S3 Wi-Fi MAC reset lifecycle](docs/m6-3.md): wire `SYSTEM_WIFIMAC_RST` (`0x60026018` bit 2) to `WifiMac::reset_mac()` on S3 to prevent stale RX DMA pointers and `last_rx_desc` reuse across Wi-Fi teardown and reinitialization.
- [ ] M7. Deferred Bluetooth LE assessment. Inventory product requirements and upstream S3 support, then evaluate advertising, scanning, GATT, pairing and provisioning gaps before selecting implementation scope.

Keep the working installation intact throughout. Compatibility evidence is required before considering any migration.
