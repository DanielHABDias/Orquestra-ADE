"""Linux accessibility bridge. One JSON request per line, one JSON answer per line.

Reads control names and acts on them through AT-SPI, so the pointer never moves.
Behaviour inspired by OpenUltron's Pilot (Apache-2.0). Password fields are never read or written.
"""
import json
import sys
import time
import warnings

warnings.filterwarnings("ignore")
import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

Atspi.init()
ACTIONABLE = {"push button", "button", "toggle button", "check box", "radio button", "menu item", "check menu item",
              "radio menu item", "menu", "link", "page tab", "list item", "combo box", "entry", "text", "spin button",
              "slider", "switch", "table cell", "tree item", "icon", "password text", "document web", "paragraph"}
SKIP = {"gnome-shell", "orquestra-ade", "orquestra ade", "mutter-x11-frames", "ibus-x11", "update-notifier"}
elements = {}


def call(fn, default=None):
    try:
        value = fn()
        return default if value is None else value
    except Exception:
        return default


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


def choose(target):
    target = (target or "").strip().lower()
    found = list(windows())
    if target:
        found = [w for w in found if target in w[0].lower() or target in call(w[1].get_name, "").lower()]
    found.sort(key=lambda w: not active(w[1]))
    if not found:
        raise ValueError("Janela não encontrada. Abra o aplicativo e tente de novo.")
    return found[0]


def value_of(item, role):
    if role == "password text":
        return ""
    text = call(item.get_text_iface)
    if text is None:
        return ""
    count = min(call(lambda: Atspi.Text.get_character_count(text), 0), 400)
    return call(lambda: Atspi.Text.get_text(text, 0, count), "") or ""


def snapshot(target):
    app, window = choose(target)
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


def type_text(key, text, replace):
    item, role, name, _, window = element(key)
    if role == "password text":
        raise ValueError("Campos de senha ficam com você.")
    editor = call(item.get_editable_text_iface)
    if editor is not None:
        if replace and call(lambda: Atspi.EditableText.set_text_contents(editor, text), False):
            return {"text": f"Escrevi em {name or role}."}
        position = call(lambda: Atspi.Text.get_character_count(item.get_text_iface()), 0)
        if call(lambda: Atspi.EditableText.insert_text(editor, position, text, len(text.encode())), False):
            return {"text": f"Escrevi em {name or role}."}
    call(lambda: item.grab_focus())
    time.sleep(0.15)
    if not active(window):
        raise ValueError("A janela não está em foco. Clique nela e tente de novo.")
    Atspi.generate_keyboard_event(0, text, Atspi.KeySynthType.STRING)
    return {"text": f"Digitei em {name or role}."}


KEYS = {"enter": 0xFF0D, "tab": 0xFF09, "esc": 0xFF1B, "escape": 0xFF1B, "backspace": 0xFF08, "delete": 0xFFFF,
        "up": 0xFF52, "down": 0xFF54, "left": 0xFF51, "right": 0xFF53, "home": 0xFF50, "end": 0xFF57,
        "pageup": 0xFF55, "pagedown": 0xFF56, "space": 0x20, "f5": 0xFFC2}
MODS = {"ctrl": 37, "shift": 50, "alt": 64}


def press(target, combo):
    _, window = choose(target)
    if not active(window):
        raise ValueError("A janela não está em foco. Clique nela e tente de novo.")
    parts = combo.lower().replace(" ", "").split("+")
    key = parts.pop()
    if any(p not in MODS for p in parts) or (key not in KEYS and len(key) != 1):
        raise ValueError("Atalho não reconhecido.")
    symbol = KEYS.get(key, ord(key) if len(key) == 1 else 0)
    for p in parts:
        Atspi.generate_keyboard_event(MODS[p], None, Atspi.KeySynthType.PRESS)
    try:
        Atspi.generate_keyboard_event(symbol, None, Atspi.KeySynthType.SYM)
    finally:
        for p in reversed(parts):
            Atspi.generate_keyboard_event(MODS[p], None, Atspi.KeySynthType.RELEASE)
    time.sleep(0.3)
    return {"text": f"Pressionei {combo}."}


for line in sys.stdin:
    try:
        request = json.loads(line)
        kind = request["do"]
        if kind == "windows":
            rows = sorted({f"{'* ' if active(w) else ''}{a} · {call(w.get_name, '')}" for a, w in windows()})
            answer = {"text": "\n".join(rows) or "Nenhuma janela acessível."}
        elif kind == "snapshot":
            answer = snapshot(request.get("app"))
        elif kind == "describe":
            _, role, name, app, _ = element(request["id"])
            answer = {"text": name, "role": role, "app": app}
        elif kind == "click":
            answer = click(request["id"])
        elif kind == "type":
            answer = type_text(request["id"], request["text"], bool(request.get("replace", True)))
        elif kind == "press":
            answer = press(request.get("app"), request["keys"])
        else:
            answer = {"error": "Ação desconhecida."}
    except ValueError as error:
        answer = {"error": str(error)}
    except Exception:
        answer = {"error": "O aplicativo não respondeu à acessibilidade."}
    print(json.dumps(answer, ensure_ascii=False), flush=True)
