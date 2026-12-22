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


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--app', type=Path, default=ROOT / 'src-tauri/target/debug/orquestra-ade')
    p.add_argument('--output', type=Path, default=ROOT / 'work/smoke-assistente')
    p.add_argument('--calculator', action='store_true', help='Open the Calculator and operate it through accessibility.')
    p.add_argument('--claude', action='store_true', help='Drive the installed Claude Code CLI against a local stand-in for its API.')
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
        # Busy also covers saving the turn, after the stop button is gone.
        wait(lambda: has('.send-button') and not has('.stop-button') and has('.thread[aria-busy=false]'), 'answer', timeout)
        time.sleep(.3)

    last = lambda agent='sol': command('load_thread', {'agentId': agent})[-1]
    with tempfile.TemporaryDirectory(prefix='assistente-', dir=args.output) as temp, (args.output / 'driver.log').open('w') as log:
        env = {**os.environ, 'ORQUESTRA_DATA_DIR': temp + '/data'}
        fake = ThreadingHTTPServer(('127.0.0.1', 0), Nvidia)
        fake.calls = []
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
        driver = subprocess.Popen([os.environ['TAURI_DRIVER'], '--port', str(a), '--native-port', str(b), '--native-driver', os.environ['WEBKIT_WEBDRIVER']], cwd=ROOT, stdout=log, stderr=log, env=env)
        try:
            wait(lambda: http('GET', '/status'), 'driver')
            session = http('POST', '/session', {'capabilities': {'alwaysMatch': {'tauri:options': {'application': str(args.app.resolve())}}}})['sessionId']
            http('POST', f'/session/{session}/timeouts', {'script': 110000})
            http('POST', f'/session/{session}/window/rect', {'width': 1320, 'height': 860})
            wait(lambda: js("return document.querySelector('#message')&&!document.querySelector('#message').disabled"), 'ready')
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
