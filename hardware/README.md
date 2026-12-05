# OpenStomp hardware

An open guitar-pedal design: ESP32-S3, stereo I/O through an external I2S codec, expression
input, 4 knobs, 2 footswitches, WiFi/BLE, USB audio.

**Status: planning stage. A draft KiCad schematic covers the signal path (MCU, codec, input, output, controls) but not the power supply, no board has been built
and nothing here is tested.** Parts marked `[verify]` or `unverified` still need checking.

- [00 Project plan](docs/00-project-plan.md): research and overall design
- [01 Schematic spec](docs/01-schematic-spec.md): sheets, GPIO map, parts
- [02 Perfboard front end](docs/02-perfboard-front-end.md): first thing to build
- [03 Enclosure](docs/03-enclosure.md), [04 Datasheet notes](docs/04-datasheet-notes.md)
- [kicad/](kicad/README.md): schematic capture in progress (all signal sheets drafted; power is a stub)
- [data/gpio-map.csv](data/gpio-map.csv), [data/bom-draft.csv](data/bom-draft.csv)

Licence: CERN-OHL-P-2.0 (see [LICENSE-CERN-OHL-P-2.0](LICENSE-CERN-OHL-P-2.0)). Copyright (c) 2026 mtyas and contributors.
