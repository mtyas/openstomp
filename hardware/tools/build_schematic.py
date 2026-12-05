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
    # I2C pull-ups (shared by codec and ADS1115)
    s.two(R, ref("R"), "2.2k", FR, 100, 225, "+3V3D", "I2C_SDA")
    s.two(R, ref("R"), "2.2k", FR, 112, 225, "+3V3D", "I2C_SCL")
    s.text("I2C pull-ups, 2.2k to 3V3 [tune].", 95, 212, 1.27)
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
                  "V_{OUT}L+": "DAC_OUTL_P", "V_{OUT}R+": "DAC_OUTR_P",
                  "V_{COM}": "CODEC_VCOM"},
            nc=("ZEROL", "ZEROR", "V_{OUT}L-", "V_{OUT}R-"))
    s.text("PCM3060 (TI SLAS533B). I2C control: MODE pin tied to DGND. VCC (analog) is 4.5-5.5 V so it runs from +5VA; VDD (digital) 2.7-3.6 V.\n"
           "ASSUMPTION [verify]: ADC and DAC clock pins (SCKI1/2, BCK1/2, LRCK1/2) tied together for one I2S master.\n"
           "MS/AD pin to GND selects the I2C address [verify the address table].\n"
           "Outputs are used single-ended on VOUTL+/VOUTR+ with VOUTL-/VOUTR- open (datasheet) [confirm the single-ended register setting in firmware].", 25, 20, 1.27)
    # decoupling
    for i, (net, v) in enumerate((("+5VA", "10u"), ("+5VA", "100n"), ("+3V3D", "10u"), ("+3V3D", "100n"))):
        s.two(C, ref("C"), v, FC8 if v == "10u" else FC, 40 + i * 12, 60, net, "GND")
    s.text("Supply decoupling at the pins. VCOM bypass: 10u + 100n (datasheet recommends 0.1u ceramic + 10u electrolytic).", 30, 48, 1.27)
    s.two(C, ref("C"), "10u", FC8, 40, 90, "CODEC_VCOM", "GND")
    s.two(C, ref("C"), "100n", FC, 52, 90, "CODEC_VCOM", "GND")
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
    s.place("Connector_Audio:AudioJack3_SwitchTR", "J3", "EXPRESSION TRS", "Connector_Audio:Jack_6.35mm_Neutrik_NJ5FD-V_Vertical", 40, 180,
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

# ------------------------------------------------------------------ INPUT
FD = "Diode_SMD:D_SOD-123"
FSJ = "Jumper:SolderJumper-2_P1.3mm_Open_Pad1.0x1.5mm"
FCP = "Capacitor_THT:CP_Radial_D5.0mm_P2.00mm"
FCF = "Capacitor_THT:C_Rect_L7.2mm_W2.5mm_P5.00mm_FKS2_FKP2_MKS2_MKP2"
CP, SJ = "Device:C_Polarized", "Jumper:SolderJumper_2_Open"
OPA, JACK = "Amplifier_Operational:OPA1678", "Connector_Audio:AudioJack2_Switch"
FJACK = "Connector_Audio:Jack_6.35mm_Neutrik_NMJ4HCD2_Horizontal"
FOP = "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm"

def opamp_power(s, ref_, value, x, y):
    s.place(OPA, ref_, value, FOP, x, y, {"8": "+9VA", "4": "GND"}, unit=3)
    s.two(C, ref("C"), "100n", FC, x + 20, y - 5, "+9VA", "GND")
    s.two(C, ref("C"), "10u", FC8, x + 32, y - 5, "+9VA", "GND")

def input_sheet():
    s = sheet("input.kicad_sch", "Instrument input: jacks, buffers, level pads (L and R)")
    s.text("Per channel: jack tip, 1k + 100p RF filter, 100n film coupling, 1M bias to VMID, 1N4148 clamps (low leakage, a Schottky would load the 1M),\
"
           "unity-gain low-bias op-amp buffer (OPA1678: 10 pA typical input bias, 4.5-36 V single supply, per its datasheet), 100R, level pad (exactly one solder jumper closed: 0 dB is bridged by default; cut it and close another for -10 / -20 dB), 4.7u coupling to the codec.\
"
           "Right jack is normalled: with nothing in R, the L tip feeds the R buffer. Its sleeve switch drives DET_INR (low = no plug).\
"
           "Codec input: about 10k (derived from the datasheet's 4.7u / 3 Hz example) and full scale about 1 Vrms (derived from its 9.1k / 2 Vrms example) [verify both].\
"
           "Pad values assume 10k codec load: 22k gives about -10 dB, 91k about -20 dB [tune].", 25, 15, 1.27)
    for ch, x0 in (("L", 30), ("R", 215)):
        c = ch
        jr = "J4" if ch == "L" else "J5"
        nets = {"S": "GND", "T": f"IN_TIP_{c}"}
        nc = ["SN"]
        if ch == "R":
            nets["TN"] = "IN_TIP_L"; nets["SN"] = "DET_INR"; nc = []
        else:
            nc.append("TN")
        s.place(JACK, jr, f"IN {c}", FJACK, x0, 80, nets, nc=nc)
        s.two(R, ref("R"), "1k", FR, x0 + 25, 80, f"IN_TIP_{c}", f"IN_F_{c}")
        s.two(C, ref("C"), "100p", FC, x0 + 38, 95, f"IN_F_{c}", "GND")
        s.two(C, ref("C"), "100n film", FCF, x0 + 50, 80, f"IN_F_{c}", f"IN_B_{c}")
        s.two(R, ref("R"), "1M", FR, x0 + 62, 95, f"IN_B_{c}", "VMID")
        s.place(D, ref("D"), "1N4148W", FD, x0 + 75, 85, {"1": "+9VA", "2": f"IN_B_{c}"})
        s.place(D, ref("D"), "1N4148W", FD, x0 + 75, 100, {"1": f"IN_B_{c}", "2": "GND"})
        u = 1 if ch == "L" else 2
        ins = {"3": f"IN_B_{c}", "2": f"BUF_{c}", "1": f"BUF_{c}"} if u == 1 else {"5": f"IN_B_{c}", "6": f"BUF_{c}", "7": f"BUF_{c}"}
        s.place(OPA, "U5", "OPA1678", FOP, x0 + 90, 125, ins, unit=u)
        s.two(R, ref("R"), "100", FR, x0 + 115, 125, f"BUF_{c}", f"PAD_P_{c}")
        # level pad: close exactly one solder jumper
        s.place("Jumper:SolderJumper_2_Bridged", ref("JP"), "0 dB (bridged)", "Jumper:SolderJumper-2_P1.3mm_Bridged_Pad1.0x1.5mm", x0 + 30, 150, {"1": f"PAD_P_{c}", "2": f"PAD_Q_{c}"})
        s.two(R, ref("R"), "22k", FR, x0 + 20, 170, f"PAD_P_{c}", f"PAD_A_{c}")
        s.place(SJ, ref("JP"), "-10 dB", FSJ, x0 + 38, 175, {"1": f"PAD_A_{c}", "2": f"PAD_Q_{c}"})
        s.two(R, ref("R"), "91k", FR, x0 + 20, 195, f"PAD_P_{c}", f"PAD_B_{c}")
        s.place(SJ, ref("JP"), "-20 dB", FSJ, x0 + 38, 200, {"1": f"PAD_B_{c}", "2": f"PAD_Q_{c}"})
        s.place(CP, ref("C"), "4.7u", FCP, x0 + 70, 160, {"1": f"PAD_Q_{c}", "2": f"ADC_IN{c}"})
    opamp_power(s, "U5", "OPA1678", 120, 225)
    # VMID reference (the spec puts this on the power sheet; kept here until that sheet exists)
    s.text("VMID: 9V/2 divider, buffered by a spare op-amp (U7), 47u reservoir behind 47R. Move to the power sheet when that is captured. [verify op-amp stability into 47u]", 215, 215, 1.27)
    s.two(R, ref("R"), "10k", FR, 215, 235, "+9VA", "VMID_REF")
    s.two(R, ref("R"), "10k", FR, 215, 255, "VMID_REF", "GND")
    s.two(C, ref("C"), "10u", FC8, 227, 255, "VMID_REF", "GND")
    s.place(OPA, "U7", "OPA1678", FOP, 255, 245, {"3": "VMID_REF", "2": "VMID_BUF", "1": "VMID_BUF"}, unit=1)
    s.place(OPA, "U7", "OPA1678", FOP, 255, 275, {"5": "VMID", "6": "VMID_SPARE", "7": "VMID_SPARE"}, unit=2)
    s.two(R, ref("R"), "47", FR, 285, 245, "VMID_BUF", "VMID")
    s.place(CP, ref("C"), "47u", "Capacitor_THT:CP_Radial_D6.3mm_P2.50mm", 300, 255, {"1": "VMID", "2": "GND"})
    s.two(C, ref("C"), "100n", FC, 312, 255, "VMID", "GND")
    s.place(OPA, "U7", "OPA1678", FOP, 340, 265, {"8": "+9VA", "4": "GND"}, unit=3)
    return s

# ------------------------------------------------------------------ OUTPUT
def output_sheet():
    s = sheet("output.kicad_sch", "Output: reconstruction filter, buffers, bypass relays, jacks (L and R)")
    s.text("Codec single-ended output is VOUT+ (VOUT- left open, per datasheet). Per channel: 10u coupling, 1k + 2.2n low-pass (about 72 kHz), 100k bias to VMID,\
"
           "op-amp buffer, 47u coupling (keeps the corner low with the 51R shunt), 100k bleed, 470R series. Close the solder jumper for instrument level (about -20 dB with the 51R shunt) [tune].\
"
           "Relay (non-latching DPDT): unpowered = jack connected to the input tip (true bypass); energised = effect output. Second pole unused.\
"
           "One N-FET drives both coils from RELAY_EN, with a gate pull-down (bypass while the MCU boots) and a flyback diode. [verify coil current]", 25, 15, 1.27)
    for ch, x0 in (("L", 30), ("R", 215)):
        c = ch
        s.place(CP, ref("C"), "10u", FCP, x0, 75, {"1": f"OUT_A_{c}", "2": f"DAC_OUT{c}_P"})
        s.two(R, ref("R"), "1k", FR, x0 + 20, 75, f"OUT_A_{c}", f"OUT_B_{c}")
        s.two(C, ref("C"), "2.2n", FC, x0 + 32, 90, f"OUT_B_{c}", "GND")
        s.two(R, ref("R"), "100k", FR, x0 + 44, 60, "VMID", f"OUT_B_{c}")
        u = 1 if ch == "L" else 2
        ins = {"3": f"OUT_B_{c}", "2": f"OBUF_{c}", "1": f"OBUF_{c}"} if u == 1 else {"5": f"OUT_B_{c}", "6": f"OBUF_{c}", "7": f"OBUF_{c}"}
        s.place(OPA, "U6", "OPA1678", FOP, x0 + 65, 85, ins, unit=u)
        s.place(CP, ref("C"), "47u", FCP, x0 + 90, 75, {"1": f"OBUF_{c}", "2": f"OUT_C_{c}"})
        s.two(R, ref("R"), "100k", FR, x0 + 102, 95, f"OUT_C_{c}", "GND")
        s.two(R, ref("R"), "470", FR, x0 + 115, 75, f"OUT_C_{c}", f"OUT_D_{c}")
        s.two(R, ref("R"), "51", FR, x0 + 128, 95, f"OUT_D_{c}", f"OUT_E_{c}")
        s.place(SJ, ref("JP"), "-20 dB", FSJ, x0 + 128, 115, {"1": f"OUT_E_{c}", "2": "GND"})
        k = "K1" if ch == "L" else "K2"
        s.place("Relay:Relay_DPDT", k, "DPDT 5V", "Relay_THT:Relay_DPDT_Finder_30.22", x0 + 60, 160,
                {"A1": "+5V", "A2": "RELAY_DRV", "11": f"OUT_JACK_{c}", "14": f"OUT_D_{c}", "12": f"IN_TIP_{c}"}, nc=("21", "22", "24"))
        jr = "J6" if ch == "L" else "J7"
        nets = {"S": "GND", "T": f"OUT_JACK_{c}"}
        nc = ["SN", "TN"]
        if ch == "R":
            nets["SN"] = "DET_OUTR"; nc = ["TN"]
        else:
            nc = ["SN", "TN"]
        s.place(JACK, jr, f"OUT {c}", FJACK, x0 + 60, 215, nets, nc=nc)
    opamp_power(s, "U6", "OPA1678", 120, 255)
    s.place("Transistor_FET:BSS138", "Q1", "BSS138", "Package_TO_SOT_SMD:SOT-23", 330, 160,
            {"1": "RELAY_EN", "3": "RELAY_DRV", "2": "GND"})
    s.two(R, ref("R"), "100k", FR, 315, 175, "RELAY_EN", "GND")
    s.place(D, ref("D"), "1N4148W", FD, 345, 140, {"1": "+5V", "2": "RELAY_DRV"})
    s.text("Relay driver", 305, 130, 1.27)
    return s

# ------------------------------------------------------------------ POWER
def power():
    s = sheet("power.kicad_sch", "Power: 9 V input, 5 V buck, 3.3 V LDO, filtered analog rails, USB OR-ing")
    s.text("9 V DC (centre-negative: tip = GND, sleeve = +9 V) -> 1 A-hold polyfuse -> P-FET reverse-polarity protection -> 12 V TVS -> +9V_IN.\n"
           "+9V_IN -> AP63205 buck (fixed 5 V, 2 A, 3.8-32 V in; L 4.7u, 10u in, 2x22u out, 100n boot: the datasheet's recommended set for 5 V) -> +5V_BUCK.\n"
           "+5V = OR of +5V_BUCK and USB VBUS through two Schottkys (no back-feed). Each drop is about 0.3-0.4 V, so the +5V rail is about 4.6 V\n"
           "[verify: USB-only operation can fall below the codec's 4.5 V minimum]. +3V3D from an AP2112K-3.3 (datasheet: 600 mA min, 2.5-6 V in, 1u X7R in/out) [verify against WiFi peaks].\n"
           "Analog rails are ferrite-filtered branches: +9VA (op-amps), +5VA (codec VCC), +3V3A (ADS1115, pots). A dedicated low-noise LDO can replace a ferrite later.\n"
           "Rail sequencing and a power-good signal are not implemented.", 25, 15, 1.27)
    # --- input
    s.place("Connector:Barrel_Jack", "J8", "DC 9V centre-neg", "Connector_BarrelJack:BarrelJack_Horizontal", 40, 80,
            {"1": "GND", "2": "+9V_RAW"})
    s.two("Device:Polyfuse", "F1", "1A hold", "Fuse:Fuse_1206_3216Metric", 70, 70, "+9V_RAW", "+9V_F")
    s.place("Transistor_FET:AO3401A", "Q2", "AO3401A", "Package_TO_SOT_SMD:SOT-23", 100, 80,
            {"1": "Q2_G", "3": "+9V_F", "2": "+9V_IN"})
    s.two(R, ref("R"), "100k", FR, 85, 100, "Q2_G", "GND")
    s.place("Device:D_Zener", ref("D"), "10V", "Diode_SMD:D_SOD-123", 115, 100, {"1": "+9V_IN", "2": "Q2_G"})
    s.text("P-FET in the positive line: drain on the input side, source toward the load, gate to GND. Wrong polarity blocks it (body diode reversed).\n"
           "10 V zener limits gate-source (the AO3401A is rated +/-12 V) [verify].", 55, 112, 1.27)
    s.place("Diode:SMAJ12A", ref("D"), "SMAJ12A", "Diode_SMD:D_SMA", 130, 100, {"1": "+9V_IN", "2": "GND"})
    s.place(CP, ref("C"), "100u 25V", "Capacitor_THT:CP_Radial_D8.0mm_P3.50mm", 145, 100, {"1": "+9V_IN", "2": "GND"})
    # --- buck
    s.place("Regulator_Switching:AP63205WU", "U8", "AP63205WU", "Package_TO_SOT_SMD:TSOT-23-6", 200, 80,
            {"3": "+9V_IN", "2": "+9V_IN", "4": "GND", "5": "BUCK_SW", "6": "BUCK_BST", "1": "+5V_BUCK"})
    s.two(C, ref("C"), "10u 25V", "Capacitor_SMD:C_1206_3216Metric", 175, 100, "+9V_IN", "GND")
    s.two(C, ref("C"), "100n", FC, 187, 100, "+9V_IN", "GND")
    s.two(C, ref("C"), "100n", FC, 225, 60, "BUCK_BST", "BUCK_SW")
    s.two("Device:L", "L1", "4.7u 2A+", "Inductor_SMD:L_Taiyo-Yuden_NR-60xx", 245, 60, "BUCK_SW", "+5V_BUCK")
    s.two(C, ref("C"), "22u", "Capacitor_SMD:C_1206_3216Metric", 262, 100, "+5V_BUCK", "GND")
    s.two(C, ref("C"), "22u", "Capacitor_SMD:C_1206_3216Metric", 275, 100, "+5V_BUCK", "GND")
    s.text("AP63205: EN tied to VIN (automatic start), FB to the output (fixed-output part). Inductor DC rating at least 35 % above the load (datasheet).", 170, 120, 1.27)
    # --- 5 V OR
    s.place("Device:D_Schottky", ref("D"), "SS14", "Diode_SMD:D_SMA", 300, 70, {"2": "+5V_BUCK", "1": "+5V"})
    s.place("Device:D_Schottky", ref("D"), "SS14", "Diode_SMD:D_SMA", 300, 90, {"2": "VBUS", "1": "+5V"})
    s.place(CP, ref("C"), "100u", "Capacitor_THT:CP_Radial_D6.3mm_P2.50mm", 320, 100, {"1": "+5V", "2": "GND"})
    s.two(C, ref("C"), "100n", FC, 332, 100, "+5V", "GND")
    # --- 3V3 digital
    s.place("Regulator_Linear:AP2112K-3.3", "U9", "AP2112K-3.3", "Package_TO_SOT_SMD:SOT-23-5", 60, 190,
            {"1": "+5V", "3": "+5V", "2": "GND", "5": "+3V3D"}, nc=("4",))
    s.two(C, ref("C"), "1u", FC, 35, 205, "+5V", "GND")
    s.two(C, ref("C"), "1u", FC, 95, 205, "+3V3D", "GND")
    s.text("+3V3D: EN tied to VIN. 1u ceramics at the LDO; 220u bulk and decoupling sit on the MCU sheet.", 25, 175, 1.27)
    # --- analog filtered rails
    for i, (src, dst, bulk, label) in enumerate((("+9V_IN", "+9VA", "100u", "op-amp rail"), ("+5V", "+5VA", "10u", "codec VCC"), ("+3V3D", "+3V3A", "10u", "ADS1115 and pots"))):
        x = 150 + i * 55
        s.two("Device:FerriteBead", ref("FB"), "600R@100MHz 1A", "Inductor_SMD:L_0805_2012Metric", x, 190, src, dst)
        if bulk == "100u":
            s.place(CP, ref("C"), "100u 16V", "Capacitor_THT:CP_Radial_D6.3mm_P2.50mm", x + 15, 205, {"1": dst, "2": "GND"})
        else:
            s.two(C, ref("C"), "10u", FC8, x + 15, 205, dst, "GND")
        s.two(C, ref("C"), "100n", FC, x + 27, 205, dst, "GND")
        s.text(label, x - 5, 170, 1.27)
    # --- rails driven by a passive path get a power flag
    for i, net in enumerate(("GND", "+9V_IN", "+5V", "+5VA", "+9VA", "+3V3A", "VBUS")):
        x, y = 40.64 + i * 30.48, 259.08
        s._symbol("power:PWR_FLAG", f"#FLG0{i + 1}", "PWR_FLAG", "", x, y, power=True)
        s.label(net, x, y, 90)
    s.text("Power flags: these nets are fed through passive parts (ferrites, diodes, FET, jack), so ERC needs them marked as driven.", 25, 245, 1.27)
    return s

def main():
    os.makedirs(OUT, exist_ok=True)
    sheets = [("Power", power()), ("MCU", mcu()), ("Codec", codec()), ("Input", input_sheet()), ("Output", output_sheet()), ("Controls", controls())]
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
