"""Linux window bridge. One JSON request per line, one JSON answer per line.

Reads control names and acts on them through AT-SPI, so the pointer stays put. Windows without
names are handled by sight: a picture of that one window, then a click at a point of the picture.
Behaviour inspired by OpenUltron's Pilot (Apache-2.0). Password fields are never read or written.
"""
import base64
import ctypes
import json
import os
import re
import sys
import time
import warnings

warnings.filterwarnings("ignore")
import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

Atspi.init()
if os.environ.get("XDG_SESSION_TYPE") == "x11":
    gi.require_version("Wnck", "3.0")
    gi.require_version("Gdk", "3.0")
    gi.require_version("GdkX11", "3.0")
    from gi.repository import Gdk, GdkPixbuf, GdkX11, GLib, Wnck
else:
    Wnck = None
ACTIONABLE = {"push button", "button", "toggle button", "check box", "radio button", "menu item", "check menu item",
              "radio menu item", "menu", "link", "page tab", "list item", "combo box", "entry", "text", "spin button",
              "slider", "switch", "table cell", "tree item", "icon", "password text", "document web", "paragraph"}
SKIP = {"gnome-shell", "orquestra-ade", "orquestra ade", "mutter-x11-frames", "ibus-x11", "update-notifier"}
SEARCH = re.compile(r"pesquis|busca|procur|localizar|endereço|filtr|search|address|find|filter|url", re.I)
PLAIN = re.compile(r"calculator|calculadora|text-editor|texteditor|editor de texto|gedit", re.I)
elements = {}
view = {}


class Hand:
    """Keyboard and mouse through XTest. Letters missing from the layout borrow an unused key."""

    def __init__(self):
        self.x, self.t = ctypes.CDLL("libX11.so.6"), ctypes.CDLL("libXtst.so.6")
        x, void, ulong = self.x, ctypes.c_void_p, ctypes.c_ulong
        x.XOpenDisplay.restype = void
        x.XKeysymToKeycode.argtypes = [void, ulong]
        x.XkbKeycodeToKeysym.argtypes = [void, ctypes.c_uint, ctypes.c_int, ctypes.c_int]
        x.XkbKeycodeToKeysym.restype = ulong
        x.XGetKeyboardMapping.argtypes = [void, ctypes.c_uint, ctypes.c_int, ctypes.POINTER(ctypes.c_int)]
        x.XGetKeyboardMapping.restype = ctypes.POINTER(ulong)
        x.XChangeKeyboardMapping.argtypes = [void, ctypes.c_int, ctypes.c_int, ctypes.POINTER(ulong), ctypes.c_int]
        x.XDisplayKeycodes.argtypes = [void, ctypes.POINTER(ctypes.c_int), ctypes.POINTER(ctypes.c_int)]
        x.XSync.argtypes = [void, ctypes.c_int]
        x.XFree.argtypes = [void]
        self.t.XTestFakeKeyEvent.argtypes = [void, ctypes.c_uint, ctypes.c_int, ulong]
        self.t.XTestFakeButtonEvent.argtypes = [void, ctypes.c_uint, ctypes.c_int, ulong]
        self.t.XTestFakeMotionEvent.argtypes = [void, ctypes.c_int, ctypes.c_int, ctypes.c_int, ulong]
        self.d = x.XOpenDisplay(None)
        if not self.d:
            raise ValueError("Teclado e mouse precisam de uma sessão X11.")
        low, high, self.per = ctypes.c_int(), ctypes.c_int(), ctypes.c_int()
        x.XDisplayKeycodes(self.d, ctypes.byref(low), ctypes.byref(high))
        x.XkbGetIndicatorState.argtypes = [void, ctypes.c_uint, ctypes.POINTER(ctypes.c_uint)]
        self.spare = []
        self.lent = {}
        for code in range(high.value, low.value - 1, -1):
            row = x.XGetKeyboardMapping(self.d, code, 1, ctypes.byref(self.per))
            free = not any(row[i] for i in range(self.per.value))
            x.XFree(row)
            if free and len(self.spare) < 8:
                self.spare.append(code)

    def sync(self, pause=0.008):
        self.x.XSync(self.d, 0)
        time.sleep(pause)

    def key(self, code, down):
        self.t.XTestFakeKeyEvent(self.d, code, int(down), 0)

    def place(self, symbol):
        code = self.x.XKeysymToKeycode(self.d, symbol)
        level = next((i for i in (0, 1) if code and self.x.XkbKeycodeToKeysym(self.d, code, 0, i) == symbol), None)
        return None if level is None else (code, level)

    def lend(self, symbols):
        """Puts the symbols on unused keys. Programs read the layout late, so callers wait before changing it again."""
        for code, symbol in zip(self.spare, symbols):
            row = (ctypes.c_ulong * self.per.value)(*([symbol, symbol] if symbol else []))
            self.x.XChangeKeyboardMapping(self.d, code, self.per.value, row, 1)
        self.lent = {s: (c, 0) for c, s in zip(self.spare, symbols) if s}
        self.sync(0.06)

    def give_back(self):
        if self.lent:
            time.sleep(0.25)
            self.lend([0] * len(self.lent))

    def tap(self, symbol, held=()):
        spot = self.lent.get(symbol) or self.place(symbol)
        if not spot:
            raise ValueError("Não consegui digitar um dos caracteres.")
        code, level = spot
        held = [*held, *([50] if level and 50 not in held else [])]
        for m in held:
            self.key(m, True)
        self.key(code, True)
        self.key(code, False)
        for m in reversed(held):
            self.key(m, False)
        self.sync()

    def write(self, text):
        symbols = [ord(c) if ord(c) < 0x100 else 0x01000000 | ord(c) for c in text]
        lights = ctypes.c_uint()
        self.x.XkbGetIndicatorState(self.d, 0x100, ctypes.byref(lights))
        caps = lights.value & 1
        if caps:
            self.tap(0xFFE5)
        try:
            while symbols:
                # As many characters as the unused keys can hold at once.
                missing, count = [], 0
                for s in symbols:
                    if s not in missing and not self.place(s):
                        if len(missing) == len(self.spare):
                            break
                        missing.append(s)
                    count += 1
                if not count:
                    raise ValueError("Não consegui digitar um dos caracteres.")
                if missing:
                    self.lend(missing)
                for s in symbols[:count]:
                    self.tap(s)
                symbols = symbols[count:]
                self.give_back()
        finally:
            self.give_back()
            if caps:
                self.tap(0xFFE5)

    def click(self, x, y, button=1, times=1):
        self.t.XTestFakeMotionEvent(self.d, -1, int(x), int(y), 0)
        self.sync(0.03)
        for _ in range(times):
            self.t.XTestFakeButtonEvent(self.d, button, 1, 0)
            self.t.XTestFakeButtonEvent(self.d, button, 0, 0)
            self.sync(0.02)


_hand = None


def hand():
    global _hand
    _hand = _hand or Hand()
    return _hand


class Blind(Exception):
    """The window exists, but tells accessibility nothing."""

    def __init__(self, window):
        super().__init__()
        self.window = window


def call(fn, default=None):
    try:
        value = fn()
        return default if value is None else value
    except Exception:
        return default


def screen():
    if Wnck is None:
        return None
    found = Wnck.Screen.get_default()
    while GLib.MainContext.default().iteration(False):
        pass
    found.force_update()
    return found


def title(w):
    return w.get_class_group_name() or w.get_name() or "Aplicativo"


def stack():
    """Real windows, front to back, without Orquestra's own."""
    found = screen()
    if found is None:
        return []
    return [w for w in reversed(found.get_windows_stacked())
            if w.get_window_type() in (Wnck.WindowType.NORMAL, Wnck.WindowType.DIALOG)
            and title(w).lower() not in SKIP and w.get_pid() != os.getppid()]


def activate(w):
    if w is None:
        raise ValueError("Não encontrei essa janela.")
    end = time.monotonic() + 1.5
    w.activate(GdkX11.x11_get_server_time(Gdk.get_default_root_window()))
    while time.monotonic() < end:
        front = screen().get_active_window()
        if front and front.get_xid() == w.get_xid():
            time.sleep(0.08)
            return
        time.sleep(0.03)
    raise ValueError("O Linux não trouxe a janela para a frente. Clique nela e tente de novo.")


def windows():
    desktop = Atspi.get_desktop(0)
    for i in range(call(desktop.get_child_count, 0)):
        app = call(lambda: desktop.get_child_at_index(i))
        name = call(app.get_name, "") if app else ""
        if not name or name.lower() in SKIP or name.startswith(("gsd-", "ibus", "xdg-", "evolution-")):
            continue
        for j in range(call(app.get_child_count, 0)):
            window = call(lambda: app.get_child_at_index(j))
            if window:
                yield name, window


def active(window):
    return bool(call(lambda: window.get_state_set().contains(Atspi.StateType.ACTIVE), False))


def twin(app, window):
    """The desktop window behind an accessible one."""
    name, pid = call(window.get_name, ""), call(window.get_process_id, 0)
    options = stack()
    return next((w for w in options if w.get_name() == name and pid in (0, w.get_pid())), None) \
        or next((w for w in options if w.get_name() == name), None) \
        or next((w for w in options if pid and w.get_pid() == pid), None)


def choose(target):
    target = (target or "").strip().lower()
    found, real = list(windows()), stack()
    if target:
        found = [w for w in found if target in w[0].lower() or target in call(w[1].get_name, "").lower()]
        real = [w for w in real if target in title(w).lower() or target in w.get_name().lower()]
    elif real:
        front = next((w for w in real if not w.is_minimized()), real[0])
        found = [w for w in found if call(w[1].get_name, "") == front.get_name()]
        real = [front]
    found.sort(key=lambda w: not active(w[1]))
    if found:
        return found[0]
    if real:
        raise Blind(real[0])
    raise ValueError("Janela não encontrada. Abra o aplicativo e tente de novo.")


def pick(target):
    """(name, accessible window or None, desktop window or None)."""
    try:
        app, window = choose(target)
        return app, window, twin(app, window)
    except Blind as blind:
        return title(blind.window), None, blind.window


def focused(window):
    if window is None:
        return None
    pending, seen, deadline = [window], 0, time.monotonic() + 1.5
    while pending and seen < 3000 and time.monotonic() < deadline:
        item = pending.pop()
        seen += 1
        states = call(item.get_state_set)
        if states is None:
            continue
        if item is not window and states.contains(Atspi.StateType.FOCUSED):
            return item
        if item is not window and not states.contains(Atspi.StateType.SHOWING):
            continue
        for i in reversed(range(min(call(item.get_child_count, 0), 150))):
            child = call(lambda: item.get_child_at_index(i))
            if child:
                pending.append(child)
    return None


def plain_enter(app, window):
    """True only where Enter clearly sends nothing: search boxes, calculators and text editors."""
    if PLAIN.search(app):
        return True
    item = focused(window)
    return item is not None and call(item.get_role_name, "") in {"entry", "text", "combo box"} \
        and bool(SEARCH.search(call(item.get_name, "") or ""))


def value_of(item, role):
    if role == "password text":
        return ""
    text = call(item.get_text_iface)
    if text is None:
        return ""
    count = min(call(lambda: Atspi.Text.get_character_count(text), 0), 400)
    return call(lambda: Atspi.Text.get_text(text, 0, count), "") or ""


def snapshot(target):
    try:
        app, window = choose(target)
    except Blind as blind:
        elements.clear()
        return {"app": title(blind.window), "window": blind.window.get_name(),
                "text": "Esta janela não informa os controles. Use look_window para ver e click_point para clicar."}
    elements.clear()
    lines, seen, deadline = [], 0, time.monotonic() + 5
    stack = [(window, "")]
    while stack and len(lines) < 140 and seen < 4000 and time.monotonic() < deadline:
        item, parent = stack.pop()
        seen += 1
        role = call(item.get_role_name, "")
        name = " ".join(call(item.get_name, "").split())[:90]
        states = call(item.get_state_set)
        showing = states is None or states.contains(Atspi.StateType.SHOWING)
        if not showing and item is not window:
            continue
        value = " ".join(value_of(item, role).split())[:200]
        editable = bool(states and states.contains(Atspi.StateType.EDITABLE))
        if role in ACTIONABLE and (name or value or editable):
            key = len(elements) + 1
            elements[key] = (item, role, name, app, window)
            line = f"#{key} {role} “{name}”"
            if role == "password text":
                line += " (senha, bloqueado)"
            elif value and value != name:
                line += f" = {value}"
            lines.append(line)
        elif role in {"label", "heading", "static", "status bar", "alert", "notification"} and parent not in ACTIONABLE:
            shown = name or value
            if shown:
                lines.append(f"texto “{shown}”")
        count = min(call(item.get_child_count, 0), 150)
        for i in reversed(range(count)):
            child = call(lambda: item.get_child_at_index(i))
            if child:
                stack.append((child, role))
    if len(elements) < 3:
        lines.append("Poucos controles informados. Se faltar algo, use look_window e click_point.")
    return {"app": app, "window": call(window.get_name, ""), "text": "\n".join(lines)}


def element(key):
    found = elements.get(int(key))
    if not found:
        raise ValueError("Elemento desconhecido. Leia a janela de novo.")
    if call(found[0].get_role_name, "") != found[1] or " ".join(call(found[0].get_name, "").split())[:90] != found[2]:
        raise ValueError("A janela mudou. Leia a janela de novo.")
    return found


def click(key):
    item, role, name, _, _ = element(key)
    if role == "password text":
        raise ValueError("Campos de senha ficam com você.")
    count = call(item.get_n_actions, 0)
    names = [call(lambda: item.get_action_name(i), "").lower() for i in range(count)]
    for wanted in ("click", "press", "activate", "jump", "toggle", "select", "open"):
        if wanted in names:
            if call(lambda: item.do_action(names.index(wanted)), False):
                time.sleep(0.35)
                return {"text": f"Cliquei em {name or role}."}
    if call(lambda: item.grab_focus(), False):
        return {"text": f"Foquei {name or role}. Este controle não aceita clique direto."}
    raise ValueError("Este controle não aceita clique.")


def keyboard(text, app):
    if "\n" in text and not PLAIN.search(app):
        raise ValueError("Escreva uma linha por vez. Aqui, a quebra de linha poderia enviar o texto.")
    for i, line in enumerate(text.split("\n")):
        if i:
            hand().tap(KEYS["enter"])
        if line:
            hand().write(line)
    time.sleep(0.15)


def type_text(key, target, text, replace):
    if key is None:
        app, window, real = pick(target)
        activate(real)
        item = focused(window)
        if item is not None and call(item.get_role_name, "") == "password text":
            raise ValueError("Campos de senha ficam com você.")
        keyboard(text, app)
        return {"text": f"Digitei em {app}."}
    item, role, name, app, window = element(key)
    if role == "password text":
        raise ValueError("Campos de senha ficam com você.")
    editor = call(item.get_editable_text_iface)
    if editor is not None:
        if replace and call(lambda: Atspi.EditableText.set_text_contents(editor, text), False):
            return {"text": f"Escrevi em {name or role}."}
        position = call(lambda: Atspi.Text.get_character_count(item.get_text_iface()), 0)
        if not replace and call(lambda: Atspi.EditableText.insert_text(editor, position, text, len(text.encode())), False):
            return {"text": f"Escrevi em {name or role}."}
    activate(twin(app, window))
    if not call(lambda: item.grab_focus(), False):
        raise ValueError("Este campo não aceitou o foco. Clique nele antes de escrever.")
    time.sleep(0.15)
    if replace:
        combo(["ctrl"], ord("a"))
    keyboard(text, app)
    return {"text": f"Digitei em {name or role}."}


KEYS = {"enter": 0xFF0D, "tab": 0xFF09, "esc": 0xFF1B, "escape": 0xFF1B, "backspace": 0xFF08, "delete": 0xFFFF,
        "up": 0xFF52, "down": 0xFF54, "left": 0xFF51, "right": 0xFF53, "home": 0xFF50, "end": 0xFF57,
        "pageup": 0xFF55, "pagedown": 0xFF56, "space": 0x20, **{f"f{n}": 0xFFBD + n for n in range(1, 13)}}
MODS = {"ctrl": 37, "shift": 50, "alt": 64}


def combo(parts, symbol):
    hand().tap(symbol, [MODS[p] for p in parts])
    time.sleep(0.3)


def press(target, keys):
    app, _, real = pick(target)
    parts = keys.lower().replace(" ", "").split("+")
    key = parts.pop()
    if any(p not in MODS for p in parts) or (key not in KEYS and len(key) != 1):
        raise ValueError("Atalho não reconhecido.")
    activate(real)
    combo(parts, KEYS.get(key) or ord(key))
    return {"text": f"Pressionei {keys} em {app}."}


def shows_password(window):
    pending, seen, deadline = [window], 0, time.monotonic() + 1.5
    while pending and seen < 3000 and time.monotonic() < deadline:
        item = pending.pop()
        seen += 1
        states = call(item.get_state_set)
        if item is not window and (states is None or not states.contains(Atspi.StateType.SHOWING)):
            continue
        if call(item.get_role_name, "") == "password text":
            return True
        for i in range(min(call(item.get_child_count, 0), 150)):
            child = call(lambda: item.get_child_at_index(i))
            if child:
                pending.append(child)
    return False


def look(target):
    app, window, real = pick(target)
    if real is None:
        raise ValueError("Não encontrei essa janela para olhar.")
    if window is not None and shows_password(window):
        raise ValueError("Há um campo de senha nesta janela. Não capturo a imagem dela.")
    activate(real)
    time.sleep(0.2)
    source = GdkX11.X11Window.foreign_new_for_display(Gdk.Display.get_default(), real.get_xid())
    width, height = source.get_width(), source.get_height()
    picture = Gdk.pixbuf_get_from_window(source, 0, 0, width, height)
    if picture is None:
        raise ValueError("Não consegui capturar essa janela.")
    scale = min(1.0, 1400 / max(width, height))
    picture = picture.scale_simple(max(1, int(width * scale)), max(1, int(height * scale)), GdkPixbuf.InterpType.BILINEAR)
    ok, data = picture.save_to_bufferv("jpeg", ["quality"], ["82"])
    if not ok:
        raise ValueError("Não consegui capturar essa janela.")
    _, x, y = source.get_origin()
    view.update(app=app, window=window, real=real, x=x, y=y, scale=scale, size=(picture.get_width(), picture.get_height()))
    return {"app": app, "window": real.get_name(), "image": "data:image/jpeg;base64," + base64.b64encode(data).decode(),
            "text": f"Imagem da janela {app}, {picture.get_width()} por {picture.get_height()} pixels. Use estas coordenadas em click_point."}


def spot(x, y):
    """Screen position of a picture point and what accessibility says is there."""
    if not view:
        raise ValueError("Use look_window antes de clicar por imagem.")
    if not (0 <= x < view["size"][0] and 0 <= y < view["size"][1]):
        raise ValueError("Esse ponto está fora da imagem.")
    px, py = int(view["x"] + x / view["scale"]), int(view["y"] + y / view["scale"])
    item, name, role = view["window"], "", ""
    for _ in range(30):
        part = call(item.get_component_iface) if item is not None else None
        below = call(lambda: Atspi.Component.get_accessible_at_point(part, px, py, Atspi.CoordType.SCREEN)) if part else None
        if below is None or below == item:
            break
        item = below
        role = call(item.get_role_name, "")
        name = " ".join((call(item.get_name, "") or name).split())[:90]
    return px, py, name, role


def point(x, y, double, right):
    px, py, name, role = spot(x, y)
    if role == "password text":
        raise ValueError("Campos de senha ficam com você.")
    activate(view["real"])
    source = GdkX11.X11Window.foreign_new_for_display(Gdk.Display.get_default(), view["real"].get_xid())
    if call(lambda: source.get_origin()[1:], None) != (view["x"], view["y"]):
        raise ValueError("A janela mudou de lugar. Use look_window de novo.")
    hand().click(px, py, 3 if right else 1, 2 if double else 1)
    time.sleep(0.4)
    return {"text": f"Cliquei em {name or 'um ponto da janela'}."}


def scroll(target, direction, amount):
    app, _, real = pick(target)
    activate(real)
    x, y, width, height = real.get_client_window_geometry()
    pointer = Gdk.Display.get_default().get_default_seat().get_pointer()
    _, px, py = pointer.get_position()
    if not (x <= px < x + width and y <= py < y + height):
        px, py = x + width // 2, y + height // 2
    hand().click(px, py, 4 if direction == "up" else 5, max(1, min(int(amount or 5), 30)))
    time.sleep(0.3)
    return {"text": f"Rolei {app} para {'cima' if direction == 'up' else 'baixo'}."}


MOVES = {"next_tab": (["ctrl"], "pagedown"), "previous_tab": (["ctrl"], "pageup"), "back": (["alt"], "left"),
         "forward": (["alt"], "right"), "new_tab": (["ctrl"], "t"), "reload": ([], "f5")}


def navigate(action):
    if action in ("scroll_down", "scroll_up"):
        return scroll("", action[7:], 8)
    if action not in MOVES:
        raise ValueError("Movimento desconhecido.")
    parts, key = MOVES[action]
    return press("", "+".join([*parts, key]))


def close(target):
    if not (target or "").strip():
        raise ValueError("Diga qual aplicativo fechar.")
    app, _, real = pick(target)
    if real is None:
        raise ValueError("Não encontrei essa janela.")
    xid = real.get_xid()
    real.close(GdkX11.x11_get_server_time(Gdk.get_default_root_window()))
    end = time.monotonic() + 3
    while time.monotonic() < end:
        time.sleep(0.1)
        if all(w.get_xid() != xid for w in stack()):
            return {"text": f"Fechei {app}."}
    return {"text": f"Pedi para {app} fechar, mas a janela continua aberta. Pode haver algo para salvar."}


for line in sys.stdin:
    try:
        request = json.loads(line)
        kind = request["do"]
        if kind == "windows":
            real = stack()
            rows = [f"{title(w)} · {w.get_name()}{' (minimizada)' if w.is_minimized() else ''}" for w in real] \
                or sorted({f"{a} · {call(w.get_name, '')}" for a, w in windows()})
            answer = {"text": "Da frente para o fundo:\n" + "\n".join(rows) if rows else "Nenhuma janela aberta."}
        elif kind == "snapshot":
            answer = snapshot(request.get("app"))
        elif kind == "describe":
            _, role, name, app, _ = element(request["id"])
            answer = {"text": name, "role": role, "app": app}
        elif kind == "click":
            answer = click(request["id"])
        elif kind == "type":
            answer = type_text(request.get("id"), request.get("app"), request["text"], bool(request.get("replace", True)))
        elif kind == "press":
            answer = press(request.get("app"), request["keys"])
        elif kind == "resolve":
            app, window, _ = pick(request.get("app"))
            answer = {"text": app, "plain": bool(request.get("enter")) and plain_enter(app, window)}
        elif kind == "spot":
            _, _, name, role = spot(request["x"], request["y"])
            answer = {"text": name, "role": role, "app": view["app"]}
        elif kind == "look":
            answer = look(request.get("app"))
        elif kind == "point":
            answer = point(request["x"], request["y"], bool(request.get("double")), bool(request.get("right")))
        elif kind == "scroll":
            answer = scroll(request.get("app"), request.get("direction"), request.get("amount"))
        elif kind == "navigate":
            answer = navigate(request.get("action"))
        elif kind == "close":
            answer = close(request.get("app"))
        else:
            answer = {"error": "Ação desconhecida."}
    except ValueError as error:
        answer = {"error": str(error)}
    except Exception:
        answer = {"error": "O aplicativo não respondeu à acessibilidade."}
    print(json.dumps(answer, ensure_ascii=False), flush=True)
