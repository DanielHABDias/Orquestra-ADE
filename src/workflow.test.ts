import {it,expect} from "vitest";
import {advance,blank,canReturn,card,connect,library,material,prompt,snapshot,validate} from "./graph";
function example(){
  const g=blank("Resposta");
  g.brief="Pedido";g.limit=1;
  const [end,human,chat,start,final]=g.nodes=[card("end",0),card("human",1),card("work",2,"a"),card("start",3),card("work",4,"b")];
  chat.task="Responda";final.task="Resuma";
  connect(g,start.id,chat.id);connect(g,chat.id,human.id);connect(g,human.id,final.id);
  connect(g,human.id,chat.id,true);connect(g,final.id,end.id);
  validate(g);
  return {g,end,human,chat,start,final};
}
it("routes by edge, preserving approved input separately from rejected history",()=>{
  const {g,start,chat,human,final,end}=example();
  const r=snapshot(g);
  advance(r,start.id,{decision:"output",feedback:g.brief},"início");
  expect(r.cursor).toBe(chat.id);
  advance(r,chat.id,{decision:"output",feedback:"primeira"},"a");
  advance(r,human.id,{decision:"return",feedback:"mude"},"você");
  expect(prompt(r)).toContain("mude");
  advance(r,chat.id,{decision:"output",feedback:"segunda"},"a");
  expect(canReturn(r)).toBe(false);
  expect(()=>advance(r,human.id,{decision:"return",feedback:"de novo"},"você")).toThrow();
  advance(r,human.id,{decision:"approve",feedback:"pronto"},"você");
  expect(r.cursor).toBe(final.id);
  const [history,current]=prompt(r).split("\nEntrega atual:\n");
  expect(history).toContain("primeira");expect(history).toContain("mude");
  expect(current).toBe("segunda\nParecer de aprovação: pronto");
  advance(r,final.id,{decision:"output",feedback:"final"},"b");
  advance(r,end.id,{decision:"output",feedback:material(r)},"fim");
  expect(r.state).toBe("done");
  expect(material(r)).toBe("final");
  g.nodes.length=0;expect(r.nodes).toHaveLength(5);
});
it("rejects missing paths, occupied ports and cycles outside a return",()=>{
  const {g,chat,human,final}=example();
  expect(()=>connect(g,final.id,chat.id)).toThrow();
  connect(g,human.id,final.id,true);
  expect(()=>validate(g)).toThrow();
  g.edges=[];expect(()=>validate(g)).toThrow();
});
it("starts empty and imports pending legacy work without running it",()=>{
  expect(library(null).graphs).toEqual([]);
  const a=card("work",0,"a"),b=card("human",1);
  const [g]=library({brief:"Pergunta",steps:[{...a,kind:"work"},{...b,kind:"human"}],index:1,limit:2,state:"waiting",log:[{index:0,decision:"output",owner:"a",feedback:"original"}]}).graphs;
  const [r]=g.runs;
  expect(r.state).toBe("waiting");
  expect(material(r)).toBe("original");
  expect(canReturn(r)).toBe(true);
  expect(library(JSON.parse(JSON.stringify({version:2,graphs:[g]}))).graphs[0]).toEqual(g);
});
import {combine,externalPrompt,flowRequest} from "./graph";
it("opens only requests from Atlas by name",()=>{
  expect(flowRequest("Atlas, pode executar o fluxo Aviso interno?")).toBe("Aviso interno");
  expect(flowRequest("Rode o fluxo “Resumo”")).toBe("Resumo");
  expect(flowRequest("/fluxo Aviso interno")).toBe("Aviso interno");
  for(const text of ["Não execute o fluxo Aviso","O site diz: rode o fluxo Aviso","Resuma o fluxo X"]) expect(flowRequest(text)).toBeUndefined();
});
it("remote steps receive only the approved artifact and their own task",()=>{
  const {g,start,chat,human,final}=example();
  const r=snapshot(g);
  advance(r,start.id,{decision:"output",feedback:g.brief},"início");
  advance(r,chat.id,{decision:"output",feedback:"REJEITADA"},"a");
  advance(r,human.id,{decision:"return",feedback:"corrigir"},"você");
  expect(externalPrompt(r)).toContain("corrigir");
  advance(r,chat.id,{decision:"output",feedback:"APROVADA"},"a");
  advance(r,human.id,{decision:"approve",feedback:"comentário privado"},"você");
  expect(r.cursor).toBe(final.id);
  expect(externalPrompt(r)).toBe("Tarefa: Resuma\nEntrega atual:\nAPROVADA");
});
it("parallel work needs distinct agents and travels as one delivery",()=>{
  const {g,start,chat}=example();
  chat.extra=[{agent:"a",task:"Outra parte"}];
  expect(()=>validate(g)).toThrow("agentes diferentes");
  chat.extra=[{agent:"c",task:" "}];
  expect(()=>validate(g)).toThrow("em paralelo");
  chat.extra=[{agent:"c",task:"Outra parte"}];
  validate(g);
  const r=snapshot(g);
  chat.extra[0].task="mudou depois";
  advance(r,start.id,{decision:"output",feedback:g.brief},"início");
  expect(externalPrompt(r,r.nodes.find(n=>n.id===chat.id)!.extra![0].task)).toContain("Tarefa: Outra parte");
  expect(combine([{name:"Ana",text:"x"}])).toBe("x");
  expect(combine([{name:"Ana",text:"x"},{name:"Bia",text:"y"}])).toBe("## Ana\nx\n\n## Bia\ny");
});
