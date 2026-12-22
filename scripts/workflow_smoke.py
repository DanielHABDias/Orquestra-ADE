"""Exercise saved graph routing in a disposable desktop profile."""
import json
import time
from http.server import BaseHTTPRequestHandler

class FlowFixture(BaseHTTPRequestHandler):
    def log_message(self,*args):
        pass
    def do_GET(self):
        self.reply({'data':[{'id':'orquestra-local'}]})
    def reply(self,value):
        data=json.dumps(value).encode()
        self.send_response(200)
        self.send_header('Content-Type','application/json')
        self.send_header('Content-Length',str(len(data)))
        self.end_headers()
        self.wfile.write(data)
    def do_POST(self):
        req=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        task=req['messages'][-1]['content']
        self.server.calls.append(task)
        if 'response_format' in req:
            decision='return' if 'LIMITE' in task or 'AZUL-2' not in task else 'approve'
            content=json.dumps({'decision':decision,'feedback':'Use o código AZUL' if decision=='return' else 'Código válido'})
        else:
            if 'PARAR' in task:
                time.sleep(3)
            content='AZUL-2 · Sala A' if 'Use o código AZUL' in task else 'RASCUNHO-1'
            if 'FALHA' in task:
                content=''
        try:
            self.reply({'choices':[{'message':{'content':content}}]})
        except BrokenPipeError:
            pass

def exercise(mode,server,check,wait,js,fill,click,ready,command,screenshot,restart,drag):
    def exists(sel):
        return js("return !!document.querySelector("+json.dumps(sel)+")")
    def see(sel):
        wait(lambda:exists(sel),sel,10)
    def state(value):
        wait(lambda:js("return document.querySelector('.flow .state')?.textContent")==value,value,120)
    def saved():
        return command('workflow_load')['graphs'][0]
    def last():
        return saved()['runs'][-1]
    def shot(name):
        time.sleep(.45)
        screenshot(name+'.png')
    def atlas(name=''):
        ready()
        fill('#message','/fluxo'+(' '+name if name else ''))
        click('.send-button')
        see('.flow[open] .layout' if name else '.flow[open] .library')
    def add(kind):
        click('[data-add='+kind+']')
    def wire(a,b,back=False):
        click('.card.'+a+(' .sendback' if back else ' .outlet'))
        click('.card.'+b+' .inlet')
    def start(brief):
        click('.flow-edit')
        fill('.flow-brief',brief)
        click('.flow-start')
    check(not exists('.workflow-open'),'No editor in main chat')
    atlas()
    check(not exists('.library-item'),'No default graph')
    click('.new-flow')
    check(not exists('.card'),'Blank canvas')
    fill('.name','Aviso interno')
    fill('.flow-brief','Escreva um aviso de uma frase sobre uma reunião de leitura na sala A às 15h.')
    add('start')
    add('work')
    fill('.node-title','Preparar aviso')
    fill('.node-agent','writer')
    fill('.node-task','Escreva apenas o aviso solicitado.')
    add('review')
    fill('.node-title','Conferir aviso')
    fill('.node-agent','reviewer')
    fill('.node-task','Aprove o aviso se menciona a sala A e 15h.')
    add('end')
    add('human')
    fill('.node-task','Confirme a clareza antes de concluir.')
    drag('.card.human .face',72,64)
    wire('start','work')
    wire('work','review')
    wire('review','human')
    wire('human','end')
    wire('review','work',True)
    wire('human','work',True)
    check(js("return document.querySelectorAll('.link-line').length")==6,'Connections and explicit return ports')
    shot('canvas')
    click('.back-list')
    see('.library-item')
    original=saved()
    check(original['nodes'][4]['x']!=288 and original['nodes'][4]['y']!=238,'Pointer drag changed positions')
    restart()
    atlas('Aviso interno')
    check(exists('.callout') and not exists('.state') and saved()==original,'Atlas opens saved graph, waits for confirmation and restores coordinates')
    click('.flow-start')
    state('Sua revisão')
    initial=last()
    check(initial['cursor']==original['nodes'][4]['id'],'Manual review before end follows edges instead of insertion order')
    shot('manual')
    if mode=='local':
        check(any(v['owner']=='Conferência' and v['decision']=='approve' for v in initial['visits']),'Real local reviewer approved the notice')
    if mode=='fixture':
        check([v['decision'] for v in initial['visits']]==['output','output','return','output','approve'],'Automatic review returned once then approved')
        check(server.calls[-1].split('Entrega atual:\n')[-1]=='AZUL-2 · Sala A','Reviewer got exact replacement')
    restart()
    atlas('Aviso interno')
    state('Sua revisão')
    check(last()==initial,'Restart preserves paused review')
    if mode=='fixture':
        fill('.review-note','Ajustar o formato')
        click('.flow-return')
        wait(lambda:len(last()['visits'])>len(initial['visits'])+1,'manual return')
        state('Sua revisão')
        check('Ajustar o formato' in server.calls[-2],'Human correction reaches the intended chat')
    fill('.review-note','Confirmado')
    click('.flow-approve')
    state('Concluído')
    result=last()
    check(result['visits'][-1]['input']==result['visits'][-2]['output'] and result['visits'][-2]['note']=='Confirmado','Approved artifact delivered intact to End')
    click('.card.work .face')
    check(exists('.input-data') and exists('.output-data'),'Node inspector')
    js("document.querySelectorAll('.link-line .hit')[3].dispatchEvent(new MouseEvent('click',{bubbles:true}))")
    check(js("return document.querySelector('.output-data')?.textContent")==result['visits'][-1]['input'],'Inspected data on edge')
    shot('edge')
    if mode=='fixture':
        start('LIMITE')
        state('Sua revisão')
        check(js("return document.querySelector('.flow-return').disabled") and sum(e['decision']=='return' for e in last()['visits'])==2,'Cycle capped and paused for human')
        click('.flow-abandon')
        see('.flow-start')
        fill('.flow-brief','FALHA')
        click('.flow-start')
        state('Erro')
        check(exists('.card.work.failed') and exists('.fault') and last()['visits'][-1]['decision']=='failed','Failed node marked X with error and input')
        shot('error')
        click('.flow-abandon')
        see('.flow-start')
        fill('.flow-brief','PARAR')
        count=len(server.calls)
        click('.flow-start')
        wait(lambda:len(server.calls)>count,'slow request')
        click('.flow-stop')
        state('Interrompido')
        time.sleep(3.25)
        check(len(server.calls)==count+1 and len(last()['visits'])==1,'Stopped before late agent response')
        click('.flow-resume')
        state('Sua revisão')
        check(last()['cursor']==original['nodes'][4]['id'],'Explicit resume')
        click('.flow-approve')
        state('Concluído')
        fill('.history','0')
        click('.card.end .face')
        check(js("return document.querySelector('.output-data').textContent")==result['visits'][-1]['input'],'Past execution inspectable')
    click('.back-list')
    see('.new-flow')
    click('.new-flow')
    check(not exists('.card'),'Second graph also starts empty')
    click('.back-list')
    see('.library')
    check(len(command('workflow_load')['graphs'])==2,'Two saved graphs')
    return result
