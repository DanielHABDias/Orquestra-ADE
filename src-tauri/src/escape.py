"""Prints one line when Esc is pressed twice within a second. No other key is looked at."""
import ctypes
import os
import sys
import time

x11 = ctypes.CDLL("libX11.so.6")
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
x11.XQueryKeymap.argtypes = [ctypes.c_void_p, ctypes.c_char * 32]
display = x11.XOpenDisplay(None)
if not display:
    sys.exit(1)
code = x11.XKeysymToKeycode(display, 0xFF1B) & 0xFF
keys, was, last = (ctypes.c_char * 32)(), False, 0.0
owner = os.getppid()
while os.getppid() == owner:
    x11.XQueryKeymap(display, keys)
    down = bool(keys.raw[code // 8] >> (code % 8) & 1)
    if down and not was:
        now = time.monotonic()
        if now - last < 1:
            print("stop", flush=True)
            now = 0.0
        last = now
    was = down
    time.sleep(0.03)
