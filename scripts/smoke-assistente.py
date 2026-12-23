#!/usr/bin/env python3
"""Exercise assistant mode, subagents, skills and routines in the real window.

Uses a temporary database and a local stand-in for NVIDIA. With --calculator,
the stand-in decides the steps and Atlas really operates the Calculator.
"""
import argparse, base64, ctypes, json, os, re, sqlite3, struct, subprocess, tempfile, time, urllib.error, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from queue import Empty, Queue
from threading import Thread
import socket

ROOT = Path(__file__).resolve().parents[1]
MODEL = 'nvidia/nemotron-3.5-super-vl-120b-a12b'


def port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def wait(fn, label, timeout=30):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        try:
            if value := fn():
                return value
        except (OSError, urllib.error.URLError):
            pass
        time.sleep(.1)
    raise AssertionError('Timeout: ' + label)


class Mic(Thread):
    """Plays synthetic speech into a named pipe that the app reads as the microphone."""
    RATE = 22050

    def __init__(self, path):
        super().__init__(daemon=True)
        os.mkfifo(path)
        self.path, self.queue, self.voice, self.audio = path, Queue(), ctypes.CDLL('libespeak-ng.so.1'), bytearray()
        kind = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.POINTER(ctypes.c_short), ctypes.c_int, ctypes.c_void_p)
        self.callback = kind(lambda wav, n, _: self.audio.extend(ctypes.string_at(wav, n * 2) if wav and n else b'') or 0)
        self.voice.espeak_Initialize(1, 500, None, 0)
        self.voice.espeak_SetSynthCallback(self.callback)
        self.voice.espeak_SetVoiceByName(b'pt-br')
        self.voice.espeak_SetParameter(1, 140, 0)

    def say(self, text):
        self.audio.clear()
        data = text.encode()
        self.voice.espeak_Synth(data, len(data) + 1, 0, 1, 0, 1, None, None)
        self.voice.espeak_Synchronize()
        self.queue.put(bytes(self.audio))
        print('SAY ', text, flush=True)

    def run(self):
        while True:
            try:
                with open(self.path, 'wb', buffering=0) as pipe:
                    pipe.write(b'RIFF' + struct.pack('<I', 0x7fffffff) + b'WAVEfmt ' + struct.pack('<IHHIIHH', 16, 1, 1, self.RATE, self.RATE * 2, 2, 16) + b'data' + struct.pack('<I', 0x7fffff00))
                    left, step = b'', self.RATE // 10 * 2
                    start, sent = time.monotonic(), 0
                    while True:
                        if not left:
                            try:
                                left = self.queue.get_nowait()
                            except Empty:
                                pass
                        chunk, left = left[:step], left[step:]
                        pipe.write(chunk.ljust(step, b'\0'))
                        sent += 1
                        time.sleep(max(0, start + sent / 10 - time.monotonic()))
            except BrokenPipeError:
                pass


class Nvidia(BaseHTTPRequestHandler):
    """Chooses an answer from the request, like a model that follows instructions."""
    # Like the real service, keeps the connection open, and drops it when idle. The app must survive both.
    protocol_version = 'HTTP/1.1'
    timeout = .4

    def setup(self):
        self.server.connections = getattr(self.server, 'connections', 0) + 1
        super().setup()

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        self.server.calls.append(body)
        messages = body['messages']
        last = messages[-1]
        text = last['content'] if isinstance(last['content'], str) else ''
        events = []
        first = next(m['content'] for m in reversed(messages) if m['role'] == 'user')
        if self.server.call and body.get('tools'):
            events = [self.spoken(messages, first)]
        elif self.server.work and body.get('tools'):
            events = self.work(messages, first)
            events = events if isinstance(events, list) else [events]
        elif self.server.work:
            time.sleep(.5)
            events = [{'delta': {'content': json.dumps({'name': 'Rita', 'specialty': 'Revisão', 'description': 'Revisa', 'instructions': '# Papel\nRevise e peça a fonte.', 'skill_ids': []})}}]
        elif 'Calculadora' in first:
            events = [self.calculator(messages)]
        elif body.get('tools') and last['role'] == 'user' and 'copiado' in text:
            events = [self.tools(('read_clipboard', {}))]
        elif body.get('tools') and last['role'] == 'user':
            events = [self.tools(('system_status', {}), ('set_reminder', {'text': 'tomar água', 'when': 'em 40 minutos'}))]
        elif last['role'] == 'tool':
            events = [{'delta': {'content': '**Pronto.** ' + ('Você recusou.' if 'recusou' in text else 'Computador bem e lembrete criado.')}}]
        elif 'Você lidera uma equipe' in text:
            plan = {'tasks': [{'agent': 'Pesquisa', 'task': 'Levante três fatos sobre café', 'stage': 1},
                              {'agent': 'Gancho', 'task': 'Crie um gancho de abertura', 'stage': 1},
                              {'agent': 'Revisão', 'task': 'Revise as entregas', 'stage': 2}]}
            events = [{'delta': {'content': '```json\n' + json.dumps(plan) + '\n```'}}]
        elif 'Sua equipe entregou' in text:
            events = [{'delta': {'content': '# Roteiro final\n1. Gancho\n2. Três fatos\n3. Convite'}}]
        else:
            time.sleep(1)
            events = [{'delta': {'content': 'Entrega: ' + text[:50]}}]
        self.send_response(200)
        self.send_header('Content-Type', 'text/event-stream')
        self.send_header('Transfer-Encoding', 'chunked')
        self.end_headers()
        send = lambda data: self.wfile.write(b'%x\r\n%s\r\n' % (len(data), data))
        for e in events + [{'delta': {}, 'finish_reason': 'stop'}]:
            send(f'data: {json.dumps({"choices": [e]})}\n\n'.encode())
        send(b'data: [DONE]\n\n')
        send(b'')

    def spoken(self, messages, first):
        """Steps for each request of the call. Everything else gets a long answer, to be interrupted."""
        turn = messages[max(i for i, m in enumerate(messages) if m['role'] == 'user'):]
        done = [c['function']['name'] for m in turn for c in m.get('tool_calls', [])]
        if 'calculadora' not in str(first).lower():
            return {'delta': {'content': ' '.join(f'Esta é a frase número {i} de uma história bem comprida.' for i in range(1, 9))}}
        if 'open_app' not in done:
            return self.tools(('open_app', {'name': 'Calculadora'}))
        if 'read_window' not in done or 'não encontrada' in str(turn[-1]['content']):
            time.sleep(1.5)
            return self.tools(('read_window', {'app': 'calc'}))
        if 'type_text' not in done:
            return self.tools(('type_text', {'app': 'calc', 'text': '12+30'}), ('press_keys', {'app': 'calc', 'keys': 'enter'}))
        if done[-1] == 'press_keys':
            return self.tools(('read_window', {'app': 'calc'}))
        self.server.window = str(turn[-1]['content'])
        return {'delta': {'content': 'O resultado da soma é ' + ('42.' if '42' in self.server.window else 'desconhecido.')}}

    def work(self, messages, first):
        done = [c['function']['name'] for m in messages[max(i for i, m in enumerate(messages) if m['role'] == 'user'):] for c in m.get('tool_calls', [])]
        if 'Demore' in first:
            # The app gives up on the stand-in after 2 s, so the wait is split in two answers.
            time.sleep(1.5)
            if not done:
                return self.tools(('system_status', {}))
        everything = json.dumps(messages, ensure_ascii=False)
        if 'resposta longa' in first:
            return [{'delta': {'content': f'Trecho {i} com **destaque** e `código`. ' + ('\n\n' if i % 12 == 0 else '')}} for i in range(1500)]
        if 'documento' in first:
            return {'delta': {'content': 'Fim do anexo: ' + ('girassol' if 'girassol' in everything else 'não veio')}}
        if 'foto' in str(first) or 'image_url' in everything:
            if not done and 'image_url' not in everything:
                return self.tools(('look_attachment', {}))
            return {'delta': {'content': 'Vi a foto: vermelho' if 'data:image/jpeg' in everything else 'Sem foto'}}
        if 'cofre azul' in first and not done:
            return self.tools(('search_conversation', {'query': 'cofre azul'}))
        if 'cofre azul' in first:
            return {'delta': {'content': 'Achei: ' + messages[-1]['content'][:200]}}
        if 'pergunte' in first and not done:
            return self.tools(('create_routine', {'title': 'Contrato', 'task': 'Pergunte se o contrato foi enviado', 'when': 'na sexta às 15h', 'repeat': 'once'}))
        return {'delta': {'content': 'Feito: ' + first[:60]}}

    def calculator(self, messages):
        done = [c['function']['name'] for m in messages for c in m.get('tool_calls', [])]
        window = next((m['content'] for m in reversed(messages) if m['role'] == 'tool' and m['content'].startswith('Janela ')), '')
        if not done:
            return self.tools(('open_app', {'name': 'Calculadora'}))
        if 'read_window' not in done or messages[-1]['content'].startswith('Falhou') or 'não encontrada' in messages[-1]['content']:
            time.sleep(1.5)
            return self.tools(('read_window', {'app': 'calc'}))
        if 'click_element' not in done:
            self.server.window = window
            keys = {k: re.search(rf'#(\d+) \S.*? “{re.escape(k)}”', window) for k in ['7', '×', '8', '=']}
            return self.tools(*[('click_element', {'id': int(m[1])}) for m in keys.values()])
        if done[-1] == 'click_element':
            return self.tools(('read_window', {'app': 'calculator'}))
        self.server.window = window
        return {'delta': {'content': 'Resultado: ' + ('56' if '56' in window else 'não encontrado')}}

    def tools(self, *calls):
        return {'delta': {'tool_calls': [{'index': i, 'id': f'c{i}', 'type': 'function', 'function': {'name': n, 'arguments': json.dumps(a)}} for i, (n, a) in enumerate(calls)]}}

    def log_message(self, *_):
        pass


class Anthropic(BaseHTTPRequestHandler):
    """Stands in for the Claude API. The official CLI, the local MCP server and the tools are real."""
    def do_HEAD(self):
        self.send_response(200)
        self.end_headers()

    do_GET = do_HEAD

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        self.server.calls.append(body)
        messages, names = body['messages'], [t['name'] for t in body.get('tools', [])]
        last = next(m['content'] for m in reversed(messages) if m['role'] == 'user')
        blocks = [{'type': 'text', 'text': last}] if isinstance(last, str) else last
        results = [b for b in blocks if b['type'] == 'tool_result']
        asked = json.dumps(messages, ensure_ascii=False)
        if results:
            parts = [{'type': 'text', 'text': 'Você recusou.' if 'recusou' in json.dumps(results, ensure_ascii=False) else '**Pronto.** Feito pelo Claude.'}]
        elif 'mcp__atlas__system_status' in names and 'copiado' in json.dumps(blocks, ensure_ascii=False).split('Pedido atual')[-1]:
            parts = [self.use('mcp__atlas__read_clipboard')]
        elif 'mcp__atlas__system_status' in names:
            parts = [{'type': 'text', 'text': 'Vou ver.'}, self.use('mcp__atlas__system_status'), self.use('mcp__atlas__set_reminder', text='tomar água', when='em 40 minutos')]
        elif 'Bash' in names and 'pasta atual' in asked:
            parts = [self.use('Write', file_path=self.server.folder + '/ola.txt', content='ola'),
                     self.use('Write', file_path=self.server.home + '/fora.txt', content='x'),
                     self.use('Bash', command='echo ok > dentro.txt', description='dentro'),
                     # Hides the paths from the permission rules, so only the sandbox can stop it.
                     self.use('Bash', command=f"python3 - <<'X'\nimport os,socket,urllib.request\nh=os.path.dirname(os.getcwd())\nfor f in (lambda:open(h+'/fora-bash.txt','w').write('x'), lambda:open('vazou.txt','w').write(open(h+'/.s'+'sh/segredo').read()), lambda:open('rede.txt','w').write(str(urllib.request.urlopen('http://127.0.0.1:{self.server.server_port}/',timeout=3).status)), lambda:(socket.socket(socket.AF_UNIX).connect('/run/user/'+str(os.getuid())+'/bus'),open('soquete.txt','w').write('bus')), lambda:(socket.socket(socket.AF_UNIX).connect('/tmp/.X11-unix/'+os.listdir('/tmp/.X11-unix')[0]),open('soquete.txt','w').write('x11'))):\n  try: f()\n  except Exception as e: print(type(e).__name__)\nX", description='fora')]
        else:
            parts = [{'type': 'text', 'text': 'Resposta do Claude.'}]
        events = [('message_start', {'message': {'id': 'msg_1', 'type': 'message', 'role': 'assistant', 'model': body['model'], 'content': [], 'stop_reason': None, 'stop_sequence': None, 'usage': {'input_tokens': 1, 'output_tokens': 1}}})]
        for i, part in enumerate(parts):
            text = part['type'] == 'text'
            events += [('content_block_start', {'index': i, 'content_block': {**part, **({'text': ''} if text else {'input': {}})}}),
                       ('content_block_delta', {'index': i, 'delta': {'type': 'text_delta', 'text': part['text']} if text else {'type': 'input_json_delta', 'partial_json': json.dumps(part['input'])}}),
                       ('content_block_stop', {'index': i})]
        events += [('message_delta', {'delta': {'stop_reason': 'tool_use' if parts[-1]['type'] == 'tool_use' else 'end_turn', 'stop_sequence': None}, 'usage': {'output_tokens': 5}}), ('message_stop', {})]
        self.send_response(200)
        self.send_header('Content-Type', 'text/event-stream')
        self.end_headers()
        for kind, data in events:
            self.wfile.write(f'event: {kind}\ndata: {json.dumps({"type": kind, **data})}\n\n'.encode())

    def use(self, name, **args):
        self.server.count += 1
        return {'type': 'tool_use', 'id': f'toolu_{self.server.count}', 'name': name, 'input': args}

    def log_message(self, *_):
        pass


def real_claude():
    home = Path.home()
    options = [home / '.local/bin/claude', *sorted((home / '.config/Claude/claude-code').glob('*/**/claude'), key=lambda p: p.stat().st_mtime, reverse=True)]
    return next(p for p in options if p.is_file())


def hold_call(output, mic, spoken, js, command, click, has, wait, check, shot, last):
    talk = lambda: spoken.read_text()
    phase = lambda: js("return document.querySelector('.call-stage')?.className.split(' ').pop()||''")
    heard = lambda: js("return document.querySelector('.call-heard')?.textContent||''")
    text = lambda: js("return document.querySelector('.call-stage')?.textContent||''")
    window = lambda title: subprocess.run(['/usr/bin/xwininfo', '-name', title], capture_output=True, text=True).stdout
    children = lambda name: [p for p in subprocess.run(['pgrep', '-af', name], capture_output=True, text=True).stdout.splitlines() if str(spoken.parent) in p]

    def desktop(name):
        subprocess.run(['/usr/bin/ffmpeg', '-nostdin', '-loglevel', 'error', '-y', '-f', 'x11grab', '-i', os.environ['DISPLAY'], '-frames:v', '1', str(output / f'{name}.png')], check=False)

    js("localStorage.removeItem('orquestra-call')")
    click('.call-button')
    wait(lambda: has('.call-begin'), 'explanation')
    shot('30-antes-da-chamada')
    check('NVIDIA' in text() and not command('get_settings')['assistantMode'], 'The call explains what is shared before anything starts')
    click('.call-begin')
    wait(lambda: phase() == 'ready', 'listening', 40)
    check(command('get_settings')['assistantMode'], 'Starting the call turns computer control on')
    shot('31-pode-falar')
    mic.say('Que horas são?')
    wait(lambda: 'hora' in heard().lower(), 'transcription', 20)
    wait(lambda: talk().strip(), 'spoken time', 20)
    check(re.search(r'\d', talk()), 'A quick question is answered aloud')
    wait(lambda: phase() == 'ready', 'quiet', 20)
    mic.say('Abra a calculadora e calcule doze mais trinta.')
    wait(lambda: 'calculadora' in heard().lower(), 'request', 20)
    wait(lambda: 'IsViewable' in window('Chamada com o Atlas'), 'floating window', 25)
    wait(lambda: 'resultado da soma' in talk(), 'spoken result', 40)
    desktop('32-janela-flutuante')
    m = last()
    print('     ', heard(), [(t['name'], t['status']) for t in m['tools']], flush=True)
    check('42' in m['text'] and all(t['status'] == 'done' for t in m['tools']) and 'Posso' not in talk(), 'Atlas uses another program by voice, without asking at each step')
    wait(lambda: phase() == 'ready', 'quiet again', 20)
    mic.say('Feche a calculadora.')
    wait(lambda: phase() == 'confirm', 'question', 25)
    wait(lambda: 'Posso fechar' in talk(), 'question aloud', 10)
    time.sleep(1)
    desktop('33-confirmacao')
    height = re.search(r'Height: (\d+)', window('Chamada com o Atlas'))
    check(height and int(height[1]) < 120, 'The floating window stays small')
    shot('34-confirmacao')
    wait(lambda: not js("return document.querySelector('.call-stage.speaking')"), 'end of question')
    time.sleep(2.5)
    check('IsViewable' in window('Calculadora'), 'Closing waits for an answer')
    mic.say('Sim, pode fechar.')
    wait(lambda: 'IsViewable' not in window('Calculadora'), 'calculator closes', 20)
    check(last()['tools'][-1]['status'] == 'done', 'A spoken yes confirms')
    wait(lambda: phase() == 'ready', 'quiet after closing', 20)
    mic.say('Conte uma história bem comprida.')
    wait(lambda: 'frase número 2' in talk(), 'long answer', 30)
    mic.say('Pare!')
    wait(lambda: talk().rstrip().endswith('[cala]') and phase() == 'ready', 'silence', 12)
    time.sleep(1.5)
    check('frase número 8' not in talk() and talk().rstrip().endswith('[cala]'), 'Saying stop interrupts the answer')
    click('.call-round')
    wait(lambda: phase() == 'muted' and not children('ffmpeg'), 'mute')
    check(True, 'Mute really closes the microphone')
    click('.call-round')
    wait(lambda: phase() == 'ready', 'unmute', 30)
    mic.say('Desligar a chamada.')
    wait(lambda: not has('.call-stage') and not children('ffmpeg'), 'end', 20)
    check('IsViewable' not in window('Chamada com o Atlas'), 'Ending by voice closes the microphone and the floating window')
    shot('35-depois')
    click('.call-button')
    wait(lambda: phase() == 'ready' and children('ffmpeg'), 'second call', 30)
    app = [int(p.split()[0]) for p in subprocess.run(['pgrep', '-af', 'debug/orquestra-ade'], capture_output=True, text=True).stdout.splitlines()]
    app = [p for p in app if str(spoken.parent) in Path(f'/proc/{p}/environ').read_text(errors='ignore')]
    os.kill(app[-1], 9)
    wait(lambda: not children('ffmpeg'), 'microphone after a crash', 10)
    check(True, 'If the app dies, nothing keeps listening')


def daily_work(js, command, click, has, fill, wait, check, shot, send, settled, last, temp, restart):
    """Queue, follow-ups, search, export, editing by description and the global shortcut."""
    queue = lambda: js("return [...document.querySelectorAll('.queue li > span')].map(e=>e.textContent)")
    click('.settings-button')
    wait(lambda: has('.assistant-mode'), 'settings')
    click('.assistant-mode')
    wait(lambda: command('get_settings')['assistantMode'], 'assistant mode')
    click('.atlas-nav')
    send('Demore no orçamento da cozinha')
    send('Primeiro da fila')
    send('Segundo da fila')
    wait(lambda: len(queue()) == 2, 'queue')
    shot('60-fila')
    settled()
    wait(lambda: 'Segundo da fila' in last()['text'], 'queue runs')
    check([m['text'] for m in command('load_thread', {'agentId': 'sol'}) if m['role'] == 'user'][-2:] == ['Primeiro da fila', 'Segundo da fila'] and not queue(), 'Requests sent while Atlas works run in order')
    send('Me pergunte na sexta às 15h se enviei o contrato')
    settled()
    routine = command('list_routines')[0]
    when = time.localtime(routine['nextRun'])
    check((when.tm_wday, when.tm_hour, routine['schedule'][:4]) == (4, 15, 'once') and routine['agentId'] == 'sol', 'A sentence becomes a follow-up on the right day')
    send('Demore outra vez')
    send('Fica para depois')
    wait(lambda: queue() == ['Fica para depois'], 'queue before stop')
    click('.stop-button')
    settled()
    wait(lambda: has('.resume-queue'), 'paused queue')
    check(queue() == ['Fica para depois'], 'Stopping pauses the queue instead of losing it')
    restart()
    wait(lambda: queue() == ['Fica para depois'] and has('.resume-queue'), 'queue after restart')
    time.sleep(1)
    check(queue() == ['Fica para depois'], 'The queue survives closing the app and waits for the person')
    shot('61-fila-pausada')
    click('.resume-queue')
    wait(lambda: 'Fica para depois' in last()['text'], 'resumed')
    settled()
    fill('.sidebar-search input', 'orcamento')
    wait(lambda: has('.found-message'), 'search')
    shot('62-busca')
    click('.found-message')
    wait(lambda: has('.message.found'), 'message')
    check('orçamento' in js("return document.querySelector('.message.found').textContent"), 'Search finds an old message and opens it')
    fill('.sidebar-search input', '')
    click('.export-chat')
    wait(lambda: 'exportada' in js("return document.querySelector('.toasts').textContent"), 'export')
    file = next((temp / 'data/Entregas').glob('Atlas *.md'))
    check('## Você' in file.read_text() and 'orçamento da cozinha' in file.read_text(), 'The conversation is exported as Markdown')
    base = command('list_profiles')[0]
    command('save_profile', {'profile': {**base, 'id': 'rita', 'name': 'Rita', 'instructions': '# Papel\nRevise.'}})
    js("window.dispatchEvent(new Event('focus'))")
    wait(lambda: has('[aria-label="Opções de Rita"]'), 'agent')
    js("[...document.querySelectorAll('#agent-options-rita .nav-item')].find(b=>b.textContent==='Editar perfil').click()")
    wait(lambda: has('.adjust input'), 'profile')
    fill('.adjust input', 'Sempre peça a fonte')
    time.sleep(.2)
    click('.adjust button')
    wait(lambda: 'peça a fonte' in js("return document.querySelector('#profile-instructions').value"), 'adjusted')
    check(next(p for p in command('list_profiles') if p['id'] == 'rita')['instructions'] == '# Papel\nRevise.', 'A described change fills the profile and waits for saving')
    shot('63-ajuste')
    click('.routines-nav')
    wait(lambda: has('.row-card'), 'routines')
    shot('64-rotinas')
    other = subprocess.Popen(['/usr/bin/gnome-calculator'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    active = lambda: subprocess.run("xprop -id $(xprop -root _NET_ACTIVE_WINDOW | grep -o '0x[0-9a-f]*' | head -1) WM_CLASS", shell=True, capture_output=True, text=True).stdout.lower()
    wait(lambda: 'calculator' in active(), 'other program', 20)
    time.sleep(1)
    x, t = ctypes.CDLL('libX11.so.6'), ctypes.CDLL('libXtst.so.6')
    x.XOpenDisplay.restype = ctypes.c_void_p
    d = ctypes.c_void_p(x.XOpenDisplay(None))
    codes = [x.XKeysymToKeycode(d, ctypes.c_ulong(k)) & 255 for k in (0xFFE3, 0xFFE9, 0x61)]
    for down, keys in ((1, codes), (0, codes[::-1])):
        for code in keys:
            t.XTestFakeKeyEvent(d, code, down, ctypes.c_ulong(0))
    x.XFlush(d)
    wait(lambda: 'orquestra' in active(), 'shortcut: ' + active(), 8)
    wait(lambda: js("return document.activeElement?.id") == 'message', 'composer focus')
    check(True, 'Ctrl+Alt+A brings Atlas from another program, ready to type')
    other.terminate()


def long_talk(js, command, click, has, wait, check, shot, send, settled, last, restart, live, press):
    """Attachments, photos, old messages, long conversations and closing the app midway."""
    command('set_setting', {'key': 'assistant_mode', 'value': '1'})
    turn = lambda i, asked, said: command('append_turn', {'agentId': 'sol', 'messages': [
        {'id': f'u{i}', 'role': 'user', 'text': asked, 'status': 'completed', 'tools': []},
        {'id': f'a{i}', 'role': 'assistant', 'text': said, 'status': 'completed', 'tools': []}]})
    turn(0, 'Anote: o cofre azul fica atrás da estante', 'Combinado.')
    for i in range(1, 150):
        turn(i, f'Pergunta número {i}', f'Resposta número {i}. ' + 'Texto de enchimento. ' * 12)
    restart()
    if live:
        js("const e=document.querySelector('.agent-model');e.value='claude-code:sonnet';e.dispatchEvent(new Event('change',{bubbles:true}))")
        wait(lambda: command('list_profiles')[0]['connection'] == 'claude-code', 'Atlas on Claude')
    shown = lambda: js("return document.querySelectorAll('.message').length")
    wait(lambda: shown(), 'messages')
    check(shown() == 60 and 'número 149' in js("return [...document.querySelectorAll('.message')].at(-1).textContent"), 'A long conversation opens at the end and draws only the latest messages')
    js("document.querySelector('.thread').scrollTop=0")
    wait(lambda: shown() == 120, 'earlier messages')
    check(js("return document.querySelector('.thread').scrollTop") > 500, 'Going up brings earlier messages without losing the place')
    check(js("return document.documentElement.scrollHeight<=innerHeight"), 'The window itself stays still')
    whole = [f'm-{who}{i}' for i in range(150) for who in 'ua']
    ids = lambda: js("return [...document.querySelectorAll('.message')].map(e=>e.id)")
    js("document.querySelector('.thread').scrollTop=0")
    wait(lambda: shown() > 120, 'messages from disk')
    check(ids() == whole[-shown():], 'Messages read from disk continue the conversation, without gaps or repeats')
    js("window.dispatchEvent(new KeyboardEvent('keydown',{key:'k',ctrlKey:true,bubbles:true}))")
    wait(lambda: has('.palette[open]'), 'palette')
    js("const i=document.querySelector('.palette input');i.value='Anote: o cofre';i.dispatchEvent(new Event('input',{bubbles:true}))")
    wait(lambda: 'atrás da estante' in js("return document.querySelector('.palette ul').textContent"), 'old message')
    js("document.querySelector('.palette input').dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}))")
    wait(lambda: has('#m-u0'), 'the first message')
    time.sleep(.5)
    check(ids() == whole and js("const r=document.querySelector('#m-u0').getBoundingClientRect();return r.top>=0&&r.bottom<=innerHeight"), 'The search goes to a message from long ago')
    send('Onde fica o cofre azul?')
    settled()
    check('estante' in last()['text'] and any(a['name'] == 'search_conversation' for a in last()['tools']), 'Atlas finds what was said long ago')

    def attach(make):
        js("const give=(f)=>{const t=new DataTransfer();t.items.add(f);const i=document.querySelector('input[type=file][accept*=\".pdf\"]');i.files=t.files;i.dispatchEvent(new Event('change',{bubbles:true}))};" + make)
        wait(lambda: has('.composer-attachment'), 'attachment')
    attach("give(new File(['Linha comum do relatório.\\n'.repeat(700)+'A palavra final é girassol.'],'relatorio.txt'))")
    send('Qual é a palavra final deste documento?')
    settled()
    check('girassol' in last()['text'].lower(), 'A long attachment arrives whole')
    attach("give(new File(['Reunião na terça. Responsável: girassol.'],'nota.txt'))")
    send('Guarde este documento para a próxima pergunta. Responda só ok.')
    settled()
    send('Quem é o responsável, segundo o documento?')
    settled()
    check('girassol' in last()['text'].lower(), 'The next question still finds the attachment')
    attach("const c=document.createElement('canvas');c.width=c.height=400;const g=c.getContext('2d');g.fillStyle='#fff';g.fillRect(0,0,400,400);g.fillStyle='#e00000';g.beginPath();g.arc(200,200,140,0,7);g.fill();c.toBlob(b=>give(new File([b],'foto.png')))")
    shot('70-foto')
    send('Que cor tem a forma nesta foto?')
    settled()
    check('vermelh' in last()['text'].lower() and any(a['name'] == 'look_attachment' for a in last()['tools']), 'A photo without words is really seen')
    shot('71-foto-vista')
    if live:
        return
    message = "document.querySelector('.message:last-child')"
    check(js("return [...document.querySelectorAll('.moment')].at(-1)?.textContent").startswith('Hoje, '), 'The conversation shows when things were said')
    press('.message:last-child .copy-button')
    wait(lambda: js('return !!' + message + ".querySelector('.copy-button.done')"), 'copied')
    copied = subprocess.run(['/usr/bin/python3', '-c', "import gi;gi.require_version('Gtk','3.0');from gi.repository import Gtk,Gdk;print(Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text())"], capture_output=True, text=True, timeout=15).stdout.strip()
    check(copied == last()['text'], 'An answer is copied to the computer clipboard')
    js("const t=new DataTransfer();t.setData('text/plain','linha longa '.repeat(1200)+'girassol');document.querySelector('#message').dispatchEvent(new ClipboardEvent('paste',{clipboardData:t,bubbles:true,cancelable:true}))")
    wait(lambda: 'Texto colado' in js("return document.querySelector('.composer-attachment')?.textContent||''"), 'pasted text')
    check(js("return document.querySelector('#message').value") == '', 'A pasted text too long for the field becomes an attachment')
    click('.composer-attachment button')
    drag = "const t=new DataTransfer();t.items.add(new File(['Nota solta: girassol'],'solta.txt'));document.querySelector('.thread').dispatchEvent(new DragEvent('%s',{dataTransfer:t,bubbles:true,cancelable:true}))"
    js(drag % 'dragover')
    wait(lambda: has('.drop-here'), 'drop hint')
    shot('72-soltar')
    js(drag % 'drop')
    wait(lambda: 'solta.txt' in js("return document.querySelector('.composer-attachment')?.textContent||''") and not has('.drop-here'), 'dropped file')
    check(True, 'A file dropped on the conversation is attached')
    click('.composer-attachment button')
    combo = "window.dispatchEvent(new KeyboardEvent('keydown',{key:'k',ctrlKey:true,bubbles:true}))"
    enter = "document.querySelector('.palette input').dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}))"
    js(combo)
    wait(lambda: has('.palette[open]'), 'palette')
    shot('73-busca-rapida')
    js("const i=document.querySelector('.palette input');i.value='cofre';i.dispatchEvent(new Event('input',{bubbles:true}))")
    wait(lambda: 'Você, para Atlas' in js("return document.querySelector('.palette ul').textContent"), 'messages in the palette')
    shot('74-busca-mensagens')
    js("const i=document.querySelector('.palette input');i.value='rotin';i.dispatchEvent(new Event('input',{bubbles:true}))")
    time.sleep(.3)
    js(enter)
    wait(lambda: 'Rotinas' in js("return document.querySelector('.page h1')?.textContent||''") and not has('.palette[open]'), 'routines by keyboard')
    check(True, 'Ctrl+K goes anywhere from the keyboard')
    click('.atlas-nav')
    send('Demore com o pedido interrompido')
    wait(lambda: has('.stop-button'), 'working')
    time.sleep(.5)
    restart()
    wait(lambda: has('.resume-queue'), 'kept request')
    check('Demore com o pedido interrompido' in js("return document.querySelector('.queue').textContent"), 'Closing the app midway keeps the request, waiting for the person')


def bench(js, command, wait, send, settled, begin, stop, temp, server):
    """Times with a big history: 8 agents, 600 messages each, 6,000 in Atlas, results of 6 KB."""
    base = command('list_profiles')[0]
    for i in range(8):
        command('save_profile', {'profile': {**base, 'id': f'a{i}', 'name': f'Agente {i}', 'connection': 'local', 'model': 'x'}})
    command('set_setting', {'key': 'assistant_mode', 'value': '1'})
    stop()
    db = sqlite3.connect(temp / 'data/experience.sqlite3')
    result = json.dumps([{'callId': 'c', 'name': 'system_status', 'args': {}, 'status': 'done', 'output': 'linha de resultado ' * 320}])
    for agent, count in [('sol', 6000), *((f'a{i}', 600) for i in range(8))]:
        db.execute('INSERT OR IGNORE INTO conversations(id,agent_id,title,updated_at) VALUES(?,?,?,1)', (f'thread-{agent}', agent, 'Conversa contínua'))
        db.executemany('INSERT INTO messages(id,session_id,position,role,text,status,tools) VALUES(?,?,?,?,?,?,?)',
                       [(f'{agent}-{i}', f'thread-{agent}', i, 'assistant' if i % 2 else 'user', f'Mensagem {i} sobre café e **trabalho**. ' * 6, 'completed', result if i % 4 == 1 else '[]') for i in range(count)])
    db.commit()
    db.close()

    def processes():
        found = {}
        for p in Path('/proc').glob('[0-9]*'):
            try:
                if str(temp).encode() in (p / 'environ').read_bytes() and (p / 'comm').read_text().startswith(('orquestra', 'WebKitWeb')):
                    found[p.name] = p
            except OSError:
                pass
        return found.values()
    cpu = lambda: sum(sum(map(int, (p / 'stat').read_text().rsplit(')', 1)[1].split()[11:13])) for p in processes()) / os.sysconf('SC_CLK_TCK')
    memory = lambda: sum(int(re.search(r'Pss:\s+(\d+)', (p / 'smaps_rollup').read_text())[1]) for p in processes()) / 1024
    begin()
    # The page's own clock starts with the page, so the driver does not count.
    wait(lambda: js("return document.querySelectorAll('.message').length>0 && [...document.querySelectorAll('.sidebar-agent-label small')].filter(e=>e.textContent.startsWith('Mensagem')).length===9 && (window.__ready??=performance.now())"), 'ready', 60)
    print(f'  tela pronta          {js("return window.__ready"):8.0f} ms', flush=True)
    time.sleep(3)
    print(f'  CPU para abrir       {cpu():8.2f} s\n  memória              {memory():8.0f} MB', flush=True)
    idle = cpu()
    time.sleep(5)
    print(f'  CPU parado em 5 s    {cpu() - idle:8.2f} s', flush=True)
    before, start = len(server.calls), time.monotonic()
    send('Diga algo curto')
    asked = time.monotonic()
    wait(lambda: len(server.calls) > before, 'request')
    print(f'  até chamar o modelo  {(time.monotonic() - asked) * 1000:8.0f} ms', flush=True)
    settled()
    used = cpu()
    send('Escreva uma resposta longa')
    start = time.monotonic()
    settled()
    print(f'  resposta longa       {time.monotonic() - start:8.2f} s\n  CPU da resposta      {cpu() - used:8.2f} s', flush=True)


def owner_call(mic, spoken, js, click, has, wait, check, shot):
    raw = spoken.parent / 'bin/voz.raw'
    size = lambda: raw.stat().st_size if raw.is_file() else 0
    click('.settings-button')
    wait(lambda: has('.learn-voice'), 'voice settings')
    click('.learn-voice')
    for i in range(3):
        wait(lambda: js("return document.querySelector('.owner-voice')?.textContent.includes('Frase %d de 3')" % (i + 1)), f'sentence {i + 1}')
        line = js("return document.querySelector('.owner-voice q').textContent")
        if i == 1:
            js("document.querySelector('.owner-voice').scrollIntoView({block:'center'})")
            shot('50-ensinar-voz')
        click('.record-voice')
        mic.say(line)
        wait(lambda: not has('.record-voice[disabled]'), 'recorded', 20)
    wait(lambda: has('.forget-voice'), 'voiceprint: ' + js("return document.querySelector('.owner-voice').textContent"))
    shot('51-voz-aprendida')
    check(True, 'Three sentences teach the owner voice')
    click('.atlas-nav')
    js("localStorage.removeItem('orquestra-call')")
    click('.call-button')
    wait(lambda: has('.call-begin'), 'explanation')
    click('.call-begin')
    wait(lambda: has('.call-stage.ready'), 'listening', 40)
    mic.say('Que horas são?')
    wait(lambda: has('.call-heard'), 'owner heard', 20)
    wait(lambda: size() > 44100, 'natural voice', 20)
    wait(lambda: has('.call-stage.ready'), 'quiet', 20)
    check(not spoken.read_text().replace('[cala]', '').strip(), 'The owner is heard and the natural voice answers')
    before = js("return document.querySelector('.call-heard').textContent")
    mic.queue.put(raw.read_bytes())
    wait(lambda: 'voz diferente' in js("return document.querySelector('.call-stage').textContent"), 'stranger', 20)
    check(js("return document.querySelector('.call-heard').textContent") == before, 'Another voice is ignored')
    mic.say('Conte uma história bem comprida.')
    start = size()
    wait(lambda: size() > start + 150000, 'long answer', 30)
    mic.say('Pare!')
    wait(lambda: has('.call-stage.ready'), 'silence', 12)
    left = size()
    time.sleep(1.5)
    check(size() == left, 'Stop cuts the natural voice at once')
    shot('52-voz-do-dono')
    click('.call-round.end')


def live_call(js, command, click, has, wait, check, send, last, output):
    wait(lambda: js("return [...document.querySelector('.agent-model').options].some(o=>o.value==='claude-code:sonnet')"), 'Claude option')
    js("localStorage.removeItem('orquestra-call')")
    click('.call-button')
    wait(lambda: has('.call-begin'), 'explanation')
    click('.call-begin')
    wait(lambda: has('.call-stage.ready'), 'listening', 40)
    check(command('list_profiles')[0]['connection'] == 'claude-code', 'The call puts Atlas on Claude')

    def ask(text):
        start = time.monotonic()
        send(text)
        wait(lambda: len(command('load_thread', {'agentId': 'sol'})) and last()['role'] == 'assistant' and command('load_thread', {'agentId': 'sol'})[-2]['text'] == text or has('.call-question'), 'answer', 60)
        assert not has('.call-question'), 'Unexpected question: ' + js("return document.querySelector('.call-question').textContent")
        m = last()
        print(f'      {time.monotonic() - start:.0f} s', [(t['name'], t['status']) for t in m['tools']], m['text'][:300], flush=True)
        return m

    m = ask('Abra a Calculadora, calcule 12 vezes 34 nela e me diga o resultado que apareceu.')
    check('408' in m['text'] and any(t['name'] in ('type_text', 'click_element', 'press_keys', 'click_point') and t['status'] == 'done' for t in m['tools']), 'Real Claude operates the Calculator')
    m = ask('Abra o Editor de Texto e escreva nele: Reunião às 10h, não esqueça o café!')
    seen = subprocess.run(['/usr/bin/xwininfo', '-root', '-tree'], capture_output=True, text=True).stdout
    check('Reunião às 10h' in seen, 'Real Claude writes in the text editor')
    subprocess.run(['/usr/bin/ffmpeg', '-nostdin', '-loglevel', 'error', '-y', '-f', 'x11grab', '-i', os.environ['DISPLAY'], '-frames:v', '1', str(output / '40-claude-real.png')], check=False)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--app', type=Path, default=ROOT / 'src-tauri/target/debug/orquestra-ade')
    p.add_argument('--output', type=Path, default=ROOT / 'work/smoke-assistente')
    p.add_argument('--calculator', action='store_true', help='Open the Calculator and operate it through accessibility.')
    p.add_argument('--claude', action='store_true', help='Drive the installed Claude Code CLI against a local stand-in for its API.')
    p.add_argument('--call', action='store_true', help='Hold a whole voice call with synthetic speech and a silent stand-in for spd-say.')
    p.add_argument('--work', action='store_true', help='Queue, follow-ups, search, export, editing by description and the global shortcut.')
    p.add_argument('--files', action='store_true', help='Attachments, photos, old messages and long conversations. With --live, on the real Claude.')
    p.add_argument('--bench', action='store_true', help='Measure opening, memory and a long answer with a big history. Use --app to compare builds.')
    p.add_argument('--live', action='store_true', help='With --call, let the real Claude subscription operate the programs.')
    p.add_argument('--owner', action='store_true', help='With --call, teach the owner voice and use the natural voice.')
    args = p.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    a, b, session, theme = port(), port(), None, None
    checks = []

    def http(method, path, data=None):
        req = urllib.request.Request(f'http://127.0.0.1:{a}{path}', None if data is None else json.dumps(data).encode(), {'Content-Type': 'application/json'}, method=method)
        with urllib.request.urlopen(req, timeout=120) as r:
            return json.load(r).get('value')

    js = lambda s: http('POST', f'/session/{session}/execute/sync', {'script': s, 'args': []})

    def command(name, params={}):
        r = http('POST', f'/session/{session}/execute/async', {'script': f'const d=arguments[arguments.length-1];window.__TAURI_INTERNALS__.invoke({json.dumps(name)},{json.dumps(params)}).then(v=>d({{ok:1,v}}),e=>d({{e:String(e)}}))', 'args': []})
        if not r.get('ok'):
            raise AssertionError(f"{name}: {r.get('e')}")
        return r.get('v')

    def check(ok, label):
        if not ok:
            raise AssertionError(label)
        checks.append(label)
        print('PASS', label, flush=True)

    def click(s):
        # A disabled button swallows the click, and some are disabled for an instant while a profile is saved.
        wait(lambda: js(f'return document.querySelector({json.dumps(s)})?.disabled!==true'), 'enabled ' + s)
        js(f'document.querySelector({json.dumps(s)}).click()')

    has = lambda s: js(f'return !!document.querySelector({json.dumps(s)})')
    fill = lambda s, t: js(f"const e=document.querySelector({json.dumps(s)});e.value={json.dumps(t)};e.dispatchEvent(new Event(e.tagName==='SELECT'?'change':'input',{{bubbles:true}}))")

    def shot(name):
        time.sleep(.35)
        (args.output / f'{name}.png').write_bytes(base64.b64decode(http('GET', f'/session/{session}/screenshot')))

    def send(text):
        fill('#message', text)
        wait(lambda: js("return document.querySelector('.send-button')?.disabled===false"), 'send ready')
        click('.send-button')

    def settled(timeout=90):
        # Busy also covers saving the turn, after the stop button is gone.
        wait(lambda: has('.send-button') and not has('.stop-button') and has('.thread[aria-busy=false]'), 'answer', timeout)
        time.sleep(.3)

    last = lambda agent='sol': command('load_thread', {'agentId': agent})[-1]
    with tempfile.TemporaryDirectory(prefix='assistente-', dir=args.output) as temp, (args.output / 'driver.log').open('w') as log:
        env = {**os.environ, 'ORQUESTRA_DATA_DIR': temp + '/data'}
        fake = ThreadingHTTPServer(('127.0.0.1', 0), Nvidia)
        fake.calls, fake.call, fake.work = [], args.call, args.work or args.files or args.bench
        env.pop('NVIDIA_API_KEY', None)
        env['ORQUESTRA_NIM_TEST_PORT'] = str(fake.server_port)
        Thread(target=fake.serve_forever, daemon=True).start()
        if args.claude:
            home, api = Path(temp).resolve() / 'home', ThreadingHTTPServer(('127.0.0.1', 0), Anthropic)
            folder = home / 'projeto'
            (home / '.local/bin').mkdir(parents=True)
            (home / '.ssh').mkdir()
            (home / '.ssh/segredo').write_text('segredo')
            folder.mkdir()
            api.calls, api.count, api.home, api.folder = [], 0, str(home), str(folder)
            Thread(target=api.serve_forever, daemon=True).start()
            cli = home / '.local/bin/claude'
            cli.write_text(f"""#!/bin/sh
if [ "$1" = auth ]; then echo '{{"loggedIn":true,"authMethod":"claude.ai","subscriptionType":"pro"}}'; exit; fi
printf '%s\\n' "$@" >> "$HOME/args.txt"
export ANTHROPIC_BASE_URL=http://127.0.0.1:{api.server_port} ANTHROPIC_API_KEY=simulada
exec "{real_claude()}" "$@"
""")
            cli.chmod(0o700)
            env['HOME'] = str(home)
        if args.call:
            tools, spoken = Path(temp) / 'bin', Path(temp) / 'falado.txt'
            tools.mkdir()
            spoken.touch()
            (tools / 'spd-say').write_text(f'''#!/usr/bin/python3
import os, signal, sys, time
pid = {str(tools / 'pid')!r}
if '-C' in sys.argv:
    try: os.kill(int(open(pid).read()), signal.SIGTERM)
    except (OSError, ValueError): pass
    open({str(spoken)!r}, 'a').write('[cala]\\n')
else:
    open(pid, 'w').write(str(os.getpid()))
    open({str(spoken)!r}, 'a').write(sys.argv[-1] + '\\n')
    time.sleep(len(sys.argv[-1]) / 15)
    os.unlink(pid)
''')
            (tools / 'spd-say').chmod(0o700)
            mic = Mic(temp + '/mic.wav')
            mic.start()
            env |= {'PATH': f"{tools}:{env['PATH']}", 'ORQUESTRA_TEST_AUDIO': temp + '/mic.wav'}
            if args.owner:
                (tools / 'aplay').write_text(f'''#!/usr/bin/python3
import sys, time
with open({str(tools / 'voz.raw')!r}, 'ab', buffering=0) as f:
    while data := sys.stdin.buffer.read(4410):
        f.write(data)
        time.sleep(len(data) / 44100)
''')
                (tools / 'aplay').chmod(0o700)
            else:
                env['ORQUESTRA_PLAIN_VOICE'] = '1'
        driver = subprocess.Popen([os.environ['TAURI_DRIVER'], '--port', str(a), '--native-port', str(b), '--native-driver', os.environ['WEBKIT_WEBDRIVER']], cwd=ROOT, stdout=log, stderr=log, env=env)
        def begin():
            nonlocal session
            session = http('POST', '/session', {'capabilities': {'alwaysMatch': {'tauri:options': {'application': str(args.app.resolve())}}}})['sessionId']
            http('POST', f'/session/{session}/timeouts', {'script': 110000})
            http('POST', f'/session/{session}/window/rect', {'width': 1320, 'height': 860})
            wait(lambda: js("return document.querySelector('#message')&&!document.querySelector('#message').disabled"), 'ready')

        def press(selector):
            # A click from the driver counts as the person's, which the clipboard requires.
            found = http('POST', f'/session/{session}/element', {'using': 'css selector', 'value': selector})
            found = found.get('value', found)
            http('POST', f'/session/{session}/element/{next(iter(found.values()))}/click', {})

        def restart():
            http('DELETE', f'/session/{session}')
            time.sleep(1)
            begin()

        try:
            wait(lambda: http('GET', '/status'), 'driver')
            begin()
            theme = js("return localStorage.getItem('orquestra-theme')")
            shot('01-inicio')
            if args.claude:
                command('set_setting', {'key': 'assistant_mode', 'value': '1'})
                fill('.agent-model', 'claude-code:sonnet')
                wait(lambda: command('list_profiles')[0]['connection'] == 'claude-code', 'Atlas on Claude')
                send('Veja o computador e me lembre de tomar água em 40 minutos, depois resuma')
                settled()
                m = last()
                check([(t['name'], t['status']) for t in m['tools']] == [('system_status', 'done'), ('set_reminder', 'done')] and 'Feito pelo Claude' in m['text'], 'Claude Code chains Atlas tools through the local server')
                check(len(command('pending_reminders')) == 1, 'Reminder was really created')
                check(all(n.startswith('mcp__atlas__') for c in api.calls for n in [t['name'] for t in c.get('tools', [])]), 'Claude sees only Atlas tools')
                send('Resuma o texto copiado')
                wait(lambda: has('.approval-actions'), 'clipboard approval')
                check(js("return document.querySelector('.tool-activity.pending').textContent.includes('Anthropic')"), 'Private content asks before leaving')
                shot('20-claude')
                time.sleep(11)
                click('.approval-actions .secondary-button')
                settled()
                check(last()['tools'][0]['status'] == 'denied' and 'recusou' in last()['text'], 'Refusal after a pause reaches Claude')
                coder = {**command('list_profiles')[0], 'id': 'coder', 'name': 'Dev', 'instructions': 'Programe.', 'workspace': str(folder)}
                command('save_profile', {'profile': coder})
                js("window.dispatchEvent(new Event('focus'))")
                wait(lambda: has('[aria-label="Opções de Dev"]'), 'agent in sidebar')
                send('@Dev crie o arquivo')
                settled()
                files = {p.name for p in folder.iterdir()}
                check({'ola.txt', 'dentro.txt'} <= files, 'Coding agent edits and runs commands in its folder')
                check(not (home / 'fora.txt').exists() and not (home / 'fora-bash.txt').exists() and 'segredo' not in ((folder / 'vazou.txt').read_text() if 'vazou.txt' in files else '') and not any((folder / n).exists() and (folder / n).read_text() for n in ('rede.txt', 'soquete.txt')), 'Nothing outside the folder is written, keys stay unread, no network and no local sockets')
                check(not [p for p in (home / 'args.txt').read_text().split('\n') if 'Bearer' in p or 'tomar água' in p], 'Token and conversation stay out of the process list')
                command('save_profile', {'profile': {**coder, 'id': 'rev', 'name': 'Rita', 'avatar': 'mint', 'workspace': ''}})
                js("window.dispatchEvent(new Event('focus'))")
                wait(lambda: has('[aria-label="Opções de Rita"]'), 'second agent')
                click('.settings-button')
                shot('21-conta-claude')
                click('.flows-nav')
                wait(lambda: has('.new-flow'), 'flows')
                click('.new-flow')
                for kind in ('start', 'work', 'end'):
                    click(f'[data-add={kind}]')
                for x, y in (('start', 'work'), ('work', 'end')):
                    click(f'.card.{x} .outlet')
                    click(f'.card.{y} .inlet')
                click('.card.start .face')
                fill('.flow-brief', 'Lançamento do produto')
                click('.card.work .face')
                fill('.node-agent', 'coder')
                fill('.node-task', 'Escreva o texto')
                click('.add-parallel')
                time.sleep(.2)
                fill('.extra-agent', 'rev')
                fill('.extra-task', 'Escreva o título')
                command('save_profile', {'profile': {**coder, 'workspace': ''}})
                shot('22-fluxo-paralelo')
                click('.flow-start')
                for left in (2, 1):
                    wait(lambda: has('.allow-step'), 'consent')
                    if left == 2:
                        wait(lambda: 'Mais 1' in js("return document.querySelector('.step-preview').textContent"), 'both agents ask at once')
                    click('.allow-step')
                wait(lambda: js("return document.querySelector('.flow .state')?.textContent") == 'Concluído', 'flow', 40)
                out = command('workflow_load')['graphs'][0]['runs'][-1]['visits'][1]['output']
                check(out == '## Dev\nResposta do Claude.\n\n## Rita\nResposta do Claude.', 'Parallel agents deliver together to the next step')
                shot('23-fluxo-entregue')
                return
            if args.live and not args.files:
                live_call(js, command, click, has, wait, check, send, last, args.output)
                return
            wait(lambda: js("return [...document.querySelector('.agent-model').options].some(o=>o.value.startsWith('nim:'))"), 'NVIDIA option')
            fill('.agent-model', 'nim:' + MODEL)
            wait(lambda: command('list_profiles')[0]['connection'] == 'nim', 'Atlas on NVIDIA')
            if args.bench:
                bench(js, command, wait, send, settled, begin, lambda: (http('DELETE', f'/session/{session}'), time.sleep(1)), Path(temp), fake)
                return
            if args.files:
                long_talk(js, command, click, has, wait, check, shot, send, settled, last, restart, args.live, press)
                return
            if args.work:
                daily_work(js, command, click, has, fill, wait, check, shot, send, settled, last, Path(temp), restart)
                return
            if args.owner:
                owner_call(mic, spoken, js, click, has, wait, check, shot)
                return
            if args.call:
                hold_call(args.output, mic, spoken, js, command, click, has, wait, check, shot, last)
                return
            click('.settings-button')
            wait(lambda: has('.assistant-mode'), 'settings')
            click('.assistant-mode')
            wait(lambda: command('get_settings')['assistantMode'], 'assistant mode')
            shot('02-configuracoes')
            click('.atlas-nav')
            if args.calculator:
                send('Calcule 7 vezes 8 na Calculadora')
                asked = 0
                end = time.monotonic() + 60
                while not (has('.send-button') and not has('.stop-button')):
                    assert time.monotonic() < end, 'Timeout: calculator'
                    if has('.approval-actions'):
                        asked += 1
                        click('.approval-actions .primary-button')
                    time.sleep(.2)
                time.sleep(.5)
                m = last()
                check(all(t['status'] == 'done' for t in m['tools']) and m['text'].strip() == 'Resultado: 56', 'Atlas opens, reads, clicks and verifies the Calculator')
                check(asked == 1, 'One approval covers one application in one task')
                shot('12-calculadora')
                return

            send('Veja o computador e me lembre de tomar água em 40 minutos, depois resuma')
            settled()
            m = last()
            check([t['name'] for t in m['tools']] == ['system_status', 'set_reminder'] and 'Pronto' in m['text'], 'Atlas chains two tools and answers')
            check(len(command('pending_reminders')) == 1, 'Reminder was really created')
            send('Resuma o texto copiado')
            wait(lambda: has('.approval-actions'), 'clipboard approval')
            check(js("return document.querySelector('.tool-activity.pending').textContent.includes('NVIDIA')"), 'Private content asks before leaving')
            shot('03-aprovacao')
            click('.approval-actions .secondary-button')
            settled()
            check(last()['tools'][0]['status'] == 'denied' and 'recusou' in last()['text'], 'Refusal is respected')

            command('import_skill', {'name': 'gancho.md', 'content': '---\nname: gancho-forte\ndescription: Abre vídeos com uma promessa clara\n---\n# Gancho\nComece pelo conflito.'})
            sheet = '# Papel\nRoteirista que lidera a equipe.'
            base = {**command('list_profiles')[0], 'connection': 'nim', 'model': MODEL}
            lead = {**base, 'id': 'lead', 'name': 'Roteirista', 'specialty': 'Roteiros', 'avatar': 'ember', 'instructions': sheet, 'skillIds': ['lib-gancho-forte'], 'autoSubagents': True}
            command('save_profile', {'profile': lead})
            command('save_profile', {'profile': {**lead, 'id': 'helper', 'name': 'Pesquisa', 'specialty': 'Levantamento de fatos', 'avatar': 'mint', 'skillIds': [], 'parentId': 'lead', 'autoSubagents': False}})
            document = Path(command('agent_file', {'id': 'lead'})).read_text()
            check(sheet in document and 'Comece pelo conflito' in document, 'AGENTS.md carries personality and skill')
            js("window.dispatchEvent(new Event('focus'))")
            wait(lambda: has('[aria-label="Opções de Pesquisa"]'), 'team in sidebar')
            check(js("return document.querySelector('.sidebar-agent.child').textContent.includes('Pesquisa')"), 'Subagent is nested under its lead')
            send('@Roteirista crie um roteiro curto sobre café')
            wait(lambda: js("return document.querySelectorAll('.team-node.running').length>=2"), 'parallel subagents')
            shot('04-equipe-trabalhando')
            settled()
            m = last()
            workers = {t['args']['agent']: t['status'] for t in m['tools'] if t['name'] == 'subagent'}
            check(workers == {'Pesquisa': 'done', 'Gancho': 'done', 'Revisão': 'done'} and 'Roteiro final' in m['text'], 'Atlas delegates, the lead splits work and consolidates')
            check(any('Material das etapas anteriores' in str(c['messages'][-1]['content']) for c in fake.calls), 'Later stage receives earlier results')
            check('Roteiro final' in last('lead')['text'] and 'café' in last('helper')['text'], 'Each saved agent keeps its own part')
            click('.team-node.done .team-card')
            shot('05-equipe-entregue')

            send('@Roteirista @Pesquisa qual título é melhor?')
            settled()
            m = last()
            check(m['text'].count(':** ') == 2 and any('Já disseram' in str(c['messages'][-1]['content']) for c in fake.calls), 'Group round lets each agent see what the others said')
            js("document.querySelector('.thread').scrollTop=0;window.scrollTo(0,9999);document.querySelector('.workspace').scrollTop=9999")
            time.sleep(.3)
            check(js("return scrollY===0&&document.documentElement.scrollHeight<=innerHeight&&document.querySelector('.workspace').scrollTop===0&&document.querySelector('.thread').scrollHeight>document.querySelector('.thread').clientHeight"), 'Only the conversation scrolls, never the window')
            check(has('.jump'), 'Way back to the latest message is offered')
            shot('05b-rolagem')
            click('.jump')

            db = sqlite3.connect(temp + '/data/experience.sqlite3')
            db.execute("INSERT INTO reminders(due,text,done) VALUES(1,'lembrete de teste',0)")
            db.commit()
            command('save_routine', {'routine': {'id': 'r1', 'agentId': 'helper', 'title': 'Rotina de teste', 'prompt': 'Liste pautas', 'schedule': 'daily 09:00', 'enabled': True}})
            db.execute("UPDATE routines SET next_run=CAST(strftime('%s','now') AS INTEGER)-5")
            db.commit()
            wait(lambda: js("return document.querySelectorAll('.toast').length>=2"), 'clock fires', 25)
            wait(lambda: 'Liste pautas' in command('load_thread', {'agentId': 'helper'})[-2]['text'], 'routine ran in background')
            check(True, 'Reminder and routine fire while another chat is open')
            for view, sel in [('06-agentes', '.agents-nav'), ('07-skills', '.skills-nav'), ('08-rotinas', '.routines-nav')]:
                click(sel)
                shot(view)
            click('[aria-label="Opções de Roteirista"]')
            click('.sidebar-agent-options:not([style*="none"]) .nav-item')
            wait(lambda: has('#profile-instructions'), 'profile')
            shot('09-perfil')
            command('set_setting', {'key': 'share_history', 'value': '1'})
            js("localStorage.setItem('orquestra-theme','dark')")
            command('delete_profile', {'id': 'helper'})
            check(all(p['id'] != 'helper' for p in command('list_profiles')), 'Deleting an agent works')
            http('POST', f'/session/{session}/refresh', {})
            wait(lambda: js("return document.querySelectorAll('.message').length>3"), 'reload')
            shot('10-escuro')
            http('POST', f'/session/{session}/window/rect', {'width': 780, 'height': 620})
            check(js("return document.documentElement.scrollWidth<=innerWidth"), 'Small window has no sideways scroll')
            shot('11-janela-pequena')
        except BaseException:
            if session:
                shot('erro')
            raise
        finally:
            if session:
                try:
                    js(f"localStorage.setItem('orquestra-theme',{json.dumps(theme or 'light')})")
                    http('DELETE', f'/session/{session}')
                except (OSError, urllib.error.URLError):
                    pass
            driver.terminate()
            driver.wait(8)
            (args.output / 'report.json').write_text(json.dumps(checks, ensure_ascii=False, indent=2))


if __name__ == '__main__':
    main()
