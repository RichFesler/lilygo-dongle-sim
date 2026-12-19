# LilyGO Dongle Sim milestones

- [x] M0. Compare upstream sources, document the board boundary and vendor pinout, and exercise the existing panel tests. See [assessment](docs/assessment.md).
- [x] M1. Register the native t-dongle-s3 hardware profile, GPIOs and memory overrides. Verify idle BOOT, ROM boot, Hello World and reboot. See [M1 checks](docs/m1.md).
- [ ] M2. Verify SPI and bit-banged ST7735 with four asymmetric corner markers, colored bars, borders and partial updates for each rotation. Check reset, sleep, binary backlight and LEDC dimming.
- [ ] M3. Verify APA102 colors and brightness, BOOT press, hold and release, and reset behavior.
- [ ] M4. Exercise a dedicated native browser view including reconnect and input cancellation.
- [ ] M5. Compare copied example application artifacts with the surrogate for rendering, Wi-Fi, HTTPS, NTP and forwarded HTTP. Record checksums and redacted results.
- [ ] M6. Test flash lifetime, NVS, provisioning and OTA on disposable images. Document unsupported paths.

Keep the working installation intact throughout. Compatibility evidence is required before considering any migration.
