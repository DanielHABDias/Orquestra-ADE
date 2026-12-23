<script setup lang="ts">
import {computed,ref,nextTick} from "vue";
import {invoke,Channel} from "@tauri-apps/api/core";
import type {AgentProfile} from "./domain";
import type {Delivery,Flow} from "./workflow";
import {externalPrompt,advance,blank,canReturn,card,connect,labels,library,link,material,node,prompt,review,snapshot,validate,type Graph,type Library,type Run,type Edge,type Type,combine,type Card} from "./graph";
import Icon from "./Icon.vue";
import FlowCanvas from "./FlowCanvas.vue";
const props=defineProps<{agents:AgentProfile[]}>();
const emit=defineEmits<{closed:[]}>();
const local=computed(()=>props.agents.filter(a=>!a.draft && ["local","codex","nim","claude-code"].includes(a.connection)));
const modal=ref<HTMLDialogElement>();
const book=ref<Library>(library(null)),graph=ref<Graph>(),selected=ref(""),edge=ref<Edge>(),view=ref(-1);
const run=computed(()=>graph.value?.runs[view.value]);
const layout=computed(()=>run.value??graph.value!);
const current=computed(()=>node(layout.value,selected.value));
const live=computed(()=>graph.value?.runs.at(-1));
const resumable=(r?:Run)=>r&&!["done","abandoned"].includes(r.state);
const pending=computed(()=>!!resumable(live.value));
const saved=ref(false);
let savedTimer:number|undefined;
const stateNames={paused:"Pausado",waiting:"Sua revisão",stopped:"Interrompido",error:"Erro",done:"Concluído",abandoned:"Encerrado"};
const busy=ref(false),saving=ref(false),loaded=ref(false),error=ref(""),note=ref(""),requested=ref(false);
const visits=computed(()=>run.value?.visits.filter(v=>edge.value?v.node===edge.value.from&&v.next===edge.value.to:v.node===selected.value).reverse()??[]);
const human=computed(()=>!busy.value&&run.value?.state==="waiting"&&run.value.cursor===selected.value&&!edge.value);
let interrupted=false;
const calls=new Set<string>();
type Preview={id:string;provider:string;model:string;name:string;instructions:string;task:string};
const approvals=ref<Preview[]>([]);
const approval=computed(()=>approvals.value[0]);
const question=ref("");
const dialogue=computed(()=>run.value?.chat?.filter(m=>m.node===selected.value)??[]);
const author=computed(()=>{
 const r=run.value;
 if(!r)return;
 const work=[...r.visits].reverse().find(v=>v.decision==="output"&&node(r,v.node)?.kind==="work");
 return local.value.find(a=>a.id===node(r,work?.node??"")?.agent);
});
const provider=(a:AgentProfile)=>({local:"Local",nim:"NVIDIA NIM",codex:"ChatGPT · Codex","claude-code":"Claude"} as Record<string,string>)[a.connection]??a.connection;
async function decide(allow:boolean){
  const callId=approval.value?.id;
  if(!callId)return;
  approvals.value=approvals.value.slice(1);
  try{await invoke("answer_tool",{callId,allow})}catch(e){error.value=String(e)}
}
async function step(agent:AgentProfile,task:string,review:boolean){
  const consent=new Channel<Preview>();
  const runId=crypto.randomUUID();
  calls.add(runId);
  let shown="";
  consent.onmessage=data=>{if(calls.has(runId)&&!interrupted){shown=data.id;approvals.value=[...approvals.value,data]}};
  try{
    return await invoke<Delivery>("workflow_step",{agentId:agent.id,runId,task,review,connection:agent.connection,model:agent.model,consent});
  }finally{calls.delete(runId);approvals.value=approvals.value.filter(a=>a.id!==shown)}
}
async function ask(){
  const r=run.value,a=author.value,text=question.value.trim();
  if(!r||!a||!human.value||!text||saving.value)return;
  const task="Responda à pergunta de revisão sem alterar a entrega.\nPergunta: "+text+"\nEntrega atual:\n"+material(r);
  busy.value=true;interrupted=false;error.value="";
  try{
    const answer=await step(a,task,false);
    (r.chat??=[]).push({node:r.cursor,owner:a.name,question:text,answer:answer.feedback,visit:r.visits.length});
    question.value="";
    await persist();
  }catch(e){error.value=interrupted?"Pergunta interrompida. A revisão continua aberta.":String(e)}
  finally{busy.value=false;select(r.cursor)}
}
function select(id:string){
  selected.value=id;edge.value=undefined;
}
function inspect(e:Edge){select("");edge.value=e}
function changeView(i:number){
  view.value=i;note.value="";question.value="";
  select(run.value?.cursor||run.value?.visits.at(-1)?.node||"");
}
function enter(g:Graph){
  graph.value=g;error.value="";requested.value=false;
  changeView(pending.value?g.runs.length-1:-1);
}
function create(){
  let i=book.value.graphs.length+1;
  while(book.value.graphs.some(g=>g.name==="Fluxo "+i))i++;
  const g=blank("Fluxo "+i);
  book.value.graphs.push(g);enter(g);
}
async function open(name?:string){
  if(modal.value?.open)return;
  graph.value=undefined;error.value="";loaded.value=false;
  modal.value?.showModal();
  try{
    book.value=library(await invoke<Library|Flow|null>("workflow_load"));
    loaded.value=true;
    if(name){
      const matches=book.value.graphs.filter(g=>g.name.trim().toLowerCase()===name.trim().toLowerCase());
      if(matches.length!==1)throw Error("Use o nome exato de um único fluxo salvo.");
      enter(matches[0]);requested.value=true;
    }
  }catch(e){error.value=String(e)}
}
defineExpose({open});
async function persist(){
  saving.value=true;
  try{await invoke("workflow_save",{data:book.value})}
  finally{saving.value=false}
}
async function leave(where:"close"|"list"|"save"){
  if(busy.value||saving.value)return;
  try{
    error.value="";
    if(loaded.value&&graph.value)await persist();
    if(where==="save"){
      saved.value=true;
      window.clearTimeout(savedTimer);
      savedTimer=window.setTimeout(()=>saved.value=false,1300);
      return;
    }
    graph.value=undefined;
    if(where==="close"){modal.value?.close();emit("closed")}
  }catch(e){error.value=String(e)}
}
function add(kind:Type){
  const g=graph.value!;
  const n=card(kind,g.nodes.length,local.value[0]?.id);
  while(g.nodes.some(a=>Math.abs(a.x-n.x)<176&&Math.abs(a.y-n.y)<90))n.y+=136;
  g.nodes.push(n);select(n.id);error.value="";
}
function wire(from:string,to:string,back:boolean){
  try{connect(graph.value!,from,to,back);error.value="";inspect(link(graph.value!,from,back)!)}
  catch(e){error.value=String(e)}
}
function remove(){
  const g=graph.value!;
  g.edges=g.edges.filter(e=>edge.value?e!==edge.value:e.from!==selected.value&&e.to!==selected.value);
  g.nodes=g.nodes.filter(n=>n.id!==selected.value);
  select("");
}
async function stop(){
  interrupted=true;
  await cancelCalls();
}
async function cancelCalls(){
  for(const runId of [...calls])try{await invoke("cancel_run",{runId})}catch(e){error.value=String(e)}
}
/** Runs every agent of this step at once. One failure stops the others and keeps the step open. */
async function together(r:Run,n:Card,agents:AgentProfile[]){
  const tasks=[n.task,...(n.extra??[]).map(e=>e.task)];
  const jobs=agents.map((a,i)=>step(a,a.connection==="local"?prompt(r,tasks[i]):externalPrompt(r,tasks[i]),n.kind==="review"));
  try{
    const results=await Promise.all(jobs);
    if(results.length===1)return results[0];
    return {decision:"output",feedback:combine(results.map((d,i)=>({name:agents[i].name,text:d.feedback})))} as Delivery;
  }catch(e){
    await cancelCalls();
    await Promise.allSettled(jobs);
    throw e;
  }
}
async function abandon(){
  if(!live.value||busy.value)return;
  live.value.state="abandoned";changeView(-1);await leave("save");
}
async function execute(action?:"approve"|"return"){
  if(busy.value||saving.value||!graph.value)return;
  const g=graph.value;
  error.value="";requested.value=false;interrupted=false;
  if(!pending.value){
    try{
      if(!g.name.trim())throw Error("Dê um nome ao fluxo.");
      validate(g);
      const missing=g.nodes.find(n=>["work","review"].includes(n.kind)&&[n.agent,...(n.extra??[]).map(e=>e.agent)].some(id=>!local.value.some(a=>a.id===id)));
      if(missing)throw Error("Escolha um agente compatível em "+missing.title+".");
    }catch(e){error.value=String(e);return}
    g.runs.push(snapshot(g));changeView(g.runs.length-1);
  }
  const r=live.value!;
  if(r!==run.value||(!action&&r.state==="waiting"))return;
  busy.value=true;
  try{
    if(action){
      advance(r,r.cursor,{decision:action,feedback:note.value.trim()||"Aprovado"},"Você");
      note.value="";
    }else r.state="paused";
    let count=0;
    while(r.state==="paused"&&!interrupted){
      if(++count>512)throw Error("Limite de segurança da execução.");
      const n=node(r,r.cursor)!;
      select(n.id);
      if(n.kind==="human"||(n.kind==="review"&&link(r,n.id,true)&&!canReturn(r))){
        r.state="waiting";break;
      }
      if(n.kind==="start"||n.kind==="end"){
        advance(r,n.id,{decision:"output",feedback:material(r)},n.title);
        continue;
      }
      await persist();
      if(interrupted)break;
      const team=[n.agent,...(n.kind==="work"?n.extra??[]:[]).map(e=>e.agent)].map(id=>local.value.find(a=>a.id===id));
      if(team.some(a=>!a))throw Error("Agente indisponível. Confira a conexão selecionada.");
      const agent={name:team.map(a=>a!.name).join(" + ")};
      const result=await together(r,n,team as AgentProfile[]);
      if(result.decision==="return"&&!canReturn(r)){
        r.visits.push({node:n.id,owner:agent.name,input:material(r),output:material(r),note:result.feedback,decision:"return"});
        r.state="waiting";break;
      }
      advance(r,n.id,result,agent.name);
      await persist();
      await nextTick();
    }
  }catch(e){
    if(!interrupted){
      select(r.cursor);
      r.visits.push({node:r.cursor,owner:node(r,r.cursor)?.title??"",input:material(r),output:"",note:String(e),decision:"failed"});
      r.state="error";
    }
  }finally{
    if(interrupted&&r.state!=="done")r.state="stopped";
    select(r.cursor||r.visits.at(-1)?.node||"");
    try{await persist()}catch(e){error.value=String(e)}
    busy.value=false;
  }
}
</script>
<template>
<dialog class="flow" ref="modal" aria-label="Fluxos" @cancel.prevent="leave('close')">
  <header>
    <button v-if="graph" class="icon-button back-list" :disabled="busy||saving" aria-label="Voltar aos fluxos" @click="leave('list')"><Icon name="arrow"/></button>
    <h2 v-if="!graph">Fluxos</h2>
    <input v-else class="name" v-model="graph.name" :disabled="!!run" aria-label="Nome do fluxo" maxlength="72"/>
    <span class="spacer"/>
    <button v-if="!graph && loaded" class="primary-button new-flow" @click="create"><Icon name="plus"/> Novo fluxo</button>
    <template v-if="graph">
      <select v-if="graph.runs.length" class="history" aria-label="Execuções" :value="view" :disabled="busy||saving" @change="changeView(Number(($event.target as HTMLSelectElement).value))">
        <option v-if="!pending" :value="-1">Editar fluxo</option>
        <option v-for="(r,i) in graph.runs" :key="i" :value="i">#{{i+1}} · {{stateNames[r.state]}} {{r.time?new Date(r.time).toLocaleString('pt-BR'):'· Importado'}}</option>
      </select>
      <button v-if="busy" class="quiet-button flow-stop" @click="stop">Interromper</button>
      <template v-else-if="!run">
        <button class="quiet-button flow-save" :disabled="saving" @click="leave('save')">{{saving?'Salvando…':saved?'Salvo':'Salvar'}}</button>
        <button class="primary-button flow-start" :disabled="saving||!graph.nodes.length" @click="execute()"><Icon name="arrow"/> Executar</button>
      </template>
      <template v-else-if="run===live&&pending">
        <button class="quiet-button flow-abandon" :disabled="saving" @click="abandon">Encerrar</button>
        <button v-if="run.state!=='waiting'" class="primary-button flow-resume" :disabled="saving" @click="execute()">{{run.state==='error'?'Tentar novamente':'Retomar'}}</button>
        <button v-else class="primary-button" @click="select(run.cursor)">Revisar</button>
      </template>
      <button v-else class="quiet-button flow-edit" @click="changeView(pending?graph.runs.length-1:-1)">{{pending?'Voltar à execução':'Editar'}}</button>
    </template>
    <button class="icon-button flow-close" aria-label="Salvar e fechar" :disabled="busy||saving" @click="leave('close')"><Icon name="close"/></button>
  </header>
  <p v-if="error" class="warning" role="alert">{{error}}</p>
  <section v-if="!graph && loaded" class="library">
    <div v-if="!book.graphs.length" class="intro"><Icon name="link"/><h3>Seu primeiro fluxo</h3><p>Combine conversas e revisões em uma sequência de trabalho.</p></div>
    <p v-else>Abra um fluxo ou peça ao Atlas <b>“Execute o fluxo Aviso interno”</b>.</p>
    <button v-for="g in book.graphs" :key="g.id" class="library-item" @click="enter(g)">
      <Icon name="link"/><span><strong>{{g.name||'Sem nome'}}</strong><small>{{g.nodes.length}} nós · {{g.runs.length}} execuções</small></span>
      <span class="spacer"/>{{g.runs.length?stateNames[g.runs.at(-1)!.state]:'Rascunho'}}<Icon name="chevron"/>
    </button>
  </section>
  <template v-if="graph">
    <div v-if="requested" class="callout">Pedido do Atlas · {{pending?'Já existe uma execução pendente.':'Confira a entrada e clique em Executar para confirmar.'}}</div>
    <div v-if="!run" class="palette">
      <button v-for="(title,k) in labels" :key="k" :data-add="k" :disabled="graph.nodes.length>=24||((k==='start'||k==='end')&&graph.nodes.some(n=>n.kind===k))" @click="add(k)"><Icon name="plus"/>{{title}}</button>
    </div>
    <div v-else class="progress"><span class="state">{{busy?'Executando':stateNames[run.state]}}</span>{{node(run,run.cursor)?.title}} · {{run.visits.length}} registros</div>
    <div v-if="approval" class="consent-layer">
      <section role="alertdialog" aria-label="Confirmar envio externo" class="step-preview">
        <h3>{{approval.name}} · {{approval.provider}}</h3><p>{{approval.model}}</p>
        <p>Confira a cota antes de autorizar esta consulta. Envie apenas material público ou sintético. Nenhum histórico ou anexo será incluído.</p>
        <p v-if="approvals.length>1">Mais {{approvals.length-1}} envio(s) aguardam depois deste.</p>
        <details><summary>Instruções e skills enviadas</summary><pre>{{approval.instructions}}</pre></details>
        <pre class="external-task">{{approval.task}}</pre>
        <div class="actions"><button class="quiet-button decline-step" @click="decide(false)">Recusar</button><button class="primary-button allow-step" @click="decide(true)">Autorizar uma vez</button></div>
      </section>
    </div>
    <div class="layout">
      <FlowCanvas :layout="layout" :run="run" :selected="selected" :agents="local" :busy="busy" @select="select" @wire="wire" @inspect="inspect"/>
      <section class="inspector" :key="selected+view+(edge?.from||'')">
        <div class="caption"><strong>{{edge?'Conexão':current?labels[current.kind]:'Fluxo'}}</strong><button v-if="edge||current" class="icon-button" aria-label="Mostrar entrada do fluxo" @click="select('')"><Icon name="close"/></button></div>
        <template v-if="edge">
          <h3>{{node(layout,edge.from)?.title}} → {{node(layout,edge.to)?.title}}</h3>
          <p>{{edge.back?'Devolução com parecer para ajuste':'Transfere a saída para a entrada do próximo nó.'}}</p>
          <button v-if="!run" class="quiet-button disconnect" @click="remove">Desconectar</button>
        </template>
        <template v-if="!current&&!edge||current?.kind==='start'">
          <label>Entrada do fluxo<textarea class="flow-brief" :disabled="!!run" v-model="layout.brief" rows="5" maxlength="1200" placeholder="Que informação deve percorrer o fluxo?"/></label>
          <label v-if="!run">Devoluções por revisão<select class="return-limit" v-model="graph.limit"><option v-for="i in 3" :value="i" :key="i">{{i}}</option></select></label>
          <p v-if="!run">Arraste os cartões. Ligue a porta da direita à entrada do próximo nó. A porta inferior devolve o trabalho a um Chat anterior.</p>
          <p v-if="!run">Cada nó usa a conexão do agente. Envios externos exigem confirmação. Sem publicação automática.</p>
        </template>
        <template v-if="current&&!run">
          <label>Nome<input class="node-title" v-model="current.title" maxlength="48"/></label>
          <label v-if="current.kind==='work'||current.kind==='review'">Agente<select class="node-agent" v-model="current.agent"><option value="">Escolher agente</option><option v-for="a in local" :key="a.id" :value="a.id">{{a.name}} · {{provider(a)}}</option></select></label>
          <template v-if="review(current)||current.kind==='work'">
            <label>{{review(current)?'Critérios':'Mensagem ao agente'}}<textarea class="node-task" rows="4" maxlength="800" v-model="current.task"/></label>
            <label>Insumos adicionais<input v-model="current.input" maxlength="480"/></label>
            <label>Entrega esperada<input v-model="current.expected" maxlength="280"/></label>
            <p v-if="review(current)">Direita · aprovar<br/>Inferior · devolver para ajuste</p>
          </template>
          <template v-if="current.kind==='work'">
            <fieldset v-for="(e,i) in current.extra??[]" :key="i" class="parallel">
              <legend>Em paralelo</legend>
              <label>Agente<select class="extra-agent" v-model="e.agent"><option value="">Escolher agente</option><option v-for="a in local" :key="a.id" :value="a.id">{{a.name}} · {{provider(a)}}</option></select></label>
              <label>Mensagem ao agente<textarea class="extra-task" rows="3" maxlength="800" v-model="e.task"/></label>
              <button type="button" class="quiet-button" @click="current.extra!.splice(i,1)">Retirar</button>
            </fieldset>
            <button type="button" class="quiet-button add-parallel" :disabled="(current.extra?.length??0)>=3" @click="(current.extra??=[]).push({agent:'',task:''})"><Icon name="plus"/> Agente em paralelo</button>
            <p v-if="current.extra?.length">Todos recebem a mesma entrada. As entregas seguem juntas para o próximo nó.</p>
          </template>
          <button class="quiet-button remove" @click="remove">Remover nó</button>
        </template>
        <template v-if="run">
          <h3 v-if="current">{{current.title}}</h3>
          <div v-if="dialogue.length" class="review-thread" role="log" aria-label="Conversa da revisão">
            <template v-for="(m,i) in dialogue" :key="i"><small>Você · etapa {{m.visit+1}}</small><pre class="bubble mine">{{m.question}}</pre><small>{{m.owner}}</small><pre class="bubble">{{m.answer}}</pre></template>
          </div>
          <template v-if="current?.id===run.cursor">
            <p>{{current.task}} {{current.input}} {{current.expected}}</p>
            <p v-for="(e,i) in current.extra??[]" :key="i">Em paralelo, {{local.find(a=>a.id===e.agent)?.name}}. {{e.task}}</p>
            <strong>Entrada</strong><pre class="review-input">{{material(run)}}</pre>
            <template v-if="human">
              <p v-if="!canReturn(run)">{{link(run,run.cursor,true)?'Limite de devoluções atingido.':'Sem ligação de devolução.'}} Aprove ou encerre.</p>
              <form v-if="author" class="review-ask" @submit.prevent="ask">
                <label>Converse com {{author.name}} · {{provider(author)}}<textarea class="review-question" v-model="question" rows="2" maxlength="600" placeholder="Pergunte sobre a entrega" @keydown.enter.exact.prevent="ask"/></label>
                <button type="submit" class="quiet-button ask-author" :disabled="saving||!question.trim()">Enviar pergunta</button>
                <p>A pergunta acompanha só a entrega atual. A decisão continua com você.</p>
              </form>
              <label>Seu parecer<textarea v-model="note" class="review-note" rows="3" maxlength="600" placeholder="Responda ou indique ajustes"/></label>
              <div class="actions"><button class="quiet-button flow-return" :disabled="!canReturn(run)||!note.trim()||saving" @click="execute('return')">Devolver</button><button class="primary-button flow-approve" :disabled="saving" @click="execute('approve')">Aprovar</button></div>
            </template>
          </template>
          <p v-if="!visits.length&&edge">Nenhum dado passou por aqui.</p>
          <article v-for="(v,i) in visits" :key="i" class="visit">
            <small>{{v.owner}} · {{({approve:'Aprovado',return:'Devolvido',failed:'✕ Erro',output:'Entregue'})[v.decision]}} · {{visits.length-i}}</small>
            <p v-if="v.note" :class="{fault:v.decision==='failed'}">{{v.note}}</p>
            <template v-if="!edge"><strong>Entrada</strong><pre class="input-data">{{v.input}}</pre></template>
            <template v-if="v.output"><strong>{{edge?'Dados enviados':'Saída'}}</strong><pre class="output-data">{{v.output}}</pre></template>
          </article>
        </template>
      </section>
    </div>
  </template>
</dialog>
</template>
<style scoped>
.consent-layer{position:absolute;inset:0;z-index:8;display:grid;place-items:center;background:#15182066}
.step-preview{display:grid;gap:14px;padding:22px;background:var(--panel);border:1px solid var(--line);border-radius:18px;width:min(520px,92%);max-height:85%;overflow:auto;box-shadow:0 16px 48px #0002}
.step-preview pre{max-height:26vh;overflow:auto}
.review-ask,.review-thread{display:grid;gap:8px;min-width:0}
.review-thread .mine{margin-left:18px;background:color-mix(in srgb,var(--accent) 10%,var(--panel))}
.review-ask{border-block:1px solid var(--line);padding-block:14px}
.review-thread small{color:var(--muted)}

.flow{width:min(1440px,96vw);height:92vh;max-width:none;max-height:none;padding:0;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:24px;box-shadow:0 24px 80px #0004;font-size:13px;overflow:hidden}
.flow[open]{display:flex;flex-direction:column}
.flow::backdrop{background:#14171950;backdrop-filter:blur(6px)}
header,.palette,.progress,.caption,.actions,.library-item{display:flex;align-items:center;gap:10px}
header{padding:14px 18px;border-bottom:1px solid var(--line)}
h2,h3,p{margin:0}h2{font-size:20px}h3{font-size:16px;overflow-wrap:anywhere}
p{line-height:1.55;color:var(--muted);overflow-wrap:anywhere}
.spacer{flex:1}.back-list svg{transform:rotate(-90deg)}
.primary-button,.quiet-button{font-size:12px;gap:6px;white-space:nowrap;justify-content:center;padding:7px 15px}
.flow-start svg{transform:rotate(90deg)}
.library{overflow:auto;padding:32px max(20px,calc(50% - 360px));flex:1;background:var(--bg)}
.library-item{width:100%;border:1px solid var(--line);border-radius:15px;padding:18px;text-align:left;background:var(--panel);margin-top:12px;font-size:12px;color:var(--muted);box-shadow:0 2px 8px #00000006}
.library-item:hover{border-color:var(--accent)}
.library-item strong{color:var(--ink);display:block;font-size:15px;overflow-wrap:anywhere;margin-bottom:4px}
.library-item svg:first-child{color:var(--accent);margin-right:8px}
.library-item svg:last-child{transform:rotate(-90deg)}
.intro{display:grid;place-content:center;justify-items:center;gap:12px;height:85%;text-align:center}
.intro svg{width:52px;height:52px;background:var(--side);padding:14px;border-radius:16px;color:var(--accent)}
.palette,.progress{min-height:55px;flex-wrap:wrap;padding:8px 20px;border-bottom:1px solid var(--line)}
.palette button{display:flex;align-items:center;gap:6px;border:1px solid var(--line);background:var(--panel);padding:8px 11px;border-radius:10px;font-size:12px}
.palette button:enabled:hover{background:var(--side)}
.palette svg{width:14px;height:14px;color:var(--muted)}
.state{font-weight:650;color:var(--accent)}
.layout{flex:1;min-height:0;display:grid;grid-template-columns:minmax(0,1fr) clamp(252px,26vw,338px)}
.inspector{overflow:auto;display:flex;flex-direction:column;align-items:stretch;gap:14px;border-left:1px solid var(--line);padding:18px}
.inspector>*{flex-shrink:0}
.caption{justify-content:space-between;font-size:14px;min-height:28px}
label{display:grid;gap:6px;font-size:12px;font-weight:550}
input,select,textarea{width:100%;min-width:0;font:inherit;font-size:13px;font-weight:400;color:var(--ink);background:var(--bg);border:1px solid var(--line);padding:10px;border-radius:9px;outline-color:var(--accent)}
textarea{resize:vertical;line-height:1.55}
.name{background:none;border-color:transparent;font-size:17px;font-weight:650;width:min(340px,32vw)}
.name:enabled:hover{border-color:var(--line)}
.parallel{display:grid;gap:10px;margin:0;padding:10px 12px 12px;border:1px solid var(--line);border-radius:12px;min-width:0}
.parallel legend{padding:0 5px;font-size:12px;font-weight:600;color:var(--muted)}
.history{width:auto;max-width:180px;font-size:12px}
.actions>*{flex:1}
.visit{border-top:1px solid var(--line);padding-top:14px;display:grid;gap:8px;font-size:12px}
.visit small{font-size:12px;color:var(--muted);margin-bottom:5px}
pre{white-space:pre-wrap;overflow-wrap:anywhere;font:inherit;font-size:13px;line-height:1.55;margin:0;padding:12px;border-radius:10px;background:var(--side)}
.output-data{background:color-mix(in srgb,var(--accent) 10%,var(--panel))}
.warning,.callout{padding:10px 22px;background:var(--side)}
.warning,.fault,.remove{color:#cc5343}
@media(max-width:900px){header{gap:5px;padding:8px}.history{max-width:120px}.palette{gap:5px;padding:7px}.inspector{padding:12px}.palette button{padding:7px}.name{width:21vw}}
</style>
