#!/usr/bin/env python3
"""Exercise assistant mode, subagents, skills and routines in the real window.

Uses a temporary database and a local stand-in for NVIDIA. With --calculator,
the stand-in decides the steps and Atlas really operates the Calculator.
"""
import argparse, base64, json, os, re, sqlite3, subprocess, tempfile, time, urllib.error, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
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


class Nvidia(BaseHTTPRequestHandler):
    """Chooses an answer from the request, like a model that follows instructions."""
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        self.server.calls.append(body)
        messages = body['messages']
        last = messages[-1]
        text = last['content'] if isinstance(last['content'], str) else ''
        events = []
        first = next(m['content'] for m in reversed(messages) if m['role'] == 'user')
        if 'Calculadora' in first:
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
            time.sleep(1.5)
            events = [{'delta': {'content': 'Entrega: ' + text[:50]}}]
        self.send_response(200)
        self.send_header('Content-Type', 'text/event-stream')
        self.end_headers()
        for e in events + [{'delta': {}, 'finish_reason': 'stop'}]:
            self.wfile.write(f'data: {json.dumps({"choices": [e]})}\n\n'.encode())
        self.wfile.write(b'data: [DONE]\n\n')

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


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--app', type=Path, default=ROOT / 'src-tauri/target/debug/orquestra-ade')
    p.add_argument('--output', type=Path, default=ROOT / 'work/smoke-assistente')
    p.add_argument('--calculator', action='store_true', help='Open the Calculator and operate it through accessibility.')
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

    click = lambda s: js(f'document.querySelector({json.dumps(s)}).click()')
    has = lambda s: js(f'return !!document.querySelector({json.dumps(s)})')
    fill = lambda s, t: js(f"const e=document.querySelector({json.dumps(s)});e.value={json.dumps(t)};e.dispatchEvent(new Event(e.tagName==='SELECT'?'change':'input',{{bubbles:true}}))")

    def shot(name):
        time.sleep(.35)
        (args.output / f'{name}.png').write_bytes(base64.b64decode(http('GET', f'/session/{session}/screenshot')))

    def send(text):
        fill('#message', text)
        wait(lambda: js("return !document.querySelector('.send-button')?.disabled"), 'send ready')
        click('.send-button')

    def settled(timeout=90):
        wait(lambda: has('.send-button') and not has('.stop-button'), 'answer', timeout)
        time.sleep(.3)

    last = lambda agent='sol': command('load_thread', {'agentId': agent})[-1]
    with tempfile.TemporaryDirectory(prefix='assistente-', dir=args.output) as temp, (args.output / 'driver.log').open('w') as log:
        env = {**os.environ, 'ORQUESTRA_DATA_DIR': temp + '/data'}
        fake = ThreadingHTTPServer(('127.0.0.1', 0), Nvidia)
        fake.calls = []
        env.pop('NVIDIA_API_KEY', None)
        env['ORQUESTRA_NIM_TEST_PORT'] = str(fake.server_port)
        Thread(target=fake.serve_forever, daemon=True).start()
        driver = subprocess.Popen([os.environ['TAURI_DRIVER'], '--port', str(a), '--native-port', str(b), '--native-driver', os.environ['WEBKIT_WEBDRIVER']], cwd=ROOT, stdout=log, stderr=log, env=env)
        try:
            wait(lambda: http('GET', '/status'), 'driver')
            session = http('POST', '/session', {'capabilities': {'alwaysMatch': {'tauri:options': {'application': str(args.app.resolve())}}}})['sessionId']
            http('POST', f'/session/{session}/timeouts', {'script': 110000})
            http('POST', f'/session/{session}/window/rect', {'width': 1320, 'height': 860})
            wait(lambda: js("return document.querySelector('#message')&&!document.querySelector('#message').disabled"), 'ready')
            theme = js("return localStorage.getItem('orquestra-theme')")
            shot('01-inicio')
            wait(lambda: js("return [...document.querySelector('.agent-model').options].some(o=>o.value.startsWith('nim:'))"), 'NVIDIA option')
            fill('.agent-model', 'nim:' + MODEL)
            wait(lambda: command('list_profiles')[0]['connection'] == 'nim', 'Atlas on NVIDIA')
            click('.settings-button')
            wait(lambda: has('.assistant-mode'), 'settings')
            click('.assistant-mode')
            wait(lambda: command('get_settings')['assistantMode'], 'assistant mode')
            shot('02-configuracoes')
            click('.page-header button')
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
