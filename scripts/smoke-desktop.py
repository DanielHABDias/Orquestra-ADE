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

def portuguese_sample(path):
    import ctypes as c
    lib = c.CDLL('libespeak-ng.so.1')
    rate = lib.espeak_Initialize(2, 0, None, 0)
    with path.open('wb') as sample:
        @c.CFUNCTYPE(c.c_int, c.c_void_p, c.c_int, c.c_void_p)
        def receive(data, size, events):
            if data:
                sample.write(c.string_at(data, size * 2))
            return 0
        lib.espeak_SetSynthCallback(receive)
        lib.espeak_SetVoiceByName(b'pt-br')
        text = 'Qual é a previsão do tempo para amanhã em Belo Horizonte?'.encode()
        lib.espeak_Synth(text, len(text)+1, 0, 1, 0, 1, None, None)
        lib.espeak_Terminate()
    return str(rate)

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--app', type=Path, default=ROOT / 'src-tauri/target/debug/orquestra-ade')
    p.add_argument('--output', type=Path, default=ROOT / 'work/smoke-agents')
    p.add_argument('--with-local', action='store_true')
    p.add_argument('--with-model-switch', action='store_true', help='Test switching models with an isolated local server in a debug build.')
    p.add_argument('--with-internet', action='store_true')
    p.add_argument('--with-codex', action='store_true', help='Use the ChatGPT login with a synthetic programming task.')
    p.add_argument('--with-atlas-team', action='store_true', help='Exercise real local agent creation and delegation independently of semantic memory.')
    p.add_argument('--verify-search', choices=['nim','offline'])
    p.add_argument('--with-nim-calculator', action='store_true', help='Authorize one actual Calculator launch during the local NIM fixture test.')
    p.add_argument('--team-fixture',action='store_true')
    p.add_argument('--reader',action='store_true')
    p.add_argument('--with-nim-fixture', action='store_true')
    p.add_argument('--workflow',choices=['local','fixture','mixed'])
    p.add_argument('--with-ui-review', action='store_true', help='Local UI review with synthetic speech, attachments, app launch and a local delegation.')
    p.add_argument('--with-voice', action='store_true')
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
        wait(lambda: js("return !document.querySelector('.stop-button')&&document.querySelector('.thread').getAttribute('aria-busy')!=='true'"), 'run settled', 120)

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
        if args.verify_search=='offline':
            test_env['ORQUESTRA_TEST_OFFLINE']='1'
        if args.team_fixture:
            import team_fixture
            fixture=ThreadingHTTPServer(('127.0.0.1',0),team_fixture.TeamFixture)
            fixture.calls=[]
            team_fixture.setup(test_env,experience,fixture)
            Thread(target=fixture.serve_forever,daemon=True).start()
        elif args.with_nim_fixture or args.verify_search:
            import nim_fixture
            fixture = ThreadingHTTPServer(('127.0.0.1',0), nim_fixture.NimFixture)
            fixture.calls=[]
            fixture.files=files.resolve()
            files.chmod(0o700)
            test_env.pop('NVIDIA_API_KEY',None)
            test_env['ORQUESTRA_NIM_TEST_PORT']=str(fixture.server_port)
            Thread(target=fixture.serve_forever,daemon=True).start()
        elif args.workflow=='mixed':
            import flow_providers
            fixture=ThreadingHTTPServer(('127.0.0.1',0),flow_providers.Fixture)
            fixture.local=[]
            fixture.remote=[]
            test_env['ORQUESTRA_LOCAL_PORT']=str(fixture.server_port)
            test_env['ORQUESTRA_NIM_TEST_PORT']=str(fixture.server_port)
            test_env.pop('NVIDIA_API_KEY',None)
            Thread(target=fixture.serve_forever,daemon=True).start()
        elif args.workflow=='fixture':
            import workflow_smoke
            fixture=ThreadingHTTPServer(('127.0.0.1',0), workflow_smoke.FlowFixture)
            fixture.calls=[]
            test_env['ORQUESTRA_LOCAL_PORT']=str(fixture.server_port)
            Thread(target=fixture.serve_forever,daemon=True).start()
        elif args.with_model_switch:
            fixture = ThreadingHTTPServer(('127.0.0.1', 0), ModelFixture)
            test_env['ORQUESTRA_LOCAL_PORT'] = str(fixture.server_port)
            Thread(target=fixture.serve_forever, daemon=True).start()
        process = subprocess.Popen([driver, '--port', str(a), '--native-port', str(b), '--native-driver', native], cwd=ROOT, stdout=log, stderr=log, env=test_env)
        try:
            wait(lambda: http('GET', '/status'), 'driver')
            session = new_session()
            http('POST', f'/session/{session}/timeouts', {'script': 180000})
            ready()
            if args.team_fixture:
                team_fixture.exercise(fixture,check,wait,js,fill,click,ready,send,settled,command,ipc,screenshot)
                profiles=command('list_profiles')
                before={p['id']:command('load_thread',{'agentId':p['id']}) for p in profiles}
                http('DELETE', f'/session/{session}')
                session=None
                session=new_session()
                ready()
                check(profiles==command('list_profiles'),'Restart preserves provider, instructions and skills')
                check(all(command('load_thread',{'agentId':k})==v for k,v in before.items()),'Restart preserves all three histories')
                check(len(fixture.calls)==4,'Restart never replays a delegation')
                (args.output/'report.json').write_text(json.dumps(dict(status='passed',checks=checks),indent=2))
                return
            if args.reader:
                import re
                check(bool(fixture),'Isolated NIM fixture available')
                wait(lambda:js("return [...document.querySelector('.agent-model').options].some(o=>o.value.startsWith('nim:'))"),'NIM selector')
                fill('.agent-model','nim:'+nim_fixture.MODEL)
                wait(lambda:command('list_profiles')[0]['connection']=='nim','Atlas selector')
                ready()
                def ask(prompt,expected=None,allow=True):
                    send(prompt)
                    if expected:
                        wait(lambda:js("return !!document.querySelector('.approval-actions')"),'local consent '+prompt,12)
                        preview=js("return document.querySelector('.approval-actions').parentElement.textContent")
                        assert expected in preview and 'NVIDIA' not in preview,preview
                        click('.approval-actions '+('.primary-button' if allow else '.secondary-button'))
                    settled()
                    return command('load_thread',{'agentId':'sol'})[-1]['text']
                url='https://example.org/'
                check('recusou' in ask('Abra '+url,url,False),'URL denial')
                def open_reader():
                    answer=ask('Abra '+url,url)
                    match=re.search(r'Leitor ([a-f0-9]{12}) · janela (\d+)',answer)
                    assert match,answer
                    return match.groups()
                rid,xid=open_reader()
                check(True,'Public HTTPS text opened in an isolated WebKit view')
                identity=ask('Identifique a janela '+xid)
                check(identity.startswith(xid+' · ') and 'PID ' in identity,'Identify selected X11 reader without titles')
                check('recusou' in ask('Foque a janela '+xid,identity,False),'Focus denial')
                result=ask('Foque a janela '+xid,identity)
                check('Foco confirmado' in result,'Active X11 target verified')
                script=str(ROOT/'src-tauri/src/windows.py')
                for label,env,token in [('stale ID',os.environ,identity+'x'),('Wayland simulated',dict(os.environ,XDG_SESSION_TYPE='wayland'),identity)]:
                    check(subprocess.run(['/usr/bin/python3','-I',script,'foque',xid,token],env=env,capture_output=True,timeout=6).returncode!=0,'Safe refusal '+label)
                rid2,xid2=open_reader()
                identity2=ask('Identifique a janela '+xid2)
                check(rid!=rid2 and xid2!=xid and 'Foco confirmado' in ask('Foque a janela '+xid2,identity2),'Second isolated window focused')
                check('recusou' in ask('Amplie o leitor '+rid,rid,False),'Reader zoom denied')
                answer=ask('Amplie o leitor '+rid,rid)
                assert 'Texto ampliado no leitor '+rid in answer,answer
                check(True,'ATK action verified on the selected first reader')
                probe="""import gi
gi.require_version('Wnck','3.0')
from gi.repository import Wnck
s=Wnck.Screen.get_default()
s.force_update()
print(s.get_active_window().get_xid())"""
                check(subprocess.check_output(['/usr/bin/python3','-I','-c',probe],text=True,stderr=subprocess.DEVNULL).strip()==xid2,'Zoom did not change the active second window')
                check(not fixture.calls,'No URL, window identity or content sent to NIM')
                check(not ipc('run_tool',dict(agentId='sol',name='atlas_reader',args={'url':url}))['ok'],'Manual tool bypass refused')
                screenshot('reader-chat.png')
                fill('.agent-model','orquestra-local')
                wait(lambda:command('list_profiles')[0]['connection']=='local','restore Qwen')
                (args.output/'report.json').write_text(json.dumps(dict(status='passed',checks=checks),indent=2))
                return
            if args.workflow=='mixed':
                def reopen():
                    nonlocal session
                    http('DELETE',f'/session/{session}')
                    session=new_session()
                    ready()
                flow_providers.exercise(fixture,check,wait,js,fill,click,ready,command,screenshot,reopen)
                (args.output/'report.json').write_text(json.dumps(dict(status='passed',checks=checks),indent=2))
                return
            if args.workflow:
                import workflow_smoke
                for ident,name in [('writer','Redação'),('reviewer','Conferência'),('editor','Síntese')]:
                    profile=dict(command('list_profiles')[0],id=ident,name=name,instructions='Responda em português com até 40 palavras.',avatar='pixel')
                    command('save_profile',{'profile':profile})
                http('DELETE', f'/session/{session}')
                session=None
                session=new_session()
                ready()
                def restart():
                    nonlocal session
                    http('DELETE', f'/session/{session}')
                    session=new_session()
                    ready()
                def drag(selector,dx,dy):
                    x,y=js("const b=document.querySelector("+json.dumps(selector)+").getBoundingClientRect();return [Math.round(b.x+38),Math.round(b.y+40)]")
                    actions=[dict(type='pointerMove',x=x,y=y,duration=50),dict(type='pointerDown',button=0),dict(type='pointerMove',x=x+dx,y=y+dy,duration=300),dict(type='pointerUp',button=0)]
                    http('POST',f'/session/{session}/actions',{'actions':[dict(type='pointer',id='pointer',parameters={'pointerType':'mouse'},actions=actions)]})
                result=workflow_smoke.exercise(args.workflow,fixture,check,wait,js,fill,click,ready,command,screenshot,restart,drag)
                (args.output/'report.json').write_text(json.dumps(dict(status='passed',mode=args.workflow,checks=checks,result=result),ensure_ascii=False,indent=2))
                return
            if args.verify_search:
                import re
                wait(lambda:js("return [...document.querySelector('.agent-model').options].some(o=>o.value.startsWith('nim:'))"),'NIM option')
                fill('.agent-model','nim:'+nim_fixture.MODEL)
                wait(lambda:command('list_profiles')[0]['connection']=='nim','Atlas selection')
                ready()
                results=[]
                for i,question in enumerate(['Descreva Vingadores: Doomsday sem spoilers','Quando estreia Vingadores: Doomsday?', 'Qual é a versão atual do Rust?', 'Liste os aplicativos']):
                    send(question)
                    if i<3:
                        wait(lambda:js("return !!document.querySelector('.approval-actions')"),'search consent')
                        check(js("return document.querySelector('.approval-actions').parentElement.textContent.includes('Pesquisar na internet')"),'Natural question triggers search')
                        click('.approval-actions .primary-button')
                    settled()
                    msg=command('load_thread',{'agentId':'sol'})[-1]
                    tools=[t['name'] for t in msg['tools']]
                    answer=msg['text']
                    if i==3:
                        check(tools==['list_applications'] and '.desktop' in answer,'Local task only uses local tool')
                    elif args.verify_search=='offline':
                        check(tools==['web_search'] and msg['tools'][0]['status']=='failed' and 'Não consegui confirmar' in answer and not re.search(r'https://|[0-9]',answer),'No invented facts or citations offline')
                    else:
                        check(tools==['web_search'] and 'Fontes consultadas' in answer,'Search reads supporting pages')
                        if i==0:
                            check('direção' in answer and not re.search(r'2012|bilh|US[$]|trailer final|dezembro',answer.split('Fontes consultadas')[0]),'Spoiler-free premise without unsupported revenue or date')
                        elif i==1:
                            check('Brasil' in answer and 'ingresso.com/noticias/' in answer and '16 de dezembro de 2026' in answer,'Brazilian release date matches inspected announcement')
                        else:
                            check('blog.rust-lang.org/releases/' in answer and 'api.github.com/repos/rust-lang/rust/releases/latest' in answer and re.search(r'\d+\.\d+\.\d+',answer),'Stable version cross-checked against official sources')
                    results.append(dict(question=question,answer=answer if i<3 else 'local list omitted',tools=tools))
                    if i<3:
                        screenshot(f'case-{i}.png')
                check(not fixture.calls,'Neither external queries nor local task forwarded to simulated NIM')
                (args.output/'report.json').write_text(json.dumps(dict(status='passed',mode=args.verify_search,checks=checks,results=results),ensure_ascii=False,indent=2))
                return
            if args.with_nim_fixture:
                metrics=nim_fixture.exercise(fixture,check,wait,js,fill,click,send,settled,ready,command,screenshot,args.with_nim_calculator)
                (args.output/'report.json').write_text(json.dumps(dict(status='passed',checks=checks,**metrics),ensure_ascii=False,indent=2))
                return
            check(js("return document.title==='Orquestra ADE'&&!document.querySelector('.history-section')"), 'App is organized by agents, without recent conversations')
            check(js("return document.querySelector('.topbar-title').textContent==='Atlas' && !!document.querySelector('.atlas-nav .character-ceramic') && !!document.querySelector('.sidebar-bottom .settings-button')"), 'Desktop opens with Atlas and Settings in the sidebar')
            http('POST', f'/session/{session}/window/rect', {'width': 760, 'height': 600})
            check(js("const box = document.querySelector('#message').getBoundingClientRect(); return box.bottom <= innerHeight && box.right <= innerWidth && document.documentElement.scrollWidth <= innerWidth"), 'Composer is visible at the minimum native window size')
            screenshot('atlas-compact.png')
            check(js("return !document.querySelector('.settings-page,.tools-nav,.memory-nav') && !!document.querySelector('.agent-model')"), 'Technical controls stay off the Atlas conversation')
            key_to('.settings-button', '\ue007')
            check(js("return !!document.querySelector('.settings-page')"), 'Keyboard opens the separate settings page')
            if args.with_ui_review:
                click('.connection-settings summary')
                check(js("return document.querySelector('.connection-settings').open && document.querySelector('.connection-settings').textContent.includes('NVIDIA_API_KEY') && !document.querySelector('.connection-settings input')"),'Credential instructions in separate Settings page, no secret fields')
                wait(lambda: js("return document.querySelector('.connection-settings dd')?.getClientRects().length"),'credential instructions visible')
                time.sleep(.2)
                screenshot('settings.png')
            key_to('.settings-page .page-header button', '\ue007')
            check(js("return !document.querySelector('.settings-page')"), 'Keyboard returns to the conversation')
            if args.with_model_switch:
                wait(lambda: js("return [...document.querySelector('.agent-model').options].some(o=>o.value==='modelo-de-teste')"), 'Atlas catalog')
                fill('.agent-model','codex:auto')
                wait(lambda: command('list_profiles')[0]['connection']=='codex','ChatGPT selection')
                ready()
                check(js("return document.querySelector('.agent-model').value==='codex:auto'"), 'Atlas switches to Codex')
                fill('.agent-model','orquestra-local')
                wait(lambda: command('list_profiles')[0]['connection']=='local','Atlas local selection')
                ready()
            if args.with_internet:
                send('Qual é a versão atual do Rust?')
                wait(lambda: js("return !!document.querySelector('.approval-actions')"), 'public search approval')
                click('.approval-actions .secondary-button')
                settled()
                check(js("return Array.from(document.querySelectorAll('.tool-activity-title small')).some(e=>e.textContent==='Recusado')"), 'Public search can be refused before sending')
                send('Quando estreia Vingadores Doomsday?')
                wait(lambda: js("return !!document.querySelector('.approval-actions')"), 'search approval for the release question')
                click('.approval-actions .primary-button')
                settled()
                check(js("return Array.from(document.querySelectorAll('.tool-activity pre')).some(e=>e.textContent.includes('https://www.ingresso.com/'))"), 'Approved Atlas search returns real source links')
                check(js("return Array.from(document.querySelectorAll('.assistant .message-text')).at(-1)?.textContent.includes('Fontes consultadas')"), 'Atlas response includes source links')
                check(js("const text=Array.from(document.querySelectorAll('.assistant .message-text')).at(-1).textContent; return /doomsday|vingadores|avengers/i.test(text) && !/2012|dicio.com.br|não tenho acesso/i.test(text)"), 'Relevant film sources and no unsupported 2012 claim')
                screenshot('approved-search.png')
            if args.with_local:
                send('Quanto é dois mais dois? Responda em português.')
                settled()
                check(js("return Array.from(document.querySelectorAll('.assistant .message-text')).at(-1)?.textContent.match(/quatro|4/i) !== null && !!document.querySelector('.assistant .message-text')"), 'Atlas answers on the actual local model')
            if args.with_media or args.with_ui_review:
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
            if args.with_voice or args.with_media or args.with_ui_review:
                click('.record-button')
                wait(lambda: js("return !!document.querySelector('.voice-cancel')"), 'recording controls')
                click('.voice-cancel')
                ready()
                check(js("return !document.querySelector('#message').value"), 'Discard leaves composer empty')
                audio_sink = os.environ['ORQUESTRA_SMOKE_AUDIO_SINK']
                sample = files / 'voz.pcm'
                rate = portuguese_sample(sample)
                click('.record-button')
                wait(lambda: js("return document.querySelector('.record-button.recording')"), 'microphone started')
                time.sleep(0.8)
                subprocess.run(['/usr/bin/ffmpeg', '-nostdin', '-loglevel', 'error', '-re', '-f', 's16le', '-ar', rate,
                    '-i', str(sample), '-f', 'pulse', '-device', audio_sink, 'Orquestra smoke test'],
                    timeout=15, check=True)
                time.sleep(0.7)
                check(js("return [...document.querySelectorAll('.wave i')].some(i=>i.offsetHeight>4)"), 'Waveform follows real audio levels')
                screenshot('voice.png')
                started=time.monotonic()
                click('.voice-done')
                wait(lambda: js("return document.querySelector('#message').value.toLowerCase().includes('tempo')"), 'Whisper transcript in composer', timeout=150)
                check(js("return !document.querySelector('.record-button.recording')"), 'Recording and local Whisper transcription return editable text')
                print('TRANSCRIPTION_SECONDS', round(time.monotonic()-started,2),flush=True)
                ready()
                check(js("return document.querySelector('#message').value.length>5 && !document.querySelector('#message').readOnly"),'Transcribed draft is editable before sending')
                time.sleep(.2)
                screenshot('transcription.png')
                fill('#message', '')
            if args.with_ui_review:
                check(js("return !document.querySelector('.connection-settings') && !document.querySelector('.agent-model').textContent.includes('chave')"),'No credential setup in chat')
                click('.add-agent')
                wait(lambda:js("return !!document.querySelector('#profile-name')"),'agent form')
                fill('#profile-name','Iris')
                fill('input[maxlength="80"]','Escrita')
                fill('#profile-connection','local')
                fill('#profile-model','orquestra-local')
                click('.save-profile')
                wait(lambda:js("return document.querySelector('.topbar-title')?.textContent==='Iris'"),'Iris created')
                ready()
                iris=next(p for p in command('list_profiles') if p['name']=='Iris')
                click('.atlas-nav')
                ready()
                send('Peça ao Iris: escreva uma frase breve de boas-vindas em português.')
                wait(lambda:js("return !!document.querySelector('.approval-actions')"),'local delegation')
                click('.approval-actions .primary-button')
                settled()
                atlas=command('load_thread',{'agentId':'sol'})
                recipient=command('load_thread',{'agentId':iris['id']})
                reply=recipient[-1]['text']
                check(len(recipient)==2 and reply.strip() and reply in atlas[-1]['text'] and atlas[-1]['tools'][0]['status']=='done','Real local delegation and matching replies in both histories')
                check(js("return [...document.querySelectorAll('.assistant .message-text')].at(-1).innerText").strip().endswith(reply.strip()),'Reply visible in Atlas')
                check(iris['id'] not in js("return document.body.innerText"),'No internal agent ID in conversation')
                screenshot('atlas-reply.png')
                click('.sidebar-agent-link:not(.atlas-nav)')
                ready()
                check(js("return document.querySelector('.assistant .message-text').innerText").strip()==reply.strip() and 'Pedido do Atlas' in js("return document.body.innerText"),'Request and reply visible in recipient chat')
                screenshot('iris-reply.png')
                for key,connection in [('codex:auto','codex'),('orquestra-local','local')]:
                    fill('.agent-model',key)
                    wait(lambda:next(p for p in command('list_profiles') if p['id']==iris['id'])['connection']==connection,'model switch')
                    ready()
                    profile=next(p for p in command('list_profiles') if p['id']==iris['id'])
                    check(all(profile[k]==iris[k] for k in ('avatar','name','specialty','instructions','id')) and command('load_thread',{'agentId':iris['id']})==recipient and js("return document.querySelectorAll('.message').length===2"),'Identity and entire history unchanged after switching to '+connection)
                click('.atlas-nav')
                ready()
                send('Abra a calculadora')
                wait(lambda:js("return !!document.querySelector('.approval-actions')"),'launch approval')
                click('.approval-actions .primary-button')
                settled()
                check(command('load_thread',{'agentId':'sol'})[-1]['tools'][0]['status']=='done','Atlas launched Calculator after approval')
                def mapped():
                    out=subprocess.check_output(['/usr/bin/python3','-I',str(ROOT/'src-tauri/src/windows.py'),'listar',''],text=True)
                    return 'calculator' in out.lower()
                wait(mapped,'calculator mapped',12)
                check(True,'Calculator visible in X11')
                (args.output/'report.json').write_text(json.dumps(dict(status='passed',checks=checks),ensure_ascii=False,indent=2))
                return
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
            if args.with_local or args.with_atlas_team:
                click('.atlas-nav')
                ready()
                send('Peça à '+iris['name']+' que escreva uma frase breve de boas-vindas em português.')
                wait(lambda:js("return !!document.querySelector('.approval-actions')"),'local delegation')
                click('.approval-actions .primary-button')
                settled()
                check(js("return Array.from(document.querySelectorAll('.tool-activity-title strong')).some(e=>e.textContent==='Delegar a um agente')"), 'Principal can delegate a real task to a created local agent')
                messages = command('load_thread', {'agentId': iris['id']})
                check(any(m['text'].startswith('Pedido do Atlas:') for m in messages), 'Delegation appears in the recipient chat')
                send('Crie um agente chamado Radar, especialidade Revisão, com a instrução: revise textos em português.')
                wait(lambda: js("return !!document.querySelector('.approval-actions')"), 'agent creation approval', 60)
                click('.approval-actions .primary-button')
                settled()
                check(any('radar' in p['name'].lower() for p in command('list_profiles')), 'Atlas creates an agent after approval')

            if args.with_internet:
                iris['permissions']['internet'] = True
                command('save_profile', {'profile': iris})
                page = command('run_tool', {'agentId': iris['id'], 'name': 'read_webpage', 'args': {'url': 'https://example.com'}})
                check('example' in page['text'].lower() and len(page['text']) > 60, 'Internet reader fetches a real public page')
                check(not ipc('run_tool', {'agentId': iris['id'], 'name': 'read_webpage', 'args': {'url': 'https://127.0.0.1/'}})['ok'], 'Web reader refuses internal/private destinations')
                search = ipc('run_tool', {'agentId': iris['id'], 'name': 'web_search', 'args': {'query': 'Rust programming language official'}})
                check(search['ok'], 'Internet search returns real results')
            if args.with_codex:
                click('.atlas-nav')
                ready()
                send('Liste as janelas')
                settled()
                check('orquestra' in command('load_thread', {'agentId':'sol'})[-1]['text'].lower(), 'Atlas lists real Linux windows')
                send('Abra a calculadora')
                wait(lambda: js("return !!document.querySelector('.approval-actions')"), 'launch confirmation')
                click('.approval-actions .primary-button')
                settled()
                check('org.gnome.Calculator.desktop' in command('load_thread', {'agentId':'sol'})[-1]['text'], 'Desktop launch confirmed')
                send('Liste as janelas')
                settled()
                def calculator():
                    rows = command('load_thread', {'agentId':'sol'})[-1]['text'].splitlines()
                    for row in rows:
                        if 'calculator' in row.lower():
                            return row.split()[0]
                    send('Liste as janelas')
                    settled()
                number = wait(calculator, 'calculator mapped by X11', 12)
                send('Minimize a janela ' + number)
                wait(lambda:js("return document.querySelector('.approval-actions')?.parentElement.textContent.toLowerCase().includes('calculator')"),'calculator target')
                click('.approval-actions .primary-button')
                settled()
                check('Pedido enviado ao Linux' in command('load_thread', {'agentId':'sol'})[-1]['text'], 'Window action accepted')
                click('.add-agent')
                fill('#profile-name', 'Programador Prodent')
                fill('#profile-connection', 'codex')
                click('.save-profile')
                wait(lambda: js("return document.querySelector('.topbar-title').textContent==='Programador Prodent'"), 'Codex profile')
                ready()
                agent = next(a for a in command('list_profiles') if a['name']=='Programador Prodent')
                check(agent['model']=='auto' and agent['connection']=='codex','ChatGPT profile saved')
                send('Escreva uma função JS chamada triplo. Só o código.')
                settled()
                check('triplo' in command('load_thread', {'agentId':agent['id']})[-1]['text'], 'Direct Codex answer')
                click('.atlas-nav')
                ready()
                for allow in [False,True]:
                    send('Peça ao Prodent: escreva uma função JS chamada dobro. Só o código.')
                    wait(lambda: js("return !!document.querySelector('.approval-actions')"), 'ChatGPT permission')
                    click('.approval-actions ' + ('.primary-button' if allow else '.secondary-button'))
                    settled()
                    turns = command('load_thread', {'agentId':agent['id']})
                    check(len(turns)==(4 if allow else 2),'Delegation accepted' if allow else 'Denied delegation leaves agent chat untouched')
                check('dobro' in turns[-1]['text'] and 'dobro' in command('load_thread', {'agentId':'sol'})[-1]['text'], 'Codex result in both conversations')
                screenshot('codex.png')
                target = Path(experience) / 'data/Entregas/dobro.js'
                for allow in [False, True, True]:
                    send('Salve a resposta do Prodent como dobro.js')
                    wait(lambda: js("return !!document.querySelector('.approval-actions')"), 'export confirmation')
                    check(not target.exists() or target.read_text()=='existing', 'No unapproved file write')
                    click('.approval-actions ' + ('.primary-button' if allow else '.secondary-button'))
                    settled()
                    if not allow:
                        check(not target.exists(), 'Refused export creates no file')
                    elif target.read_text()=='existing':
                        check('Não salvo' in command('load_thread', {'agentId':'sol'})[-1]['text'], 'Existing file protected')
                    else:
                        check('dobro' in target.read_text(), 'Code saved after review')
                        target.write_text('existing')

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
