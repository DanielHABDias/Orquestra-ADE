"""Synthetic mixed flow. No traffic outside loopback. No saved credentials."""
from http.server import BaseHTTPRequestHandler
import json,time

MODEL='nvidia/nemotron-3.5-super-vl-120b-a12b'
class Fixture(BaseHTTPRequestHandler):
    def log_message(self,*args):
        pass
    def do_GET(self):
        self.send_response(200)
        self.send_header('Content-Type','application/json')
        self.end_headers()
        self.wfile.write(b'{"data":[{"id":"orquestra-local"}]}')
    def do_POST(self):
        body=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        assert len(body['messages'])==2 and 'tools' not in body
        task=body['messages'][1]['content']
        if body['model']=='orquestra-local':
            self.server.local.append(task)
            answer='RASCUNHO' if len(self.server.local)==1 else 'RESPOSTA-LOCAL' if 'Pergunta:' in task else 'SALA AZUL'
            self.send_response(200)
            self.send_header('Content-Type','application/json')
            self.end_headers()
            self.wfile.write(json.dumps({'choices':[{'message':{'content':answer}}]}).encode())
            return
        assert body['model']==MODEL and self.headers['Authorization']=='Bearer fixture-only'
        self.server.remote.append(body)
        n=len(self.server.remote)
        if n==1:
            self.send_response(429)
            self.send_header('Retry-After','2')
            self.end_headers()
            return
        if n==2:
            time.sleep(1.4)
        delta={'choices':[{'index':0,'delta':{'content':'AZUL CONFIRMADA'},'finish_reason':'stop'}]}
        try:
            self.send_response(200)
            self.send_header('Content-Type','text/event-stream')
            self.end_headers()
            self.wfile.write(('data: '+json.dumps(delta)+'\n\ndata: [DONE]\n\n').encode())
        except (BrokenPipeError,ConnectionResetError):
            pass

def exercise(server,check,wait,js,fill,click,ready,command,screenshot,restart):
    def see(sel,seconds=15):
        wait(lambda:js("return !!document.querySelector("+json.dumps(sel)+")"),sel,seconds)
    def state(label):
        wait(lambda:js("return document.querySelector('.flow .state')?.textContent")==label,label,20)
    def run():
        return command('workflow_load')['graphs'][0]['runs'][-1]
    def atlas():
        ready()
        fill('#message','Atlas, pode executar o fluxo Encontro?')
        click('.send-button')
        see('.flow[open] .callout')
    def profile(name,provider):
        ready()
        click('.add-agent')
        see('#profile-name')
        fill('#profile-name',name)
        if provider=='nim':
            see('#profile-connection option[value=nim]')
        fill('#profile-connection',provider)
        fill('#profile-instructions','Responda em português.')
        click('.save-profile')
        wait(lambda:js("return document.querySelector('.topbar-title')?.textContent==="+json.dumps(name)),name)
        ready()
        p=next(p for p in command('list_profiles') if p['name']==name)
        check(p['connection']==provider,'Configured '+provider+' using profile editor')
        return p['id']
    writer=profile('Autor','local')
    final=profile('Finalista','nim')
    command('add_memory',dict(agentId=final,id='private',content='MEMORIA-PRIVADA'))
    click('.atlas-nav')
    ready()
    fill('#message','Abra o fluxo')
    click('.send-button')
    see('.new-flow')
    click('.new-flow')
    fill('.name','Encontro')
    fill('.flow-brief','BRIEF-LOCAL')
    for kind,agent,task in [('start','',''),('work',writer,'Proponha uma sala.'),('human','',''),('work',final,'Confirme a sala.'),('end','','')]:
        click('[data-add='+kind+']')
        if agent:
            fill('.node-agent',agent)
            fill('.node-task',task)
    def wire(a,b,back=False):
        js("document.querySelectorAll('.flow .card')["+str(a)+"].querySelector('"+('.sendback' if back else '.outlet')+"').click()")
        js("document.querySelectorAll('.flow .card')["+str(b)+"].querySelector('.inlet').click()")
    for i in range(4):
        wire(i,i+1)
    wire(2,1,True)
    click('.flow-close')
    ready()
    atlas()
    check(not server.local and not server.remote,'Natural request opens only the named flow, confirmation required')
    click('.flow-start')
    state('Sua revisão')
    fill('.review-question','PERGUNTA-LOCAL')
    click('.ask-author')
    see('.review-thread')
    see('.review-note')
    check('RESPOSTA-LOCAL' in js("return document.querySelector('.review-thread').textContent") and run()['state']=='waiting','Chat with upstream author keeps review paused')
    screenshot('review-chat.png')
    restart()
    atlas()
    see('.review-thread')
    check(len(run()['chat'])==1 and len(server.local)==2,'Review chat preserved after reopening')
    fill('.review-note','CORRECAO-LOCAL')
    click('.flow-return')
    wait(lambda:len(server.local)==3,'revision')
    state('Sua revisão')
    check('CORRECAO-LOCAL' in server.local[-1] and run()['visits'][-1]['output']=='SALA AZUL','Corrected material reached review')
    fill('.review-note','PARECER-LOCAL')
    click('.flow-approve')
    see('.allow-step')
    check(js("return document.querySelector('.external-task').textContent")=='Tarefa: Confirme a sala.\nEntrega atual:\nSALA AZUL','Preview only approved material')
    screenshot('preview.png')
    click('.decline-step')
    state('Erro')
    check(not server.remote,'Refusal prevents all outbound traffic')
    click('.flow-resume')
    see('.allow-step')
    click('.allow-step')
    state('Erro')
    check('Aguarde 2 s' in run()['visits'][-1]['note'] and len(server.remote)==1,'429 suspends the node without automatic retry')
    screenshot('rate-limit.png')
    restart()
    atlas()
    state('Erro')
    click('.flow-resume')
    see('.allow-step')
    click('.allow-step')
    wait(lambda:len(server.remote)==2,'in-flight remote')
    click('.flow-stop')
    state('Interrompido')
    time.sleep(1.6)
    check(not command('load_thread',dict(agentId=final)) and len(server.remote)==2,'Stopped remote response discarded')
    click('.flow-resume')
    see('.allow-step')
    click('.allow-step')
    state('Concluído')
    result=run()
    check(len(server.local)==3 and len(server.remote)==3 and result['visits'][-1]['output']=='AZUL CONFIRMADA','Explicit resume executes only pending node')
    check(all(b['messages'][1]['content']=='Tarefa: Confirme a sala.\nEntrega atual:\nSALA AZUL' for b in server.remote) and not any(marker in str(server.remote) for marker in ['LOCAL','RASCUNHO','PRIVADA']),'Approved output reaches provider without private history, corrections or chat')
    check(len(command('load_thread',dict(agentId=final)))==2,'Exactly one successful recipient turn')
    screenshot('done.png')

