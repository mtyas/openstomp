"""Generate hardware/kicad/*.kicad_sch from the design data in this file.

Run:  python hardware/tools/build_schematic.py
Needs KiCad 9 installed (symbol libraries are read from it; set KICAD_DIR if not in the default path).
Source of truth for the design is hardware/docs/01-schematic-spec.md and hardware/data/gpio-map.csv.
"""
import os, sys
sys.path.insert(0, os.path.dirname(__file__))
from sch import Sheet, root_sheet, uid, q

OUT = os.path.join(os.path.dirname(__file__), "..", "kicad")
ROOT = uid("root")
R, C, LED, D = "Device:R", "Device:C", "Device:LED", "Device:D"
FR, FC, FC8 = "Resistor_SMD:R_0603_1608Metric", "Capacitor_SMD:C_0603_1608Metric", "Capacitor_SMD:C_0805_2012Metric"
cnt = {}
def ref(p):
    cnt[p] = cnt.get(p, 0) + 1
    return f"{p}{cnt[p]}"

def sheet(fn, title): return Sheet(fn, title, ROOT, uid("sheet", fn))

# ------------------------------------------------------------------ MCU
def mcu():
    s = sheet("mcu.kicad_sch", "MCU: ESP32-S3, USB-C, debug")
    ex, ey = 127.0, 127.0
    s.place("RF_Module:ESP32-S3-WROOM-1", "U1", "ESP32-S3-WROOM-1-N16R8", "RF_Module:ESP32-S3-WROOM-1", ex, ey,
            nets={"3V3": "+3V3D", "1": "GND", "40": "GND", "41": "GND",
                  "3": "EN", "27": "BOOT",
                  "39": "EXPR_ADC", "38": "SPARE_ADC", "4": "VBUS_SENSE", "5": "DET_EXPR", "6": "DET_INR", "7": "DET_OUTR",
                  "12": "I2S_MCLK", "17": "I2S_BCLK", "18": "I2S_WS", "19": "I2S_DOUT", "20": "I2S_DIN",
                  "21": "I2C_SDA", "22": "I2C_SCL", "8": "CODEC_RST", "9": "RELAY_EN", "10": "FSW1", "11": "FSW2",
                  "13": "USB_DM", "14": "USB_DP", "23": "LED_STATUS", "31": "LED2",
                  "32": "DISP_SCK", "33": "DISP_MOSI", "34": "DISP_DC", "35": "DISP_CS",
                  "37": "UART0_TX", "36": "UART0_RX", "24": "DISP_RST_BL", "25": "ADS_RDY"},
            # IO3/IO45/IO46 are strapping pins: left open. IO35-37 are the octal PSRAM and not usable on N16R8.
            nc=("15", "26", "16", "28", "29", "30"))
    s.text("GPIO map: hardware/data/gpio-map.csv. IO3, IO45, IO46 are strapping pins and stay open (test pads to add at layout).\n"
           "IO35-IO37 are used by the octal PSRAM on the N16R8 module and are not available.", 25, 20)
    # supply decoupling at the module
    s.two(C, ref("C"), "10u", FC8, 190, 40, "+3V3D", "GND")
    s.two(C, ref("C"), "100n", FC, 200, 40, "+3V3D", "GND")
    s.two(C, ref("C"), "220u", "Capacitor_SMD:CP_Elec_6.3x5.4", 210, 40, "+3V3D", "GND")
    s.text("Module 3V3 decoupling: 10u + 100n at the pad, 220u bulk for WiFi bursts [verify against datasheet]", 185, 30, 1.27)
    # EN: pull-up, delay cap, reset button
    s.two(R, ref("R"), "10k", FR, 40, 70, "+3V3D", "EN")
    s.two(C, ref("C"), "1u", FC, 55, 70, "EN", "GND")
    s.place("Switch:SW_Push", ref("SW"), "RESET", "Button_Switch_SMD:SW_SPST_TL3342", 75, 70, {"1": "EN", "2": "GND"})
    # BOOT
    s.two(R, ref("R"), "10k", FR, 40, 100, "+3V3D", "BOOT")
    s.place("Switch:SW_Push", ref("SW"), "BOOT", "Button_Switch_SMD:SW_SPST_TL3342", 75, 100, {"1": "BOOT", "2": "GND"})
    s.text("EN: 10k + 1u, reset button. GPIO0: 10k pull-up, boot button. Hold BOOT while resetting for ROM download.", 30, 55, 1.27)
    # jack-detect pull-ups
    for i, n in enumerate(("DET_INR", "DET_OUTR")):
        s.two(R, ref("R"), "100k", FR, 40 + i * 12, 150, "+3V3D", n)
    s.text("Jack-detect pull-ups for the right input and right output jacks (contact to GND with no plug). DET_EXPR has a pull-down on the controls sheet.", 30, 135, 1.27)
    # FSW pull-ups + debounce
    for i, n in enumerate(("FSW1", "FSW2")):
        s.two(R, ref("R"), "10k", FR, 40 + i * 12, 185, "+3V3D", n)
        s.two(C, ref("C"), "100n", FC, 46 + i * 12, 185, n, "GND")
    s.text("Footswitch pull-ups and 100n debounce (switches are on the controls sheet).", 30, 172, 1.27)
    # VBUS sense divider
    s.two(R, ref("R"), "100k", FR, 40, 225, "VBUS", "VBUS_SENSE")
    s.two(R, ref("R"), "47k", FR, 40, 240, "VBUS_SENSE", "GND")
    s.two(C, ref("C"), "100n", FC, 52, 240, "VBUS_SENSE", "GND")
    s.text("VBUS presence divider: 100k / 47k gives about 1.6 V from 5 V.", 30, 212, 1.27)

    # USB-C
    s.place("Connector:USB_C_Receptacle_USB2.0_16P", "J1", "USB-C", "Connector_USB:USB_C_Receptacle_Amphenol_12401610E4-2A",
            255, 115,
            nets={"A4": "VBUS", "A9": "VBUS", "B4": "VBUS", "B9": "VBUS", "A1": "GND", "A12": "GND", "B1": "GND", "B12": "GND",
                  "S1": "GND", "A5": "CC1", "B5": "CC2", "A7": "USB_DM_C", "B7": "USB_DM_C", "A6": "USB_DP_C", "B6": "USB_DP_C"},
            nc=("A8", "B8"))
    s.two(R, ref("R"), "5.1k", FR, 295, 105, "CC1", "GND")
    s.two(R, ref("R"), "5.1k", FR, 305, 105, "CC2", "GND")
    s.text("CC1/CC2 5.1k to GND: device (UFP). Footprint is a placeholder: pick the real connector and re-assign.", 285, 90, 1.27)
    s.place("Power_Protection:USBLC6-2SC6", "U2", "USBLC6-2SC6", "Package_TO_SOT_SMD:SOT-23-6", 290, 150,
            nets={"1": "USB_DP_C", "6": "USB_DP", "3": "USB_DM_C", "4": "USB_DM", "5": "VBUS", "2": "GND"})
    s.text("USB ESD protection between the connector (_C nets) and the module D+/D-.", 270, 135, 1.27)
    s.two(C, ref("C"), "10u", FC8, 330, 120, "VBUS", "GND")

    # debug header
    s.place("Connector:Conn_01x06_Pin", "J2", "DEBUG", "Connector_PinHeader_2.54mm:PinHeader_1x06_P2.54mm_Vertical", 330, 195,
            nets={"1": "+3V3D", "2": "GND", "3": "EN", "4": "BOOT", "5": "UART0_TX", "6": "UART0_RX"})
    s.text("Debug header: 3V3, GND, EN, GPIO0, TXD0, RXD0.", 305, 175, 1.27)
    return s

# ------------------------------------------------------------------ CODEC
def codec():
    s = sheet("codec.kicad_sch", "Codec: PCM3060")
    x, y = 150, 120
    s.place("Audio:PCM3060", "U3", "PCM3060PW", "Package_SO:TSSOP-28_4.4x9.7mm_P0.65mm", x, y,
            nets={"V_{DD}": "+3V3D", "V_{CC}": "+5VA", "DGND": "GND", "SGND": "GND", "AGND1": "GND", "AGND2": "GND",
                  "MODE": "GND",                       # I2C control mode (datasheet: MODE pin directly to DGND)
                  "MC/SCL/FMT": "I2C_SCL", "MD/SDA/DEMP": "I2C_SDA", "~{MS}/AD/IFMD": "GND", "~{RST}": "CODEC_RST",
                  "V_{IN}L": "ADC_INL", "V_{IN}R": "ADC_INR",
                  "LRCK1": "CODEC_LRCK", "LRCK2": "CODEC_LRCK", "BCK1": "CODEC_BCK", "BCK2": "CODEC_BCK",
                  "SCKI1": "CODEC_SCKI", "SCKI2": "CODEC_SCKI", "DIN": "I2S_DOUT", "DOUT": "CODEC_DOUT",
                  "V_{OUT}L+": "DAC_OUTL_P", "V_{OUT}L-": "DAC_OUTL_N", "V_{OUT}R+": "DAC_OUTR_P", "V_{OUT}R-": "DAC_OUTR_N",
                  "V_{COM}": "CODEC_VCOM"},
            nc=("ZEROL", "ZEROR"))
    s.text("PCM3060 (TI SLAS533B). I2C control: MODE pin tied to DGND. VCC (analog) is 4.5-5.5 V so it runs from +5VA; VDD (digital) 2.7-3.6 V.\n"
           "ASSUMPTION [verify]: ADC and DAC clock pins (SCKI1/2, BCK1/2, LRCK1/2) tied together for one I2S master.\n"
           "MS/AD pin to GND selects the I2C address [verify the address table].\n"
           "Output mode (differential or single-ended) is a register setting in I2C mode; all four VOUT pins are brought out.", 25, 20, 1.27)
    # decoupling
    for i, (net, v) in enumerate((("+5VA", "10u"), ("+5VA", "100n"), ("+3V3D", "10u"), ("+3V3D", "100n"))):
        s.two(C, ref("C"), v, FC8 if v == "10u" else FC, 40 + i * 12, 60, net, "GND")
    s.text("Supply decoupling at the pins. Reference voltage: VCOM bypass below [verify value in datasheet].", 30, 48, 1.27)
    s.two(C, ref("C"), "10u", FC8, 40, 90, "CODEC_VCOM", "GND")
    # clock/data series resistors (ESP32 is the I2S master)
    for i, (src, dst) in enumerate((("I2S_MCLK", "CODEC_SCKI"), ("I2S_BCLK", "CODEC_BCK"), ("I2S_WS", "CODEC_LRCK"))):
        s.two(R, ref("R"), "33", FR, 40 + i * 12, 130, src, dst)
    s.two(R, ref("R"), "33", FR, 40 + 3 * 12, 130, "CODEC_DOUT", "I2S_DIN")
    s.text("33R series resistors on MCLK, BCLK, LRCK (ESP32 master) and on the codec data output.", 30, 118, 1.27)
    # reset RC
    s.two(C, ref("C"), "100n", FC, 40, 165, "CODEC_RST", "GND")
    return s

# ------------------------------------------------------------------ CONTROLS
def controls():
    s = sheet("controls.kicad_sch", "Controls: knobs, expression, footswitches, LEDs")
    s.place("Analog_ADC:ADS1115IDGS", "U4", "ADS1115IDGS", "Package_SO:VSSOP-10_3x3mm_P0.5mm", 230, 70,
            nets={"VDD": "+3V3A", "GND": "GND", "SCL": "I2C_SCL", "SDA": "I2C_SDA", "ADDR": "GND", "ALERT/RDY": "ADS_RDY",
                  "AIN0": "KNOB1", "AIN1": "KNOB2", "AIN2": "KNOB3", "AIN3": "KNOB4"})
    s.two(C, ref("C"), "100n", FC, 255, 45, "+3V3A", "GND")
    s.text("ADS1115 on I2C, ADDR to GND gives address 0x48. +3V3A is the filtered analog 3.3 V from the power sheet.", 205, 35, 1.27)
    for i in range(4):
        x = 30 + i * 40
        pn = f"KNOB{i + 1}"
        s.place("Device:R_Potentiometer", f"RV{i + 1}", "10k lin", "Potentiometer_THT:Potentiometer_Alps_RK097_Single_Horizontal",
                x, 60, {"1": "+3V3A", "3": "GND", "2": f"POT{i + 1}_W"})
        s.two(R, ref("R"), "1k", FR, x + 15, 85, f"POT{i + 1}_W", f"POT{i + 1}_F")
        s.two(C, ref("C"), "100n", FC, x + 15, 100, f"POT{i + 1}_F", "GND")
        s.two(R, ref("R"), "0", FR, x + 15, 115, f"POT{i + 1}_F", pn)
    s.text("4 knobs: 10k pot across +3V3A/GND, 1k + 100n RC, then ADS1115 channel (the 0R links allow tapping or re-routing the filtered node).", 25, 20, 1.27)
    # expression input: tip = wiper, ring = +V, sleeve = GND (polarity varies between pedals: make it selectable at layout)
    s.place("Connector_Audio:AudioJack3_SwitchTR", "J3", "EXPRESSION TRS", "Connector_Audio:Jack_6.35mm_Neutrik_NJ3FD-V_Vertical", 40, 180,
            nets={"T": "EXPR_W", "TN": "GND", "R": "+3V3A", "RN": "DET_EXPR", "S": "GND"})
    s.two(R, ref("R"), "100k", FR, 70, 190, "DET_EXPR", "GND")
    s.text("Expression jack: tip = wiper, ring = +3V3A, sleeve = GND. Unplugged, the tip is grounded (clean reading) and the ring\n"
           "contact pulls DET_EXPR high; plugged in, the 100k pulls it low. So DET_EXPR high = no pedal. Check the jack's switch wiring.", 25, 150, 1.27)
    s.two(R, ref("R"), "1k", FR, 100, 180, "EXPR_W", "EXPR_F")
    s.two(C, ref("C"), "100n", FC, 112, 190, "EXPR_F", "GND")
    s.two(R, ref("R"), "1M", FR, 124, 190, "EXPR_W", "GND")
    s.place(D, ref("D"), "BAT54", "Diode_SMD:D_SOD-323", 112, 160, {"1": "+3V3A", "2": "EXPR_F"})
    s.place(D, ref("D"), "BAT54", "Diode_SMD:D_SOD-323", 132, 160, {"1": "EXPR_F", "2": "GND"})
    s.two(R, ref("R"), "0", FR, 140, 180, "EXPR_F", "EXPR_ADC")
    # footswitches
    for i in range(2):
        s.place("Switch:SW_Push", f"SW{i + 3}", f"FSW{i + 1}", "Button_Switch_THT:SW_PUSH_6mm", 190 + i * 40, 180, {"1": f"FSW{i + 1}", "2": "GND"})
    s.text("Footswitches (momentary): pull-ups and debounce are on the MCU sheet. Replace with the chosen stomp switch.", 175, 165, 1.27)
    # LEDs
    for i, n in enumerate(("LED_STATUS", "LED2")):
        s.two(R, ref("R"), "1k", FR, 190 + i * 40, 215, n, f"LED{i + 1}_A")
        s.place(LED, ref("D"), "LED", "LED_SMD:LED_0603_1608Metric", 200 + i * 40, 222, {"2": f"LED{i + 1}_A", "1": "GND"})
    s.text("Status LEDs (current set by the 1k series resistor: about 1 mA at 3.3 V; adjust for the LED chosen).", 175, 205, 1.27)
    return s

# ------------------------------------------------------------------ POWER (stub)
def power():
    s = sheet("power.kicad_sch", "Power: STUB, regulators not yet captured")
    s.text("POWER SHEET NOT YET CAPTURED.\n"
           "This sheet only marks the rails as driven so ERC is meaningful on the other sheets. Needed here, per the spec:\n"
           "9 V DC jack, polyfuse, reverse-polarity FET, TVS, 9V -> 5V buck, USB VBUS diode-OR, 3V3 digital, low-noise 3V3 analog,\n"
           "filtered +5VA for the codec, VMID bias, relay rail. Part choices are still open (see hardware/docs/01-schematic-spec.md).", 25, 20, 1.8)
    for i, net in enumerate(("+3V3D", "+3V3A", "+5VA", "VBUS", "GND")):
        x, y = 40.64 + i * 30.48, 91.44
        s._symbol("power:PWR_FLAG", f"#FLG0{i + 1}", "PWR_FLAG", "", x, y, power=True)
        s.label(net, x, y, 90)
    return s

def main():
    os.makedirs(OUT, exist_ok=True)
    sheets = [("Power (stub)", power()), ("MCU", mcu()), ("Codec", codec()), ("Controls", controls())]
    meta = []
    for name, sh in sheets:
        with open(os.path.join(OUT, sh.filename), "w", encoding="utf-8", newline="\n") as fh:
            fh.write(sh.render())
        meta.append((name, sh.filename, sh.sheet_uuid))
    with open(os.path.join(OUT, "openstomp.kicad_sch"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(root_sheet(ROOT, meta))
    with open(os.path.join(OUT, "openstomp.kicad_pro"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write('{\n  "meta": { "filename": "openstomp.kicad_pro", "version": 3 },\n  "sheets": [],\n  "text_variables": {}\n}\n')
    print("wrote", len(sheets) + 1, "schematics to", os.path.abspath(OUT))

if __name__ == "__main__":
    main()
