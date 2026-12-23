#!/usr/bin/env python3
"""Exercise pilot.py alone, on a virtual display: yielding the mouse, the ring and open browser tabs.

It moves the pointer and types, so it refuses to run on display :0 or :1.
"""
import ctypes, http.server, json, os, shutil, subprocess, sys, tempfile, threading, time
from pathlib import Path

if os.environ.get('DISPLAY', '') in ('', ':0', ':1'):
    sys.exit('Use uma tela virtual.')
ROOT = Path(__file__).resolve().parents[1]
x, t = ctypes.CDLL('libX11.so.6'), ctypes.CDLL('libXtst.so.6')
x.XOpenDisplay.restype = ctypes.c_void_p
display = ctypes.c_void_p(x.XOpenDisplay(None))


def move(px, py):
    t.XTestFakeMotionEvent(display, -1, px, py, ctypes.c_ulong(0))
    x.XFlush(display)


class Pilot:
    def __init__(self):
        self.p = subprocess.Popen(['/usr/bin/python3', '-I', '-c', (ROOT / 'src-tauri/src/pilot.py').read_text()], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def __call__(self, do, **args):
        self.p.stdin.write(json.dumps({'do': do, **args}) + '\n')
        self.p.stdin.flush()
        return json.loads(self.p.stdout.readline())


def until(fn, label, limit=20):
    end = time.monotonic() + limit
    while time.monotonic() < end:
        if value := fn():
            return value
        time.sleep(.3)
    raise AssertionError('Timeout: ' + label)


def check(ok, label):
    if not ok:
        raise AssertionError(label)
    print('PASS', label, flush=True)


pilot, programs = Pilot(), []
try:
    move(700, 450)
    programs.append(subprocess.Popen(['gnome-text-editor', '--standalone'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
    until(lambda: 'error' not in pilot('snapshot', app='editor'), 'text editor')
    time.sleep(1)
    start = time.monotonic()
    done = pilot('type', app='editor', text='Mouse parado')
    check('error' not in done and time.monotonic() - start < 3, 'With the mouse at rest, typing goes ahead')

    def nudge():
        time.sleep(1.2)
        for i in range(8):
            move(500 + i * 30, 400)
            time.sleep(.02)

    threading.Thread(target=nudge, daemon=True).start()
    text = 'palavra ' * 400
    stopped = pilot('type', app='editor', text=text)
    check(stopped.get('taken') and 'mouse' in stopped['error'], 'Moving the mouse stops Atlas in the middle of the text')
    seen = pilot('snapshot', app='editor')['text']
    check('palavra' in seen, 'What was typed before stays in the window')
    pilot('look', app='editor')
    grab = subprocess.Popen(['ffmpeg', '-nostdin', '-loglevel', 'error', '-y', '-f', 'x11grab', '-framerate', '30', '-i', os.environ['DISPLAY'], '-t', '2', '-vf', "select='gt(n,3)'", '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], stdout=subprocess.PIPE)
    frames = []
    reader = threading.Thread(target=lambda: frames.append(grab.stdout.read()), daemon=True)
    reader.start()
    time.sleep(.7)
    clicked = pilot('point', x=300, y=200, double=False, right=False)
    reader.join(15)
    size = 1440 * 900 * 3
    near = lambda f: sum(1 for i in range(0, size, 3) if f[i] > 225 and 95 < f[i + 1] < 140 and f[i + 2] < 80)
    orange = max(near(frames[0][k:k + size]) for k in range(0, len(frames[0]) - size + 1, size * 3))
    print('     ', 'ring pixels', orange, clicked, flush=True)
    check('error' not in clicked and orange > 50, 'A ring shows where Atlas clicks, and the click passes through it')
    browser = shutil.which('brave-browser') or shutil.which('google-chrome') or shutil.which('chromium')
    if browser and '--tabs' in sys.argv:
        class Page(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                self.send_response(200)
                self.send_header('Content-Type', 'text/html; charset=utf-8')
                self.end_headers()
                self.wfile.write(f'<title>{self.path[1:]}</title><p>{self.path}'.encode())

            def log_message(self, *_):
                pass

        server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Page)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
            programs.append(subprocess.Popen([browser, f'--user-data-dir={profile}', '--no-first-run', '--no-default-browser-check', '--disable-sync', '--disable-background-networking', '--disable-component-update', *[f'http://127.0.0.1:{server.server_port}/{n}' for n in ('Receitas', 'YouTube', 'Agenda')]], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True))
            title = lambda: subprocess.run(['xwininfo', '-root', '-tree'], capture_output=True, text=True).stdout
            until(lambda: any(n in title() for n in ('Receitas', 'YouTube', 'Agenda')), 'browser', 30)
            time.sleep(3)
            for name in ('youtube.com', 'receitas'):
                answer = pilot('tab', site=name)
                print('     ', name, answer, flush=True)
                check('error' not in answer, f'Goes to the open tab: {name}')
            check('error' in pilot('tab', site='inexistente'), 'A tab that is not open is reported')
            programs[-1].terminate()
            time.sleep(2)
finally:
    pilot.p.kill()
    for p in programs:
        p.terminate()
