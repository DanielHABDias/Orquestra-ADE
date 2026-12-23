<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { computed, nextTick, onMounted, ref } from "vue";
import { avatarChoices, PRINCIPAL_ID, worksInFolder, type AgentProfile, type Skill } from "./domain";
import { checkCodex, cliModels, cliName, cliReady, cliSigningIn, cliStatus, signInClaude, codexStatus, NIM_MODEL, nimAvailable, remoteConnections } from "./connections";
import { useSharedChat } from "./chat";
import Avatar from "./Avatar.vue";
import Icon from "./Icon.vue";
const props = defineProps<{ profile: AgentProfile }>();
const emit = defineEmits<{ close: []; saved: []; duplicate: [AgentProfile] }>();
const { profiles, localModels, profileWorking, profileError, saveProfile, deleteProfile, desktop } = useSharedChat();
const editing = ref<AgentProfile>(JSON.parse(JSON.stringify(props.profile)));
const exists = computed(() => profiles.value.some((p) => p.id === editing.value.id));
const principal = computed(() => editing.value.id === PRINCIPAL_ID);
const skills = ref<Skill[]>([]);
const file = ref("");
const confirming = ref(false);
const hasTeam = computed(() => profiles.value.some((p) => p.parentId === editing.value.id));
const leads = computed(() =>
  profiles.value.filter(
    (p) => p.id !== PRINCIPAL_ID && p.id !== editing.value.id && !profiles.value.some((l) => l.id === p.parentId),
  ),
);
const chosenSkills = computed(() => editing.value.skillIds.length + (editing.value.customSkill?.trim() ? 1 : 0));
onMounted(async () => {
  profileError.value = "";
  if (editing.value.connection === "codex") void checkCodex();
  if (desktop) {
    skills.value = await invoke<Skill[]>("list_skills").catch(() => []);
    if (exists.value) file.value = await invoke<string>("agent_file", { id: editing.value.id }).catch(() => "");
  }
  await nextTick();
  const input = document.getElementById("profile-name") as HTMLInputElement | null;
  input?.focus();
  input?.select();
});
function connectionChanged() {
  const p = editing.value;
  if (p.connection === "codex") void checkCodex();
  if (!worksInFolder(p.connection)) p.workspace = "";
  p.model =
    ({ nim: NIM_MODEL, "claude-code": "sonnet", codex: "auto", local: "orquestra-local" } as Record<string, string>)[p.connection] ?? "";
}
async function importSheet(event: Event) {
  const input = event.target as HTMLInputElement;
  const text = await input.files?.[0]?.text();
  input.value = "";
  if (text === undefined) return;
  if (text.length > 24000) profileError.value = "O arquivo passa de 24.000 caracteres.";
  else editing.value.instructions = text.trim();
}
const request = ref("");
const adjusting = ref(false);
/** Writes the change in the form. Nothing is kept until the person saves. */
async function adjust() {
  if (!request.value.trim() || adjusting.value) return;
  adjusting.value = true;
  profileError.value = "";
  try {
    const { name, specialty, description, instructions, skillIds } = await invoke<AgentProfile>("draft_agent", { description: request.value, current: editing.value });
    Object.assign(editing.value, { name, instructions }, principal.value ? {} : { specialty, description, skillIds });
    request.value = "";
  } catch (cause) {
    profileError.value = String(cause);
  } finally {
    adjusting.value = false;
  }
}
async function submit() {
  const p = editing.value;
  for (const key of ["name", "specialty", "description"] as const) p[key] = p[key].trim();
  p.workspace = p.workspace?.trim() ?? "";
  if (await saveProfile({ ...p, draft: false })) emit("saved");
}
async function remove() {
  if (await deleteProfile(editing.value.id)) emit("saved");
}
function customAvatar(e: Event) {
  const image = (e.target as HTMLInputElement).files?.[0];
  if (!image) return;
  if (image.size > 1_000_000 || !["image/png", "image/jpeg", "image/webp"].includes(image.type)) {
    profileError.value = "Escolha uma imagem PNG, JPEG ou WebP de até 1 MB.";
    return;
  }
  const reader = new FileReader();
  reader.onload = () => (editing.value.avatar = String(reader.result));
  reader.readAsDataURL(image);
}
</script>
<template>
  <section class="page profile-page" aria-labelledby="profile-title">
    <header class="page-header">
      <div class="profile-heading">
        <Avatar :avatar="editing.avatar" aria-hidden="true" />
        <div><h1 id="profile-title">{{ exists ? "Personalizar perfil" : "Criar agente" }}</h1><p>{{ editing.name || "Novo agente" }}</p></div>
      </div>
      <button class="icon-button" aria-label="Fechar perfil" @click="emit('close')"><Icon name="close" /></button>
    </header>
    <form v-if="desktop" class="creator adjust" @submit.prevent="adjust">
      <Icon name="spark" />
      <input v-model="request" maxlength="2000" aria-label="Descreva o que mudar" placeholder="Descreva o que mudar. Ex.: responda mais curto e sempre peça a fonte" />
      <button class="primary-button" :disabled="adjusting || !request.trim()">{{ adjusting ? "Ajustando…" : "Ajustar" }}</button>
    </form>
    <form class="profile-form" @submit.prevent="submit">
      <fieldset>
        <legend>Identidade</legend>
        <div class="columns">
          <label>Nome<input id="profile-name" v-model="editing.name" maxlength="40" required placeholder="Como ele vai se chamar?" /></label>
          <label v-if="!principal">Especialidade<input v-model="editing.specialty" maxlength="80" /></label>
        </div>
        <label>Descrição<textarea v-model="editing.description" maxlength="600" rows="2" placeholder="Quando chamar este agente. O Atlas usa isto para decidir a quem delegar."></textarea></label>
        <div class="avatar-catalog">
          <button v-for="choice in avatarChoices" :key="choice.id" type="button" :class="{ chosen: editing.avatar === choice.id }" :aria-label="`Personagem ${choice.name}`" :title="choice.name" @click="editing.avatar = choice.id">
            <Avatar :avatar="choice.id" />
          </button>
          <label class="upload-avatar" title="Usar uma imagem própria"><Icon name="plus" /><span class="sr-only">Usar uma imagem própria</span><input type="file" accept="image/png,image/jpeg,image/webp" @change="customAvatar" /></label>
        </div>
      </fieldset>

      <fieldset>
        <legend>Personalidade · AGENTS.md</legend>
        <label><span class="sr-only">Instruções</span>
          <textarea id="profile-instructions" v-model="editing.instructions" class="code" rows="11" maxlength="24000" placeholder="# Papel&#10;Quem ele é.&#10;&#10;# Como trabalha&#10;Jeito, prioridades e passos.&#10;&#10;# Entrega&#10;O formato do resultado.&#10;&#10;# Limites&#10;O que não fazer."></textarea>
        </label>
        <div class="field-actions">
          <label class="quiet-button file-button">Importar CLAUDE.md ou AGENTS.md<input type="file" accept=".md,.txt" @change="importSheet" /></label>
          <small v-if="file" class="hint">Cópia em {{ file }}</small>
        </div>
      </fieldset>

      <fieldset v-if="!principal">
        <legend>Skills</legend>
        <details class="skill-picker" :open="chosenSkills > 0">
          <summary>{{ chosenSkills ? `${chosenSkills} ligada(s)` : "Escolher skills" }}</summary>
          <label v-for="s in skills" :key="s.id" class="check-row">
            <input v-model="editing.skillIds" type="checkbox" :value="s.id" />
            <span><strong>{{ s.name }}</strong><small>{{ s.description }}</small></span>
          </label>
          <label v-for="id in editing.skillIds.filter((id) => !skills.some((s) => s.id === id))" :key="id" class="check-row">
            <input v-model="editing.skillIds" type="checkbox" :value="id" /><span>{{ id }} · indisponível</span>
          </label>
          <label for="custom-skill">Skill personalizada</label>
          <textarea id="custom-skill" v-model="editing.customSkill" rows="3" maxlength="2000" placeholder="Descreva uma rotina de trabalho só deste agente."></textarea>
          <p class="hint">As skills seguem com as instruções para o provedor escolhido. Use texto sem segredos. Não concedem permissões.</p>
        </details>
      </fieldset>

      <fieldset v-if="!principal">
        <legend>Modelo</legend>
        <div class="columns">
          <label>Integração
            <select id="profile-connection" v-model="editing.connection" @change="connectionChanged">
              <option value="local">Modelo local</option>
              <option v-if="nimAvailable || editing.connection === 'nim'" value="nim">NVIDIA NIM · Nemotron</option>
              <option value="claude-code">Claude · assinatura</option>
              <option value="codex">ChatGPT via Codex</option>
              <option value="openai-api">OpenAI API · cobrança separada</option>
              <option value="claude-api">Anthropic API · cobrança separada</option>
              <option v-if="editing.connection === 'mock'" value="mock">Demonstração</option>
              <option v-if="editing.connection === 'claude'" value="claude">Claude (pendente)</option>
              <option v-if="editing.connection === 'opencode'" value="opencode">OpenCode (pendente)</option>
            </select>
          </label>
          <label>Modelo
            <select v-if="editing.connection === 'claude-code'" id="profile-model" v-model="editing.model">
              <option v-for="model in cliModels" :key="model" :value="model">{{ cliName(model) }}</option>
            </select>
            <input v-else id="profile-model" v-model="editing.model" :readonly="editing.connection === 'nim'" :list="editing.connection === 'local' ? 'local-models' : undefined" maxlength="200" placeholder="Identificador do modelo" />
          </label>
        </div>
        <datalist id="local-models"><option v-for="model in localModels" :key="model" :value="model" /></datalist>
        <p v-if="editing.connection === 'claude-code'" class="hint connect-card"><span>{{ cliStatus }}</span><button v-if="!cliReady" type="button" class="quiet-button" :disabled="cliSigningIn" @click="signInClaude">Entrar com Claude</button></p>
        <p v-if="editing.connection === 'codex'" class="hint">{{ codexStatus }}</p>
        <p v-if="!['local', 'mock', ...remoteConnections].includes(editing.connection)" class="hint">Esta integração aguarda autenticação e suporte no aplicativo.</p>
        <label v-if="worksInFolder(editing.connection)">Pasta de trabalho
          <input v-model="editing.workspace" class="workspace-path" maxlength="4096" placeholder="Caminho completo do projeto. Vazio deixa só conversa" />
          <small class="hint">Com uma pasta, o agente lê, altera arquivos e roda comandos dentro dela, em um ambiente isolado e sem internet.</small>
        </label>
      </fieldset>

      <fieldset v-if="!principal">
        <legend>Equipe</legend>
        <label>Responde a
          <select v-model="editing.parentId" class="profile-lead" :disabled="hasTeam">
            <option value="">Atlas, como agente</option>
            <option v-for="p in leads" :key="p.id" :value="p.id">{{ p.name }}, como subagente</option>
          </select>
          <small v-if="hasTeam" class="hint">Este agente já lidera subagentes.</small>
        </label>
        <label v-if="!editing.parentId" class="check-row">
          <input v-model="editing.autoSubagents" class="auto-subagents" type="checkbox" />
          <span><strong>Criar subagentes quando precisar</strong><small>Divide pedidos grandes entre ajudantes temporários, visíveis no painel Equipe. Usa mais chamadas ao modelo.</small></span>
        </label>
      </fieldset>

      <p v-if="profileError" class="error" role="alert">{{ profileError }}</p>
      <div class="form-actions sticky">
        <template v-if="exists && !principal">
          <button v-if="!confirming" type="button" class="quiet-button" @click="confirming = true">Excluir</button>
          <template v-else>
            <span class="hint">Apaga o agente, a conversa e as memórias dele.</span>
            <button type="button" class="danger-button confirm-delete" @click="remove">Excluir de vez</button>
          </template>
          <button type="button" class="quiet-button" @click="emit('duplicate', editing)">Duplicar</button>
        </template>
        <span class="grow"></span>
        <button class="primary-button save-profile" :disabled="profileWorking || !editing.name.trim()">
          {{ profileWorking ? "Guardando…" : editing.draft ? "Salvar e ativar" : "Salvar perfil" }}
        </button>
      </div>
    </form>
  </section>
</template>
