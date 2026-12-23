<script setup lang="ts">
import {computed,ref,nextTick,watch} from "vue";
import Icon from "./Icon.vue";
import Avatar from "./Avatar.vue";
import {labels,node,review,type Edge,type Layout,type Run,type Card} from "./graph";
import type {AgentProfile} from "./domain";
const p=defineProps<{layout:Layout;run?:Run;agents:AgentProfile[];selected:string;busy:boolean}>();
const emit=defineEmits<{select:[id:string];wire:[from:string,to:string,back:boolean];inspect:[edge:Edge]}>();
const viewport=ref<HTMLElement>(),plane=ref<HTMLElement>();
const zoom=ref(1);
const wire=ref<{from:string;back:boolean;x:number;y:number}>();
const drag=ref<{id:string;x:number;y:number}>();
const width=computed(()=>Math.max(1300,...p.layout.nodes.map(n=>n.x+460)));
const height=computed(()=>Math.max(820,...p.layout.nodes.map(n=>n.y+300)));
const profile=(n:Card)=>p.agents.find(a=>a.id===n.agent);
function status(n:Card){
  const r=p.run;
  if(!r)return "";
  if(r.cursor===n.id)return p.busy?"running":r.state==="waiting"?"waiting":r.state==="error"?"failed":"paused";
  return r.visits.some(v=>v.node===n.id)?"done":"";
}
function path(e:Edge,x?:number,y?:number){
  const a=node(p.layout,e.from)!,b=node(p.layout,e.to);
  if(!a)return "";
  const sx=a.x+(e.back?90:180),sy=a.y+(e.back?84:42);
  const tx=b?b.x:x!,ty=b?b.y+42:y!;
  if(e.back)return 'M'+sx+' '+sy+' C'+sx+' '+(sy+108)+' '+(tx-80)+' '+(ty+126)+' '+(tx-34)+' '+(ty+28)+' Q'+(tx-26)+' '+ty+' '+tx+' '+ty;
  if(b&&tx<sx+32){
    const middle=Math.abs(ty-sy)>148 ? Math.round((sy+ty)/2) : Math.max(sy,ty)+106;
    const left=Math.max(10,tx-32),right=sx+32;
    const d1=Math.sign(middle-sy)*12,d2=Math.sign(ty-middle)*12;
    return [
      "M",sx,sy,"H",right-12,"Q",right,sy,right,sy+d1,
      "V",middle-d1,"Q",right,middle,right-12,middle,
      "H",left+12,"Q",left,middle,left,middle+d2,
      "V",ty-d2,"Q",left,ty,left+12,ty,"H",tx
    ].join(" ");
  }
  const k=Math.max(30,Math.abs(tx-sx)*.44);
  return 'M'+sx+' '+sy+' C'+(sx+k)+' '+sy+' '+(tx-k)+' '+ty+' '+tx+' '+ty;
}
function pos(e:PointerEvent){
  const b=plane.value!.getBoundingClientRect();
  return {x:(e.clientX-b.left)/zoom.value,y:(e.clientY-b.top)/zoom.value};
}
function start(e:PointerEvent,n:Card){
  if(e.button!==0)return;
  emit("select",n.id);
  wire.value=undefined;
  if(p.run)return;
  const pt=pos(e);
  drag.value={id:n.id,x:pt.x-n.x,y:pt.y-n.y};
  (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
}
function move(e:PointerEvent){
  const pt=pos(e);
  if(wire.value)Object.assign(wire.value,pt);
  if(!drag.value||!(e.buttons&1))return;
  const d=drag.value,n=node(p.layout,d.id)!;
  n.x=Math.max(32,Math.min(4200,Math.round((pt.x-d.x)/8)*8));
  n.y=Math.max(32,Math.min(3200,Math.round((pt.y-d.y)/8)*8));
}
function choose(n:Card,back:boolean){
  if(p.run)return;
  wire.value={from:n.id,back,x:n.x+(back?90:207),y:n.y+(back?110:42)};
}
function finish(id:string){
  const w=wire.value;
  if(w)emit("wire",w.from,id,w.back);
  wire.value=undefined;
}
function release(e:PointerEvent){
  if(drag.value){
    const moved=node(p.layout,drag.value.id)!;
    while(p.layout.nodes.some(n=>n!==moved&&Math.abs(n.x-moved.x)<192&&Math.abs(n.y-moved.y)<100))moved.y+=112;
    drag.value=undefined;
    focus(moved.id);
  }
  if(!wire.value)return;
  const id=document.elementFromPoint(e.clientX,e.clientY)?.closest<HTMLElement>(".inlet")?.dataset.id;
  if(id)finish(id);
}
function focus(id:string){
  const n=node(p.layout,id),box=viewport.value;
  if(!n||!box)return;
  const x=n.x*zoom.value,y=n.y*zoom.value;
  if(x<box.scrollLeft+10||x+195*zoom.value>box.scrollLeft+box.clientWidth||y<box.scrollTop+10||y+115*zoom.value>box.scrollTop+box.clientHeight)
    box.scrollTo({left:x-box.clientWidth/2+90,top:y-box.clientHeight/2+42,behavior:"smooth"});
}
watch(()=>[p.selected,p.run],()=>{wire.value=undefined;nextTick(()=>focus(p.selected))},{immediate:true});
defineExpose({focus});
</script>
<template>
<div class="board">
  <div ref="viewport" class="viewport">
    <div :style="{width:width*zoom+'px',height:height*zoom+'px',overflow:'hidden'}">
      <div ref="plane" class="plane" :style="{width:width+'px',height:height+'px',transform:'scale('+zoom+')'}"
        @pointermove="move" @pointerup="release" @pointercancel="drag=wire=undefined" @pointerdown.self="wire=undefined;emit('select','')">
        <svg class="lines" :width="width" :height="height">
          <defs><marker id="flow-tip" markerWidth="5" markerHeight="5" refX="11" refY="4" viewBox="0 0 8 8" orient="auto"><path d="M0 0 L8 4 L0 8" fill="#89938e"/></marker></defs>
          <g v-for="edge in layout.edges" :key="edge.from+edge.back" class="link-line" :class="{back:edge.back,passed:run?.visits.some(v=>v.node===edge.from&&v.next===edge.to),moving:busy&&run?.visits.at(-1)?.node===edge.from&&run?.cursor===edge.to}" @click="emit('inspect',edge)">
            <path class="stroke" :d="path(edge)" marker-end="url(#flow-tip)"/>
            <path class="hit" :d="path(edge)"><title>{{edge.back?'Devolver':'Inspecionar conexão'}}</title></path>
            <circle v-if="run?.visits.some(v=>v.node===edge.from&&v.next===edge.to)" class="parcel" r="5" :cx="node(layout,edge.from)!.x+(edge.back?90:201)" :cy="node(layout,edge.from)!.y+(edge.back?106:42)"/>
          </g>
          <path v-if="wire" class="preview" :d="path({...wire,to:''},wire.x,wire.y)"/>
        </svg>
        <article v-for="n in layout.nodes" :key="n.id" class="card" :class="[n.kind,status(n),{chosen:selected===n.id}]" :data-node="n.id"
          :style="{left:n.x+'px',top:n.y+'px'}">
          <button class="face" :class="{fixed:!!run}" @pointerdown.prevent="start($event,n)" @click="emit('select',n.id)">
            <span class="glyph">
              <Avatar v-if="(n.kind==='work'||n.kind==='review')&&profile(n)" :avatar="profile(n)!.avatar"/>
              <Icon v-else :name="({start:'arrow',work:'chat',review:'brain',human:'users',end:'check'})[n.kind]"/>
            </span>
            <span class="copy"><strong>{{n.title}}</strong><small>{{n.kind==='human'?'Você':n.kind==='work'||n.kind==='review'?(profile(n)?.name||'Escolha o agente')+(n.extra?.length?' + '+n.extra.length:''):n.kind==='start'?'Entrada':'Resultado'}}</small></span>
          </button>
          <span v-if="run" class="badge">{{({done:'✓ Concluído',running:'Executando',waiting:'Sua revisão',failed:'✕ Erro',paused:'Pausado'} as Record<string,string>)[status(n)]||'Pendente'}}</span>
          <button v-if="n.kind!=='start'" class="port inlet" :class="{target:wire}" :data-id="n.id" :disabled="!!run" aria-label="Entrada" @pointerdown.stop @click="finish(n.id)"/>
          <button v-if="n.kind!=='end'" class="port outlet" :disabled="!!run" :aria-label="review(n)?'Aprovar':'Saída'" @pointerdown.stop="choose(n,false)" @click="!$event.detail && choose(n,false)"/>
          <button v-if="review(n)" class="port sendback" :disabled="!!run" aria-label="Devolver para ajuste" title="Devolver para ajuste" @pointerdown.stop="choose(n,true)" @click="!$event.detail && choose(n,true)"/>
        </article>
      </div>
    </div>
  </div>
  <div v-if="!layout.nodes.length" class="empty"><Icon name="link"/><strong>Adicione o primeiro nó</strong><span>Use a barra acima para começar.</span></div>
  <div class="zoom"><button :disabled="zoom<=.55" @click="zoom-=.15">−</button><button @click="zoom=1">{{Math.round(zoom*100)}}%</button><button :disabled="zoom>=1.4" @click="zoom+=.15">+</button></div>
  <div v-if="wire" class="help">{{wire.back?'Conecte ao Chat que receberá os ajustes':'Selecione uma porta de entrada'}} <button @click="wire=undefined">Cancelar</button></div>
</div>
</template>
<style scoped>
.board{position:relative;min-width:0;background:var(--bg);overflow:hidden}
.viewport{position:absolute;inset:0;overflow:auto;overscroll-behavior:contain}
.plane{position:relative;transform-origin:top left;background:radial-gradient(circle,color-mix(in srgb,var(--muted) 34%,transparent) 1px,transparent 1.2px) 0 0/20px 20px;user-select:none}
.lines{position:absolute;inset:0;fill:none;pointer-events:none}
.stroke,.preview{stroke:#a5aaa7;stroke-width:2}
.back .stroke{stroke:#c38a44;stroke-dasharray:5 4}
.parcel{fill:var(--accent);stroke:var(--panel);stroke-width:1.5;pointer-events:all;cursor:pointer}.hit{pointer-events:stroke;stroke:transparent;stroke-width:18;cursor:pointer}
.passed .stroke,.preview,.link-line:hover .stroke{stroke:var(--accent);stroke-width:3}
.moving .stroke,.preview{stroke-dasharray:6 5;animation:flow 1s linear infinite}
@keyframes flow{to{stroke-dashoffset:-22}}
.card{position:absolute;width:180px;height:84px;--tone:#7684bf;touch-action:none}
.start,.end{--tone:var(--accent)}.human{--tone:#c58838}.review{--tone:#9672ba}
.face{display:flex;align-items:center;text-align:left;gap:10px;background:var(--panel);border:1px solid var(--line);border-radius:16px;padding:14px;width:100%;height:100%;box-shadow:0 3px 10px #2426240b,0 1px 2px #2426240d;cursor:grab}
.face:active{cursor:grabbing}.face.fixed{cursor:pointer}
.chosen .face,.running .face,.face:hover{box-shadow:0 0 0 2px var(--tone),0 6px 22px #151d2112}
.glyph{display:grid;place-items:center;flex:none;width:34px;height:34px;background:color-mix(in srgb,var(--tone) 12%,transparent);color:var(--tone);border-radius:11px}
.glyph :deep(.character-avatar){width:32px;height:32px}
.start .glyph svg{transform:rotate(90deg)}
.copy{min-width:0}.copy>*{display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.copy strong{font-size:13px}.copy small{margin-top:4px;color:var(--muted)}
.port{position:absolute;padding:0;width:15px;height:15px;border:3px solid var(--tone);border-radius:50%;background:var(--panel);top:calc(50% - 7.5px);opacity:1}
.inlet{left:-8px}.outlet{right:-8px}.sendback{top:auto;bottom:-8px;left:82px;border-color:#ca8030}
.target,.port:enabled:hover{transform:scale(1.3);cursor:crosshair}
.badge{position:absolute;bottom:-32px;left:0;width:100%;font-size:11px;color:var(--muted);text-align:center;font-weight:600}
.failed .face{border:2px solid #d25048}.failed .badge{color:#d25048}.done .badge{color:var(--accent)}.waiting .badge{color:#c58838}.running .badge{color:var(--ink)}
.empty{position:absolute;inset:0;display:grid;place-content:center;justify-items:center;pointer-events:none;gap:8px;color:var(--muted);font-size:13px}
.empty strong{color:var(--ink);font-size:17px}.empty svg{width:30px;height:30px;margin-bottom:6px}
.zoom,.help{position:absolute;bottom:20px;left:18px;display:flex;gap:6px;align-items:center;border-radius:12px;background:var(--panel);border:1px solid var(--line);box-shadow:0 3px 12px #0001;padding:4px;font-size:12px}
.help{bottom:auto;top:12px;padding-left:12px}
.zoom button,.help button{border:0;border-radius:8px;padding:6px;background:transparent}
.zoom button:hover,.help button{background:var(--side)}
@media(prefers-reduced-motion:reduce){.moving .stroke,.preview{animation:none}}
</style>
