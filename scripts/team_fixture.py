"""Two synthetic agents, a loopback provider and an isolated Claude CLI double."""
import json
import os
import time
from pathlib import Path
from http.server import BaseHTTPRequestHandler

class TeamFixture(BaseHTTPRequestHandler):
    def log_message(self,*args):
        pass
    def reply(self,body):
        self.send_response(200)
        self.send_header("Content-Type","application/json")
        self.end_headers()
        try:
            self.wfile.write(json.dumps(body).encode())
        except (BrokenPipeError, ConnectionResetError):
            pass
    def do_GET(self):
        self.reply({'data':[{'id':'orquestra-local'}]})
    def do_POST(self):
        body=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        self.server.calls.append(body)
        if self.headers.get('Authorization') or body.get('stream'):
            self.send_error(400)
            return
        text=body['messages'][-1]['content']
        if 'demorado' in text:
            time.sleep(1.5)
        answer={'content':'Resposta local sintética.','tool_calls':[]}
        if 'ferramenta' in text:
            answer['tool_calls']=[{'function':{'name':'open_application','arguments':'{}'}}]
        self.reply({'choices':[{'message':answer}]})

def setup(env,work,server):
    # Prevent either the fixture or app from resolving a real CLI account.
    folder=Path(work).resolve()/'home'
    cli=folder/'.local/bin/claude'
    cli.parent.mkdir(parents=True)
    cli.write_text("""#!/usr/bin/python3
import json,sys,os
args=sys.argv[1:]
if args==['auth','status']:
    print(json.dumps(dict(loggedIn=True,authMethod='claude.ai',subscriptionType='pro')))
else:
    assert args[0]=='-p' and args[args.index('--tools')+1]==''
    assert '--safe-mode' in args and '--strict-mcp-config' in args and '--no-session-persistence' in args
    assert args[args.index('--model')+1]=='sonnet'
    text=sys.stdin.read()
    assert 'MARCA-B' in text and 'MARCA-A' not in text and 'MEMORIA-' not in text and 'NUNCA-ENVIAR' not in text
    assert 'três pontos' in text and 'resuma a frase' in text
    print(json.dumps(dict(type='result',is_error=False,subtype='success',result='Claude simulado com resumo.')))
""")
    cli.chmod(0o700)
    env['HOME']=str(folder)
    env['ORQUESTRA_LOCAL_PORT']=str(server.server_port)
    env['ORQUESTRA_NIM_TEST_PORT']=str(server.server_port)
    for k in ('NVIDIA_API_KEY','ANTHROPIC_API_KEY','OPENAI_API_KEY','CODEX_API_KEY','ORQUESTRA_OPENAI_API_KEY','ORQUESTRA_ANTHROPIC_API_KEY'):
        env.pop(k,None)

def exercise(server,check,wait,js,fill,click,ready,send,settled,command,ipc,screenshot):
    def profile(name):
        return next((a for a in command('list_profiles') if a['name']==name),None)
    def history(id='sol'):
        return command('load_thread',{'agentId':id})
    def select(name):
        js("return [...document.querySelectorAll('.sidebar-agent-link')].find(e=>e.querySelector('strong').innerText==="+json.dumps(name)+").click()")
        wait(lambda:js("return document.querySelector('.topbar-title')?.textContent==="+json.dumps(name)),name)
        ready()
    def create(name,mark,skill):
        click('.add-agent')
        wait(lambda:js("return !!document.querySelector('#profile-name')"),'agent form')
        fill('#profile-name',name)
        fill('#profile-instructions',mark)
        click('.skill-picker summary')
        click('.skill-picker input[value="'+skill+'"]')
        if name=='Lina':
            fill('#custom-skill','Use o formato FICHA-A.')
        click('.save-profile')
        wait(lambda:js("return document.querySelector('.topbar-title')?.textContent==="+json.dumps(name)),'agent created')
        ready()
        p=profile(name)
        check(p['skillIds']==[skill] and p['instructions']==mark,'Configured '+name)
        command('add_memory',dict(agentId=p['id'],id='m-'+p['id'],content='MEMORIA-'+mark))
        return p['id']
    def choose(key,conn,name):
        wait(lambda:js("return [...document.querySelector('.agent-model').options].some(e=>e.value==="+json.dumps(key)+")"),'model available')
        fill('.agent-model',key)
        wait(lambda:profile(name)['connection']==conn,'connection changed')
        ready()
    def ask(text,name,allow=True):
        send(text)
        wait(lambda:js("return !!document.querySelector('.approval-actions')"),'approval '+text,10)
        preview=js("return document.querySelector('.approval-actions').parentElement.textContent")
        assert name in preview and 'NVIDIA' not in preview,preview
        click('.approval-actions '+('.primary-button' if allow else '.secondary-button'))
    lina=create('Lina','MARCA-A','revisao-v1')
    nico=create('Nico','MARCA-B','resumo-v1')
    select('Atlas')
    command('add_memory',dict(agentId='sol',id='mem-atlas',content='MEMORIA-NUNCA-ENVIAR'))
    choose('nim:nvidia/nemotron-3.5-super-vl-120b-a12b','nim','Atlas')
    send('Peça ao Inexistente que revise o texto')
    settled()
    check('Não encontrei' in js('return document.body.innerText') and not server.calls,'Missing agent fails locally')
    ask('Peça à Lina que revise o texto','Lina',False)
    settled()
    check(not server.calls and not history(lina) and history()[-1]['tools'][0]['status']=='denied','Refusal prevents dispatch and recipient write')
    ask('Pode pedir pra Lina revisar o texto demorado','Lina')
    wait(lambda:len(server.calls)==1,'request dispatched')
    click('.stop-button')
    settled()
    time.sleep(1.6)
    check(not history(lina) and history()[-1]['status']=='cancelled','In-flight cancellation drops late answer')
    ask('Atlas, peça à Lina que revise ABC: X','Lina')
    settled()
    check(len(history(lina))==2 and history(lina)[-1]['text'] in history()[-1]['text'] and not history(nico),'Same answer in Atlas and Lina only')
    check('Resposta local sintética' in js('return document.body.innerText'),'Visible Atlas result')
    req=server.calls[-1]
    system,user=req['messages']
    check(user['content']=='revise ABC: X' and 'MARCA-A' in system['content'] and 'FICHA-A' in system['content'] and 'Corrija ortografia' in system['content'] and 'MARCA-B' not in str(req),'Only current task and selected skills')
    ask('Peça à Lina que avalie ferramenta','Lina')
    settled()
    check(history()[-1]['tools'][0]['status']=='failed' and len(history(lina))==2,'Provider tool proposal rejected')
    ask('Chame o Nico para resumir NUNCA-ENVIAR','Nico')
    settled()
    check(len(history(nico))==2 and 'três pontos' in str(server.calls[-1]) and 'MARCA-A' not in str(server.calls[-1]),'Separate local agent context')
    select('Nico')
    saved=history(nico)
    choose('claude-code:sonnet','claude-code','Nico')
    check(profile('Nico')['id']==nico and history(nico)==saved,'Provider switch preserves ID and history')
    select('Atlas')
    ask('Fale com o Nico: resuma a frase','Claude Code')
    settled()
    check('Claude simulado' in history()[-1]['text'] and len(history(nico))==4,'Claude CLI fixture returns to both chats')
    check(len(server.calls)==4 and 'MEMORIA-' not in str(server.calls) and not any('tools' in r or r['model']!='orquestra-local' for r in server.calls),'No memory, tools, NIM calls or fallback')
    check(not ipc('run_tool',dict(agentId=nico,name='delegate_agent',args={'agentId':lina,'task':'TESTE'}))['ok'],'Agent cannot authorize another delegation')
    screenshot('atlas-team.png')
    select('Nico')
    check('Claude simulado' in js('return document.body.innerText') and 'Resposta local sintética' in js('return document.body.innerText'),'Both providers visible in recipient chat')
    screenshot('recipient.png')
    select('Atlas')
    choose('orquestra-local','local','Atlas')

