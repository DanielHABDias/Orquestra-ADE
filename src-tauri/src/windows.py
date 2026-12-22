"""Wnck only. Never inspect titles, entry fields or the global input stream."""
import os
import sys
import time
import gi

if os.environ.get("XDG_SESSION_TYPE") != "x11":
    sys.exit(1)
gi.require_version("Wnck", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("GdkX11", "3.0")
from gi.repository import Gdk, GdkX11, Wnck, GLib

screen = Wnck.Screen.get_default()
screen.force_update()
windows = {w.get_xid(): w for w in screen.get_windows()
           if w.get_window_type() == Wnck.WindowType.NORMAL and not w.is_skip_tasklist()}
action, target, expected = sys.argv[1:]

def identity(w):
    name = w.get_class_group_name() or "Aplicativo"
    label = ''.join(c for c in name[:60] if c.isalnum() or c in ' ._-')
    return f"{w.get_xid()} · {label} · PID {w.get_pid()}"

if action == "listar":
    for window in windows.values():
        print(identity(window))
    sys.exit(0)
window = windows.get(int(target))
if window is None or window.get_pid() <= 0:
    sys.exit(1)
if action == "identificar":
    print(identity(window))
    sys.exit(0)
if identity(window) != expected:
    sys.exit(1)
timestamp = GdkX11.x11_get_server_time(Gdk.get_default_root_window())
if action == "maximize":
    window.maximize()
elif action == "minimize":
    window.minimize()
elif action == "restaure":
    window.unmaximize()
    window.unminimize(timestamp)
elif action == "foque":
    window.activate(timestamp)
else:
    sys.exit(1)
Gdk.Display.get_default().sync()
if action == "foque":
    end = time.monotonic() + 1.5
    while time.monotonic() < end:
        GLib.MainContext.default().iteration(False)
        screen.force_update()
        active = screen.get_active_window()
        if active and identity(active) == expected:
            print("Foco confirmado ·", expected)
            sys.exit(0)
        time.sleep(.025)
    sys.exit(1)
print("Pedido enviado ao Linux ·", action, target)

