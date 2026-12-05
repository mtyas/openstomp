"""Minimal ctypes wrapper around the ngspice shared library that ships with KiCad.

Usage:
    sp = NgSpice()
    sp.load(netlist_text)          # full circuit text, ending with .end
    sp.cmd("op")                   # any ngspice command
    v = sp.vec("v(out)")           # numpy array (real or complex)
Set NGSPICE_DLL to use a different library (for example on Linux: libngspice.so).
"""
import ctypes, os, sys
import numpy as np

KICAD = os.environ.get("KICAD_DIR", r"C:\Program Files\KiCad\9.0")


class _VecInfo(ctypes.Structure):
    pass


class _Complex(ctypes.Structure):
    _fields_ = [("re", ctypes.c_double), ("im", ctypes.c_double)]


_VecInfo._fields_ = [
    ("name", ctypes.c_char_p), ("type", ctypes.c_int), ("flags", ctypes.c_short),
    ("realdata", ctypes.POINTER(ctypes.c_double)), ("compdata", ctypes.POINTER(_Complex)),
    ("length", ctypes.c_int),
]

_SEND_CHAR = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_void_p)
_SEND_STAT = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_void_p)
_EXIT = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_int, ctypes.c_bool, ctypes.c_bool, ctypes.c_int, ctypes.c_void_p)
_SEND_DATA = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_void_p)
_SEND_INIT = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p)
_BG = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_bool, ctypes.c_int, ctypes.c_void_p)


class NgSpice:
    def __init__(self):
        dll = os.environ.get("NGSPICE_DLL") or os.path.join(KICAD, "bin", "ngspice.dll")
        if hasattr(os, "add_dll_directory") and os.path.isdir(os.path.dirname(dll)):
            os.add_dll_directory(os.path.dirname(dll))
        self.lib = ctypes.CDLL(dll)
        self.out = []
        self._cb = (
            _SEND_CHAR(self._on_char), _SEND_STAT(lambda s, i, u: 0), _EXIT(lambda a, b, c, d, e: 0),
            _SEND_DATA(lambda a, b, c, d: 0), _SEND_INIT(lambda a, b, c: 0), _BG(lambda a, b, c: 0),
        )
        self.lib.ngSpice_Init(*self._cb, None)
        self.lib.ngGet_Vec_Info.restype = ctypes.POINTER(_VecInfo)
        self.lib.ngSpice_CurPlot.restype = ctypes.c_char_p
        self.lib.ngSpice_AllVecs.restype = ctypes.POINTER(ctypes.c_char_p)

    def _on_char(self, s, i, u):
        self.out.append(s.decode(errors="replace"))
        return 0

    def cmd(self, c):
        self.out = []
        self.lib.ngSpice_Command(c.encode())
        return "\n".join(self.out)

    def load(self, text):
        self.cmd("destroy all")
        lines = [l.encode() for l in text.strip().splitlines()]
        arr = (ctypes.c_char_p * (len(lines) + 1))(*lines, None)
        self.out = []
        self.lib.ngSpice_Circ(arr)
        errs = [o for o in self.out if "rror" in o]
        if errs:
            raise RuntimeError("ngspice netlist error:\n" + "\n".join(errs[:10]))

    def plot(self):
        return self.lib.ngSpice_CurPlot().decode()

    def vec(self, name):
        p = self.lib.ngGet_Vec_Info(name.encode())
        if not p:
            raise KeyError(f"no vector {name!r} in plot {self.plot()}")
        v = p.contents
        n = v.length
        if v.realdata:
            return np.ctypeslib.as_array(v.realdata, shape=(n,)).copy()
        c = np.ctypeslib.as_array(ctypes.cast(v.compdata, ctypes.POINTER(ctypes.c_double)), shape=(2 * n,)).copy()
        return c[0::2] + 1j * c[1::2]

    def vecs(self):
        p = self.lib.ngSpice_AllVecs(self.plot().encode())
        out, i = [], 0
        while p and p[i]:
            out.append(p[i].decode()); i += 1
        return out
