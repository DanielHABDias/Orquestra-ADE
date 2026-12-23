<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, provide, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { flowRequest } from "./graph";
import { chatKey, useChat } from "./chat";
import { checkConnections, choiceKey, cliReady, cliSigningIn, cliStatus, signInClaude, remoteConnections, useModelChoices } from "./connections";
import { connectionNames, momentOf, PRINCIPAL_ID, teamOf, worksInFolder, type AgentProfile, type AppSettings, type Attachment, type Found, type Message, type Waiting } from "./domain";
import Agents from "./Agents.vue";
import Avatar from "./Avatar.vue";
import { phaseLabels } from "./call";
import CallStage from "./CallStage.vue";
import Dialogs from "./Dialogs.vue";
import Icon from "./Icon.vue";
import Markdown from "./markdown";
import CopyButton from "./CopyButton.vue";
import Palette, { type Command } from "./Palette.vue";
import Profile from "./Profile.vue";
import Routines from "./Routines.vue";
import Settings from "./Settings.vue";
import Skills from "./Skills.vue";
import TeamPanel from "./TeamPanel.vue";
import ToolCard from "./ToolCard.vue";
import { callKey, useCall } from "./useCall";
import Workflow from "./Workflow.vue";
import logo from "./assets/app-icon-rounded.svg";

const chat = useChat();
provide(chatKey, chat);
const {
  profiles, selectedId, current, threads, messages, generating, busy, stopping, loading, error, profileWorking,
  profileError, desktop, engine, localModels, stateOf, finished, send, sendTo, stop, selectAgent, saveProfile, unqueue, resumeQueue,
} = chat;

// ---------- navegação ----------
type View = "chat" | "settings" | "profile" | "agents" | "skills" | "routines";
const view = ref<View>("chat");
const editing = ref<AgentProfile>();
const workflow = ref<InstanceType<typeof Workflow>>();
const dialogs = ref<InstanceType<typeof Dialogs>>();
type Theme = "auto" | "light" | "dark";
const theme = ref((localStorage.getItem("orquestra-theme") as Theme | null) ?? "auto");
const system = matchMedia("(prefers-color-scheme: dark)");
const systemDark = ref(system.matches);
system.addEventListener("change", (e) => (systemDark.value = e.matches));
const dark = computed(() => (theme.value === "auto" ? systemDark.value : theme.value === "dark"));
const openMenu = ref<string>();
const search = ref("");
const conversationOpen = computed(() => view.value === "chat");
const isLead = (id: string) => profiles.value.some((p) => p.parentId === id);
const matches = (p: AgentProfile) => (p.name + " " + p.specialty).toLowerCase().includes(search.value.trim().toLowerCase());
const roster = computed(() => {
  const team = profiles.value.filter((p) => p.id !== PRINCIPAL_ID);
  if (search.value.trim()) return team.filter(matches).map((agent) => ({ agent, child: false }));
  const known = new Set(team.map((p) => p.id));
  return team
    .filter((p) => !known.has(p.parentId ?? ""))
    .flatMap((lead) => [
      { agent: lead, child: false },
      ...team.filter((p) => p.parentId === lead.id).map((agent) => ({ agent, child: true })),
    ]);
});
// ---------- busca nas conversas ----------
const found = ref<Found[]>([]);
let searchTimer: ReturnType<typeof setTimeout> | undefined;
watch(search, (text) => {
  clearTimeout(searchTimer);
  if (!desktop || text.trim().length < 3) return void (found.value = []);
  searchTimer = setTimeout(async () => {
    const list = await invoke<Found[]>("search_messages", { query: text }).catch(() => []);
    if (search.value === text) found.value = list;
  }, 200);
});
const nameOf = (id: string) => profiles.value.find((p) => p.id === id)?.name ?? "Agente";
async function openFound(hit: Found) {
  await chooseAgent(hit.agentId);
  if (selectedId.value !== hit.agentId) return;
  callOpen.value = false;
  follow.value = false;
  const at = messages.value.findIndex((m) => m.id === hit.id);
  if (at >= 0 && at < first.value) first.value = Math.max(0, at - 10);
  await nextTick();
  const message = document.getElementById("m-" + hit.id);
  if (!message) return;
  message.scrollIntoView({ block: "center" });
  message.classList.add("found");
  setTimeout(() => message.classList.remove("found"), 2500);
}
async function exportChat(agent: AgentProfile) {
  openMenu.value = undefined;
  try {
    const path = await invoke<string>("export_conversation", { agentId: agent.id });
    toast("Conversa exportada", path.replace(/^\/home\/[^/]+\//, "~/"));
  } catch (cause) {
    toast("Não exportei", String(cause));
  }
}

const groups = computed(() => [
  { id: "atlas", label: "Assistente", rows: profiles.value.filter((p) => p.id === PRINCIPAL_ID).map((agent) => ({ agent, child: false })) },
  { id: "agents", label: "Agentes", rows: roster.value },
]);
const stateLabel = { waiting: "Aguardando você", working: "Trabalhando…", failed: "Não concluiu", unread: "", idle: "" };
function preview(agent: AgentProfile) {
  if (agent.draft) return "Rascunho";
  const state = stateLabel[stateOf(agent.id)];
  if (state) return state;
  const last = threads[agent.id]?.messages.at(-1)?.text.replace(/[#*`>|_]/g, "").replace(/\s+/g, " ").trim();
  return last ? last.slice(0, 80) : agent.id === PRINCIPAL_ID ? "Pronto para ajudar" : agent.description || agent.specialty || "Sem mensagens";
}
const attention = computed(() => profiles.value.filter((p) => ["waiting", "failed", "unread"].includes(stateOf(p.id)) && p.id !== selectedId.value).length);
function go(next: View) {
  openMenu.value = undefined;
  view.value = next;
}
const drafts = new Map<string, string>();
async function chooseAgent(id: string) {
  if (!idle.value) return;
  profileError.value = "";
  go("chat");
  if (selectedId.value === id) return;
  drafts.set(selectedId.value, draft.value);
  follow.value = true;
  attachment.value = undefined;
  mediaError.value = "";
  draft.value = drafts.get(id) ?? "";
  await selectAgent(id);
}
function editProfile(profile?: Partial<AgentProfile>) {
  editing.value = {
    id: crypto.randomUUID(), name: "", specialty: "", description: "", draft: false, avatar: "puff", instructions: "",
    connection: "local", model: localModels.value[0] ?? "orquestra-local",
    permissions: { files: true, internet: true, applications: true, screen: true, folders: [] },
    skillIds: [], customSkill: "", workspace: "", parentId: "", autoSubagents: false,
    ...JSON.parse(JSON.stringify(profile ?? {})),
  };
  go("profile");
}
const duplicate = (p: AgentProfile) =>
  editProfile({ ...p, id: crypto.randomUUID(), name: (p.name + " cópia").slice(0, 40) });
async function profileSaved() {
  go("chat");
  await nextTick();
  composer.value?.focus();
}
function closeMenu(event: KeyboardEvent) {
  if (!openMenu.value) return;
  openMenu.value = undefined;
  (event.currentTarget as HTMLElement).querySelector<HTMLButtonElement>(".agent-more")?.focus();
}
function leaveRow(event: FocusEvent) {
  if (!(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node | null)) openMenu.value = undefined;
}
function setTheme(value: Theme) {
  theme.value = value;
  localStorage.setItem("orquestra-theme", value);
}
/** Links in answers open in the user's browser, never inside the app window. */
const openLink = (url: string) =>
  invoke("run_tool", { agentId: PRINCIPAL_ID, name: "open_website", args: { url } }).catch((e) => (error.value = String(e)));

// ---------- conversa ----------
const draft = ref("");
const composer = ref<HTMLTextAreaElement>();
const thread = ref<HTMLElement>();
const messageList = ref<HTMLElement>();
const follow = ref(true);
const attachmentPicker = ref<HTMLInputElement>();
const attachment = ref<Attachment & { note?: string }>();
const mediaState = ref<"idle" | "reading" | "starting" | "recording" | "transcribing">("idle");
const mediaError = ref("");
let captureTimer: ReturnType<typeof setTimeout> | undefined;
const idle = computed(() => !!current.value && !profileWorking.value && mediaState.value === "idle");
const isAtlas = computed(() => selectedId.value === PRINCIPAL_ID);
const remote = computed(() => remoteConnections.includes(current.value?.connection ?? ""));
const limit = computed(() => (engine.value === "local" && current.value?.connection === "local" ? 4000 : 8000));
const canSend = computed(
  () =>
    desktop && !(current.value?.connection === "claude-code" && !cliReady.value) && idle.value && !loading.value && !!current.value && !current.value.draft &&
    (!!draft.value.trim() || !!attachment.value) &&
    (!attachment.value || (engine.value === "local" && !busy.value)) &&
    (engine.value === "mock" || current.value.connection === "local" || remote.value) &&
    draft.value.length <= limit.value,
);
const modelChoices = useModelChoices(() => localModels.value, () => current.value);
async function changeModel(event: Event) {
  const select = event.target as HTMLSelectElement;
  const profile = current.value;
  const choice = modelChoices.value.find((c) => choiceKey(c) === select.value);
  if (!profile || !choice || choiceKey(profile) === select.value) return;
  if (!(await saveProfile({ ...profile, model: choice.model, connection: choice.connection, workspace: worksInFolder(choice.connection) ? profile.workspace : "" })))
    select.value = choiceKey(profile);
}
const mentions = computed(() => {
  const typed = /^(?:@[^\n@]*\s)*@([^\n@]*)$/.exec(draft.value)?.[1].toLowerCase();
  if (typed === undefined || !isAtlas.value) return [];
  return profiles.value.filter((p) => p.id !== PRINCIPAL_ID && !p.draft && !draft.value.includes(`@${p.name} `) && p.name.toLowerCase().startsWith(typed)).slice(0, 6);
});
function mention(name: string) {
  draft.value = draft.value.replace(/@[^@]*$/, `@${name} `);
  composer.value?.focus();
}
/** "@Nome tarefa" is shorthand for asking Atlas to delegate. Two names or more open a group round. */
function delegation(text: string) {
  if (!isAtlas.value || !text.startsWith("@")) return text;
  const agent = [...profiles.value]
    .sort((a, b) => b.name.length - a.name.length)
    .find((p) => p.id !== PRINCIPAL_ID && text.slice(1).toLowerCase().startsWith(p.name.toLowerCase() + " "));
  if (agent && /^[\s,:]*(?:e\s+)?@/.test(text.slice(agent.name.length + 1))) return text;
  return agent ? `Peça a ${agent.name}: ${text.slice(agent.name.length + 1).trim()}` : text;
}
const waiting = computed(() => threads[selectedId.value]?.queue ?? []);
const queuePaused = computed(() => !!threads[selectedId.value]?.paused && !busy.value);
function editQueued(item: Waiting) {
  draft.value = [unqueue(selectedId.value, item.id), draft.value.trim()].filter(Boolean).join("\n");
  composer.value?.focus();
}
async function submit() {
  if (!canSend.value) return;
  follow.value = true;
  const prompt = delegation(draft.value.trim() || "Leia o anexo e me diga o que ele contém.");
  const flow = flowRequest(prompt);
  if (flow !== undefined && !attachment.value && isAtlas.value) {
    draft.value = "";
    await workflow.value?.open(flow);
    return;
  }
  // Cleared first: what is typed while this one starts is the next message.
  const pending = attachment.value, written = draft.value;
  draft.value = "";
  attachment.value = undefined;
  mediaError.value = "";
  if (!(await send(prompt, pending))) {
    draft.value = [written, draft.value].filter(Boolean).join("\n");
    attachment.value ??= pending;
  }
  await nextTick();
  composer.value?.focus();
}
const suggestions = computed(() =>
  isAtlas.value
    ? ["Bom dia", "Me lembre de beber água em 30 minutos", "O que tem na minha tela?", "Como está o computador?"]
    : [],
);
/** The request behind the last answer, unless it had a file, which is not kept whole. */
const repeatable = computed(() => {
  const asked = messages.value.at(-2);
  return !busy.value && messages.value.at(-1)?.role === "assistant" && asked?.role === "user" && !asked.tools?.length ? asked.text : "";
});
const repeat = () => void (follow.value = true, send(repeatable.value));
function reuse(message: Message) {
  draft.value = [draft.value.trim(), message.text.replace(/\n📎 .*$/, "")].filter(Boolean).join("\n");
  composer.value?.focus();
}
function suggest(text: string) {
  draft.value = text;
  void submit();
}
function paste(event: ClipboardEvent) {
  const text = event.clipboardData?.getData("text/plain") ?? "";
  const file = event.clipboardData?.files[0];
  // Spreadsheets copy the cells as text and as a picture. The text is what matters.
  if (file && !text) {
    event.preventDefault();
    const kind = file.type === "image/jpeg" ? "jpg" : "png";
    void attach(file.type.startsWith("image/") ? new File([file], `Imagem colada.${kind}`, { type: file.type }) : file);
    return;
  }
  // A long text would be cut at the limit of the field.
  if (draft.value.length + text.length <= limit.value || busy.value) return;
  event.preventDefault();
  void attach(new File([text], "Texto colado.txt", { type: "text/plain" }));
}
const dropping = ref(false);
function dragOver(event: DragEvent) {
  dropping.value = !!event.dataTransfer?.types.includes("Files");
}
function drop(event: DragEvent) {
  dropping.value = false;
  const file = event.dataTransfer?.files[0];
  if (file) void attach(file);
}
function dragLeave(event: DragEvent) {
  if (!(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node | null)) dropping.value = false;
}
/** A file dropped anywhere else must not replace the app with its content. */
const ignoreDrop = (event: Event) => event.preventDefault();
/** Models that see get the photo itself, not only the text found in it. */
const seesImages = computed(() => settings.value.assistantMode && !current.value?.workspace && ["nim", "claude-code"].includes(current.value?.connection ?? ""));
async function shrink(file: File) {
  const picture = await createImageBitmap(file);
  const scale = Math.min(1, 1568 / Math.max(picture.width, picture.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(picture.width * scale));
  canvas.height = Math.max(1, Math.round(picture.height * scale));
  const context = canvas.getContext("2d")!;
  context.fillStyle = "#fff";
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(picture, 0, 0, canvas.width, canvas.height);
  return canvas.toDataURL("image/jpeg", 0.85);
}
async function attachFile(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (file) await attach(file);
}
/** From the file picker, the clipboard or dropped on the conversation. */
async function attach(file: File) {
  if (!desktop || !idle.value || !current.value || current.value.draft) return;
  mediaError.value = "";
  if (busy.value || engine.value !== "local") {
    mediaError.value = "Espere a resposta terminar para anexar.";
    return;
  }
  if (!/\.(txt|md|csv|json|log|pdf|png|jpe?g)$/i.test(file.name)) {
    mediaError.value = "Anexe texto, PDF, PNG ou JPEG.";
    return;
  }
  if (file.size > 4 * 1024 * 1024) {
    mediaError.value = "Escolha um arquivo ou foto de até 4 MB.";
    return;
  }
  mediaState.value = "reading";
  try {
    const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
    const image = seesImages.value && /\.(png|jpe?g)$/i.test(file.name) ? await shrink(file) : undefined;
    const text = await invoke<string>("extract_attachment", { name: file.name, bytes }).catch((cause) => {
      // A photo without words is still a photo.
      if (image) return "";
      throw cause;
    });
    const room = current.value?.connection === "local" ? 5000 : 40_000;
    const count = (n: number) => n.toLocaleString("pt-BR");
    attachment.value = {
      name: file.name, image, text: room === 5000 ? text.slice(0, room) : text,
      note: text.length > room ? `Só os primeiros ${count(room)} caracteres serão lidos.` : undefined,
    };
  } catch (cause) {
    mediaError.value = String(cause);
  } finally {
    mediaState.value = "idle";
  }
}

const audioBars=ref<number[]>(Array(56).fill(0));
const elapsed=ref(0);
let levelTimer: ReturnType<typeof setInterval> | undefined;
function stopMeter(){
  clearInterval(levelTimer);
  clearTimeout(captureTimer);
}
onUnmounted(stopMeter);
function startMeter(){
  const start=performance.now();
  elapsed.value=0;
  audioBars.value=Array(56).fill(0);
  let polling=false;
  levelTimer=setInterval(async()=>{
    elapsed.value=Math.floor((performance.now()-start)/1000);
    if(polling)return;
    polling=true;
    try {
      const level=await invoke<number>("recording_level");
      audioBars.value=[...audioBars.value.slice(1),level];
    }catch{clearInterval(levelTimer)}finally{polling=false}
  },90);
}
async function toggleRecording() {
  mediaError.value = "";
  if (mediaState.value === "recording") {
    stopMeter();
    mediaState.value = "transcribing";
    try {
      const text = await invoke<string>("transcribe_recording");
      const combined = [draft.value.trim(), text].filter(Boolean).join("\n");
      const limit = engine.value === "local" ? 4000 : 8000;
      draft.value = combined.slice(0, limit);
      if (combined.length > limit)
        mediaError.value = "A transcrição atingiu o limite da mensagem.";
    } catch (cause) {
      mediaError.value = String(cause);
    } finally {
      mediaState.value = "idle";
      await nextTick();
      composer.value?.focus();
    }
  } else if (idle.value) {
    mediaState.value = "starting";
    try {
      await invoke("start_recording");
      mediaState.value = "recording";
      startMeter();
      captureTimer = setTimeout(() => void toggleRecording(), 60_000);
    } catch (cause) {
      mediaError.value = String(cause);
      mediaState.value = "idle";
    }
  }
}

async function cancelRecording() {
  stopMeter();
  mediaState.value="starting";
  try {
    await invoke("cancel_recording");
  } catch (cause) {
    mediaError.value = String(cause);
  } finally {
    mediaState.value = "idle";
  }
}
function keydown(e: KeyboardEvent) {
  if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
    e.preventDefault();
    if (mentions.value.length) mention(mentions.value[0].name);
    else if (canSend.value) void submit();
  }
}
/** Long conversations draw only the end. The rest comes when the person goes up. */
const PAGE = 60;
const first = ref(0);
const visible = computed(() => messages.value.slice(first.value));
watch([selectedId, () => threads[selectedId.value]?.loaded], () => (first.value = Math.max(0, messages.value.length - PAGE)), { immediate: true, flush: "sync" });
let growing = false;
async function showEarlier() {
  const e = thread.value;
  if (!e || growing) return;
  growing = true;
  const below = e.scrollHeight - e.scrollTop;
  first.value = Math.max(0, first.value - PAGE);
  await nextTick();
  e.scrollTop = e.scrollHeight - below;
  growing = false;
}
function onScroll() {
  const e = thread.value;
  if (e && e.scrollTop < 80 && first.value) void showEarlier();
  if (e) follow.value = e.scrollHeight - e.scrollTop - e.clientHeight < 90;
}
watch(
  () => {
    const message = messages.value.at(-1);
    return [selectedId.value, messages.value.length, message?.id, message?.text, message?.status, message?.tools?.map((a) => a.status).join()].join("|");
  },
  async () => {
    await nextTick();
    if (follow.value && thread.value) thread.value.scrollTop = thread.value.scrollHeight;
  },
);
function toEnd() {
  follow.value = true;
  if (thread.value) thread.value.scrollTop = thread.value.scrollHeight;
}
// Images, opened results and window size change the height after the message arrives.
const sizes = new ResizeObserver(() => follow.value && conversationOpen.value && toEnd());
watch([thread, messageList], () => {
  sizes.disconnect();
  for (const e of [thread.value, messageList.value]) if (e) sizes.observe(e);
}, { flush: "post" });
onUnmounted(() => sizes.disconnect());
watch(draft, async () => {
  await nextTick();
  const box = composer.value;
  if (!box) return;
  box.style.height = "auto";
  box.style.height = Math.min(box.scrollHeight, 200) + "px";
});

// ---------- busca rápida ----------
const palette = ref<InstanceType<typeof Palette>>();
const commands = computed<Command[]>(() => [
  ...profiles.value.map((p) => ({ id: "agent-" + p.id, title: p.name, hint: p.id === PRINCIPAL_ID ? "Assistente principal" : p.specialty || "Agente", avatar: p.avatar, run: () => chooseAgent(p.id) })),
  { id: "call", title: "Ligar para o Atlas", hint: "Chamada de voz", icon: "phone", run: async () => { await chooseAgent(PRINCIPAL_ID); await startCall(); } },
  { id: "new-agent", title: "Novo agente", hint: "Criar", icon: "plus", run: () => editProfile() },
  { id: "agents", title: "Agentes", hint: "Equipe", icon: "users", run: () => go("agents") },
  { id: "flows", title: "Fluxos", hint: "Automação", icon: "flow", run: () => workflow.value?.open() },
  { id: "skills", title: "Skills", hint: "Instruções", icon: "book", run: () => go("skills") },
  { id: "routines", title: "Rotinas", hint: "Tarefas com horário", icon: "clock", run: () => go("routines") },
  { id: "settings", title: "Ajustes", hint: "Ctrl+,", icon: "settings", run: () => go("settings") },
  { id: "memory", title: `Memória de ${current.value?.name ?? "Atlas"}`, icon: "brain", run: () => dialogs.value?.memory() },
  { id: "export", title: "Exportar esta conversa", hint: "Markdown", icon: "book", run: () => current.value && exportChat(current.value) },
  { id: "theme", title: dark.value ? "Usar tema claro" : "Usar tema escuro", hint: "Aparência", icon: dark.value ? "sun" : "moon", run: () => setTheme(dark.value ? "light" : "dark") },
]);
async function askAtlas(text: string) {
  await chooseAgent(PRINCIPAL_ID);
  if (!isAtlas.value) return;
  follow.value = true;
  await send(delegation(text.slice(0, limit.value)));
}
function shortcuts(event: KeyboardEvent) {
  if (!event.ctrlKey || event.altKey || event.shiftKey) return;
  if (event.key.toLowerCase() === "k") palette.value?.toggle();
  else if (event.key === "," && idle.value && !document.querySelector("dialog[open]")) go("settings");
  else return;
  event.preventDefault();
}
onMounted(() => {
  window.addEventListener("keydown", shortcuts);
  window.addEventListener("dragover", ignoreDrop);
  window.addEventListener("drop", ignoreDrop);
});
onUnmounted(() => {
  window.removeEventListener("keydown", shortcuts);
  window.removeEventListener("dragover", ignoreDrop);
  window.removeEventListener("drop", ignoreDrop);
});

// ---------- equipe ----------
const teamOpen = ref(false);
const team = computed(() => teamOf(messages.value));
const showsTeam = computed(() => !!current.value && (team.value.length > 0 || isLead(current.value.id) || !!current.value.autoSubagents));
watch(
  () => team.value.filter((a) => a.status === "running").length,
  (now, before) => {
    if (now > before) teamOpen.value = true;
  },
);
const teamSummary = (tools: { name: string; status: string }[]) => {
  const list = tools.filter((a) => a.name === "subagent");
  return `${list.filter((a) => a.status === "done").length} de ${list.length} subagentes entregaram`;
};

// ---------- voz, lembretes e rotinas ----------
const settings = ref<AppSettings>({ assistantMode: false, shareHistory: false, speak: false, city: "", google: false, trackApps: false, wakeOnly: false, notify: true, hotkey: true });
const loadSettings = async () => {
  settings.value = await invoke<AppSettings>("get_settings");
};
const call = useCall(chat, () => settings.value, loadSettings, delegation);
provide(callKey, call);
const { active: inCall, intro: callIntro, phase: callPhase, say } = call;
const callOpen = ref(true);
const callStage = computed(() => isAtlas.value && (callIntro.value || (inCall.value && callOpen.value)));
async function startCall() {
  if (inCall.value) return (callOpen.value = true);
  callOpen.value = true;
  await call.open();
}
async function backToCall() {
  callOpen.value = true;
  go("chat");
  if (!isAtlas.value) await chooseAgent(PRINCIPAL_ID);
}
const toasts = ref<{ id: number; title: string; text: string }[]>([]);
let toastId = 0;
function toast(title: string, text: string, stays = false) {
  const id = ++toastId;
  toasts.value.push({ id, title, text });
  if (!stays) setTimeout(() => (toasts.value = toasts.value.filter((t) => t.id !== id)), 12000);
}
finished.add((id, message) => {
  if (id === PRINCIPAL_ID && message.status === "completed" && settings.value.speak && !inCall.value) {
    const direct = message.tools?.length === 1 && !message.text ? message.tools[0].output : message.text;
    if (direct) say(direct);
  }
});
watch(
  () => stateOf(PRINCIPAL_ID),
  (state) => {
    if (state === "waiting" && settings.value.speak && !inCall.value) say("Preciso da sua confirmação na tela.");
  },
);
/** Only when the person is elsewhere, and never with the content. */
const notify = (title: string, text: string) => {
  if (desktop && settings.value.notify && !document.hasFocus() && !inCall.value) void invoke("notify", { title, text }).catch(() => {});
};
finished.add((id, message) => {
  if (message.status === "completed") notify(nameOf(id), "Terminou. A resposta está no Orquestra.");
  else if (message.status === "failed") notify(nameOf(id), "Não conseguiu concluir. Veja o motivo no Orquestra.");
});
watch(
  () => profiles.value.filter((p) => stateOf(p.id) === "waiting").map((p) => p.id),
  (now, before) => now.filter((id) => !before.includes(id)).forEach((id) => notify(nameOf(id), "Precisa da sua confirmação.")),
);
const unlisten: UnlistenFn[] = [];
onMounted(async () => {
  checkConnections();
  if (!desktop) return;
  await loadSettings();
  unlisten.push(
    await listen<{ kind: string; text: string; title: string; agentId: string; prompt: string }>("assistant", ({ payload }) => {
      if (payload.kind === "summon") {
        if (inCall.value) void backToCall();
        else void chooseAgent(PRINCIPAL_ID).then(() => nextTick()).then(() => composer.value?.focus());
      } else if (payload.kind === "reminder") {
        toast("Lembrete", payload.text, true);
        if (settings.value.speak || inCall.value) say("Lembrete. " + payload.text, true);
      } else {
        const agent = profiles.value.find((p) => p.id === payload.agentId);
        toast("Rotina · " + payload.title, `${agent?.name ?? "Agente"} começou a trabalhar.`);
        void sendTo(payload.agentId, payload.prompt);
      }
    }),
  );
});
onUnmounted(() => unlisten.forEach((off) => off()));
</script>
<template>
  <div class="workspace" :class="{ dark }">
    <nav class="rail" aria-label="Áreas do aplicativo">
      <img class="app-logo" :src="logo" alt="Orquestra ADE" />
      <button class="rail-item palette-open" title="Busca rápida (Ctrl+K)" @click="palette?.toggle()"><Icon name="search" /><span>Buscar</span></button>
      <button class="rail-item chat-nav" :aria-current="view === 'chat' || view === 'profile' ? 'page' : undefined" @click="go('chat')"><Icon name="chat" /><span>Conversas</span><i v-if="attention" :aria-label="`${attention} com novidades`">{{ attention }}</i></button>
      <button class="rail-item agents-nav" :aria-current="view === 'agents' ? 'page' : undefined" @click="go('agents')"><Icon name="users" /><span>Agentes</span></button>
      <button class="rail-item flows-nav" @click="workflow?.open()"><Icon name="flow" /><span>Fluxos</span></button>
      <button class="rail-item skills-nav" :aria-current="view === 'skills' ? 'page' : undefined" @click="go('skills')"><Icon name="book" /><span>Skills</span></button>
      <button class="rail-item routines-nav" :aria-current="view === 'routines' ? 'page' : undefined" @click="go('routines')"><Icon name="clock" /><span>Rotinas</span></button>
      <span class="grow"></span>
      <button class="rail-item settings-button" :aria-current="view === 'settings' ? 'page' : undefined" :disabled="!idle" @click="go('settings')"><Icon name="settings" /><span>Ajustes</span></button>
    </nav>
    <div class="pane">
    <aside v-show="view === 'chat' || view === 'profile'" class="sidebar">
      <div class="sidebar-top">
        <label class="sidebar-search"><Icon name="search" /><input v-model="search" type="search" aria-label="Buscar agentes e conversas" placeholder="Buscar" /></label>
        <button class="round-button add-agent" type="button" aria-label="Novo agente" title="Novo agente" :disabled="!idle || !desktop" @click="editProfile()"><Icon name="plus" /></button>
      </div>
      <nav class="primary-navigation" aria-label="Assistentes e agentes">
        <section v-for="group in groups" :key="group.id" class="sidebar-group" :aria-labelledby="'sidebar-' + group.id">
          <div class="sidebar-group-heading">
            <h2 :id="'sidebar-' + group.id">{{ group.label }}</h2>
          </div>
          <ul v-if="group.rows.length" class="sidebar-roster">
            <li v-for="{ agent, child } in group.rows" :key="agent.id" class="sidebar-agent" :class="{ 'is-current': conversationOpen && selectedId === agent.id, child }" @focusout="leaveRow" @keydown.esc.stop="closeMenu">
              <div class="sidebar-agent-row">
                <button class="sidebar-agent-link" :class="{ 'atlas-nav': agent.id === PRINCIPAL_ID }" :aria-current="conversationOpen && selectedId === agent.id ? 'page' : undefined" :disabled="!idle" @click="chooseAgent(agent.id)">
                  <span class="avatar-slot"><Avatar :avatar="agent.avatar" aria-hidden="true" /><i class="state-dot" :class="stateOf(agent.id)"></i></span>
                  <span class="sidebar-agent-label"><span class="sidebar-agent-name"><strong>{{ agent.name }}</strong><em v-if="agent.specialty && agent.id !== PRINCIPAL_ID && !child">{{ agent.specialty }}</em></span><small :class="stateOf(agent.id)">{{ preview(agent) }}</small></span>
                </button>
                <button class="icon-button agent-more" type="button" :aria-label="'Opções de ' + agent.name" :aria-expanded="openMenu === agent.id" :aria-controls="'agent-options-' + agent.id" @click="openMenu = openMenu === agent.id ? undefined : agent.id"><Icon name="ellipsis" /></button>
              </div>
              <div v-show="openMenu === agent.id" :id="'agent-options-' + agent.id" class="sidebar-agent-options">
                <button class="nav-item" @pointerdown.prevent @click="editProfile(agent)">Editar perfil</button>
                <button class="nav-item export-chat" @pointerdown.prevent @click="exportChat(agent)">Exportar conversa</button>
                <button v-if="agent.id !== PRINCIPAL_ID" class="nav-item" @pointerdown.prevent @click="duplicate(agent)">Duplicar</button>
                <button v-if="agent.id !== PRINCIPAL_ID && !child" class="nav-item" @pointerdown.prevent @click="editProfile({ parentId: agent.id, connection: agent.connection, model: agent.model })">Novo subagente</button>
              </div>
            </li>
          </ul>
          <p v-else-if="group.id === 'agents' && !found.length" class="sidebar-empty">{{ search ? "Nenhum agente com esse nome." : "Crie um agente para dividir o trabalho." }}</p>
        </section>
        <section v-if="found.length" class="sidebar-group found-messages" aria-labelledby="sidebar-found">
          <div class="sidebar-group-heading"><h2 id="sidebar-found">Nas conversas</h2></div>
          <button v-for="hit in found" :key="hit.id" class="found-message" :disabled="!idle" @click="openFound(hit)">
            <strong>{{ hit.role === "user" ? `Você, para ${nameOf(hit.agentId)}` : nameOf(hit.agentId) }}</strong><small>{{ hit.text }}</small>
          </button>
        </section>
      </nav>
    </aside>

    <Workflow ref="workflow" :agents="profiles.filter((p) => p.id !== PRINCIPAL_ID)" @closed="selectAgent(selectedId)" />

    <main class="main">
      <header v-if="conversationOpen" class="topbar">
        <span class="conversation-identity">
          <Avatar v-if="current" :avatar="current.avatar" aria-hidden="true" />
          <span><span class="topbar-title">{{ current?.name ?? "Atlas" }}</span><small>{{ isAtlas ? "Assistente principal" : current?.specialty }}</small></span>
        </span>
        <div class="conversation-actions">
          <button v-if="showsTeam" class="quiet-button team-toggle" :aria-pressed="teamOpen" @click="teamOpen = !teamOpen"><Icon name="users" /> Equipe</button>
          <button v-if="isAtlas && !callIntro" class="call-button" :class="{ on: inCall }" :disabled="!desktop || mediaState !== 'idle'" @click="startCall"><Icon name="phone" /> <span>{{ inCall ? "Em chamada" : "Ligar" }}</span></button>
          <select v-if="current && !current.draft" class="agent-model" aria-label="Modelo da conversa" :value="choiceKey(current)" :disabled="busy || profileWorking || mediaState !== 'idle' || !!attachment" @change="changeModel">
            <option v-for="choice in modelChoices" :key="choiceKey(choice)" :value="choiceKey(choice)">{{ choice.label }}</option>
          </select>
        </div>
      </header>

      <Agents v-if="view === 'agents'" @open="chooseAgent" @edit="editProfile" @create="editProfile" @close="go('chat')" />
      <Skills v-if="view === 'skills'" />
      <Routines v-if="view === 'routines'" />
      <Settings v-if="view === 'settings'" v-model="settings" :theme="theme" @close="go('chat')" @edit="editProfile(current)" @workflows="workflow?.open()" @memory="dialogs?.memory()" @tools="dialogs?.tools()" @diagnostics="dialogs?.engine()" @theme="setTheme" />
      <Profile v-if="view === 'profile' && editing" :key="editing.id" :profile="editing" @close="go('chat')" @saved="profileSaved" @duplicate="duplicate" />

      <div v-show="conversationOpen" class="conversation">
        <div class="conversation-main" @dragover="dragOver" @dragleave="dragLeave" @drop="drop">
          <div v-if="dropping" class="drop-here"><Icon name="paperclip" /> Solte para anexar</div>
          <CallStage v-if="callStage" v-model="settings" @chat="callOpen = false" @link="openLink" />
          <section v-show="!callStage" ref="thread" class="thread" :class="{ 'thread-empty': !messages.length }" aria-label="Conversa contínua do agente" :aria-busy="busy" @scroll="onScroll">
            <div v-if="!messages.length && !loading" class="welcome">
              <Avatar class="hero-companion" :avatar="current?.avatar ?? 'ceramic'" :name="current?.name" />
              <h1>{{ isAtlas ? "Como posso ajudar?" : current?.name }}</h1>
              <button v-if="isAtlas && !inCall" class="primary-button welcome-call" :disabled="!desktop" @click="startCall"><Icon name="phone" /> Falar com o Atlas</button>
              <p v-if="!isAtlas">{{ current?.description || current?.specialty }}</p>
              <div v-if="suggestions.length" class="suggestions"><button v-for="s in suggestions" :key="s" :disabled="!desktop" @click="suggest(s)">{{ s }}</button></div>
            </div>
            <div v-else ref="messageList" class="messages" role="log" aria-label="Mensagens">
              <button v-if="first" type="button" class="quiet-button earlier" @click="showEarlier">Mostrar mensagens anteriores</button>
              <template v-for="(message, i) in visible" :key="message.id">
              <p v-if="momentOf(message.createdAt, visible[i - 1]?.createdAt)" class="moment">{{ momentOf(message.createdAt, visible[i - 1]?.createdAt) }}</p>
              <article :id="'m-' + message.id" class="message" :class="message.role">
                <template v-if="message.role === 'assistant'">
                  <Avatar class="message-avatar" :avatar="current?.avatar ?? 'ceramic'" aria-hidden="true" />
                  <div class="message-body">
                    <template v-for="activity in message.tools ?? []" :key="activity.callId"><ToolCard v-if="activity.name !== 'subagent'" :activity="activity" /></template>
                    <button v-if="message.tools?.some((a) => a.name === 'subagent')" class="team-summary" @click="teamOpen = true">
                      <Icon name="users" /> {{ teamSummary(message.tools) }} <span>Ver equipe</span>
                    </button>
                    <div v-if="message.text" class="bubble-row">
                      <Markdown class="message-text bubble" :text="message.text" @open="openLink" />
                      <span v-if="message.status !== 'streaming'" class="message-actions"><CopyButton :text="message.text" label="Copiar resposta" /></span>
                    </div>
                    <span v-if="message.status === 'streaming' && !message.tools?.some((a) => a.status === 'pending')" class="typing" role="status"><i></i><i></i><i></i><span class="sr-only">{{ stopping ? "Parando" : "Respondendo" }}</span></span>
                    <p v-if="message.status === 'cancelled'" class="message-note">Resposta interrompida. Podemos continuar daqui.</p>
                    <p v-if="message.status === 'failed'" class="message-note failure">A resposta não foi concluída.</p>
                    <button v-if="repeatable && message.id === messages.at(-1)?.id && message.status !== 'completed'" type="button" class="quiet-button repeat" @click="repeat"><Icon name="refresh" /> Tentar de novo</button>
                  </div>
                </template>
                <span v-if="message.role === 'user'" class="message-actions"><button type="button" class="icon-button reuse" aria-label="Editar e enviar de novo" title="Editar e enviar de novo" @click="reuse(message)"><Icon name="pencil" /></button><CopyButton :text="message.text" label="Copiar mensagem" /></span>
                <div v-if="message.role === 'user'" class="user-bubble"><span class="sr-only">Você: </span><div class="message-text plain">{{ message.text }}</div></div>
              </article>
              </template>
            </div>
          </section>

          <footer v-show="!callIntro || !isAtlas" class="composer-area">
            <button v-if="!follow && messages.length && !callStage" type="button" class="jump" @click="toEnd"><Icon name="chevron" /> Ir para o fim</button>
            <div v-if="desktop && current?.connection === 'claude-code' && !cliReady" class="notice connect-card">
              <span>{{ cliStatus }}</span>
              <button class="primary-button" :disabled="cliSigningIn" @click="signInClaude">{{ cliSigningIn ? "Aguardando o navegador…" : "Entrar com Claude" }}</button>
            </div>
            <div v-if="current && engine !== 'mock' && !['local', 'mock', ...remoteConnections].includes(current.connection)" class="notice">
              O perfil {{ current.connection }} / {{ current.model }} está salvo. Esta conexão ainda precisa da integração e autenticação. Nenhum modelo local será usado no lugar.
            </div>
            <div v-if="!desktop" class="notice">Abra o aplicativo desktop para acessar agentes, memória e ferramentas.</div>
            <p v-if="error || profileError || mediaError" class="error" role="alert">{{ error || profileError || mediaError }}</p>
            <div v-if="current?.draft" class="notice">
              Revise as instruções e salve o perfil para ativar este agente.
              <button class="quiet-button" @click="editProfile(current)">Revisar perfil</button>
            </div>
            <section v-if="waiting.length" class="queue" aria-label="Fila de pedidos">
              <header><strong>{{ queuePaused ? "Fila pausada" : "Na fila" }}</strong><button v-if="queuePaused" class="quiet-button resume-queue" :disabled="!idle" @click="resumeQueue(selectedId)"><Icon name="play" /> Continuar fila</button></header>
              <ol><li v-for="item in waiting" :key="item.id"><span>{{ item.text }}</span>
                <button type="button" class="quiet-button" @click="editQueued(item)">Editar</button>
                <button type="button" class="icon-button" :aria-label="'Tirar da fila: ' + item.text.slice(0, 60)" @click="unqueue(selectedId, item.id)"><Icon name="close" /></button></li></ol>
            </section>
            <form class="composer" @submit.prevent="canSend && submit()">
              <div v-if="mentions.length" class="mentions" role="listbox" aria-label="Agentes">
                <button v-for="p in mentions" :key="p.id" type="button" role="option" @click="mention(p.name)"><Avatar :avatar="p.avatar" aria-hidden="true" /><strong>{{ p.name }}</strong><small>{{ p.specialty || connectionNames[p.connection] }}</small></button>
              </div>
              <div v-if="mediaState === 'recording'" class="voice-row" @keydown.esc.prevent="cancelRecording">
                <button type="button" class="icon-button voice-cancel" aria-label="Descartar gravação" @click="cancelRecording"><Icon name="close"/></button>
                <span class="voice-time" aria-label="Tempo de gravação">{{ Math.floor(elapsed/60) }}:{{ String(elapsed%60).padStart(2,'0') }}</span>
                <span class="wave" aria-hidden="true"><i v-for="(level,index) in audioBars" :key="index" :style="{height: (3+level*0.31)+'px'}"></i></span>
                <button type="button" class="record-button recording voice-done" aria-label="Parar e transcrever" title="Parar e transcrever" @click="toggleRecording"><Icon name="check"/></button>
              </div>
              <div v-else-if="mediaState === 'transcribing'" class="voice-row" role="status"><span class="voice-spinner"></span>Transcrevendo no computador…</div>
              <div v-show="mediaState !== 'recording' && mediaState !== 'transcribing'" class="composer-body">
                <div v-if="attachment" class="composer-attachment"><Icon name="paperclip" /> {{ attachment.name }} <small v-if="attachment.note">{{ attachment.note }}</small>
                  <button type="button" class="icon-button" aria-label="Remover anexo" @click="attachment = undefined"><Icon name="close" /></button>
                </div>
                <label for="message" class="sr-only">Mensagem para {{ current?.name }}</label>
                <div class="composer-line">
                  <input ref="attachmentPicker" type="file" hidden accept=".txt,.md,.csv,.json,.log,.pdf,.png,.jpg,.jpeg" @change="attachFile" />
                  <button class="icon-button attach-button" type="button" aria-label="Anexar arquivo ou foto" title="Anexar arquivo ou foto" :disabled="!desktop || !idle || busy || engine !== 'local'" @click="attachmentPicker?.click()"><Icon name="plus" /></button>
                  <textarea id="message" ref="composer" v-model="draft" :disabled="!desktop || loading || mediaState === 'recording' || mediaState === 'transcribing'" :maxlength="limit" rows="1" :placeholder="isAtlas ? 'Peça algo ou use @ para chamar agentes' : `Mensagem para ${current?.name ?? 'o agente'}`" @keydown="keydown" @paste="paste"></textarea>
                  <button class="icon-button record-button" type="button" aria-label="Gravar áudio" title="Gravar áudio" :disabled="!desktop || !idle || inCall" @click="toggleRecording"><Icon name="mic" /></button>
                  <button v-if="generating" class="stop-button" type="button" :disabled="stopping" :aria-label="stopping ? 'Parando' : 'Parar'" title="Parar" @click="stop()"><span></span></button>
                  <button v-if="!generating || draft.trim()" class="send-button" type="submit" :disabled="!canSend" :aria-label="busy ? 'Colocar na fila' : 'Enviar mensagem'" :title="busy ? 'Colocar na fila' : undefined"><Icon name="arrow" /></button>
                </div>
              </div>
            </form>
            <p class="composer-note" role="status">
              <template v-if="mediaState !== 'idle'">{{ { reading: "Lendo anexo…", starting: "Abrindo microfone…", recording: "Gravando…", transcribing: "Transcrevendo no computador…" }[mediaState] }}</template>
              <template v-else-if="engine === 'mock'">Demonstração. As respostas são simuladas.</template>
              <template v-else-if="current?.connection === 'claude-code'">{{ current.workspace && !isAtlas ? "Pode alterar arquivos na pasta de trabalho." : settings.assistantMode ? "Modo assistente. A conversa vai para a Anthropic." : "Envio ao Claude com confirmação a cada mensagem." }}</template>
              <template v-else-if="current?.connection === 'nim'">{{ settings.assistantMode ? "Modo assistente. A conversa vai para a NVIDIA." : "Envio à NVIDIA com confirmação a cada mensagem." }}</template>
              <template v-else-if="current?.connection === 'codex'">{{ current.workspace ? "Pode alterar arquivos na pasta de trabalho." : "Usa os limites da sua conta ChatGPT." }}</template>
              <template v-else-if="remote">API com cobrança separada.</template>
              <template v-else>Roda neste computador.</template>
            </p>
          </footer>
        </div>
        <TeamPanel v-if="teamOpen && showsTeam" @close="teamOpen = false" @open="chooseAgent" @link="openLink" @add="(p) => editProfile({ parentId: p.id, connection: p.connection, model: p.model })" />
      </div>
    </main>
    </div>

    <button v-if="inCall && !(conversationOpen && callStage)" class="call-chip" :class="callPhase" @click="backToCall"><i></i>Em chamada · {{ phaseLabels[callPhase] }}</button>
    <Palette ref="palette" :commands="commands" :name-of="nameOf" @message="openFound" @ask="askAtlas" />
    <Dialogs ref="dialogs" @edit="editProfile(current)" />
    <div class="toasts" :class="{ low: !conversationOpen }" role="status"><div v-for="t in toasts" :key="t.id" class="toast"><Icon name="clock" /><span><strong>{{ t.title }}</strong>{{ t.text }}</span><button class="icon-button" aria-label="Fechar aviso" @click="toasts = toasts.filter((x) => x.id !== t.id)"><Icon name="close" /></button></div></div>
  </div>
</template>
