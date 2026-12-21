#!/usr/bin/env python3
"""Exercise the real Linux window with an isolated personal database and fixture files."""
import argparse, base64, json, os, shutil, socket, subprocess, tempfile, time, urllib.request
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]

def port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]

def wait(fn, label, timeout=45):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        try:
            value = fn()
            if value:
                return value
        except (OSError, urllib.error.URLError):
            pass
        time.sleep(0.05)
    raise AssertionError('Timeout: ' + label)

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--app', type=Path, default=ROOT / 'src-tauri/target/debug/orquestra-ade')
    p.add_argument('--output', type=Path, default=ROOT / 'work/smoke-agents')
    p.add_argument('--with-local', action='store_true')
    p.add_argument('--with-internet', action='store_true')
    args = p.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    driver = os.environ.get('TAURI_DRIVER') or shutil.which('tauri-driver')
    native = os.environ.get('WEBKIT_WEBDRIVER') or shutil.which('WebKitWebDriver')
    if not driver or not native:
        p.error('Defina TAURI_DRIVER e WEBKIT_WEBDRIVER.')
    a, b = (port(), port())
    base = f'http://127.0.0.1:{a}'
    session = None
    checks = []

    def http(method, path, data=None):
        req = urllib.request.Request(base + path, data=None if data is None else json.dumps(data).encode(), method=method, headers={'Content-Type': 'application/json'})
        with urllib.request.urlopen(req, timeout=180) as response:
            return json.load(response).get('value')

    def js(script):
        return http('POST', f'/session/{session}/execute/sync', {'script': script, 'args': []})

    def ipc(command, params={}):
        result = http('POST', f'/session/{session}/execute/async', {'script': f'const done=arguments[arguments.length-1];window.__TAURI_INTERNALS__.invoke({json.dumps(command)},{json.dumps(params)}).then(value=>done({{ok:true,value}}),error=>done({{ok:false,error:String(error)}}));', 'args': []})
        return result

    def command(name, params={}):
        result = ipc(name, params)
        if not result['ok']:
            raise AssertionError(name + ': ' + result['error'])
        return result.get('value')

    def check(test, label):
        if not test:
            raise AssertionError(label)
        checks.append(label)
        print('PASS ' + label, flush=True)

    def fill(selector, text):
        js(f"const e=document.querySelector({json.dumps(selector)});e.value={json.dumps(text)};e.dispatchEvent(new Event(e.tagName==='SELECT'?'change':'input',{{bubbles:true}}));")

    def click(selector):
        js(f'document.querySelector({json.dumps(selector)}).click()')

    def screenshot(name):
        wait(lambda: js('return Array.from(document.images).filter(i=>i.getClientRects().length).every(i=>i.complete&&i.naturalWidth>0)'), 'images decoded')
        js("document.querySelectorAll('.hero-companion').forEach(e=>e.style.animation='none')")
        (args.output / name).write_bytes(base64.b64decode(http('GET', f'/session/{session}/screenshot')))

    def ready():
        wait(lambda: js("return !!document.querySelector('#message')&&!document.querySelector('#message').disabled&&!document.querySelector('.edit-profile').disabled"), 'window ready')

    def send(text):
        fill('#message', text)
        wait(lambda: js("return !document.querySelector('.send-button')?.disabled"), 'send ready')
        click('.send-button')

    def settled():
        wait(lambda: js("return !document.querySelector('.stop-button')&&!document.querySelector('.edit-profile').disabled"), 'run settled', 120)

    def open_memory():
        click('.memory-nav')
        wait(lambda: js("return document.querySelector('.memory-sheet').open"), 'memory dialog')

    def close_memory():
        click('.memory-sheet .sheet-header button')

    def note(text):
        open_memory()
        fill('#memory-content', text)
        click('.memory-form button')
        wait(lambda: js("return document.querySelector('#memory-content').value===''"), 'note saved')
        close_memory()

    def new_session():
        value = http('POST', '/session', {'capabilities': {'alwaysMatch': {'tauri:options': {'application': str(args.app.resolve())}}}})
        return value['sessionId']
    with tempfile.TemporaryDirectory(prefix='experience-', dir=args.output) as experience, (args.output / 'driver.log').open('w') as log:
        files = Path(experience) / 'fixtures'
        files.mkdir()
        (files / 'nota.txt').write_text('O código de teste é LARANJA-ORQUESTRA.\n')
        (files / '.env').write_text('DUMMY=not-a-real-secret\n')
        process = subprocess.Popen([driver, '--port', str(a), '--native-port', str(b), '--native-driver', native], cwd=ROOT, stdout=log, stderr=log, env={**os.environ, 'ORQUESTRA_DATA_DIR': str(Path(experience) / 'data')})
        try:
            wait(lambda: http('GET', '/status'), 'driver')
            session = new_session()
            http('POST', f'/session/{session}/timeouts', {'script': 180000})
            ready()
            check(js("return document.title==='Orquestra ADE'&&!document.querySelector('.history-section')"), 'App is organized by agents, without recent conversations')
            click('.edit-profile')
            wait(lambda: js("return document.querySelector('.profile-sheet').open"), 'profile dialog')
            check(js("return document.querySelectorAll('.avatar-catalog button').length===7"), 'Character catalog replaces initials')
            screenshot('characters.png')
            fill('#profile-name', 'Ultron')
            click('[aria-label="Personagem Cosmo"]')
            fill('#profile-instructions', 'Ajude de forma objetiva. Utilize as ferramentas quando o usuário pedir.')
            click('.save-profile')
            wait(lambda: js("return document.querySelector('.topbar-title').textContent==='Ultron'&&!document.querySelector('.profile-sheet').open"), 'principal profile saved')
            note('Tenho um gato chamado Mochi.')
            note('Prefiro café preto.')
            note('Uso Linux para trabalhar.')
            note('Gosto de respostas breves.')
            note('Minha cor favorita é verde.')
            click('.new-agent')
            wait(lambda: js("return document.querySelector('.profile-sheet').open"), 'create agent dialog')
            fill('#profile-name', 'Iris')
            click('[aria-label="Personagem Puff"]')
            fill('#profile-instructions', 'Você é um agente de escrita. Responda brevemente em português.')
            fill('#profile-connection', 'claude')
            fill('#profile-model', 'opus-escolhido-pelo-usuario')
            click('.save-profile')
            wait(lambda: js("return document.querySelector('.topbar-title').textContent==='Iris'&&!document.querySelector('.profile-sheet').open"), 'agent created')
            profiles = command('list_profiles')
            iris = next((a for a in profiles if a['name'] == 'Iris'))
            check(iris['connection'] == 'claude' and iris['model'] == 'opus-escolhido-pelo-usuario', 'Agent stores its own connection and exact model')
            check(command('list_memories', {'agentId': iris['id']}) == [], 'New agent cannot see principal memories')
            note('Meu trabalho de escrita é sobre uma biblioteca lunar.')
            click('.engine-pill')
            wait(lambda: js("return document.querySelector('.engine-sheet').open"), 'engine dialog')
            click('.engine-option:nth-of-type(2)')
            if js("return document.querySelector('.engine-sheet').open"):
                js("document.querySelectorAll('.engine-option')[1].click()")
            send('Vamos organizar um projeto de escrita.')
            wait(lambda: js("return document.querySelector('.assistant .message-text')?.textContent.length>10"), 'mock streaming')
            click('.stop-button')
            settled()
            check(js("return !!document.querySelector('.message-note')"), 'Cancellation preserves partial text in the agent thread')
            click('.principal-card')
            ready()
            check(js("return document.querySelector('.topbar-title').textContent==='Ultron'"), 'Principal personalization stays separate from agent personalization')
            check(len(command('list_memories', {'agentId': 'sol'})) == 5, 'Principal retains only its own memories')
            screenshot('agents.png')
            http('DELETE', f'/session/{session}')
            session = None
            session = new_session()
            http('POST', f'/session/{session}/timeouts', {'script': 180000})
            ready()
            check(js("return document.querySelector('.topbar-title').textContent==='Ultron'&&document.querySelectorAll('.agent-card').length===1"), 'Names, characters and agent list survive restart')
            command('load_thread', {'agentId': iris['id']})
            click('.agent-card')
            ready()
            check(js("return document.querySelectorAll('.message').length===2"), 'Each agent resumes its same continuous thread')
            iris['connection'] = 'local'
            iris['model'] = 'orquestra-local'
            iris['permissions'] = {'files': True, 'internet': False, 'applications': False, 'screen': False, 'folders': [str(files)]}
            command('save_profile', {'profile': iris})
            http('DELETE', f'/session/{session}')
            session = None
            session = new_session()
            http('POST', f'/session/{session}/timeouts', {'script': 180000})
            ready()
            output = command('run_tool', {'agentId': iris['id'], 'name': 'read_file', 'args': {'path': str(files / 'nota.txt')}})
            check('LARANJA-ORQUESTRA' in output['text'], 'Real file tool reads only the authorized fixture')
            check(not ipc('run_tool', {'agentId': iris['id'], 'name': 'read_file', 'args': {'path': '/etc/passwd'}})['ok'], 'File tool refuses paths outside allowed folders')
            check(not ipc('run_tool', {'agentId': iris['id'], 'name': 'read_file', 'args': {'path': str(files / '.env')}})['ok'], 'File tool does not read credentials')
            check(not ipc('run_tool', {'agentId': iris['id'], 'name': 'read_webpage', 'args': {'url': 'https://example.com'}})['ok'], 'Internet tool respects disabled permission')
            if args.with_local:
                send(f'Use a ferramenta read_file para ler o arquivo {files}/nota.txt e me diga qual é o código de teste.')
                settled()
                check(js("return Array.from(document.querySelectorAll('.assistant .message-text')).at(-1)?.textContent.includes('LARANJA-ORQUESTRA')"), 'Local model calls a real file tool and uses its result')
                screenshot('file-tool.png')
                click('.principal-card')
                ready()
                command('index_memory', {'agentId': 'sol'})
                status = command('embedding_status', {'agentId': 'sol'})
                check(status['available'] and status['indexed'] >= 5, 'Local encoder stores semantic embeddings per agent')
                send('Qual é o nome do meu animal de estimação?')
                settled()
                check(js("return Array.from(document.querySelectorAll('.assistant .message-text')).at(-1)?.textContent.includes('Mochi')"), 'Principal retrieves a memory by meaning instead of matching words')
                screenshot('semantic-memory.png')
                principal = next((a for a in command('list_profiles') if a['id'] == 'sol'))
                principal['permissions']['applications'] = True
                command('save_profile', {'profile': principal})
                send('Use a ferramenta open_application para abrir org.gnome.Nautilus.desktop.')
                wait(lambda: js("return !!document.querySelector('.approval-actions')"), 'application approval', 60)
                screenshot('approval.png')
                click('.approval-actions .secondary-button')
                settled()
                check(js("return Array.from(document.querySelectorAll('.tool-activity-title small')).some(e=>e.textContent==='Recusado')"), 'Model must await confirmation before opening an application')
                principal['permissions']['applications'] = False
                command('save_profile', {'profile': principal})
                send(f'Use delegate_agent para pedir ao agente {iris['id']} uma frase breve de boas-vindas em português.')
                settled()
                check(js("return Array.from(document.querySelectorAll('.tool-activity-title strong')).some(e=>e.textContent==='Delegar a um agente')"), 'Principal can delegate a real task to a created local agent')
            if args.with_internet:
                iris['permissions']['internet'] = True
                command('save_profile', {'profile': iris})
                page = command('run_tool', {'agentId': iris['id'], 'name': 'read_webpage', 'args': {'url': 'https://example.com'}})
                check('example' in page['text'].lower() and len(page['text']) > 60, 'Internet reader fetches a real public page')
                check(not ipc('run_tool', {'agentId': iris['id'], 'name': 'read_webpage', 'args': {'url': 'https://127.0.0.1/'}})['ok'], 'Web reader refuses internal/private destinations')
                search = ipc('run_tool', {'agentId': iris['id'], 'name': 'web_search', 'args': {'query': 'Rust programming language official'}})
                check(search['ok'], 'Internet search returns real results')
            (args.output / 'report.json').write_text(json.dumps({'status': 'passed', 'checks': checks}, ensure_ascii=False, indent=2))
        except Exception as e:
            if session:
                try:
                    screenshot('failure.png')
                    (args.output / 'failure.html').write_text(js('return document.documentElement.outerHTML'))
                except Exception:
                    pass
            (args.output / 'report.json').write_text(json.dumps({'status': 'failed', 'checks': checks, 'error': str(e)}, ensure_ascii=False, indent=2))
            raise
        finally:
            try:
                if session:
                    http('DELETE', f'/session/{session}')
            finally:
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
if __name__ == '__main__':
    main()
