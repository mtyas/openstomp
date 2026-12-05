# Datasheet-verified facts

Taken from the TI PCM3060 datasheet (SLAS533B, Mar 2008) and the Espressif ESP32-S3-WROOM-1
datasheet v1.8. Re-check against the current revisions before ordering boards.

**PCM3060**
- Supplies: analog VCC 4.5-5.5 V, digital VDD 2.7-3.6 V.
- Control mode comes from the MODE pin (28): VDD = SPI; VDD via 220k = H/W single-ended
  outputs; DGND via 220k = H/W differential outputs; DGND directly = I2C.
- I2C: MC/SCL pin 1, MD/SDA pin 2, MS/ADR pin 27. RST pin 15 is active low.
- Separate ADC and DAC clocks exist (SCKI1/2, BCK1/2, LRCK1/2). How to tie them for a single
  I2S master is still to be confirmed against the application circuit section.

**ESP32-S3-WROOM-1**
- 3V3 on pin 2. EN pin 3 must not float.
- With octal PSRAM (N16R8), IO35, IO36, IO37 are used by the PSRAM and are unavailable.
- GPIO33/34 are not brought out on this module.
- Strapping pins: GPIO0 (pull-up), GPIO3 (floating), GPIO45 (pull-down), GPIO46 (pull-down).
- USB D- = IO19, D+ = IO20. Console UART0 TX = IO43, RX = IO44.
- On R16V parts GPIO47/48 run at 1.8 V; not applicable to the N16R8.
