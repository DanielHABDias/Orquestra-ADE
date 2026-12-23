import type { Activity, Message } from "./domain";

export type Phase = "starting" | "muted" | "ready" | "hearing" | "thinking" | "working" | "speaking" | "confirm";
export const phaseLabels: Record<Phase, string> = {
  starting: "Preparando a escuta…",
  muted: "Microfone desligado",
  ready: "Pode falar",
  hearing: "Ouvindo…",
  thinking: "Entendendo…",
  working: "Fazendo…",
  speaking: "Falando…",
  confirm: "Posso continuar?",
};
/** What the floating window shows. The main window owns the call and sends this. */
export interface CallView {
  phase: Phase;
  level: number;
  text: string;
  question: string;
}

export const toolNames: Record<string, [string, string]> = {
  create_file: ["Criar documento vazio", "book"],
  rename_file: ["Renomear documento", "book"],
  find_file: ["Localizar documento", "search"],
  list_directory: ["Listar uma pasta", "book"],
  read_file: ["Ler um arquivo", "book"],
  web_search: ["Pesquisar na internet", "search"],
  read_webpage: ["Ler uma página", "link"],
  list_applications: ["Listar aplicativos", "apps"],
  open_application: ["Abrir aplicativo", "apps"],
  open_app: ["Abrir aplicativo", "apps"],
  capture_screen: ["Capturar a tela", "screen"],
  claude_code_prompt: ["Autorizar envio ao Claude", "lock"],
  nim_prompt: ["Autorizar envio à NVIDIA", "lock"],
  team_prompt: ["Autorizar trabalho da equipe", "users"],
  somar: ["Soma local", "cpu"],
  save_answer: ["Salvar resposta em arquivo novo", "book"],
  delegate_codex: ["Enviar tarefa ao ChatGPT via Codex", "users"],
  delegate_agent: ["Delegar a um agente", "users"],
  delegate_to_agent: ["Delegar a um agente", "users"],
  google_mail: ["Consultar o Gmail", "search"],
  google_calendar: ["Consultar o Google Agenda", "clock"],
  create_agent: ["Criar agente", "users"],
  agent_activity: ["Consultar atividade da equipe", "users"],
  atlas_reader: ["Leitor isolado do Atlas", "book"],
  desktop_windows: ["Janelas do Linux", "screen"],
  get_weather: ["Previsão do tempo", "sun"],
  set_reminder: ["Criar lembrete", "clock"],
  list_reminders: ["Consultar lembretes", "clock"],
  cancel_reminder: ["Cancelar lembrete", "clock"],
  remember: ["Guardar na memória", "brain"],
  recall_memory: ["Consultar a memória", "brain"],
  media_control: ["Controlar a mídia", "play"],
  set_volume: ["Ajustar o volume", "volume"],
  set_brightness: ["Ajustar o brilho", "sun"],
  lock_screen: ["Bloquear a tela", "lock"],
  system_status: ["Estado do computador", "cpu"],
  read_clipboard: ["Ler o texto copiado", "book"],
  find_files: ["Procurar arquivos", "search"],
  open_file: ["Abrir um arquivo", "book"],
  open_website: ["Abrir um site", "link"],
  read_screen: ["Olhar a tela", "screen"],
  daily_brief: ["Resumo do dia", "sun"],
  list_windows: ["Listar janelas", "screen"],
  read_window: ["Ler uma janela", "screen"],
  click_element: ["Clicar", "pointer"],
  type_text: ["Escrever em um campo", "pointer"],
  press_keys: ["Pressionar teclas", "pointer"],
  look_window: ["Olhar uma janela", "screen"],
  click_point: ["Clicar por imagem", "pointer"],
  scroll: ["Rolar a janela", "pointer"],
  navigate: ["Mover a página", "pointer"],
  look_attachment: ["Olhar a imagem anexada", "screen"],
  search_conversation: ["Procurar na conversa", "search"],
  switch_tab: ["Ir para uma aba", "pointer"],
  create_routine: ["Agendar uma tarefa", "clock"],
  list_routines: ["Consultar rotinas", "clock"],
  delete_routine: ["Apagar uma rotina", "trash"],
  close_app: ["Fechar aplicativo", "close"],
  move_file: ["Mover um arquivo", "book"],
  power: ["Suspender, reiniciar ou desligar", "lock"],
  startup_apps: ["Ver o que abre com o computador", "apps"],
  set_startup_app: ["Mudar o que abre com o computador", "apps"],
  clean_cache: ["Limpar miniaturas guardadas", "trash"],
  app_usage: ["Tempo de uso dos aplicativos", "clock"],
  forget_memory: ["Apagar uma lembrança", "brain"],
  add_calendar_event: ["Preparar um compromisso", "clock"],
  draft_email: ["Preparar um e-mail", "book"],
  look_camera: ["Olhar pela câmera", "eye"],
  latest_news: ["Últimas notícias", "search"],
};

const field = (a: Activity, key: string) => String(a.args[key] ?? "").trim();
/** Short line for what Atlas is doing now. */
export function stepOf(a: Activity) {
  const name = toolNames[a.name]?.[0] ?? a.name;
  const about = field(a, "alvo") || field(a, "name") || field(a, "app") || field(a, "query") || field(a, "agent") || field(a, "title") || field(a, "site") || field(a, "url");
  return about ? `${name}: ${about.slice(0, 60)}` : name;
}
const verbs: Record<string, string> = { suspend: "suspender", restart: "reiniciar", shutdown: "desligar" };
/** The confirmation as it is read aloud. */
export function questionOf(a: Activity) {
  const target = field(a, "alvo"), app = field(a, "app"), where = app ? ` em ${app}` : "";
  switch (a.name) {
    case "click_element":
    case "click_point":
      return `Posso clicar em ${target || "um botão sem nome"}${where}?`;
    case "press_keys":
      return `Posso apertar ${target}${where}?`;
    case "close_app":
      return `Posso fechar ${field(a, "name")}?`;
    case "power":
      return `Posso ${verbs[field(a, "action")] ?? "mudar a energia d"} o computador?`;
    case "read_clipboard":
      return "Posso ler o que você copiou?";
    case "look_camera":
      return "Posso tirar uma foto com a câmera?";
    case "open_website":
      return `Posso abrir ${field(a, "url").replace(/^https?:\/\//, "").split(/[/?]/)[0]}?`;
  }
  const about = field(a, "agent") || field(a, "name") || field(a, "path").split("/").at(-1);
  return `Posso fazer isto? ${toolNames[a.name]?.[0] ?? a.name}${about ? `, ${about}` : ""}.`;
}

const YES = new Set("sim pode claro confirmo confirma confirmar autorizo autorizado isso ok okay beleza certo vai faz faça manda continue continua prossiga".split(" "));
const NO = new Set("não nao negativo cancela cancele cancelar pare para deixa espera nunca".split(" "));
const FILLER = new Set("atlas por favor ver sim pode ir fazer clicar enviar abrir fechar isso com certeza aí tudo bem lá agora mesmo eu a o e".split(" "));
/** A spoken yes counts only when the whole phrase is a yes. Any doubt is not a yes. */
export function yesOrNo(text: string): boolean | undefined {
  const words = text.toLowerCase().replace(/[^\p{L}\s]/gu, " ").split(/\s+/).filter(Boolean);
  if (words.some((w) => NO.has(w))) return false;
  if (words.length > 6 || !words.some((w) => YES.has(w))) return undefined;
  return words.every((w) => YES.has(w) || FILLER.has(w)) ? true : undefined;
}
/** Said while Atlas works: a correction interrupts, anything else waits its turn. */
export const corrects = (text: string) => /^\W*(atlas\W+)?(não|nao|espera|pera|cancela|para|pare|esquece|na verdade|deixa)\b/iu.test(text.replace(/ã/g, "a").replace(/Ã/g, "A"));

/** Sentences ready to be spoken while the answer is still being written. */
export function sentences(text: string, from: number, done: boolean): { ready: string[]; next: number } {
  // Code is for the eyes. An open block waits until it closes.
  const fence = text.indexOf("```", from);
  const closed = fence < 0 ? -1 : text.indexOf("```", fence + 3);
  if (fence >= 0 && closed >= 0) {
    const before = sentences(text.slice(0, fence), from, true);
    const after = sentences(text, closed + 3, done);
    return { ready: [...before.ready, ...after.ready], next: after.next };
  }
  const end = fence < 0 ? text.length : fence;
  const ready: string[] = [];
  let next = from;
  const mark = /[.!?…](?=\s)|\n+/g;
  mark.lastIndex = from;
  for (let m = mark.exec(text); m && m.index < end; m = mark.exec(text)) {
    const cut = m.index + m[0].length;
    // "1." and "Dr." do not end a sentence.
    if (m[0] === "." && cut - next < 12) continue;
    ready.push(text.slice(next, cut));
    next = cut;
  }
  if (done) {
    ready.push(text.slice(next, end));
    next = text.length;
  }
  return { ready: ready.map((s) => s.trim()).filter((s) => /[\p{L}\p{N}]/u.test(s)), next };
}
/** What to say when the turn ends without text from a model, as in direct commands. */
export function resultOf(message: Message) {
  if (message.text.trim()) return "";
  const last = message.tools?.at(-1);
  return last && ["done", "failed"].includes(last.status) ? last.output : "";
}
