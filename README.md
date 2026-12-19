# LilyGO Dongle Sim

Unofficial project, independent of LilyGO and Espressif Systems. This is the sanitized M2 source baseline based on [mikroverk/esp32sim v0.4.0](https://github.com/mikroverk/esp32sim/tree/v0.4.0) by Joakim Eriksson, Alice and Mattia Fiumara. See LICENSE and esp-periph/LICENSE-ADC.

Build with `cargo build --locked --release --bin esp32sim`. Select `--board t-dongle-s3`. The public source baseline omits imported firmware, ROMs, historical dumps, UI artwork and tests dependent on those files. The executable was renamed in M2.1.
