<script setup lang="ts">
import { computed, nextTick, ref, watch, onMounted, onUnmounted } from "vue";
import {flowRequest} from "./graph";
import { invoke } from "@tauri-apps/api/core";
import { useChat } from "./chat";
import { PRINCIPAL_ID, avatarChoices, type AgentProfile } from "./domain";
import Avatar from "./Avatar.vue";
import Workflow from "./Workflow.vue";
const workflow=ref<InstanceType<typeof Workflow>>();
import Icon from "./Icon.vue";
import logo from "./assets/app-icon-rounded.svg";
const {
  profiles,
  selectedId,
  current,
  messages,
  memories,
  generating,
  busy,
  stopping,
  loading,
  error,
  memoryError,
  memoryWorking,
  profileWorking,
  profileError,
  desktop,
  engine,
  localAvailable,
  localModels,
  probing,
  embedding,
  indexing,
  probeLocal,
  chooseEngine,
  send,
  stop,
  selectAgent,
  saveProfile,
  addMemory,
  deleteMemory,
  indexMemory,
  answerTool,
} = useChat();
const draft = ref(""),
  memoryDraft = ref("");
const composer = ref<HTMLTextAreaElement>(),
  thread = ref<HTMLElement>(),
  memoryDialog = ref<HTMLDialogElement>(),
  engineDialog = ref<HTMLDialogElement>(),
  toolsDialog = ref<HTMLDialogElement>();
const editing = ref<AgentProfile | null>(null),
  localSkills = ref<[string,string,string][]>([]);
const codexStatus=ref("Verificando login do Codex…");
async function checkCodex(){
  if(!desktop)return;
  try {await invoke("codex_status");codexStatus.value="ChatGPT conectado pelo Codex CLI."}
  catch(e){codexStatus.value=String(e)}
}
onMounted(async()=>{
  if(desktop) localSkills.value=await invoke<[string,string,string][]>("local_skills");
});

const agentsOpen = ref(false),
  settingsOpen = ref(false),
  profileOpen = ref(false),
  dark = ref(localStorage.getItem("orquestra-theme") === "dark"),
  follow = ref(true);
const agents = computed(() =>
  profiles.value.filter((a) => a.id !== PRINCIPAL_ID),
);
const conversationOpen = computed(() => !agentsOpen.value && !settingsOpen.value && !profileOpen.value);
const attachmentPicker = ref<HTMLInputElement>();
const attachment = ref<{name: string; text: string}>();
const mediaState = ref<"idle" | "reading" | "starting" | "recording" | "transcribing">("idle");
const mediaError = ref("");
let captureTimer: ReturnType<typeof setTimeout> | undefined;
const canNavigate = computed(
  () => !!current.value && !busy.value && !profileWorking.value && mediaState.value === "idle",
);
const sidebarGroups = computed(() => [
  { id: "atlas", label: "Assistente principal", profiles: profiles.value.filter((profile) => profile.id === PRINCIPAL_ID) },
  { id: "agents", label: "Agentes", profiles: agents.value },
]);
const openAgentMenu = ref<string>();
const hasMessages = computed(() => messages.value.length > 0);
const apiConnections = ["openai-api", "claude-api", "claude-code", "codex","nim"];
const activeApi = computed(() => apiConnections.includes(current.value?.connection ?? ""));
const canSend = computed(
  () =>
    desktop &&
    (!!draft.value.trim() || !!attachment.value) &&
    canNavigate.value &&
    (!attachment.value || engine.value === "local") &&
    !!current.value &&
    !current.value.draft &&
    (engine.value === "mock" || current.value.connection === "local" || activeApi.value) &&
    draft.value.length <= (engine.value === "local" ? 4000 : 8000),
);
const toolNames: Record<string, string> = {
  create_file:"Criar documento vazio", rename_file:"Renomear documento", find_file:"Localizar documento",
  list_directory: "Listar uma pasta",
  read_file: "Ler um arquivo",
  web_search: "Pesquisar na internet",
  read_webpage: "Ler uma página",
  list_applications: "Listar aplicativos",
  open_application: "Abrir aplicativo",
  capture_screen: "Capturar a tela",
  claude_code_prompt: "Autorizar envio ao Claude Code",
  somar: "Soma local",
  nim_prompt:"Autorizar envio à NVIDIA",
  save_answer: "Salvar resposta em arquivo novo",
  delegate_codex: "Enviar tarefa ao ChatGPT via Codex",
  atlas_reader: "Leitor isolado do Atlas",
  desktop_windows: "Janelas do Linux",
  delegate_agent: "Delegar a um agente",
  create_agent: "Criar agente",
  agent_activity: "Consultar atividade da equipe",
};
const tool = ref("list_directory"),
  toolInput = ref(""),
  toolWorking = ref(false),
  toolOutput = ref(""),
  toolImage = ref("");
const toolAllowed = computed(() => {
  const p = current.value?.permissions;
  return (
    !!p &&
    (["read_file", "list_directory"].includes(tool.value)
      ? p.files
      : ["web_search", "read_webpage"].includes(tool.value)
        ? p.internet
        : ["list_applications", "open_application"].includes(tool.value)
          ? p.applications
          : p.screen)
  );
});
const toolPlaceholder = computed(() =>
  ["read_file", "list_directory"].includes(tool.value)
    ? "Caminho dentro de uma pasta autorizada"
    : tool.value === "web_search"
      ? "O que você quer pesquisar?"
      : tool.value === "read_webpage"
        ? "https://exemplo.com"
        : tool.value === "open_application"
          ? "Identificador exibido na lista de aplicativos"
          : "",
);
function toggleTheme() {
  dark.value = !dark.value;
  localStorage.setItem("orquestra-theme", dark.value ? "dark" : "light");
}
async function submit() {
  if (!canSend.value) return;
  follow.value = true;
  const prompt = draft.value.trim() || "Leia o anexo e me diga o que ele contém.";
  const flowCommand=flowRequest(prompt);
  if(flowCommand!==undefined && !attachment.value && current.value?.id===PRINCIPAL_ID){
    draft.value="";
    await workflow.value?.open(flowCommand);
    return;
  }
  if (await send(prompt, attachment.value)) {
    draft.value = "";
    attachment.value = undefined;
    mediaError.value = "";
  }
  await nextTick();
  composer.value?.focus();
}

async function attachFile(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file || !canNavigate.value) return;
  mediaError.value = "";
  if (file.size > 4 * 1024 * 1024) {
    mediaError.value = "Escolha um arquivo ou foto de até 4 MB.";
    return;
  }
  mediaState.value = "reading";
  try {
    const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
    const text = await invoke<string>("extract_attachment", { name: file.name, bytes });
    attachment.value = { name: file.name, text };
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
  } else if (canNavigate.value) {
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
    if (canSend.value) void submit();
  }
}
function onScroll() {
  const e = thread.value;
  if (e) follow.value = e.scrollHeight - e.scrollTop - e.clientHeight < 90;
}
async function chooseAgent(id: string) {
  if (!canNavigate.value) return;
  openAgentMenu.value = undefined;
  profileError.value = "";
  if (selectedId.value !== id) {
    follow.value = true;
    await selectAgent(id);
    if (selectedId.value !== id) return;
    draft.value = "";
    attachment.value = undefined;
    mediaError.value = "";
  }
  settingsOpen.value = false;
  profileOpen.value = false;
  agentsOpen.value = false;
}

function closeAgentMenu(event: KeyboardEvent) {
  if (!openAgentMenu.value) return;
  openAgentMenu.value = undefined;
  const row = event.currentTarget as HTMLElement;
  row.querySelector<HTMLButtonElement>(".agent-more")?.focus();
}

function leaveAgentRow(event: FocusEvent) {
  const row = event.currentTarget as HTMLElement;
  if (!row.contains(event.relatedTarget as Node | null)) openAgentMenu.value = undefined;
}

const folderPath=ref(""), folderGranted=ref(""), folderError=ref(""),folderBusy=ref(false)
async function changeFolder(value:string|null){
  folderBusy.value=true
  folderError.value=""
  try {
    folderGranted.value=await invoke<string>("atlas_folder",{value})
    folderPath.value=folderGranted.value
  } catch(e){folderError.value=String(e)}
  finally{folderBusy.value=false}
}
function showSettings() {
  void checkCodex();
  void changeFolder(null)
  openAgentMenu.value = undefined;
  agentsOpen.value = false;
  profileOpen.value = false;
  settingsOpen.value = true;
}

function openAgents() {
  openAgentMenu.value = undefined;
  settingsOpen.value = false;
  profileOpen.value = false;
  agentsOpen.value = true;
}
async function editProfile(profile?: AgentProfile) {
  if (!canNavigate.value) return;
  openAgentMenu.value = undefined;
  profileError.value = "";
  editing.value = profile
    ? JSON.parse(JSON.stringify(profile))
    : {
        id: crypto.randomUUID(),
        name: "",
        specialty: "",
        description: "",
        draft: false,
        avatar: "puff",
        instructions: "",
        connection: "local",
        model: localModels.value[0] ?? "orquestra-local",
        permissions: {
          files: true,
          internet: true,
          applications: true,
          screen: true,
          folders: [],
        },
        skillIds: [],
      };
  if(editing.value?.connection==="codex")void checkCodex();
  profileOpen.value = true;
  await nextTick();
  const input = document.getElementById(
    "profile-name",
  ) as HTMLInputElement | null;
  input?.focus();
  input?.select();
}
const cliReady = ref(false);
const cliStatus = ref("Verificando Claude Code…");
const cliChecking = ref(false);
const cliModels = ["sonnet","opus","haiku"];
async function checkClaudeCode() {
  if (!desktop || cliChecking.value) return;
  cliChecking.value = true;
  try {
    await invoke("claude_code_status");
    cliReady.value = true;
    cliStatus.value = "Assinatura conectada pelo CLI. Confira se o uso extra pago está desativado.";
  } catch (e) {
    cliReady.value = false;
    cliStatus.value = String(e);
  } finally { cliChecking.value = false; }
}
onMounted(checkClaudeCode);
const nimAvailable=ref(false);
const revealNode = ref<HTMLElement>();
const showingKey = ref(false);
const requestingKey = ref(false);
const revealError = ref(false);
let revealTimer: number | undefined;
let revealSequence = 0;
function conceal() {
  ++revealSequence;
  window.clearTimeout(revealTimer);
  if (revealNode.value) revealNode.value.textContent = "";
  showingKey.value = requestingKey.value = revealError.value = false;
}
async function toggleKey(event: MouseEvent) {
  if (!event.isTrusted) return;
  if (showingKey.value || requestingKey.value) return conceal();
  const button = event.currentTarget as HTMLButtonElement;
  button.focus();
  if (!document.hasFocus() || !vaultPresent.value || vaultBusy.value) return;
  const id = ++revealSequence;
  requestingKey.value = true;
  revealError.value = false;
  try {
    const secret = await invoke<string>("nim_reveal_key");
    if (id !== revealSequence) return;
    if (document.activeElement !== button || !document.hasFocus() || !revealNode.value || !button.closest("details[open]")) return conceal();
    revealNode.value.textContent = secret;
    showingKey.value = true;
    revealTimer = window.setTimeout(conceal, 10000);
  } catch {
    if (id === revealSequence) revealError.value = true;
  } finally { if (id === revealSequence) requestingKey.value = false; }
}
watch([settingsOpen,profileOpen],conceal,{flush:"sync"});
onMounted(() => {
  window.addEventListener("blur",conceal);
  document.addEventListener("visibilitychange",conceal);
});
onUnmounted(() => {
  conceal();
  window.removeEventListener("blur",conceal);
  document.removeEventListener("visibilitychange",conceal);
});
const nimField = ref<HTMLInputElement>();
const vaultPresent = ref<boolean | null>(null);
const vaultBusy = ref(false);
const vaultError = ref("");
const confirmRemoval = ref(false);
let nimRevision = 0;
async function updateAvailability() {
  const revision = ++nimRevision;
  const available = await invoke<boolean>("nim_available").catch(() => false);
  if (revision === nimRevision) nimAvailable.value = available;
}
onMounted(() => { if (desktop) void updateAvailability(); });
async function manageVault(action: "check" | "save" | "remove") {
  if (!desktop || vaultBusy.value) return;
  conceal();
  vaultBusy.value = true;
  vaultError.value = "";
  confirmRemoval.value = false;
  try {
    if (action === "save") {
      const input = nimField.value;
      if (!input?.value.trim()) {
        vaultError.value = "Cole a chave antes de salvar.";
        return;
      }
      const saved = invoke<void>("nim_save_key", { value: input.value });
      input.value = "";
      await saved;
    } else if (action === "remove") {
      await invoke<void>("nim_remove_key");
    }
    vaultPresent.value = await invoke<boolean>("nim_vault_present");
    await updateAvailability();
  } catch (error) {
    vaultPresent.value = null;
    vaultError.value = typeof error === "string" && error.startsWith("Confira a chave")
      ? "Confira a chave e tente novamente."
      : "Cofre do Linux indisponível ou bloqueado. Desbloqueie o cofre e tente novamente.";
  } finally {
    if (nimField.value) nimField.value.value = "";
    vaultBusy.value = false;
  }
}
function connectionToggle(event: Event) {
  conceal();
  confirmRemoval.value = false;
  if (nimField.value) nimField.value.value = "";
  if ((event.target as HTMLDetailsElement).open) void manageVault("check");
}
const claudeModels = ref<[string,string][]>([]);
const claudeStatus = ref("Claude Opus · verificando acesso");
onMounted(async () => {
  if (!desktop) return;
  try {
    claudeModels.value = await invoke<[string,string][]>("claude_models");
    claudeStatus.value = "Claude Opus · indisponível nesta conta";
  } catch (e) { claudeStatus.value = String(e); }
});
const modelChoices = computed(() => {
  type Choice = Pick<AgentProfile,"connection"|"model"> & {label:string};
  const choices: Choice[] = [...new Set([...localModels.value,"orquestra-local"])].map(model=>({
    connection:"local", model, label:model==="orquestra-local"?"Qwen · local":model
  }));
  if (cliReady.value) for (const model of cliModels)
    choices.push({connection:"claude-code",model,label:"Claude Code · "+model[0].toUpperCase()+model.slice(1)});
  choices.push({connection:"codex",model:"auto",label:"ChatGPT · Codex"});
  if(nimAvailable.value) choices.push({connection:"nim",model:"nvidia/nemotron-3.5-super-vl-120b-a12b",label:"Nemotron · NVIDIA"});
  for (const [model,label] of claudeModels.value)
    choices.push({connection:"claude-api",model,label:label+" · API paga"});
  const p = current.value;
  if (p && !choices.some(c=>c.connection===p.connection && c.model===p.model))
    choices.push({connection:p.connection,model:p.model,label:p.model});
  return choices;
});
const choiceKey = (p:Pick<AgentProfile,"connection"|"model">) => p.connection==="local" ? p.model : p.connection+":"+p.model;
async function changeModel(event: Event) {
  const select = event.target as HTMLSelectElement;
  const profile = current.value;
  const choice = modelChoices.value.find(c=>choiceKey(c)===select.value);
  if (!profile || !choice || choiceKey(profile)===select.value) return;
  if (!(await saveProfile({ ...profile, model:choice.model, connection:choice.connection }))) select.value = choiceKey(profile);
}
async function submitProfile() {
  if (!editing.value) return;
  editing.value.name = editing.value.name.trim();
  editing.value.specialty = editing.value.specialty.trim();
  editing.value.description = editing.value.description.trim();
  const previousId = selectedId.value;
  if (await saveProfile({ ...editing.value, draft: false })) {
    if (selectedId.value !== previousId) {
      draft.value = "";
      attachment.value = undefined;
    }
    agentsOpen.value = false;
    profileOpen.value = false;
    settingsOpen.value = false;
    await nextTick();
    composer.value?.focus();
  }
}
async function customAvatar(e: Event) {
  const file = (e.target as HTMLInputElement).files?.[0];
  if (!file || !editing.value) return;
  if (
    file.size > 1_000_000 ||
    !["image/png", "image/jpeg", "image/webp"].includes(file.type)
  ) {
    profileError.value = "Escolha uma imagem PNG, JPEG ou WebP de até 1 MB.";
    return;
  }
  const reader = new FileReader();
  reader.onload = () => {
    if (editing.value) editing.value.avatar = String(reader.result);
  };
  reader.readAsDataURL(file);
}
async function saveMemory() {
  if (await addMemory(memoryDraft.value)) memoryDraft.value = "";
}
function selectEngine(value: "mock" | "local") {
  chooseEngine(value);
  engineDialog.value?.close();
}
async function executeTool() {
  if (!current.value || !toolAllowed.value || toolWorking.value) return;
  toolWorking.value = true;
  toolOutput.value = "";
  toolImage.value = "";
  const key = ["read_file", "list_directory"].includes(tool.value)
    ? "path"
    : tool.value === "web_search"
      ? "query"
      : tool.value === "read_webpage"
        ? "url"
        : "desktopId";
  const args = ["list_applications", "capture_screen"].includes(tool.value)
    ? {}
    : { [key]: toolInput.value };
  try {
    const output = await invoke<{ text: string; screenshot?: string }>(
      "run_tool",
      { agentId: current.value.id, name: tool.value, args },
    );
    toolOutput.value = output.text;
    toolImage.value = output.screenshot ?? "";
  } catch (cause) {
    toolOutput.value = String(cause);
  } finally {
    toolWorking.value = false;
  }
}
watch(
  () => {
    const message = messages.value.at(-1);
    return [
      messages.value.length,
      message?.id,
      message?.text,
      message?.status,
      message?.tools?.map((a) => a.status).join(),
    ].join("|");
  },
  async () => {
    await nextTick();
    if (follow.value && thread.value)
      thread.value.scrollTop = thread.value.scrollHeight;
  },
);
</script>
<template>
  <div class="workspace" :class="{ dark }">
    <aside class="sidebar">
      <div class="sidebar-brand">
        <img class="app-logo" :src="logo" alt="Orquestra ADE" />
        <span class="brand-name" aria-hidden="true">orquestra<span>ADE</span></span>
      </div>
      <nav class="primary-navigation" aria-label="Assistentes e agentes">
        <section v-for="group in sidebarGroups" :key="group.id" class="sidebar-group" :aria-labelledby="'sidebar-' + group.id">
          <div class="sidebar-group-heading">
            <h2 :id="'sidebar-' + group.id">{{ group.label }}</h2>
            <button
              v-if="group.id === 'agents'"
              class="icon-button add-agent"
              type="button"
              aria-label="Adicionar agente"
              title="Adicionar agente"
              :disabled="!canNavigate || !desktop"
              @click="editProfile()"
            >
              <Icon name="plus" />
            </button>
          </div>
          <ul v-if="group.profiles.length" class="sidebar-roster">
            <li
              v-for="agent in group.profiles"
              :key="agent.id"
              class="sidebar-agent"
              :class="{ 'is-current': conversationOpen && selectedId === agent.id }"
              @focusout="leaveAgentRow"
              @keydown.esc.stop="closeAgentMenu"
            >
              <div class="sidebar-agent-row">
                <button
                  class="sidebar-agent-link"
                  :class="{ 'atlas-nav': agent.id === PRINCIPAL_ID }"
                  :aria-current="conversationOpen && selectedId === agent.id ? 'page' : undefined"
                  :disabled="!canNavigate"
                  @click="chooseAgent(agent.id)"
                >
                  <Avatar :avatar="agent.avatar" aria-hidden="true" />
                  <span class="sidebar-agent-label">
                    <strong>{{ agent.name }}</strong>
                    <small v-if="agent.draft">Rascunho</small>
                    <small v-else-if="agent.specialty">{{ agent.specialty }}</small>
                  </span>
                </button>
                <button
                  class="icon-button agent-more"
                  type="button"
                  :aria-label="'Opções de ' + agent.name"
                  :aria-expanded="openAgentMenu === agent.id"
                  :aria-controls="'agent-options-' + agent.id"
                  :disabled="!canNavigate"
                  @click="openAgentMenu = openAgentMenu === agent.id ? undefined : agent.id"
                >
                  <Icon name="ellipsis" />
                </button>
              </div>
              <div v-show="openAgentMenu === agent.id" :id="'agent-options-' + agent.id" class="sidebar-agent-options">
                <button class="nav-item" :disabled="!canNavigate" @pointerdown.prevent @click="editProfile(agent)">
                  Editar perfil
                </button>
              </div>
            </li>
          </ul>
          <button v-if="group.id === 'agents' && group.profiles.length" class="nav-item agents-nav" :disabled="!canNavigate" @click="openAgents">
            Ver todos
          </button>
        </section>
      </nav>
      <footer class="sidebar-bottom">
        <button
          class="nav-item settings-button"
          :aria-current="settingsOpen && !profileOpen ? 'page' : undefined"
          :disabled="!canNavigate"
          @click="showSettings"
        >
          <Icon name="settings" /> Configurações
        </button>
      </footer>
    </aside>
    <Workflow ref="workflow" :agents="agents" @closed="selectAgent(selectedId)" />
    <main class="main">
      <header v-if="conversationOpen" class="topbar">
        <span class="conversation-identity">
          <Avatar v-if="current" :avatar="current.avatar" aria-hidden="true" />
          <span class="topbar-title">{{ current?.name ?? "Atlas" }}</span>
        </span>
        <div class="conversation-actions">
          <select
            v-if="current && !current.draft"
            class="agent-model"
            aria-label="Modelo da conversa"
            :value="choiceKey(current)"
            :disabled="busy || profileWorking || mediaState !== 'idle' || !!attachment"
            @change="changeModel"
          >
            <option v-for="choice in modelChoices" :key="choiceKey(choice)" :value="choiceKey(choice)">{{ choice.label }}</option>
            <option v-if="!cliReady && !claudeModels.some(([id])=>id.includes('opus'))" disabled>Opus · indisponível</option>
          </select>

        </div>
      </header>
      <section v-if="agentsOpen && !profileOpen" class="agent-directory" aria-labelledby="agents-title">
        <header>
          <h1 id="agents-title" style="margin-right:auto">Agentes</h1>
          <button class="quiet-button workflow-open" :disabled="busy || !desktop" @click="workflow?.open()">Fluxos</button>
          <button class="primary-button new-agent" :disabled="busy || !desktop" @click="editProfile()">
            <Icon name="plus" /> Criar agente
          </button>
        </header>
        <p v-if="error" class="error" role="alert">{{ error }}</p>
        <p v-if="!agents.length" class="directory-empty">Seus agentes aparecem aqui.</p>
        <ul v-else>
          <li v-for="agent in agents" :key="agent.id">
            <button class="agent-card" :disabled="busy" @click="chooseAgent(agent.id)">
              <Avatar :avatar="agent.avatar" :name="agent.name" />
              <span class="agent-identity">
                <strong>{{ agent.name }}</strong>
                <small v-if="agent.specialty">{{ agent.specialty }}</small>
              </span>
            </button>
          </li>
        </ul>
      </section>
      <section
        v-show="conversationOpen"
        ref="thread"
        class="thread"
        :class="{ 'thread-empty': !hasMessages }"
        aria-label="Conversa contínua do agente"
        :aria-busy="generating"
        @scroll="onScroll"
      >
        <div v-if="!hasMessages" class="welcome">
          <Avatar
            class="hero-companion"
            :avatar="current?.avatar ?? 'ceramic'"
            :name="current?.name"
          />
          <h1>{{ selectedId === PRINCIPAL_ID ? "Como posso ajudar?" : current?.name }}</h1>
        </div>
        <div v-else class="messages" role="log" aria-label="Mensagens">
          <article
            v-for="message in messages"
            :key="message.id"
            class="message"
            :class="message.role"
          >
            <template v-if="message.role === 'assistant'"
              ><Avatar
                class="message-avatar"
                :avatar="current?.avatar ?? 'ceramic'"
                :name="current?.name"
              />
              <div class="message-body">
                <div class="message-author">
                  {{ current?.name
                  }}<span v-if="message.status === 'streaming'">{{
                    stopping ? "Parando…" : "Trabalhando com você"
                  }}</span>
                </div>
                <div v-if="message.text" class="message-text">
                  {{ message.text }}
                </div>
                <div
                  v-for="activity in message.tools ?? []"
                  :key="activity.callId"
                  class="tool-activity"
                >
                  <div class="tool-activity-title">
                    <Icon
                      :name="activity.status === 'done' ? 'check' : 'cpu'"
                    /><strong>{{
                      toolNames[activity.name] ?? activity.name
                    }}</strong
                    ><small>{{
                      activity.status === "pending"
                        ? "Aguardando você"
                        : activity.status === "running"
                          ? "Executando…"
                          : activity.status === "done"
                            ? "Concluído"
                            : activity.status === "denied"
                              ? "Recusado"
                              : "Não concluído"
                    }}</small>
                  </div>
                  <template v-if="activity.name === 'save_answer'">
                    <p class="tool-arguments">{{ activity.args.path }}</p>
                    <pre v-if="activity.status === 'pending'" style="max-height: 220px; overflow: auto; white-space: pre-wrap">{{ activity.args.content }}</pre>
                  </template>
                  <p v-else-if="activity.name === 'delegate_agent' || activity.name === 'delegate_codex'" class="tool-arguments">
                    {{ activity.args.provider }} · {{ activity.args.agent || profiles.find(p => p.id === activity.args.agentId)?.name || "Agente" }} · {{ activity.args.task }}
                  </p>
                  <p v-else class="tool-arguments">
                    {{ Object.values(activity.args).join(" · ") }}
                  </p>
                  <p v-if="activity.status === 'pending' && activity.name === 'web_search' && !activity.args.destino" class="inline-note">
                    Envia a consulta acima ao Bing. Se necessário, consulta a Wikipédia em português.
                  </p>
                  <p v-if="activity.status==='pending' && activity.name==='delegate_agent'" class="inline-note">
                    A tarefa e as instruções do agente, incluindo skills, serão enviadas sem memória, histórico ou anexos.
                    <template v-if="activity.args.connection==='claude-code'">Confirme somente se o uso extra pago estiver desativado na assinatura Claude.</template>
                  </p>
                  <p v-if="activity.status === 'pending' && activity.name === 'delegate_codex'" class="inline-note">
                    O ChatGPT receberá a tarefa e as instruções do agente, incluindo skills, via Codex. Usa os limites da sua conta.
                  </p>
                  <div
                    v-if="activity.status === 'pending'"
                    class="approval-actions"
                  >
                    <button
                      class="primary-button"
                      @click="answerTool(activity.callId, true)"
                    >
                      {{activity.name==="open_application"?"Abrir aplicativo":"Permitir esta ação"}}</button
                    ><button
                      class="secondary-button"
                      @click="answerTool(activity.callId, false)"
                    >
                      Recusar
                    </button>
                  </div>
                  <details v-if="activity.output">
                    <summary>Ver resultado</summary>
                    <pre>{{ activity.output }}</pre>
                  </details>
                  <img
                    v-if="activity.screenshot"
                    class="tool-screenshot"
                    :src="activity.screenshot"
                    alt="Captura da tela atual"
                  />
                </div>
                <span
                  v-if="message.status === 'streaming'"
                  class="typing-cursor"
                  aria-label="Respondendo"
                ></span>
                <p v-if="message.status === 'cancelled'" class="message-note">
                  Resposta interrompida. Podemos continuar daqui.
                </p>
                <p
                  v-if="message.status === 'failed'"
                  class="message-note failure"
                >
                  A resposta não foi concluída.
                </p>
              </div></template
            >
            <div v-else class="user-bubble">
              <span class="sr-only">Você: </span>
              <div class="message-text">{{ message.text }}</div>
            </div>
          </article>
        </div>
      </section>
      <footer v-show="conversationOpen" class="composer-area">
        <div
          v-if="
            current &&
            engine !== 'mock' &&
            !['local', 'mock', ...apiConnections].includes(current.connection)
          "
          class="notice"
        >
          O perfil {{ current.connection }} / {{ current.model }} está salvo. A
          execução desta conexão ainda precisa da integração e autenticação.
          Nenhum modelo local será usado no lugar.
        </div>
        <div v-if="!desktop" class="notice">
          Abra o aplicativo desktop para acessar agentes, memória e ferramentas.
        </div>
        <p v-if="error || profileError || mediaError" class="error" role="alert">{{ error || profileError || mediaError }}</p>
        <p v-if="current?.connection === 'codex' && engine !== 'mock'" class="inline-note">
          ChatGPT via Codex · Envia esta mensagem e o perfil do agente. Usa os limites da sua conta. Sem anexos ou histórico.
        </p>
        <p v-else-if="current?.connection === 'claude-code'" class="inline-note">{{ cliStatus }}</p>
        <p v-else-if="current?.connection === 'nim'" class="inline-note">NVIDIA NIM · Use apenas texto público ou sintético. Confirme a cota da conta antes do envio.</p>
        <p v-else-if="activeApi && engine !== 'mock'" class="inline-note">
          Ao enviar, este turno e as instruções do agente vão para a API {{ current?.connection === 'openai-api' ? 'da OpenAI' : 'do Claude' }}. O uso pode ser cobrado.
        </p>
        <div v-if="current?.draft" class="notice">
          Revise as instruções e salve o perfil para ativar este agente.
          <button class="quiet-button" :disabled="!canNavigate" @click="editProfile(current)">Revisar perfil</button>
        </div>
        <form class="composer" @submit.prevent="canSend && submit()">
          <div v-if="mediaState === 'recording'" class="voice-row" @keydown.esc.prevent="cancelRecording">
            <button type="button" class="icon-button voice-cancel" aria-label="Descartar gravação" @click="cancelRecording"><Icon name="close"/></button>
            <span class="voice-time" aria-label="Tempo de gravação">{{ Math.floor(elapsed/60) }}:{{ String(elapsed%60).padStart(2,'0') }}</span>
            <span class="wave" aria-hidden="true"><i v-for="(level,index) in audioBars" :key="index" :style="{height: (3+level*0.31)+'px'}"></i></span>
            <button type="button" class="record-button recording voice-done" aria-label="Parar e transcrever" title="Parar e transcrever" @click="toggleRecording"><Icon name="check"/></button>
          </div>
          <div v-else-if="mediaState === 'transcribing'" class="voice-row" role="status"><span class="voice-spinner"></span>Transcrevendo no computador…</div>
          <div v-show="mediaState !== 'recording' && mediaState !== 'transcribing'" class="composer-body">
          <label for="message" class="sr-only"
            >Mensagem para {{ current?.name }}</label
          ><textarea
            id="message"
            ref="composer"
            v-model="draft"
            :disabled="!desktop || loading || mediaState === 'recording' || mediaState === 'transcribing'"
            :maxlength="engine === 'local' ? 4000 : 8000"
            rows="2"
            :placeholder="`Converse com ${current?.name ?? 'seu assistente'}…`"
            @keydown="keydown"
          ></textarea>
          <div v-if="attachment" class="composer-attachment">
            <Icon name="paperclip" /> {{ attachment.name }}
            <button type="button" class="icon-button" aria-label="Remover anexo" @click="attachment = undefined">
              <Icon name="close" />
            </button>
          </div>
          <div class="composer-bottom">
            <div class="composer-input-actions">
              <input ref="attachmentPicker" type="file" hidden accept=".txt,.md,.csv,.json,.log,.pdf,.png,.jpg,.jpeg" @change="attachFile" />
              <button class="icon-button attach-button" type="button" aria-label="Anexar arquivo ou foto" title="Anexar arquivo ou foto"
                :disabled="!desktop || !canNavigate || engine !== 'local' || current?.connection !== 'local'" @click="attachmentPicker?.click()">
                <Icon name="paperclip" />
              </button>
              <button class="icon-button record-button" type="button" aria-label="Gravar áudio" title="Gravar áudio"
                :disabled="!desktop || !canNavigate" @click="toggleRecording">
                <Icon name="mic" />
              </button>
              <span v-if="mediaState !== 'idle'" role="status">
                {{ { reading: "Lendo anexo…", starting: "Abrindo microfone…", recording: "Gravando…", transcribing: "Transcrevendo no computador…" }[mediaState] }}
              </span>
            </div>
            <button
              v-if="generating"
              class="stop-button"
              type="button"
              :disabled="stopping"
              @click="stop"
            >
              <span></span>{{ stopping ? "Parando" : "Parar" }}</button
            ><button
              v-else
              class="send-button"
              type="submit"
              :disabled="!canSend"
              aria-label="Enviar mensagem"
            >
              <Icon name="arrow" />
            </button>
          </div>
          </div>
        </form>
      </footer>

      <section v-if="settingsOpen && !profileOpen" class="settings-page" aria-labelledby="settings-title">
        <header class="page-header">
          <h1 id="settings-title">Configurações</h1>
          <button class="quiet-button" @click="settingsOpen = false">Voltar à conversa</button>
        </header>
        <div class="settings-list">
          <button class="nav-item edit-profile" :disabled="!current || !canNavigate" @click="editProfile(current)">
            <Icon name="users" /> Editar perfil de {{ current?.name }}
          </button>
          <button class="nav-item workflow-open" @click="workflow?.open()"><Icon name="link"/> Fluxos</button>
          <button class="nav-item memory-nav" @click="memoryDialog?.showModal()"><Icon name="brain" /> Memória</button>
          <button class="nav-item tools-nav" @click="toolsDialog?.showModal()"><Icon name="cpu" /> Verificar ferramentas</button>
          <details class="connection-settings atlas-folder">
            <summary class="nav-item"><Icon name="lock"/> Pasta do Atlas <Icon name="chevron"/></summary>
            <div>
              <p>Com Nemotron, o Atlas pode listar, localizar, ler, criar documentos vazios e renomear arquivos .txt, .md e .csv nesta pasta. Cada ação pede confirmação. O resultado fica no histórico local.</p>
              <p>Use uma pasta própria sem escrita para terceiros, dentro da sua pasta pessoal ou de /tmp. Exemplo de pedido no chat — “Liste a pasta autorizada”.</p>
              <label>Caminho absoluto <input class="folder-path" v-model="folderPath" :disabled="folderBusy" placeholder="/home/usuario/Documentos/Atlas"/></label>
              <button class="primary-button folder-grant" :disabled="folderBusy || !folderPath.trim()" @click="changeFolder(folderPath)">Autorizar pasta</button>
              <p class="folder-active" role="status">{{folderGranted || "Nenhuma pasta autorizada"}}</p>
              <button v-if="folderGranted" class="quiet-button folder-revoke" :disabled="folderBusy" @click="changeFolder('')">Revogar acesso</button>
              <p v-if="folderError" role="alert">{{ folderError }}</p>
            </div>
          </details>
          <details class="connection-settings" @toggle="connectionToggle">
            <summary class="nav-item"><Icon name="lock" /> Conexões e credenciais <Icon name="chevron" /></summary>
            <div>
              <p>Não cole chaves no chat. A chave NVIDIA fica no cofre do Linux.</p>
              <dl>
                <dt>ChatGPT · Codex</dt>
                <dd>{{codexStatus}} <button class="quiet-button" @click="checkCodex">Verificar</button></dd>
                <dt>Claude Code · assinatura</dt>
                <dd class="cli-status">{{ cliStatus }} <button class="quiet-button cli-check" :disabled="cliChecking" @click="checkClaudeCode">Verificar</button></dd>
                <dt>Anthropic API · cobrança separada</dt>
                <dd>{{ claudeModels.length ? "Modelos disponíveis na conversa" : claudeStatus }}<br><code>ORQUESTRA_ANTHROPIC_API_KEY</code></dd>
                <dt>OpenAI API</dt>
                <dd><code>ORQUESTRA_OPENAI_API_KEY</code></dd>
                <dt>NVIDIA NIM</dt>
                <dd class="nim-vault">
                  <span role="status" class="vault-status">{{ vaultBusy ? "Aguarde…" : vaultError || (vaultPresent ? "Chave salva no cofre" : nimAvailable ? "Chave disponível no ambiente" : "Chave não configurada") }}</span>
                  <div v-if="vaultPresent && !vaultError && !vaultBusy && !confirmRemoval" class="stored-key">
                    <span v-show="!showingKey" aria-hidden="true">••••••••</span>
                    <span ref="revealNode" class="vault-revealed" v-show="showingKey"></span>
                    <button type="button" class="icon-button vault-eye" :aria-label="showingKey ? 'Ocultar chave NVIDIA' : 'Mostrar chave NVIDIA por dez segundos'" :aria-pressed="showingKey" @click="toggleKey" @blur="conceal" @keydown.esc="conceal"><Icon :name="showingKey ? 'hidden' : 'eye'"/></button>
                    <span v-if="revealError">Não foi possível exibir a chave.</span>
                  </div>
                  <button v-if="vaultError" class="quiet-button vault-retry" @click="manageVault('check')">Tentar novamente</button>
                  <div class="vault-controls" v-else-if="!confirmRemoval">
                    <input ref="nimField" type="password" autocomplete="off" autocapitalize="none" :spellcheck="false" maxlength="1024"
                      aria-label="Chave NVIDIA NIM" placeholder="Cole a chave NVIDIA" :disabled="vaultBusy || vaultPresent===null"
                      @keydown.enter.prevent="manageVault('save')"/>
                    <button class="primary-button vault-save" :disabled="vaultBusy || vaultPresent===null" @click="manageVault('save')">{{ vaultPresent ? "Substituir" : "Salvar" }}</button>
                    <button v-if="vaultPresent" class="quiet-button vault-remove" :disabled="vaultBusy" @click="confirmRemoval=true">Remover</button>
                  </div>
                  <div v-else class="vault-controls">
                    <span>Remover a chave do cofre?</span>
                    <button class="quiet-button" @click="confirmRemoval=false">Cancelar</button>
                    <button class="quiet-button vault-confirm" @click="manageVault('remove')">Confirmar remoção</button>
                  </div>
                </dd>
              </dl>
              <p>O uso de APIs pode gerar cobranças separadas das assinaturas.</p>
            </div>
          </details>
          <button class="nav-item diagnostics-button" @click="engineDialog?.showModal()"><Icon name="cpu" /> Diagnóstico</button>
          <button class="nav-item theme-button" @click="toggleTheme">
            <Icon :name="dark ? 'sun' : 'moon'" /> {{ dark ? "Tema claro" : "Tema escuro" }}
          </button>
        </div>
      </section>

      <section v-if="profileOpen && editing" class="profile-page profile-sheet" aria-labelledby="profile-title">
        <header class="sheet-header">
          <span class="sheet-icon"><Icon name="users" /></span
          ><button
            class="icon-button"
            aria-label="Fechar perfil"
            @click="profileOpen = false"
          >
            <Icon name="close" />
          </button>
        </header>
        <h2 id="profile-title">{{ profiles.some((p) => p.id === editing?.id) ? "Personalizar perfil" : "Criar agente" }}</h2>
        <form class="profile-form" @submit.prevent="submitProfile">
          <label
            >Nome<input
              id="profile-name"
              v-model="editing.name"
              maxlength="40"
              required
              placeholder="Como ele vai se chamar?"
          /></label>
          <label v-if="editing.id !== PRINCIPAL_ID">
            Especialidade<input v-model="editing.specialty" maxlength="80" />
          </label>
          <label>
            Descrição<textarea v-model="editing.description" maxlength="600" rows="2" />
          </label>
          <div v-if="editing.id !== PRINCIPAL_ID" class="profile-columns">
            <label
              >Integração<select
                id="profile-connection"
                v-model="editing.connection"
                @change="if(editing.connection==='codex')checkCodex(); editing.model = editing.connection === 'nim' ? 'nvidia/nemotron-3.5-super-vl-120b-a12b' : editing.connection === 'claude-code' ? 'sonnet' : editing.connection === 'codex' ? 'auto' : editing.connection === 'local' ? 'orquestra-local' : ''"
              >
                <option value="local">Modelo local</option>
                <option v-if="nimAvailable||editing.connection==='nim'" value="nim">NVIDIA NIM · Nemotron</option>
                <option value="openai-api">OpenAI API · cobrança separada</option>
                <option value="claude-code">Claude Code · assinatura</option>
                <option value="claude-api">Anthropic API · cobrança separada</option>
                <option v-if="editing.connection === 'mock'" value="mock">Demonstração</option>
                <option v-if="editing.connection === 'claude'" value="claude">Claude (pendente)</option>
                <option value="codex">ChatGPT via Codex</option>
                <option v-if="editing.connection === 'opencode'" value="opencode">OpenCode (pendente)</option>
              </select></label
            ><label
              >Modelo<select v-if="editing.connection==='claude-code'" v-model="editing.model" id="profile-model">
                <option v-for="model in cliModels" :key="model" :value="model">{{model}}</option>
              </select><input v-else
                :readonly="editing.connection==='nim'"
                id="profile-model"
                :list="editing.connection === 'local' ? 'local-models' : undefined"
                v-model="editing.model"
                maxlength="200"
                placeholder="Nome ou identificador do modelo"
            /></label>
          </div>
          <p v-if="editing.connection==='claude-code'" class="inline-note">{{cliStatus}}</p>
          <p v-if="editing.connection==='codex'" class="inline-note">{{codexStatus}}</p>
          <datalist id="local-models">
            <option v-for="model in localModels" :key="model" :value="model" />
          </datalist>
          <p v-if="!['local', 'mock', ...apiConnections].includes(editing.connection)" class="inline-note">
            Esta integração aguarda autenticação e suporte no aplicativo.
          </p>
          <label
            >Instruções<textarea
              id="profile-instructions"
              v-model="editing.instructions"
              rows="3"
              maxlength="8000"
              placeholder="Especialidade, jeito de trabalhar e o que deve priorizar."
            ></textarea>
          </label>
          <details v-if="editing.id!==PRINCIPAL_ID" class="skill-picker">
            <summary>Skills locais · {{editing.skillIds.filter(id=>localSkills.some(s=>s[0]===id)).length + (editing.customSkill?.trim()?1:0)}}</summary>
            <label v-for="[id,name,body] in localSkills" :key="id">
              <input type="checkbox" :value="id" v-model="editing.skillIds"/>
              <span><strong>{{name}}</strong><small>{{body}}</small></span>
            </label>
            <label v-for="id in editing.skillIds.filter(id=>!localSkills.some(s=>s[0]===id))" :key="id">
              <input type="checkbox" :value="id" v-model="editing.skillIds"/><span>{{id}} · indisponível</span>
            </label>
            <label for="custom-skill">Skill personalizada</label>
            <textarea id="custom-skill" v-model="editing.customSkill" rows="3" maxlength="2000" placeholder="Descreva uma rotina de trabalho para este agente."></textarea>
            <p class="inline-note">As skills entram nas instruções enviadas ao provedor escolhido. Use apenas texto sem segredos. Não concedem permissões.</p>
          </details>
          <fieldset class="avatar-fieldset">
            <legend>Aparência</legend>
            <div class="avatar-catalog">
              <button
                v-for="choice in avatarChoices"
                :key="choice.id"
                type="button"
                :class="{ chosen: editing.avatar === choice.id }"
                :aria-label="`Personagem ${choice.name}`"
                @click="editing.avatar = choice.id"
              >
                <Avatar :avatar="choice.id" /><span>{{ choice.name }}</span>
              </button>
            </div>
            <label class="upload-avatar"
              >Ou usar uma imagem própria<input
                type="file"
                accept="image/png,image/jpeg,image/webp"
                @change="customAvatar"
            /></label>
          </fieldset>
          <p v-if="profileError" class="error" role="alert">
            {{ profileError }}
          </p>
          <button
            class="primary-button save-profile"
            :disabled="profileWorking || !editing.name.trim()"
          >
            {{ profileWorking ? "Guardando…" : editing.draft ? "Salvar e ativar" : "Salvar perfil"
            }}<Icon name="check" />
          </button>
        </form>
      </section>
    </main>

    <dialog ref="memoryDialog" class="sheet memory-sheet">
      <header class="sheet-header">
        <span class="sheet-icon"><Icon name="brain" /></span
        ><button
          class="icon-button"
          aria-label="Fechar memória"
          @click="memoryDialog?.close()"
        >
          <Icon name="close" />
        </button>
      </header>
      <p class="eyebrow">MEMÓRIA DE {{ current?.name }}</p>
      <h2>O que continua aqui.</h2>
      <p class="sheet-description">
        Cada agente tem sua própria memória. Personalizar o nome, personagem ou
        conexão não apaga sua história.
      </p>
      <form class="memory-form" @submit.prevent="saveMemory">
        <label for="memory-content">O que este agente deve lembrar?</label
        ><textarea
          id="memory-content"
          v-model="memoryDraft"
          maxlength="2000"
          rows="3"
          placeholder="Preferências, contexto e coisas importantes…"
        ></textarea
        ><button
          class="primary-button"
          :disabled="!desktop || !memoryDraft.trim() || memoryWorking"
        >
          {{ memoryWorking ? "Guardando…" : "Guardar lembrança"
          }}<Icon name="plus" />
        </button>
      </form>
      <p v-if="memoryError" class="error" role="alert">{{ memoryError }}</p>
      <div class="memory-list">
        <p class="section-label">
          {{ memories.length }} LEMBRANÇA(S) GUARDADA(S)
        </p>
        <div v-if="!memories.length" class="memory-empty">
          <Icon name="book" />
          <p>Você escolhe o que fica com este agente.</p>
        </div>
        <article v-for="note in memories" :key="note.id" class="memory-note">
          <Icon name="spark" />
          <p>{{ note.content }}</p>
          <button
            class="icon-button"
            :disabled="memoryWorking"
            :aria-label="`Apagar lembrança: ${note.content}`"
            @click="deleteMemory(note.id)"
          >
            <Icon name="trash" />
          </button>
        </article>
      </div>
      <div class="memory-index">
        <span class="engine-dot" :class="{ local: embedding.available }"></span
        ><span>{{
          embedding.available
            ? `Busca semântica local · ${embedding.indexed} itens indexados`
            : "Busca textual local · encoder não iniciado"
        }}</span
        ><button
          class="icon-button"
          :disabled="indexing || !embedding.available"
          aria-label="Atualizar índice semântico"
          @click="indexMemory"
        >
          <Icon name="refresh" />
        </button>
      </div>
      <div class="privacy-note">
        <Icon name="lock" />
        <p>
          Salva neste Linux e fora do Git.<br />As memórias não são
          compartilhadas entre agentes.
        </p>
      </div>
    </dialog>

    <dialog ref="engineDialog" class="sheet engine-sheet">
      <header class="sheet-header">
        <span class="sheet-icon"><Icon name="cpu" /></span
        ><button
          class="icon-button"
          aria-label="Fechar execução"
          @click="engineDialog?.close()"
        >
          <Icon name="close" />
        </button>
      </header>
      <p class="eyebrow">EXECUÇÃO DE {{ current?.name }}</p>
      <h2>O motor muda.<br />A identidade fica.</h2>
      <p class="sheet-description">
        {{
          selectedId === PRINCIPAL_ID
            ? "O assistente principal usa somente IAs gratuitas, com prioridade local."
            : "A conexão e o modelo são definidos no perfil deste agente."
        }}
      </p>
      <button
        class="engine-option"
        :class="{ chosen: engine === 'local' }"
        :disabled="!localAvailable || busy || current?.connection !== 'local'"
        @click="selectEngine('local')"
      >
        <Icon name="cpu" /><span
          ><strong>Modelo local</strong
          ><small>{{
            localAvailable ? current?.model : "Servidor local não iniciado"
          }}</small></span
        ><Icon v-if="engine === 'local'" name="check" /></button
      ><button
        class="engine-option"
        :class="{ chosen: engine === 'mock' }"
        :disabled="busy"
        @click="selectEngine('mock')"
      >
        <Icon name="spark" /><span
          ><strong>Demonstração</strong
          ><small>Resposta simulada, sem executar ferramentas</small></span
        ><Icon v-if="engine === 'mock'" name="check" /></button
      ><button class="refresh-local" :disabled="probing" @click="probeLocal">
        <Icon name="refresh" />{{
          probing ? "Verificando…" : "Verificar modelo local"
        }}</button
      ><button
        class="secondary-button full-width"
        :disabled="busy || !current"
        @click="
          engineDialog?.close();
          editProfile(current);
        "
      >
        Configurar perfil e modelo
      </button>
      <p class="technical-note">
        APIs gratuitas de reserva e autenticação de conexões externas ainda não
        estão configuradas.
      </p>
    </dialog>

    <dialog ref="toolsDialog" class="sheet tools-sheet">
      <header class="sheet-header">
        <span class="sheet-icon"><Icon name="cpu" /></span
        ><button
          class="icon-button"
          aria-label="Fechar ferramentas"
          @click="toolsDialog?.close()"
        >
          <Icon name="close" />
        </button>
      </header>
      <p class="eyebrow">FERRAMENTAS DE {{ current?.name }}</p>
      <h2>Um pouco além da conversa.</h2>
      <p class="sheet-description">
        Você pode testar as ferramentas liberadas neste perfil. O modelo também
        pode solicitá-las durante a conversa.
      </p>
      <form class="profile-form" @submit.prevent="executeTool">
        <label
          >Ferramenta<select
            v-model="tool"
            @change="
              toolOutput = '';
              toolImage = '';
              toolInput = '';
            "
          >
            <option
              v-for="(label, name) in toolNames"
              v-show="!['create_file','rename_file','find_file','claude_code_prompt','nim_prompt','save_answer', 'delegate_codex', 'atlas_reader', 'desktop_windows', 'delegate_agent', 'create_agent', 'agent_activity'].includes(name)"
              :key="name"
              :value="name"
            >
              {{ label }}
            </option>
          </select></label
        ><label v-if="!['list_applications', 'capture_screen'].includes(tool)"
          >Entrada<input
            id="tool-input"
            v-model="toolInput"
            :placeholder="toolPlaceholder"
        /></label>
        <p v-if="!toolAllowed" class="inline-note">
          Esta ferramenta está desativada no perfil. Você pode liberá-la em
          Personalizar.
        </p>
        <p
          v-if="['open_application', 'capture_screen', 'web_search', 'read_webpage'].includes(tool)"
          class="inline-note"
        >
          Ao executar este teste, você autoriza esta ação no seu computador.
        </p>
        <button
          class="primary-button execute-tool"
          :disabled="
            !toolAllowed ||
            toolWorking ||
            (!['list_applications', 'capture_screen'].includes(tool) &&
              !toolInput.trim())
          "
        >
          {{ toolWorking ? "Executando…" : "Executar ferramenta"
          }}<Icon name="arrow" />
        </button>
      </form>
      <pre v-if="toolOutput" class="manual-tool-output">{{ toolOutput }}</pre>
      <img
        v-if="toolImage"
        class="tool-screenshot"
        :src="toolImage"
        alt="Captura da tela atual"
      />
    </dialog>
  </div>
</template>
