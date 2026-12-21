<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useChat } from "./chat";
import { PRINCIPAL_ID, avatarChoices, type AgentProfile } from "./domain";
import Avatar from "./Avatar.vue";
import Icon from "./Icon.vue";
import logo from "./assets/orquestra-logo.png";
const {
  profiles,
  selectedId,
  current,
  messages,
  memories,
  generating,
  busy,
  saving,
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
  profileDialog = ref<HTMLDialogElement>(),
  toolsDialog = ref<HTMLDialogElement>();
const editing = ref<AgentProfile | null>(null),
  folderDraft = ref(""),
  skillDraft = ref("");
const collapsed = ref(false),
  dark = ref(localStorage.getItem("orquestra-theme") === "dark"),
  follow = ref(true);
const mainProfile = computed(() =>
  profiles.value.find((a) => a.id === PRINCIPAL_ID),
);
const agents = computed(() =>
  profiles.value.filter((a) => a.id !== PRINCIPAL_ID),
);
const hasMessages = computed(() => messages.value.length > 0);
const canSend = computed(
  () =>
    desktop &&
    !!draft.value.trim() &&
    !busy.value &&
    !!current.value &&
    (engine.value === "mock" || current.value.connection === "local") &&
    draft.value.length <= (engine.value === "local" ? 4000 : 8000),
);
const engineLabel = computed(() =>
  engine.value === "mock"
    ? "Demonstração"
    : current.value?.connection === "local"
      ? "Modelo local"
      : (current.value?.connection ?? "Modelo local"),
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
async function submit(text = draft.value) {
  if (
    !text.trim() ||
    busy.value ||
    !desktop ||
    text.length > (engine.value === "local" ? 4000 : 8000)
  )
    return;
  follow.value = true;
  draft.value = "";
  await send(text);
  await nextTick();
  composer.value?.focus();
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
  follow.value = true;
  draft.value = "";
  await selectAgent(id);
}
async function editProfile(profile?: AgentProfile) {
  if (busy.value) return;
  profileError.value = "";
  editing.value = profile
    ? JSON.parse(JSON.stringify(profile))
    : {
        id: crypto.randomUUID(),
        name: "",
        avatar: "puff",
        instructions: "",
        connection: "local",
        model: "orquestra-local",
        permissions: {
          files: false,
          internet: false,
          applications: false,
          screen: false,
          folders: [],
        },
        skillIds: [],
      };
  folderDraft.value = editing.value!.permissions.folders.join("\n");
  skillDraft.value = editing.value!.skillIds.join(", ");
  await nextTick();
  profileDialog.value?.showModal();
  const input = document.getElementById(
    "profile-name",
  ) as HTMLInputElement | null;
  input?.focus();
  input?.select();
}
async function submitProfile() {
  if (!editing.value) return;
  editing.value.name = editing.value.name.trim();
  editing.value.permissions.folders = folderDraft.value
    .split("\n")
    .map((p) => p.trim())
    .filter(Boolean);
  editing.value.skillIds = skillDraft.value
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
  if (await saveProfile(editing.value)) profileDialog.value?.close();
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
  <div class="workspace" :class="{ 'sidebar-collapsed': collapsed, dark }">
    <aside class="sidebar" aria-label="Navegação por agentes">
      <div class="sidebar-brand">
        <img class="app-logo" :src="logo" alt="Orquestra ADE" /><span
          class="brand-name"
          >orquestra<span>ADE</span></span
        ><button
          class="icon-button collapse-button"
          aria-label="Recolher barra lateral"
          @click="collapsed = true"
        >
          <Icon name="panel" />
        </button>
      </div>
      <button
        class="new-chat new-agent"
        :disabled="busy || !desktop"
        @click="editProfile()"
      >
        <Icon name="plus" /><span>Criar agente</span><kbd>↗</kbd>
      </button>
      <div class="section-label principal-label">SEU ASSISTENTE</div>
      <button
        v-if="mainProfile"
        class="assistant-card principal-card"
        :class="{ selected: selectedId === PRINCIPAL_ID }"
        :disabled="busy"
        @click="chooseAgent(PRINCIPAL_ID)"
      >
        <Avatar :avatar="mainProfile.avatar" :name="mainProfile.name" /><span
          ><strong>{{ mainProfile.name }}</strong
          ><small>Assistente principal · gratuito</small></span
        ><Icon v-if="selectedId === PRINCIPAL_ID" name="check" />
      </button>
      <div class="agent-section">
        <div class="section-label">
          SEUS AGENTES <span>{{ agents.length }}</span>
        </div>
        <div v-if="!agents.length" class="history-empty">
          Um personagem para cada tarefa.<br />Crie o primeiro do seu time.
        </div>
        <button
          v-for="agent in agents"
          :key="agent.id"
          class="agent-card"
          :class="{ selected: selectedId === agent.id }"
          :disabled="busy"
          @click="chooseAgent(agent.id)"
        >
          <Avatar :avatar="agent.avatar" :name="agent.name" /><span
            ><strong>{{ agent.name }}</strong
            ><small
              >{{ agent.connection === "local" ? "Local" : agent.connection }} ·
              {{ agent.model }}</small
            ></span
          >
        </button>
      </div>
      <nav class="navigation agent-navigation">
        <button class="nav-item memory-nav" @click="memoryDialog?.showModal()">
          <Icon name="brain" /><span
            >Memória de {{ current?.name ?? "seu assistente" }}</span
          ><small>{{ memories.length }}</small></button
        ><button class="nav-item tools-nav" @click="toolsDialog?.showModal()">
          <Icon name="cpu" /><span>Ferramentas</span></button
        ><button
          class="nav-item profile-nav"
          :disabled="busy || !current"
          @click="editProfile(current)"
        >
          <Icon name="users" /><span
            >Personalizar
            {{ selectedId === PRINCIPAL_ID ? "assistente" : "agente" }}</span
          >
        </button>
      </nav>
      <div class="sidebar-footer">
        <button class="runtime-card" @click="engineDialog?.showModal()">
          <span class="runtime-icon"><Icon name="cpu" /></span
          ><span
            ><strong>{{
              engine === "mock"
                ? "Demonstração"
                : current?.connection === "local"
                  ? "Inteligência no seu computador"
                  : "Conexão do agente"
            }}</strong
            ><small>{{ engineLabel }} · memória independente</small></span
          ><Icon name="chevron" />
        </button>
        <div class="footer-meta">
          <span><Icon name="lock" /> A sua experiência, só sua</span
          ><button
            class="icon-button theme-button"
            :aria-label="dark ? 'Usar tema claro' : 'Usar tema escuro'"
            @click="toggleTheme"
          >
            <Icon :name="dark ? 'sun' : 'moon'" />
          </button>
        </div>
      </div>
    </aside>
    <main class="main">
      <header class="topbar">
        <div class="topbar-left">
          <button
            v-if="collapsed"
            class="icon-button"
            aria-label="Expandir barra lateral"
            @click="collapsed = false"
          >
            <Icon name="panel" /></button
          ><span class="topbar-title">{{
            current?.name ?? "Orquestra ADE"
          }}</span
          ><span class="topbar-subtitle">{{
            selectedId === PRINCIPAL_ID
              ? "Seu assistente. A mesma memória."
              : "Um agente. Uma especialidade."
          }}</span>
        </div>
        <div class="topbar-actions">
          <button class="memory-shortcut" @click="memoryDialog?.showModal()">
            <Icon name="brain" /><span>{{
              embedding.available ? "Memória semântica" : "Memória local"
            }}</span
            ><i></i></button
          ><button
            class="icon-button edit-profile"
            :disabled="busy || !current"
            aria-label="Personalizar perfil"
            @click="editProfile(current)"
          >
            <Icon name="users" />
          </button>
        </div>
      </header>
      <section
        ref="thread"
        class="thread"
        :class="{ 'thread-empty': !hasMessages }"
        aria-label="Conversa contínua do agente"
        :aria-busy="generating"
        @scroll="onScroll"
      >
        <div v-if="!hasMessages" class="welcome">
          <div class="companion-stage">
            <span class="companion-glow"></span
            ><Avatar
              class="hero-companion"
              :avatar="current?.avatar ?? 'ceramic'"
              :name="current?.name"
            /><span class="companion-label"
              ><i></i> Oi, eu sou {{ current?.name ?? "seu assistente" }}.</span
            >
          </div>
          <h1>
            {{
              selectedId === PRINCIPAL_ID
                ? "O que vamos fazer hoje?"
                : "Um novo talento no seu time."
            }}
          </h1>
          <p>
            {{
              selectedId === PRINCIPAL_ID
                ? "Suas ideias, seus agentes."
                : "Um espaço contínuo para este agente."
            }}<br />Você escolhe o caminho. A memória acompanha.
          </p>
          <div class="welcome-memory">
            <Icon name="brain" /><span>{{
              memories.length
                ? `${memories.length} lembrança(s) comigo.`
                : "Sem recomeçar do zero a cada conversa."
            }}</span>
          </div>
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
      <footer class="composer-area">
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
        <p v-if="error" class="error" role="alert">{{ error }}</p>
        <form class="composer" @submit.prevent="canSend && submit()">
          <label for="message" class="sr-only"
            >Mensagem para {{ current?.name }}</label
          ><textarea
            id="message"
            ref="composer"
            v-model="draft"
            :disabled="!desktop || loading"
            :maxlength="engine === 'local' ? 4000 : 8000"
            rows="2"
            :placeholder="`Converse com ${current?.name ?? 'seu assistente'}. O próximo passo começa aqui…`"
            @keydown="keydown"
          ></textarea>
          <div class="composer-bottom">
            <div class="composer-tools">
              <button
                class="icon-button"
                type="button"
                aria-label="Ver lembranças"
                @click="memoryDialog?.showModal()"
              >
                <Icon name="brain" /></button
              ><button
                class="icon-button"
                type="button"
                aria-label="Abrir ferramentas"
                @click="toolsDialog?.showModal()"
              >
                <Icon name="cpu" /></button
              ><span class="tool-divider"></span
              ><button
                class="engine-pill"
                type="button"
                :disabled="busy"
                @click="engineDialog?.showModal()"
              >
                <span
                  class="engine-dot"
                  :class="{ local: engine === 'local' && localAvailable }"
                ></span
                >{{ engineLabel }}<Icon name="chevron" />
              </button>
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
        <div v-if="!hasMessages" class="suggestions">
          <button
            :disabled="!desktop || busy"
            @click="
              submit('Quais são suas ferramentas e como você pode me ajudar?')
            "
          >
            <Icon name="spark" />O que podemos fazer?</button
          ><button
            :disabled="!desktop || busy"
            @click="submit('O que você lembra sobre mim e meus projetos?')"
          >
            <Icon name="brain" />O que você lembra de mim?
          </button>
        </div>
        <p class="composer-hint">
          <span
            ><Icon name="lock" />{{
              saving
                ? "Guardando este turno…"
                : `${current?.name ?? "Assistente"} tem sua própria memória.`
            }}</span
          ><span>Enter para enviar · Shift + Enter para nova linha</span>
        </p>
      </footer>
    </main>

    <dialog ref="profileDialog" class="sheet profile-sheet">
      <template v-if="editing"
        ><header class="sheet-header">
          <span class="sheet-icon"><Icon name="users" /></span
          ><button
            class="icon-button"
            aria-label="Fechar perfil"
            @click="profileDialog?.close()"
          >
            <Icon name="close" />
          </button>
        </header>
        <p class="eyebrow">
          {{
            editing.id === PRINCIPAL_ID
              ? "SEU ASSISTENTE PRINCIPAL"
              : profiles.some((p) => p.id === editing?.id)
                ? "PERSONALIZAR AGENTE"
                : "UM NOVO AGENTE"
          }}
        </p>
        <h2>Uma identidade própria.</h2>
        <form class="profile-form" @submit.prevent="submitProfile">
          <div class="profile-preview">
            <Avatar :avatar="editing.avatar" :name="editing.name" />
            <div>
              <strong>{{ editing.name || "Seu novo agente" }}</strong>
              <p>
                O nome e o personagem mudam.<br />A memória continua com ele.
              </p>
            </div>
          </div>
          <label
            >Nome<input
              id="profile-name"
              v-model="editing.name"
              maxlength="40"
              required
              placeholder="Como ele vai se chamar?"
          /></label>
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
          <label
            >Instruções<textarea
              id="profile-instructions"
              v-model="editing.instructions"
              rows="3"
              maxlength="8000"
              placeholder="Especialidade, jeito de trabalhar e o que deve priorizar."
            ></textarea>
          </label>
          <div class="profile-columns">
            <label
              >Conexão<select
                id="profile-connection"
                v-model="editing.connection"
              >
                <option value="local">Modelo local</option>
                <option value="mock">Demonstração</option>
                <template v-if="editing.id !== PRINCIPAL_ID"
                  ><option value="claude">Claude</option>
                  <option value="codex">Codex</option>
                  <option value="opencode">OpenCode</option></template
                >
              </select></label
            ><label
              >Modelo<input
                id="profile-model"
                v-model="editing.model"
                maxlength="200"
                placeholder="Nome ou identificador do modelo"
            /></label>
          </div>
          <p
            v-if="!['local', 'mock'].includes(editing.connection)"
            class="inline-note"
          >
            A configuração ficará salva. A execução desta conexão ainda precisa
            da integração e autenticação; nenhum outro modelo será usado no
            lugar.
          </p>
          <p v-if="editing.id === PRINCIPAL_ID" class="inline-note">
            Seu assistente principal usa somente IAs gratuitas. A prioridade é o
            modelo local.
          </p>
          <label
            >Skills deste agente<input
              v-model="skillDraft"
              placeholder="Identificadores separados por vírgula"
          /></label>
          <p class="inline-note">
            O vínculo das skills fica salvo no perfil; o carregamento das
            instruções ainda está pendente.
          </p>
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
          <p v-if="profileError" class="error" role="alert">
            {{ profileError }}
          </p>
          <button
            class="primary-button save-profile"
            :disabled="profileWorking || !editing.name.trim()"
          >
            {{ profileWorking ? "Guardando…" : "Salvar perfil"
            }}<Icon name="check" />
          </button></form
      ></template>
    </dialog>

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
