# LilyGO Dongle Sim

Work only in this fork. Leave external firmware projects and existing ESP32Sim installations untouched. Use disposable copies of firmware and flash outside Git. Keep credentials out of logs and commits. Preserve the Atech14 default and native networking. Follow ROADMAP.md one milestone at a time, recording verification and remaining hardware assumptions in docs/assessment.md. Maintain Doxygen Markdown alongside Rust API comments. Run doxygen Doxyfile when available.

## Hardware profiles

- Give each new S3 PCB revision a stable, unique CLI key in `esp32s3/src/board/profile.rs`. Record the source, verification status and memory sizes. Reuse a wiring variant for pin changes and introduce a typed variant for a different device layout.
- Keep device behavior in the board module and physical constants in the profile. Preserve upstream factory aliases, the no-flag Atech14 default and independent CLI memory overrides.
- Exercise the profile through the native CLI setup and the ROM boot fixture described in docs/m1.md. Distinguish detected capacity from the image header limit. Keep upstream MIT notices and attribution intact.

## Display verification

- Keep the physical T-Dongle-S3 frame at 160 × 80. The shared controller applies MADCTL during writes. Preserve raw GRAM when blanking, dimming or resetting the panel.
- For display changes run the pin-level tests and the independent SPI2 firmware in docs/m2.md. Check all eight stages before intentionally refreshing the four screenshots. Keep PlatformIO outputs and private firmware out of Git.
- Preserve the default board timing path through BoardModel::advance_inputs_with_clock. Recheck Atech14 goldens and instruction counts when changing the S3 bus. Distinguish software color checks from physical calibration.

## Public source distribution

- Build with `cargo build --locked --release --bin lilygo-dongle-sim`. Keep the esp32sim library name and chip aliases compatible.
- Run `cargo test --locked --workspace` in the public tree. Run fixture-dependent upstream tests separately in the complete development checkout. Keep the separate public history isolated from development history.
- Audit all new reachable objects and commit metadata before publishing. Exclude private paths, credentials, generated configuration, firmware, ROMs, dumps and unlicensed media. Preserve notices. Use the supplied device diagnostic source and generated captures for public examples.
- Keep the unofficial-project disclaimer in README.md. Follow ROADMAP.md and stop for milestone review.

## Peripheral verification

- Run the M3 pin tests and firmware WebSocket checks in docs/m3.md when changing LED, input, reset or WebSocket behavior. Preserve the existing ring message and the separate raw APA102 report.
- Treat the one-second long press as a simulated-time notification. Preserve GPIO0 level across reset and sample straps only at power-on or hardware reset. Verify download mode with the real ROM and UART0 SYNC.

## Browser device view

Keep web/ self-contained. Follow docs/m4.md to verify both diagnostics, reconnect, input cancellation and mobile sizing. Use native panel pixels and effective LED colors. Gate GPIO input on the connected board identity.
Keep Atech14 in the emulator and out of the LilyGO selector. Require manufacturer evidence for new profiles and distinguish optional peripherals from simulated functions in docs/hardware.md.

## Firmware integration

Keep legacy TFT wiring opt-in. Test native pins independently and retain the Atech14 baseline. Run external firmware checks from disposable copies, keep local launchers and evidence outside the public tree, and record only redacted outcomes. See docs/m5.md.
