<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { computed, ref } from "vue";
import { PRINCIPAL_ID } from "./domain";
import { useSharedChat } from "./chat";
import Icon from "./Icon.vue";
defineEmits<{ edit: [] }>();
const {
  selectedId, current, memories, busy, memoryError, memoryWorking, desktop, engine, localAvailable, probing, embedding,
  indexing, probeLocal, chooseEngine, addMemory, deleteMemory, indexMemory,
} = useSharedChat();
const memoryDialog = ref<HTMLDialogElement>(), engineDialog = ref<HTMLDialogElement>(), toolsDialog = ref<HTMLDialogElement>();
defineExpose({
  memory: () => memoryDialog.value?.showModal(),
  engine: () => engineDialog.value?.showModal(),
  tools: () => toolsDialog.value?.showModal(),
});
const memoryDraft = ref("");
const toolNames = {
  list_directory: "Listar uma pasta",
  read_file: "Ler um arquivo",
  web_search: "Pesquisar na internet",
  read_webpage: "Ler uma página",
  list_applications: "Listar aplicativos",
  open_application: "Abrir aplicativo",
  capture_screen: "Capturar a tela",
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
</script>
<template>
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
      <h2>Memória de {{ current?.name }}</h2>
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
      <h2>Execução de {{ current?.name }}</h2>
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
        $emit('edit');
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
      <h2>Ferramentas de {{ current?.name }}</h2>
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
          <option v-for="(label, name) in toolNames" :key="name" :value="name">{{ label }}</option>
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
</template>
