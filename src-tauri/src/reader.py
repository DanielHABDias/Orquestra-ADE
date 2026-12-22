"""Ephemeral WebKit reader. Only inert escaped text and one local ATK action."""
import html
import json
import sys
import gi

gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
gi.require_version("Atk", "1.0")
from gi.repository import Atk, GLib, Gtk, WebKit2

page = json.loads(sys.stdin.buffer.readline(600000))
window = Gtk.Window(title="Atlas · Leitor " + page["id"])
window.set_default_size(760, 580)
window.connect("destroy", lambda *_: Gtk.main_quit())
layout = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
layout.set_border_width(14)
window.add(layout)
header = Gtk.Label(label=page["url"])
header.set_line_wrap(True)
layout.pack_start(header, False, False, 0)
button = Gtk.Button(label="Ampliar texto")
layout.pack_start(button, False, False, 0)
view = WebKit2.WebView.new_with_context(WebKit2.WebContext.new_ephemeral())
view.get_settings().set_enable_javascript(False)
view.get_settings().set_auto_load_images(False)
view.set_editable(False)
layout.pack_start(view, True, True, 0)
button.connect("clicked", lambda *_: view.set_zoom_level(min(2.0, view.get_zoom_level() + 0.25)))

def loaded(_, event):
    if event != WebKit2.LoadEvent.FINISHED:
        return
    xid = 0
    if page["x11"]:
        gi.require_version("GdkX11", "3.0")
        from gi.repository import GdkX11
        xid = window.get_window().get_xid()
    print("READY", xid, flush=True)

def receive(_, condition):
    if condition & (GLib.IO_HUP | GLib.IO_ERR):
        Gtk.main_quit()
        return False
    command = sys.stdin.buffer.readline(80)
    if command != b"zoom\n":
        Gtk.main_quit()
        return False
    before = view.get_zoom_level()
    control = button.get_accessible()
    # Never consult the globally focused object, window, mouse or keyboard.
    if (before >= 2 or not window.get_visible() or button.get_toplevel() != window
            or not isinstance(control, Atk.Action) or control.get_role() != Atk.Role.PUSH_BUTTON
            or control.get_n_actions() != 1 or not control.do_action(0)):
        print("BLOCKED", flush=True)
    else:
        def verify():
            print("ZOOM" if view.get_zoom_level() > before else "BLOCKED", flush=True)
            return False
        GLib.timeout_add(350, verify)
    return True

GLib.io_add_watch(sys.stdin.fileno(), GLib.IO_IN | GLib.IO_HUP | GLib.IO_ERR, receive)
view.connect("load-changed", loaded)
window.show_all()
view.load_html("""<!doctype html><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<style>body{padding:1em 2em;font:18px/1.55 sans-serif;white-space:pre-wrap;overflow-wrap:anywhere}</style><body>"""
               + html.escape(page["text"]) + "</body>", None)
Gtk.main()

