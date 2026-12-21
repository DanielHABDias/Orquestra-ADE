<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useChat } from "./chat";
import { PRINCIPAL_ID, avatarChoices, type AgentProfile } from "./domain";
import Avatar from "./Avatar.vue";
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
  profileOptions = ref<HTMLDetailsElement>(),
  toolsDialog = ref<HTMLDialogElement>();
const editing = ref<AgentProfile | null>(null),
  folderDraft = ref(""),
  skillDraft = ref("");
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
const canSend = computed(
  () =>
    desktop &&
    (!!draft.value.trim() || !!attachment.value) &&
    canNavigate.value &&
    (!attachment.value || engine.value === "local") &&
    !!current.value &&
    (engine.value === "mock" || current.value.connection === "local") &&
    draft.value.length <= (engine.value === "local" ? 4000 : 8000),
);
const toolNames: Record<string, string> = {
  list_directory: "Listar uma pasta",
  read_file: "Ler um arquivo",
  web_search: "Pesquisar na internet",
  read_webpage: "Ler uma página",
  list_applications: "Listar aplicativos",
  open_application: "Abrir aplicativo",
  capture_screen: "Capturar a tela",
  delegate_agent: "Delegar a um agente",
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

async function toggleRecording() {
  mediaError.value = "";
  if (mediaState.value === "recording") {
    clearTimeout(captureTimer);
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
      captureTimer = setTimeout(() => void toggleRecording(), 60_000);
    } catch (cause) {
      mediaError.value = String(cause);
      mediaState.value = "idle";
    }
  }
}

async function cancelRecording() {
  clearTimeout(captureTimer);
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

function showSettings() {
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
        avatar: "puff",
        instructions: "",
        connection: "local",
        model: localModels.value[0] ?? "orquestra-local",
        permissions: {
          files: false,
          internet: true,
          applications: true,
          screen: false,
          folders: [],
        },
        skillIds: [],
      };
  folderDraft.value = editing.value!.permissions.folders.join("\n");
  skillDraft.value = editing.value!.skillIds.join(", ");
  profileOpen.value = true;
  await nextTick();
  if (profileOptions.value) profileOptions.value.open = false;
  const input = document.getElementById(
    "profile-name",
  ) as HTMLInputElement | null;
  input?.focus();
  input?.select();
}
async function changeModel(event: Event) {
  const select = event.target as HTMLSelectElement;
  const profile = current.value;
  if (!profile || profile.id === PRINCIPAL_ID || profile.connection !== "local") return;
  const model = select.value;
  if (!localModels.value.includes(model) || model === profile.model) return;
  if (!(await saveProfile({ ...profile, model }))) select.value = profile.model;
}
async function submitProfile() {
  if (!editing.value) return;
  editing.value.name = editing.value.name.trim();
  editing.value.specialty = editing.value.specialty.trim();
  editing.value.description = editing.value.description.trim();
  editing.value.permissions.folders = folderDraft.value
    .split("\n")
    .map((p) => p.trim())
    .filter(Boolean);
  editing.value.skillIds = skillDraft.value
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
  const previousId = selectedId.value;
  if (await saveProfile(editing.value)) {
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
                    <small v-if="agent.specialty">{{ agent.specialty }}</small>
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
                <button class="nav-item" :disabled="!canNavigate" @click="editProfile(agent)">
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
    <main class="main">
      <header v-if="conversationOpen" class="topbar">
        <span class="conversation-identity">
          <Avatar v-if="current" :avatar="current.avatar" aria-hidden="true" />
          <span class="topbar-title">{{ current?.name ?? "Atlas" }}</span>
        </span>
        <div class="conversation-actions">
          <select
            v-if="current && selectedId !== PRINCIPAL_ID && current.connection === 'local'"
            class="agent-model"
            aria-label="Modelo do agente"
            :value="current.model"
            :disabled="busy || profileWorking || mediaState !== 'idle' || !localModels.some((model) => model !== current?.model)"
            @change="changeModel"
          >
            <option v-if="!localModels.includes(current.model)" :value="current.model">{{ current.model }}</option>
            <option v-for="model in localModels" :key="model" :value="model">{{ model }}</option>
          </select>

        </div>
      </header>
      <section v-if="agentsOpen && !profileOpen" class="agent-directory" aria-labelledby="agents-title">
        <header>
          <h1 id="agents-title">Agentes</h1>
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
                  <p class="tool-arguments">
                    {{ Object.values(activity.args).join(" · ") }}
                  </p>
                  <div
                    v-if="activity.status === 'pending'"
                    class="approval-actions"
                  >
                    <button
                      class="primary-button"
                      @click="answerTool(activity.callId, true)"
                    >
                      Permitir esta ação</button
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
            !['local', 'mock'].includes(current.connection)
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
        <form class="composer" @submit.prevent="canSend && submit()">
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
              <button class="icon-button record-button" type="button"
                :aria-label="mediaState === 'recording' ? 'Parar e transcrever' : 'Gravar áudio'"
                :title="mediaState === 'recording' ? 'Parar e transcrever' : 'Gravar áudio'"
                :class="{ recording: mediaState === 'recording' }"
                :disabled="!desktop || (!canNavigate && mediaState !== 'recording')" @click="toggleRecording">
                <Icon :name="mediaState === 'recording' ? 'square' : 'mic'" />
              </button>
              <button v-if="mediaState === 'recording'" class="quiet-button" type="button" @click="cancelRecording">Descartar gravação</button>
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
        </form>
      </footer>

      <section v-if="settingsOpen && !profileOpen" class="settings-page" aria-labelledby="settings-title">
        <header class="page-header">
          <h1 id="settings-title">Configurações</h1>
          <button class="quiet-button" @click="settingsOpen = false">Voltar à conversa</button>
        </header>
        <div class="settings-list">
          <button class="nav-item edit-profile" :disabled="!current || !canNavigate" @click="editProfile(current)">
            <Icon name="users" /> Perfil e permissões de {{ current?.name }}
          </button>
          <button class="nav-item memory-nav" @click="memoryDialog?.showModal()"><Icon name="brain" /> Memória</button>
          <button class="nav-item tools-nav" @click="toolsDialog?.showModal()"><Icon name="cpu" /> Verificar ferramentas</button>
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
              >
                <option value="local">Modelo local</option>
                <option v-if="editing.connection === 'mock'" value="mock">Demonstração</option>
                <option v-if="editing.connection === 'claude'" value="claude">Claude (pendente)</option>
                <option v-if="editing.connection === 'codex'" value="codex">Codex (pendente)</option>
                <option v-if="editing.connection === 'opencode'" value="opencode">OpenCode (pendente)</option>
              </select></label
            ><label
              >Modelo<input
                id="profile-model"
                :list="editing.connection === 'local' ? 'local-models' : undefined"
                v-model="editing.model"
                maxlength="200"
                placeholder="Nome ou identificador do modelo"
            /></label>
          </div>
          <datalist id="local-models">
            <option v-for="model in localModels" :key="model" :value="model" />
          </datalist>
          <p v-if="!['local', 'mock'].includes(editing.connection)" class="inline-note">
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
          <label
            >Skills deste agente<input
              v-model="skillDraft"
              placeholder="Identificadores separados por vírgula"
          /></label>
          <p class="inline-note">
            O vínculo das skills fica salvo no perfil; o carregamento das
            instruções ainda está pendente.
          </p>
          <details ref="profileOptions" class="profile-options">
            <summary>Aparência e permissões</summary>
            <fieldset class="avatar-fieldset">
              <legend>Escolha o personagem</legend>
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
            <fieldset class="permissions-fieldset">
              <legend>O que ele pode acessar</legend>
              <label
                ><input v-model="editing.permissions.files" type="checkbox" />Ler
                arquivos e listar pastas autorizadas</label
              ><textarea
                v-if="editing.permissions.files"
                id="profile-folders"
                v-model="folderDraft"
                rows="2"
                placeholder="Pastas permitidas, uma por linha. Ex.: /home/seu-usuario/Documentos"
              ></textarea
              ><label
                ><input
                  v-model="editing.permissions.internet"
                  type="checkbox"
                />Pesquisar e ler páginas da internet</label
              ><label
                ><input
                  v-model="editing.permissions.applications"
                  type="checkbox"
                />Listar e abrir aplicativos</label
              ><label
                ><input
                  v-model="editing.permissions.screen"
                  type="checkbox"
                />Capturar a tela atual</label
              >
              <p>
                Abrir aplicativos e capturar a tela exige sua confirmação quando a
                IA solicitar. Este modelo de texto ainda não interpreta imagens
                nem controla cliques e teclado.
              </p>
            </fieldset>
          </details>
          <p v-if="profileError" class="error" role="alert">
            {{ profileError }}
          </p>
          <button
            class="primary-button save-profile"
            :disabled="profileWorking || !editing.name.trim()"
          >
            {{ profileWorking ? "Guardando…" : "Salvar perfil"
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
              v-show="name !== 'delegate_agent'"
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
          v-if="['open_application', 'capture_screen'].includes(tool)"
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
