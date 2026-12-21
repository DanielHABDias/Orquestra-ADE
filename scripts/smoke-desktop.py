#!/usr/bin/env python3
"""Exercise the real Linux window with an isolated personal database and fixture files."""
import argparse, base64, json, os, shutil, socket, subprocess, tempfile, time, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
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

class ModelFixture(BaseHTTPRequestHandler):
    def do_GET(self):
        self.reply('application/json', json.dumps({
            'data': [{'id': 'orquestra-local'}, {'id': 'modelo-de-teste'}],
        }))

    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        delta = {'choices': [{'delta': {'content': request['model']}}]}
        self.reply('text/event-stream', f'data: {json.dumps(delta)}\n\ndata: [DONE]\n\n')

    def reply(self, content_type, data):
        self.send_response(200)
        self.send_header('Content-Type', content_type)
        self.end_headers()
        self.wfile.write(data.encode())

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--app', type=Path, default=ROOT / 'src-tauri/target/debug/orquestra-ade')
    p.add_argument('--output', type=Path, default=ROOT / 'work/smoke-agents')
    p.add_argument('--with-local', action='store_true')
    p.add_argument('--with-model-switch', action='store_true', help='Test switching models with an isolated local server in a debug build.')
    p.add_argument('--with-internet', action='store_true')
    p.add_argument('--with-media', action='store_true', help='Exercise local attachments and record from a test audio source.')
    args = p.parse_args()
    if args.with_media and not args.with_local:
        p.error('--with-media exige --with-local.')
    if args.with_model_switch and args.with_local:
        p.error('Execute --with-model-switch e --with-local separadamente.')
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
        wait(lambda: js("return document.querySelector('#message')?.getClientRects().length&&!document.querySelector('#message').disabled&&!document.querySelector('.settings-button').disabled"), 'window ready')

    def send(text):
        fill('#message', text)
        wait(lambda: js("return !document.querySelector('.send-button')?.disabled"), 'send ready')
        click('.send-button')

    def settled():
        wait(lambda: js("return !document.querySelector('.stop-button')&&!document.querySelector('.settings-button').disabled"), 'run settled', 120)

    def open_options():
        click('.settings-button')
        wait(lambda: js("return !!document.querySelector('.settings-page')"), 'settings page')

    def open_memory():
        open_options()
        click('.memory-nav')
        wait(lambda: js("return document.querySelector('.memory-sheet').open"), 'memory dialog')

    def close_memory():
        click('.memory-sheet .sheet-header button')
        click('.settings-page .page-header button')

    def note(text):
        open_memory()
        fill('#memory-content', text)
        click('.memory-form button')
        wait(lambda: js("return document.querySelector('#memory-content').value===''"), 'note saved')
        close_memory()

    def key_to(selector, text):
        element = http('POST', f'/session/{session}/element', {'using': 'css selector', 'value': selector})['element-6066-11e4-a52e-4f735466cecf']
        http('POST', f'/session/{session}/element/{element}/value', {'text': text})

    def new_session():
        value = http('POST', '/session', {'capabilities': {'alwaysMatch': {'tauri:options': {'application': str(args.app.resolve())}}}})
        return value['sessionId']
    with tempfile.TemporaryDirectory(prefix='experience-', dir=args.output) as experience, (args.output / 'driver.log').open('w') as log:
        files = Path(experience) / 'fixtures'
        files.mkdir()
        (files / 'nota.txt').write_text('O código de teste é LARANJA-ORQUESTRA.\n')
        (files / '.env').write_text('DUMMY=not-a-real-secret\n')
        test_env = {**os.environ, 'ORQUESTRA_DATA_DIR': str(Path(experience) / 'data')}
        fixture = None
        if args.with_model_switch:
            fixture = ThreadingHTTPServer(('127.0.0.1', 0), ModelFixture)
            test_env['ORQUESTRA_LOCAL_PORT'] = str(fixture.server_port)
            Thread(target=fixture.serve_forever, daemon=True).start()
        process = subprocess.Popen([driver, '--port', str(a), '--native-port', str(b), '--native-driver', native], cwd=ROOT, stdout=log, stderr=log, env=test_env)
        try:
            wait(lambda: http('GET', '/status'), 'driver')
            session = new_session()
            http('POST', f'/session/{session}/timeouts', {'script': 180000})
            ready()
            check(js("return document.title==='Orquestra ADE'&&!document.querySelector('.history-section')"), 'App is organized by agents, without recent conversations')
            check(js("return document.querySelector('.topbar-title').textContent==='Atlas' && !!document.querySelector('.atlas-nav .character-ceramic') && !!document.querySelector('.sidebar-bottom .settings-button')"), 'Desktop opens with Atlas and Settings in the sidebar')
            http('POST', f'/session/{session}/window/rect', {'width': 760, 'height': 600})
            check(js("const box = document.querySelector('#message').getBoundingClientRect(); return box.bottom <= innerHeight && box.right <= innerWidth && document.documentElement.scrollWidth <= innerWidth"), 'Composer is visible at the minimum native window size')
            screenshot('atlas-compact.png')
            check(js("return !document.querySelector('.settings-page,.tools-nav,.memory-nav,.agent-model')"), 'Technical controls stay off the Atlas conversation')
            key_to('.settings-button', '\ue007')
            check(js("return !!document.querySelector('.settings-page')"), 'Keyboard opens the separate settings page')
            key_to('.settings-page .page-header button', '\ue007')
            check(js("return !document.querySelector('.settings-page')"), 'Keyboard returns to the conversation')
            if args.with_local:
                send('Quanto é dois mais dois? Responda em português.')
                settled()
                check(js("return Array.from(document.querySelectorAll('.assistant .message-text')).at(-1)?.textContent.match(/quatro|4/i) !== null && !!document.querySelector('.assistant .message-text')"), 'Atlas answers on the actual local model')
            if args.with_media:
                from PIL import Image, ImageDraw, ImageFont
                photo = files / 'cartao.png'
                image = Image.new('RGB', (800, 240), 'white')
                font = ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf', 60)
                ImageDraw.Draw(image).text((25, 80), 'CARTAO ORQUESTRA', font=font, fill='black')
                image.save(photo)
                image.save(files / 'cartao.jpg')
                check('CARTAO ORQUESTRA' in command('extract_attachment', {'name': 'cartao.jpg', 'bytes': list((files / 'cartao.jpg').read_bytes())}), 'Local OCR extracts text from a JPEG photo')
                pdf = files / 'cartao.pdf'
                pdf.write_bytes(b'%PDF-invalid')
                check(not ipc('extract_attachment', {'name': pdf.name, 'bytes': list(pdf.read_bytes())})['ok'], 'Invalid PDF is rejected')
                key_to('input[type=file][accept*=".pdf"]', str(photo.resolve()))
                wait(lambda: js("return document.querySelector('.composer-attachment')?.textContent.includes('cartao.png')"), 'photo attached')
                click('.composer-attachment button')
                key_to('input[type=file][accept*=".pdf"]', str((files / 'nota.txt').resolve()))
                wait(lambda: js("return document.querySelector('.composer-attachment')?.textContent.includes('nota.txt')"), 'file attached')
                send('Qual é o código de teste do anexo?')
                settled()
                check(js("return Array.from(document.querySelectorAll('.assistant .message-text')).at(-1)?.textContent.includes('LARANJA-ORQUESTRA')"), 'Selected text file reaches the real local model')
                audio_sink = os.environ['ORQUESTRA_SMOKE_AUDIO_SINK']
                click('.record-button')
                wait(lambda: js("return document.querySelector('.record-button.recording')"), 'microphone started')
                time.sleep(0.8)
                subprocess.run(['/usr/bin/ffmpeg', '-nostdin', '-loglevel', 'error', '-re', '-f', 'lavfi',
                    '-i', "flite=text=The orchestra is ready to play.", '-f', 'pulse', '-device', audio_sink, 'Orquestra smoke test'],
                    timeout=15, check=True)
                time.sleep(0.7)
                click('.record-button')
                wait(lambda: js("return document.querySelector('#message').value.toLowerCase().includes('orchestra')"), 'Whisper transcript in composer', timeout=150)
                check(js("return !document.querySelector('.record-button.recording')"), 'Recording and local Whisper transcription return editable text')
                screenshot('transcription.png')
                fill('#message', '')
            key_to('[aria-label="Opções de Atlas"]', '\ue007')
            check(js("return document.querySelector('.agent-more').getAttribute('aria-expanded')==='true'"), 'Keyboard opens Atlas options')
            key_to('[aria-label="Opções de Atlas"]', '\ue00c')
            check(js("return document.querySelector('.agent-more').getAttribute('aria-expanded')==='false'"), 'Escape closes Atlas options')
            click('[aria-label="Opções de Atlas"]')
            edit = http('POST', f'/session/{session}/element', {'using': 'css selector', 'value': '.sidebar-agent-options button'})['element-6066-11e4-a52e-4f735466cecf']
            http('POST', f'/session/{session}/element/{edit}/click', {})
            wait(lambda: js("return !!document.querySelector('.profile-page')"), 'profile page')
            check(js("return document.querySelectorAll('.avatar-catalog button').length===7"), 'Character catalog replaces initials')
            screenshot('characters.png')
            fill('#profile-name', 'Ultron')
            click('[aria-label="Personagem Cosmo"]')
            fill('#profile-instructions', 'Ajude de forma objetiva. Utilize as ferramentas quando o usuário pedir.')
            click('.save-profile')
            wait(lambda: js("return document.querySelector('.topbar-title').textContent==='Ultron'&&!document.querySelector('.profile-page')"), 'principal profile saved')
            note('Tenho um gato chamado Mochi.')
            note('Prefiro café preto.')
            note('Uso Linux para trabalhar.')
            note('Gosto de respostas breves.')
            note('Minha cor favorita é verde.')
            check(js("return !!document.querySelector('.atlas-nav .character-cosmo')"), 'Atlas uses its saved avatar in the sidebar')
            click('.add-agent')
            wait(lambda: js("return !!document.querySelector('.profile-page')"), 'create agent page')
            fill('#profile-name', 'Iris')
            check(js("return document.querySelector('.avatar-catalog button')?.getClientRects().length && !!document.querySelector('.upload-avatar input') && !document.querySelector('.permissions-fieldset,.profile-options')"), 'New agent exposes appearance and image upload without permission controls')
            fill('input[maxlength="80"]', 'Escrita')
            fill('textarea[maxlength="600"]', 'Organiza rascunhos e revisões.')
            fill('#profile-connection', 'local')
            fill('#profile-model', 'orquestra-local')
            click('.save-profile')
            wait(lambda: js("return document.querySelector('.topbar-title').textContent==='Iris'&&!document.querySelector('.profile-page')"), 'agent created')
            check(js("return !!document.querySelector('.sidebar-agent.is-current .character-puff') && !!document.querySelector('[aria-label=\"Opções de Iris\"]')"), 'New agent appears with an avatar and options in the sidebar')
            click('[aria-label="Opções de Iris"]')
            screenshot('sidebar-agents.png')
            click('[aria-label="Opções de Iris"]')
            profiles = command('list_profiles')
            iris = next((a for a in profiles if a['name'] == 'Iris'))
            check(iris['connection'] == 'local' and iris['model'] == 'orquestra-local' and iris['specialty'] == 'Escrita' and iris['description'] == 'Organiza rascunhos e revisões.', 'Agent stores its own connection and exact model')
            check(all(iris['permissions'][key] for key in ('files', 'internet', 'applications', 'screen')), 'Fresh agent receives all shared tools')
            check(command('list_memories', {'agentId': iris['id']}) == [], 'New agent cannot see principal memories')
            note('Meu trabalho de escrita é sobre uma biblioteca lunar.')
            open_options()
            click('.diagnostics-button')
            wait(lambda: js("return document.querySelector('.engine-sheet').open"), 'engine dialog')
            click('.engine-option:nth-of-type(2)')
            if js("return document.querySelector('.engine-sheet').open"):
                js("document.querySelectorAll('.engine-option')[1].click()")
            click('.settings-page .page-header button')
            send('Vamos organizar um projeto de escrita.')
            wait(lambda: js("return document.querySelector('.assistant .message-text')?.textContent.length>10"), 'mock streaming')
            click('.stop-button')
            settled()
            check(js("return !!document.querySelector('.message-note')"), 'Cancellation preserves partial text in the agent thread')
            click('.atlas-nav')
            ready()
            check(js("return document.querySelector('.topbar-title').textContent==='Ultron'"), 'Principal personalization stays separate from agent personalization')
            check(len(command('list_memories', {'agentId': 'sol'})) == 5, 'Principal retains only its own memories')
            click('.agents-nav')
            check(js("return document.querySelector('.agent-card').textContent.includes('Escrita')"), 'Directory displays the agent specialty')
            screenshot('agents.png')
            click('.agent-card')
            http('DELETE', f'/session/{session}')
            session = None
            session = new_session()
            http('POST', f'/session/{session}/timeouts', {'script': 180000})
            ready()
            check(js("return document.querySelector('.topbar-title').textContent==='Ultron'"), 'Restart returns to Atlas even when an agent was open')
            click('.sidebar-agent-link:not(.atlas-nav)')
            ready()
            check(js("return document.querySelectorAll('.message').length===2"), 'Each agent resumes its same continuous thread')
            if args.with_model_switch:
                options = wait(lambda: js("const options = Array.from(document.querySelector('.agent-model').options, option => option.value); return options.length > 1 ? options : null"), 'two local models')
                new_model = next(model for model in options if model != iris['model'])
                fill('.agent-model', new_model)
                wait(lambda: next(a for a in command('list_profiles') if a['id'] == iris['id'])['model'] == new_model, 'model switched')
                ready()
                check(js("return document.querySelectorAll('.message').length===2"), 'Header model switch preserves the agent thread')
                send('Qual modelo recebeu este turno?')
                settled()
                check(js("return document.querySelectorAll('.message').length===4 && Array.from(document.querySelectorAll('.assistant .message-text')).at(-1)?.textContent==='modelo-de-teste'"), 'The next turn uses the selected model')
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
            check(bool(command('run_tool', {'agentId': iris['id'], 'name': 'list_applications', 'args': {}})['text']), 'Existing profiles also receive shared tools')
            if args.with_local:
                click('.agents-nav')
                click('.agent-card')
                ready()
                send(f'Use a ferramenta read_file para ler o arquivo {files}/nota.txt e me diga qual é o código de teste.')
                settled()
                check(js("return Array.from(document.querySelectorAll('.assistant .message-text')).at(-1)?.textContent.includes('LARANJA-ORQUESTRA')"), 'Local model calls a real file tool and uses its result')
                screenshot('file-tool.png')
                click('.atlas-nav')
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
                if fixture:
                    fixture.shutdown()
                    fixture.server_close()
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
if __name__ == '__main__':
    main()
