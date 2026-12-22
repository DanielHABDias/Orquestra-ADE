import type {Flow,Step,Delivery} from "./workflow";
export const labels={start:"Início",work:"Chat",human:"Revisão manual",review:"Agente revisor",end:"Fim"};
export type Type=keyof typeof labels;
/** Same step, other agents, at the same time. Their deliveries travel together. */
export type Extra={agent:string;task:string};
export type Card=Omit<Step,"kind">&{kind:Type; id:string; x:number; y:number; extra?:Extra[]};
export type Edge={from:string;to:string;back:boolean};
export type Visit={
  node:string; owner:string; input:string; output:string; note:string;
  decision:Delivery["decision"]|"failed"; next?:string;
};
export type Layout={nodes:Card[]; edges:Edge[]; brief:string; limit:number};
export type Run=Layout & {
  time:number; cursor:string; visits:Visit[];
  chat?:{node:string;owner:string;question:string;answer:string;visit:number}[];
  state:"paused"|"waiting"|"done"|"stopped"|"error"|"abandoned";
};
export type Graph=Layout & {id:string;name:string;runs:Run[]};
export type Library={version:2; graphs:Graph[]};
export const review=(n:Card)=>n.kind==="review"||n.kind==="human";
export function blank(name:string):Graph{
  return {id:crypto.randomUUID(),name,brief:"",nodes:[],edges:[],runs:[],limit:2};
}
export function card(kind:Type,i:number,agent=""):Card{
  return {id:crypto.randomUUID(),kind,title:labels[kind],agent,task:"",input:"",expected:"",
    x:48+(i%3)*240,y:72+Math.floor(i/3)*166};
}
export const node=(l:Layout,id:string)=>l.nodes.find(n=>n.id===id);
export const link=(l:Layout,id:string,back=false)=>l.edges.find(e=>e.from===id && e.back===back);
export function connect(l:Layout,from:string,to:string,back=false){
  const a=node(l,from),b=node(l,to);
  if(!a||!b||from===to||b.kind==="start"||a.kind==="end")throw Error("Portas incompatíveis.");
  if(back && (!review(a)||b.kind!=="work"))throw Error("Devolva a revisão a um Chat anterior.");
  const rest=l.edges.filter(e=>e.from!==from||e.back!==back);
  if(!back && rest.some(e=>e.to===to&&!e.back))throw Error("Desconecte a entrada ocupada antes de conectar outra saída.");
  l.edges=[...rest,{from,to,back}];
}
export function validate(l:Layout){
  if(!l.brief.trim())throw Error("Preencha a entrada do fluxo.");
  if(![1,2,3].includes(l.limit))throw Error("Escolha de 1 a 3 devoluções.");
  if(["start","end"].some(k=>l.nodes.filter(n=>n.kind===k).length!==1))throw Error("Use um Início e um Fim.");
  const seen=new Set<string>();
  let n=l.nodes.find(n=>n.kind==="start")!;
  while(true){
    if(seen.has(n.id))throw Error("Use a porta de devolução para criar um ciclo.");
    seen.add(n.id);
    if(!n.title.trim())throw Error("Dê um nome ao nó.");
    if(n.kind==="end")break;
    if((n.kind==="work"||n.kind==="review")&&(!n.agent||!n.task.trim()))throw Error("Escolha agente e tarefa em "+n.title+".");
    const extra=n.kind==="work"?n.extra??[]:[];
    if(extra.some(e=>!e.agent||!e.task.trim()))throw Error("Escolha agente e tarefa de cada trabalho em paralelo de "+n.title+".");
    if(new Set([n.agent,...extra.map(e=>e.agent)]).size!==extra.length+1)throw Error("Use agentes diferentes no trabalho em paralelo de "+n.title+".");
    const back=link(l,n.id,true);
    if(back&&(!review(n)||!seen.has(back.to)||node(l,back.to)?.kind!=="work"))throw Error("Conecte a devolução a um Chat anterior.");
    const target=node(l,link(l,n.id)?.to??"");
    if(!target)throw Error("Conecte a saída de "+n.title+".");
    n=target;
  }
  if(seen.size!==l.nodes.length)throw Error("Conecte todos os nós entre Início e Fim.");
}
export function snapshot(g:Graph):Run{
  const {nodes,edges,brief,limit}=g;
  return {nodes:nodes.map(n=>n.extra?{...n,extra:n.extra.map(e=>({...e}))}:{...n}),edges:edges.map(e=>({...e})),brief,limit,
    cursor:nodes.find(n=>n.kind==="start")!.id,visits:[],state:"paused",time:Date.now()};
}
export const latest=(r:Run)=>[...r.visits].reverse().find(v=>v.decision!=="failed");
export const material=(r:Run)=>latest(r)?.output??r.brief;
export const canReturn=(r:Run)=>!!link(r,r.cursor,true) &&
  r.visits.filter(v=>v.node===r.cursor&&v.decision==="return").length<r.limit;
export function advance(r:Run,id:string,d:Delivery,owner:string){
  const n=node(r,id);
  if(!n||r.cursor!==id||!["paused","waiting"].includes(r.state))throw Error("Etapa inativa.");
  if(review(n)===(d.decision==="output")||!d.feedback.trim())throw Error("Entrega inválida.");
  if(d.decision==="return"&&!canReturn(r))throw Error("Devolução indisponível.");
  const input=material(r);
  const next=link(r,id,d.decision==="return")?.to;
  if(!next&&n.kind!=="end")throw Error("Saída sem conexão.");
  r.visits.push({node:id,input,owner,next,decision:d.decision,
    output:review(n)?input:d.feedback,note:review(n)?d.feedback:""});
  r.cursor=next??"";
  r.state=next?"paused":"done";
}
export const combine=(parts:{name:string;text:string}[])=>
  parts.length===1?parts[0].text:parts.map(p=>"## "+p.name+"\n"+p.text).join("\n\n");
export function prompt(r:Run,task=node(r,r.cursor)!.task){
  const n=node(r,r.cursor)!;
  const prev=latest(r);
  const context=["Etapa: "+n.title,"Tarefa: "+task,n.expected&&"Entrega esperada: "+n.expected,
    "Pedido inicial: "+r.brief,n.input&&"Insumos: "+n.input].filter(Boolean).join("\n");
  const current=["Entrega atual:",material(r),prev?.decision==="approve"&&"Parecer de aprovação: "+prev.note,
    prev?.decision==="return"&&"Revise a entrega completa aplicando esta correção: "+prev.note].filter(Boolean).join("\n");
  const room=7900-context.length-current.length-32;
  if(room<0)throw Error("Entrada grande demais para o modelo local. Reduza o material.");
  const history=r.visits.filter(v=>v!==prev&&v.decision!=="failed").map(v=>v.owner+" · "+v.decision+" · "+(v.note||v.output).slice(0,180)).join("\n");
  return [context,history&&room>0&&"Histórico resumido:\n"+history.slice(-room),current].filter(Boolean).join("\n");
}
export function library(raw:Library|Flow|null):Library{
  if(!raw)return {version:2,graphs:[]};
  if("version" in raw){
    if(raw.version!==2||!Array.isArray(raw.graphs))throw Error("Versão de fluxos incompatível.");
    return raw;
  }
  const g=blank("Fluxo importado");
  g.limit=raw.limit;g.brief=raw.brief;
  g.nodes=[card("start",0),...raw.steps.map((s,i)=>({...card(s.kind,i+1),...s})),card("end",raw.steps.length+1)];
  g.nodes.forEach((n,i)=>{
    if(i)connect(g,g.nodes[i-1].id,n.id);
    if(review(n)&&g.nodes[i-1]?.kind==="work")connect(g,n.id,g.nodes[i-1].id,true);
  });
  if(raw.state!=="edit"){
    const r=snapshot(g);
    r.time=0;
    advance(r,r.cursor,{decision:"output",feedback:g.brief},"Início");
    for(const e of raw.log)advance(r,g.nodes[e.index+1].id,e,e.owner);
    if(raw.state==="done")advance(r,r.cursor,{decision:"output",feedback:material(r)},"Fim");
    else r.state=raw.state;
    g.runs.push(r);
  }
  return {version:2,graphs:[g]};
}

// Only a direct request typed into Atlas may open a workflow. No auto-start.
export function flowRequest(text:string){
  const input=text.trim();
  const command=/^\/fluxo(?:\s+(.+))?$/iu.exec(input);
  if(command)return command[1]?.trim()??"";
  const hit=/^(?:atlas[, ]+\s*)?(?:por favor,?\s+)?(?:(?:você\s+)?pode\s+|quero\s+)?(?:rode|rodar|execute|executar|inicie|iniciar|abra|abrir|retome|retomar|comece|começar|dispare|disparar)\s+(?:o\s+)?fluxo(?:\s+(?:chamado\s+)?|:\s*|$)(.*)$/iu.exec(input);
  if(!hit)return undefined;
  return hit[1].replace(/(?:,?\s+por favor)?[.!?]?$/iu,"").trim().replace(/^[“"](.+)[”"]$/u,"$1");
}
export function externalPrompt(r:Run,task=node(r,r.cursor)!.task){
  const n=node(r,r.cursor)!;
  const last=latest(r);
  return ["Tarefa: "+task,n.expected&&"Entrega esperada: "+n.expected,n.input&&"Insumos: "+n.input,
    last?.decision==="return"&&"Ajuste solicitado: "+last.note,"Entrega atual:",material(r)].filter(Boolean).join("\n");
}
