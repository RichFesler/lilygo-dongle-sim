# Public source distribution

LilyGO Dongle Sim is an unofficial, independent project. It is based on [ESP32Sim v0.4.0](https://github.com/mikroverk/esp32sim/tree/v0.4.0), commit 357b0e542dfe97d4c62ec4a15c01c4969164448c. See the original copyright and MIT terms in LICENSE. The ADC calibration data retains its Espressif attribution and Apache 2.0 license in esp-periph/LICENSE-ADC.

## Scope

The public M1 and M2 tags are sanitized source snapshots with distinct commit IDs. They use the historical esp32sim executable. M2.1 renames the CLI package and main executable to lilygo-dongle-sim. The Rust library, auxiliary chip aliases and ESP32SIM_ROM_DIR environment variable keep their upstream names for compatibility. Select the dongle explicitly with `--board t-dongle-s3`.

The source distribution includes the Rust workspace, unit tests, the device-specific display tests, CLI version tests, the independent diagnostic sketches and their verifiers. The four M2 PNG files are simulator captures of the display sketch's generated test pattern. The public tree omits upstream web UI assets, example firmware binaries, ROMs, flash dumps, private configuration, build logs, third-party demonstration media and the broader fixture-dependent integration suite. Historical test totals in the milestone documents refer to a full development checkout. The M4 client uses a user-approved SVG design and project diagnostic screenshots. The native web server can use a separately provided client directory via `--web-dir`.

## Redistribution review

- The included source keeps the upstream MIT notice and applicable ADC license. Firmware sources in examples/dongle-display and examples/dongle-io were authored for this project. PlatformIO downloads the external toolchain and Arduino framework separately.
- Espressif publishes [esp-rom-elfs](https://github.com/espressif/esp-rom-elfs) under Apache 2.0. The included download script verifies pinned checksums locally. No mask ROM image is in the public history.
- The upstream [firmware inventory](https://github.com/mikroverk/esp32sim/blob/v0.4.0/web/wasm/fw/README.md) identifies different licenses and corresponding-source requirements across examples. The simulator's MIT notice alone does not establish redistribution rights for all linked binaries. Upstream firmware and imported graphic assets were excluded wherever independent clearance was incomplete.
- Review each public commit and annotated tag, including authorship metadata, file paths and all blobs. Scan for secrets and private host configuration. Review scanner matches in context. Check PNG contents and provenance against the diagnostic output. Do not publish full-history branches, private fixtures or tool reports.

## M5 publication scope

The legacy display adapter and forwarding fixes use synthetic test inputs in the public tree. The [compatibility report](m5.md) summarizes observations from private runs. The distribution excludes the local integration launcher, application images, device identifiers, guest screenshots, network traces, credentials and private checksums.
