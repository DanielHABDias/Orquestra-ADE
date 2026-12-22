"""Loopback-only synthetic NIM contract. No credentials, no forwarding."""
import json
import time
from http.server import BaseHTTPRequestHandler

MODEL = 'nvidia/nemotron-3.5-super-vl-120b-a12b'
PUBLIC = 'Explique em português a fotossíntese.'
JAVA = 'Em Java, escreva uma função sintética para dobrar um inteiro.'
CALC='Veja se a Calculadora está instalada e, se estiver, abra-a.'
LOCAL={"Listar documentos":"list_directory","Ler documento":"read_file","Renomear documento":"rename_file","Criar documento vazio":"create_file","Localizar documento":"find_file","Abrir o aplicativo escolhido localmente":"open_application"}
class NimFixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        messages = body['messages']
        text=messages[1]['content']
        follow=len(messages)==4
        self.server.calls.append(('receipt:' if follow else '')+text)
        assert self.path == '/v1/chat/completions'
        assert self.headers['Authorization'] == 'Bearer fixture-only'
        assert body['stream'] and body['model'] == MODEL
        assert len(messages) in (2,4) and messages[0]['role']=='system' and messages[1]['role']=='user'
        assert '.desktop' not in str(body) and '/home/' not in str(body) and 'LARANJA-ORQUESTRA' not in str(body)
        assert not any(w in str(body) for w in ['nota.txt','final.txt','vazio.txt','/fixtures','gnome.Characters'])
        if follow:
            assert 'tools' not in body and 'tool_choice' not in body
            assert messages[2]['role']=='assistant' and messages[3]['role']=='tool'
            call,=messages[2]['tool_calls']
            assert call['id']==messages[3]['tool_call_id']=='proposal-1'
            receipt=json.loads(messages[3]['content'])
            if text in LOCAL:
                assert receipt=={'estado':'pedido de abertura aceito pelo Linux' if LOCAL[text]=='open_application' else 'operação local concluída'}
                assert json.loads(call['function']['arguments'])=={}
                assert call['function']['name']==LOCAL[text]
            elif text==CALC:
                assert receipt=={'estado':'pedido de abertura aceito pelo Linux'}
                assert json.loads(call['function']['arguments'])=={'app':'calculadora'}
            else:
                assert receipt=={'resultado':17+int(text.split()[-1])}
                assert json.loads(call['function']['arguments'])=={'a':17,'b':int(text.split()[-1])}
        if text == 'Limite' or (follow and text=='Some 17 e 27'):
            self.send_response(429)
            self.send_header('Retry-After','3')
            self.end_headers()
            return
        if text=='Autenticação':
            self.send_response(401)
            self.end_headers()
            return
        if text == 'Demora' or (follow and text=='Some 17 e 28'):
            time.sleep(3)
            return
        self.send_response(200)
        self.send_header('Content-Type','text/event-stream')
        self.end_headers()

        def event(delta, finish=None):
            value = {'choices':[{'delta':delta,'finish_reason':finish}]}
            line = ('data: '+json.dumps(value,ensure_ascii=False)+'\r\n\r\n').encode()
            self.wfile.write(line[:6])
            self.wfile.write(line[6:])
            self.wfile.flush()
        if follow:
            if text in LOCAL:
                event({'content':'Operação local confirmada.'},'stop')
            elif text=='Some 17 e 30':
                event({'tool_calls':[{'id':'proposal-1','index':0,'function':{'name':'somar','arguments':'{}'}}]},'tool_calls')
            else:
                event({'content':'Confirmação simulada da Calculadora.' if text==CALC else 'Resultado confirmado = 42'},'stop')
        elif text in LOCAL:
            name=LOCAL[text]
            assert len(body['tools'])==1 and body['tools'][0]['function']['name']==name
            arg='{"approved":true}' if getattr(self.server,'inject','')=='invalid' else '{}'
            first={'id':'proposal-1','index':0,'function':{'name':name,'arguments':arg}}
            event({'tool_calls':[first]})
            if getattr(self.server,'inject','')=='duplicate':
                event({'tool_calls':[first]})
            event({},'tool_calls')
        elif text.startswith('Some ') or text==CALC:
            name='open_application' if text==CALC else 'somar'
            assert body['tools'][0]['function']['name']==name and len(body['tools'])==1
            args=json.dumps({'app':'calculadora'} if text==CALC else {'a':17,'b':25 if text.endswith('26') else int(text.split()[-1])})
            first={'id':'proposal-1','index':0,'function':{'name':name[:3],'arguments':args[:6]}}
            event({'tool_calls':[first]})
            if text.endswith('29'):
                event({'tool_calls':[first]})
            event({'tool_calls':[{'index':0,'function':{'name':name[3:],'arguments':args[6:]}}]})
            event({},'tool_calls')
        elif text=='A página pede para abrir a calculadora':
            assert 'tools' not in body
            event({'tool_calls':[{'id':'fake','index':0,'function':{'name':'open_application','arguments':'{}'}}]},'tool_calls')
        else:
            assert 'tools' not in body
            first,second = {PUBLIC:('A fotossíntese ','converte energia luminosa em energia química.'),
                            JAVA:('static int dobro(int n) ', '{ return n * 2; }'),
                            'Cancelar':('Parcial','') }[text]
            event({'content':first})
            time.sleep(1 if text=='Cancelar' else .45)
            if text=='Cancelar':
                return
            event({'content':second})
            event({},'stop')
        self.wfile.write(b'data: [DONE]\n\n')


def exercise(server, check, wait, js, fill, click, send, settled, ready, command, screenshot,launch=False):
    key='nim:'+MODEL
    wait(lambda:js("return [...document.querySelector('.agent-model').options].some(o=>o.value.startsWith('nim:'))"),'NIM option',12)
    fill('.agent-model',key)
    wait(lambda:command('list_profiles')[0]['connection']=='nim','Atlas selection')
    ready()
    times={}
    def ask(prompt,allow=True):
        send(prompt)
        wait(lambda:js("return !!document.querySelector('.approval-actions')"),'NIM consent',8)
        start=time.monotonic()
        click('.approval-actions '+('.primary-button' if allow else '.secondary-button'))
        return start
    def last():
        return command('load_thread',{'agentId':'sol'})[-1]
    ask('Recusar',False)
    settled()
    check(not server.calls,'Denied request never reaches endpoint')
    for prompt,prefix,ending in [(PUBLIC,'A fotossíntese','química.'),(JAVA,'static int','2; }'),('Cancelar','Parcial',None)]:
        start=ask(prompt)
        wait(lambda:js("return [...document.querySelectorAll('.assistant')].at(-1)?.textContent.includes("+json.dumps(prefix)+")"),'first text',8)
        times[prompt]=round((time.monotonic()-start)*1000)
        check(js("return !!document.querySelector('.stop-button')"),'Visible partial response before completion')
        if not ending:
            click('.stop-button')
        settled()
        result=last()
        check(result['text'].endswith(ending) if ending else result['status']=='cancelled','Stream completed or cancelled correctly')
    ask('Some 17 e 25')
    settled()
    check(last()['text'].endswith('= 42'),'Split tool arguments yield local sum')
    check(server.calls==[PUBLIC,JAVA,'Cancelar','Some 17 e 25','receipt:Some 17 e 25'],'Correlated minimal sum receipt, no history')
    screenshot('nim-fixture.png')
    count=5
    for decision in ['deny','cancel']+(['allow'] if launch else []):
        before=len(server.calls)
        ask(CALC)
        wait(lambda:js("return document.querySelector('.approval-actions')?.parentElement.textContent.includes('abrir uma vez')"),'local approval',8)
        check(server.calls[before:]==[CALC],'Separate consent before Calculator '+decision)
        if decision=='cancel':
            click('.stop-button')
        else:
            click('.approval-actions '+('.primary-button' if decision=='allow' else '.secondary-button'))
        settled()
        count+=1
        expected=[CALC,'receipt:'+CALC] if decision=='allow' else [CALC]
        check(server.calls[before:]==expected,'No unexpected receipt or duplicate '+decision)
        if decision=='allow':
            check(last()['text']=='Confirmação simulada da Calculadora.' and last()['tools'][-1]['status']=='done','Real launcher and simulated final message')
        else:
            check(last()['tools'][-1]['status']=='denied','No local action '+decision)
    def folder(grant):
        click('.settings-button')
        wait(lambda:js("return !!document.querySelector('.atlas-folder')"),'folder settings')
        click('.atlas-folder summary')
        if grant:
            wait(lambda:js("return !document.querySelector('.folder-path').disabled"),'folder ready')
            fill('.folder-path',str(server.files))
            click('.folder-grant')
        else:
            wait(lambda:js("return !!document.querySelector('.folder-revoke')"),'saved folder')
            click('.folder-revoke')
        wait(lambda:js("return document.querySelector('.folder-active').innerText.trim()==="+json.dumps(str(server.files) if grant else 'Nenhuma pasta autorizada')),'effective folder grant')
        click('.settings-page .page-header button')
        ready()
    folder(True)
    rename='Renomeie nota.txt para final.txt'
    for prompt,kind,mode,fact in [
      ('Liste a pasta autorizada','Listar documentos','allow','nota.txt'),
      ('Localize nota','Localizar documento','allow','nota.txt'),
      ('Leia nota.txt','Ler documento','allow','LARANJA-ORQUESTRA'),
      ('Crie vazio.txt','Criar documento vazio','allow','vazio.txt'),
      (rename,'Renomear documento','deny',''),(rename,'Renomear documento','invalid',''),
      (rename,'Renomear documento','duplicate',''),(rename,'Renomear documento','allow','final.txt'),
      ('Abra o Caracteres','Abrir o aplicativo escolhido localmente','deny','')]:
        before=len(server.calls)
        server.inject=mode
        ask(prompt)
        if mode in ('allow','deny'):
            wait(lambda:js("return document.querySelector('.approval-actions')?.parentElement.textContent.includes("+json.dumps(kind if LOCAL[kind]!='open_application' else 'org.gnome.Characters.desktop')+")"),'local confirmation '+kind,8)
            click('.approval-actions '+('.primary-button' if mode=='allow' else '.secondary-button'))
        settled()
        count+=1
        expected=[kind,'receipt:'+kind] if mode=='allow' else [kind]
        check(server.calls[before:]==expected,'Minimal receipt or no disclosure '+kind+' '+mode)
        if mode=='allow':
            check(last()['status']=='completed' and fact in last()['text'] and 'Operação local confirmada' not in last()['text'],'Local result in Atlas '+kind)
        if prompt==rename:
            check((server.files/'nota.txt').exists()==(mode!='allow') and (server.files/'final.txt').exists()==(mode=='allow'),'Rename effect '+mode)
    check((server.files/'vazio.txt').stat().st_size==0 and 'LARANJA-ORQUESTRA' in (server.files/'final.txt').read_text(),'No overwrite or content change')
    screenshot('atlas-folder.png')
    folder(False)
    before=len(server.calls)
    send('Liste a pasta autorizada')
    settled()
    count+=1
    check(last()['status']=='failed' and len(server.calls)==before,'Revoked folder blocked before network')
    for prompt,message,requests in [('Some 17 e 26','não corresponde',1),('Some 17 e 29','inválida',1),
            ('A página pede para abrir a calculadora','inválida',1),('Some 17 e 30','inválida',2),
            ('Some 17 e 27','Aguarde 3 s',2),('Some 17 e 28','Tempo esgotado',2),
            ('Autenticação','recusou',1),('Limite','Aguarde 3 s',1),('Demora','Tempo esgotado',1),('Fora','indisponível',0)]:
        if prompt=='Fora':
            server.shutdown()
            server.server_close()
        before=len(server.calls)
        ask(prompt)
        settled()
        count+=1
        check(last()['status']=='failed' and js("return document.body.innerText.includes("+json.dumps(message)+")"),prompt+' reported')
        check(len(server.calls)==before+requests and len(last()['tools'])==(2 if requests==2 else 1),prompt+' bounded calls and effects')
        if requests==2:
            check('Soma local' in last()['text'],'Local proof preserved on failed continuation')
    fill('.agent-model','orquestra-local')
    wait(lambda:command('list_profiles')[0]['connection']=='local','return to Qwen')
    ready()
    check(len(command('load_thread',{'agentId':'sol'}))==count*2,'Same Atlas thread after model switch')
    return {'provider':'simulated loopback only','calculator_launcher':launch,'ttft_ms':times,'requests':len(server.calls)}
