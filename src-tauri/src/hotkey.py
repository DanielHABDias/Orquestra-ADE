"""Holds one global shortcut, Ctrl+Alt+A, and prints a line when it is pressed. Sees no other key."""
import ctypes
import os
import select
import sys

SYMBOL, CTRL_ALT = 0x61, 4 | 8
x11 = ctypes.CDLL("libX11.so.6")
void, ulong = ctypes.c_void_p, ctypes.c_ulong
x11.XOpenDisplay.restype = void
x11.XDefaultRootWindow.argtypes, x11.XDefaultRootWindow.restype = [void], ulong
x11.XKeysymToKeycode.argtypes = [void, ulong]
x11.XGrabKey.argtypes = [void, ctypes.c_int, ctypes.c_uint, ulong, ctypes.c_int, ctypes.c_int, ctypes.c_int]
x11.XNextEvent.argtypes = [void, void]
x11.XSync.argtypes = [void, ctypes.c_int]
x11.XPending.argtypes = x11.XConnectionNumber.argtypes = [void]
display = x11.XOpenDisplay(None)
if not display:
    sys.exit(1)
root = x11.XDefaultRootWindow(display)
code = x11.XKeysymToKeycode(display, SYMBOL) & 0xFF
# Caps Lock and Num Lock count as modifiers. If another program owns the shortcut, X11 ends this one.
for lights in (0, 2, 16, 18):
    x11.XGrabKey(display, code, CTRL_ALT | lights, root, 1, 1, 1)
x11.XSync(display, 0)
event, owner = (ctypes.c_long * 24)(), os.getppid()
while os.getppid() == owner:
    if not x11.XPending(display):
        select.select([x11.XConnectionNumber(display)], [], [], 1)
        continue
    x11.XNextEvent(display, event)
    if event[0] & 0xFFFFFFFF == 2:
        print("ask", flush=True)
