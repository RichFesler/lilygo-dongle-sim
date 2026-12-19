# LilyGO T-Dongle variants and PCB evidence

Reviewed the public product listings, hardware drawings, examples and revision histories on 2026-12-19. Verification here means manufacturer evidence and simulator tests. No physical units were inspected. LilyGO does not provide a complete serial-number-to-PCB history. A wiki page version, a board layout and an assembly option are different identifiers.

## Selectable profiles

| CLI key | Hardware basis | Processor | Flash / PSRAM | Screen | Other hardware |
| --- | --- | --- | --- | --- | --- |
| t-dongle-s3 | [Standard S3](https://wiki.lilygo.cc/products/t-dongle-series/t-dongle-s3/), [QWIIC V1.5 drawing](https://github.com/Xinyuan-LilyGO/T-Dongle-S3/blob/6fecd40f85932b16801742b4344a41e76c60a06b/schematic/T-Dongle-S3-QWIIC.pdf) | ESP32-S3 | 16 / 0 MiB | 0.96-inch ST7735, 160 × 80 | APA102, BOOT, TF, QWIIC |
| t-dongle-s3-no-lcd | [Without LCD](https://lilygo.cc/products/t-dongle-s3), [factory example](https://github.com/Xinyuan-LilyGO/T-Dongle-S3/blob/6fecd40f85932b16801742b4344a41e76c60a06b/examples/factory_no_screen/factory_no_screen.ino) | ESP32-S3 | 16 / 0 MiB | Absent | APA102, BOOT, TF. No connector revision assumed |
| t-dongle-s3-plus | [Plus](https://wiki.lilygo.cc/products/t-dongle-series/t-dongle-s3-plus/), [V1.0 schematic](https://github.com/Xinyuan-LilyGO/T-Dongle-S3/blob/6fecd40f85932b16801742b4344a41e76c60a06b/schematic/T-Dongle-S3-Plus.pdf) | ESP32-S3 | 16 / 8 MiB OPI | Same ST7735 | Standard features plus PDM microphone and IR emitter |

All three have one dual-core Xtensa LX7 SoC, 512 KiB internal SRAM, quad SPI flash, USB-A, 2.4 GHz Wi-Fi and BLE hardware. These are hardware specifications. The table below defines what firmware can exercise in the simulator.

## Peripheral support in M4.1

| Feature | Coverage | What you can verify |
| --- | --- | --- |
| ST7735 and GPIO38 | Modeled on standard and Plus | Check pixel writes, clipping, four orientations, reset, blanking and PWM brightness. The screenless board ignores panel writes and has no framebuffer. Optical calibration requires hardware. |
| APA102 and GPIO0 | Modeled on all three | Check BGR order, global brightness, active-low BOOT, long press and ROM strap sampling. The browser releases a held button when its controlling socket disconnects. |
| Serial and USB | Output console | Inspect UART0, UART1, UART2 and USB logs. Reconnect restores UART0 and USB history only. The console does not validate physical USB enumeration or host interoperability. |
| TF / microSD | Pin assignments only | Inspect SDMMC routing. These S3 profiles supply no virtual card, filesystem or removable media events. |
| QWIIC | TX/RX assignments on standard and Plus | Inspect UART pin assignments. External devices, pull-ups and sensor responses require separate modeling. The screenless connector is unconfirmed. |
| Plus microphone and IR | Pin assignments only | Inspect PDM clock/data and IR TX GPIO activity. No acoustic input, microphone sample stream or optical IR link is provided by the profile. |
| Plus security option | Unmodeled | The optional ATECC508A has no simulated I²C responses or key storage. |
| Flash and PSRAM | In-process memory | Inspect selected capacities and retain flash across supported restarts. PSRAM is volatile. Guest writes do not persist across process exits. |
| Wireless | Upstream networking available | The profiles do not simulate RF propagation or antenna differences. See [M5 network checks](m5.md) for the tested simulation images. BLE remains unverified. |

The [browser controls](m4.md) exercise guest firmware. In particular, the demo rotates the display on BOOT because its firmware handles GPIO0. Other applications may respond differently.

### GPIO numbers

| Signal order | Standard S3 | S3 without LCD | S3 Plus |
| --- | --- | --- | --- |
| TFT reset, D/C, MOSI, CS, clock, active-low light | 1, 2, 3, 4, 5, 38 | absent | 1, 2, 3, 4, 5, 38 |
| APA102 clock, data | 39, 40 | 39, 40 | 39, 40 |
| Active-low BOOT | 0 | 0 | 0 |
| SDMMC CLK, CMD, D0–D3 | 12, 16, 14, 17, 21, 18 | same | same |
| QWIIC UART TX, RX | 43, 44 | unconfirmed | 43, 44 |
| PDM clock, data and IR TX | — | — | 9, 8, 7 |

The [LCD initialization example](https://github.com/Xinyuan-LilyGO/T-Dongle-S3/blob/6fecd40f85932b16801742b4344a41e76c60a06b/examples/lcd/lcd.ino) defines the SPI and active-low brightness pins. The [Plus build definition](https://github.com/Xinyuan-LilyGO/T-Dongle-S3/blob/6fecd40f85932b16801742b4344a41e76c60a06b/boards/dongles3-plus.json) confirms the QIO/OPI memory combination. QWIIC uses UART by default and requires external pull-ups for I²C.

## Other assemblies, revisions and support boundaries

- The [October 2022 S3 drawing](https://github.com/Xinyuan-LilyGO/T-Dongle-S3/blob/6fecd40f85932b16801742b4344a41e76c60a06b/schematic/T-Dongle-S3.pdf) labels W25Q32 (4 MiB). The August 2023 QWIIC drawing labels W25Q128 (16 MiB) and identifies V1.5 in its source filename. The manufacturer specifies 16 MB for the S3. The older part label alone cannot verify a shipping 4 MiB assembly. Use a flash override for an independently measured unit.
- The [S3 store](https://lilygo.cc/products/t-dongle-s3) also lists a screenless external-antenna option. It shares the no-LCD simulation. Antenna behavior and any unconfirmed PCB changes are outside that profile.
- The [Plus encrypted assembly](https://github.com/Xinyuan-LilyGO/T-Dongle-S3/blob/6fecd40f85932b16801742b4344a41e76c60a06b/schematic/T-Dongle%20S3%20Plus-Encrypted.pdf) adds an ATECC508A on SDA 11 and SCL 10. The Plus profile covers shared features only. No simulated security chip or distinct encrypted profile is supplied.
- The [Dual](https://wiki.lilygo.cc/products/t-dongle-series/t-dongle-s3-dual/) has two independent ESP32-S3 chips, each with 16 MiB flash and zero PSRAM. The manufacturer uses the no-screen example. Both chips list APA102 clock/data 39/40. MCU 1 lists BOOT 0 and the standard SDMMC pins. [LilyGO’s clarification](https://github.com/Xinyuan-LilyGO/T-Dongle-S3/issues/40) describes no direct inter-MCU connection and flags version ambiguity. A single dual-core S3 machine cannot represent this topology.
- The [original T-Dongle](https://lilygo.cc/products/t-dongle-esp32-s2-1-14-inch-lcd-board) uses a single-core Xtensa ESP32-S2, 1.14-inch ST7789V (135 × 240), DIP switch and antenna options. Its [drawing](https://github.com/Xinyuan-LilyGO/T-Dongle-ESP32S2/blob/86471ffc844bc619515af97d3a61d7e9daf7f327/schematic.pdf) shows W25Q32 (4 MiB) and BOOT 0. PSRAM capacity is unconfirmed. The [factory pin file](https://github.com/Xinyuan-LilyGO/T-Dongle-ESP32S2/blob/86471ffc844bc619515af97d3a61d7e9daf7f327/example/factory/pin_config.h) gives TFT reset/DC/MOSI/CS/clock/light 38/37/35/34/36/33, LED 39, SD MOSI/MISO/clock/CS 11/13/12/10 and I²C SDA/SCL 44/43. This workspace lacks an S2 machine.
- The [C5](https://wiki.lilygo.cc/products/t-dongle-series/t-dongle-c5/) uses a single-core RISC-V ESP32-C5, dual-band Wi-Fi 6, 802.15.4, BLE, 16 MiB flash, 8 MiB PSRAM and a 0.96-inch 80 × 160 ST7735. The [V1.1 drawing](https://github.com/Xinyuan-LilyGO/T-Dongle-C5/blob/0fe7367959509af38b45bd1b81471018932df625/hardware/T-Dongle-C5%20V1.1.pdf) identifies C5HR8. The [factory pins](https://github.com/Xinyuan-LilyGO/T-Dongle-C5/blob/0fe7367959509af38b45bd1b81471018932df625/examples/Factory/pin_config.h) give TFT reset/DC/MOSI/CS/clock/light 1/3/2/10/6/0, LED clock/data 4/5, BOOT 28, SD MOSI/MISO/clock/CS 2/7/6/23 and UART TX/RX 11/12. The [archived C5 drawings](https://github.com/Xinyuan-LilyGO/T-Dongle-C5/tree/ddd43e03c8674aab3d23eee17e081c8c36121cd2/hardware) show W25Q128 and generic C5 labels on V0.1 and V0.2. V0.1 shows separate LED lines. V0.2 shares LED signals with SPI clock and MOSI. Early PSRAM populations and retail availability remain unconfirmed. This workspace lacks a C5 machine.

## Review checks

Native tests exercise profile lookup, display presence, GPIO bindings, memory defaults and overrides, and flash retention through Plus and standard resets. The browser suite exercises the three profiles in sequence with the same disposable app. Physical PCB identification, memory measurements and validation of optional hardware remain open.
