<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { computed, ref } from "vue";
import { connectionNames, PRINCIPAL_ID, type AgentProfile } from "./domain";
import { useSharedChat } from "./chat";
import Avatar from "./Avatar.vue";
import Icon from "./Icon.vue";
const emit = defineEmits<{ open: [string]; edit: [AgentProfile]; create: [Partial<AgentProfile>]; close: [] }>();
const { profiles, desktop, stateOf } = useSharedChat();
const atlas = computed(() => profiles.value.find((p) => p.id === PRINCIPAL_ID));
const exists = (id?: string) => !!id && id !== PRINCIPAL_ID && profiles.value.some((p) => p.id === id);
const leads = computed(() => profiles.value.filter((p) => p.id !== PRINCIPAL_ID && !exists(p.parentId)));
const children = (id: string) => profiles.value.filter((p) => p.parentId === id && p.id !== PRINCIPAL_ID);
const describe = ref("");
const drafting = ref(false);
const error = ref("");
async function draft() {
  if (!describe.value.trim() || drafting.value) return;
  drafting.value = true;
  error.value = "";
  try {
    emit("create", await invoke<Partial<AgentProfile>>("draft_agent", { description: describe.value }));
    describe.value = "";
  } catch (cause) {
    error.value = String(cause);
  } finally {
    drafting.value = false;
  }
}
const sheet = (role: string, how: string, delivery: string, limits: string) =>
  `# Papel\n${role}\n\n# Como trabalha\n${how}\n\n# Entrega\n${delivery}\n\n# Limites\n${limits}`;
const templates: (Partial<AgentProfile> & { hint: string })[] = [
  {
    name: "Roteirista", specialty: "Roteiros e narrativa", avatar: "ember", autoSubagents: true,
    hint: "Lidera subagentes de pesquisa, escrita e revisão",
    description: "Transforma uma ideia em roteiro pronto para gravar.",
    instructions: sheet(
      "Você é roteirista e líder de equipe. Transforma um tema em roteiro com gancho, desenvolvimento e final.",
      "- Defina a promessa do vídeo em uma frase.\n- Separe pesquisa, escrita e revisão entre subagentes quando o pedido for grande.\n- Junte tudo em uma voz só.",
      "Roteiro completo, com indicação de cena e fala.",
      "Não invente fatos nem fontes. Marque o que precisa de conferência."),
  },
  {
    name: "Pesquisador", specialty: "Pesquisa e síntese", avatar: "mint",
    hint: "Organiza informações e separa fato de dúvida",
    description: "Levanta pontos principais de um tema e aponta lacunas.",
    instructions: sheet(
      "Você pesquisa temas e entrega sínteses úteis para decidir.",
      "- Comece pela pergunta que precisa de resposta.\n- Separe fato, interpretação e dúvida.\n- Aponte o que falta confirmar.",
      "Resumo curto, pontos principais e lacunas.",
      "Só cite fonte que recebeu. Não invente números."),
  },
  {
    name: "Programador", specialty: "Código e correções", avatar: "pixel", connection: "claude-code", model: "sonnet",
    hint: "Trabalha em uma pasta de projeto pelo Claude",
    description: "Lê, altera e testa código na pasta de trabalho.",
    instructions: sheet(
      "Você é programador. Resolve a causa do problema com a menor mudança que funciona.",
      "- Leia o código antes de mudar.\n- Siga o padrão do projeto.\n- Rode os testes ligados à mudança.",
      "O que mudou, em quais arquivos e o que foi verificado.",
      "Não publique, não apague dados e não mexa em segredos."),
  },
  {
    name: "Revisor", specialty: "Revisão crítica", avatar: "cosmo",
    hint: "Confere entregas de outros agentes",
    description: "Encontra erros, contradições e trechos fracos.",
    instructions: sheet(
      "Você revisa textos, planos e código com olhar independente.",
      "- Compare a entrega com o pedido.\n- Priorize o que muda o resultado.\n- Mostre o trecho e a correção.",
      "Lista de problemas por gravidade e um parecer: aprovar ou ajustar.",
      "Não reescreva tudo. Não aponte gosto pessoal como erro."),
  },
];
</script>
<template>
  <section class="page agents-page" aria-labelledby="agents-title">
    <header class="page-header">
      <div><h1 id="agents-title">Agentes</h1><p>Quem trabalha com você e quem responde a quem.</p></div>
      <button class="primary-button" :disabled="!desktop" @click="emit('create', {})"><Icon name="plus" /> Novo agente</button>
    </header>
    <form class="creator" @submit.prevent="draft">
      <Icon name="spark" />
      <input v-model="describe" maxlength="2000" aria-label="Descreva o agente" placeholder="Descreva um agente e o Atlas monta o perfil. Ex.: um social media que escreve no meu tom" />
      <button class="primary-button" :disabled="drafting || !describe.trim()">{{ drafting ? "Montando…" : "Montar" }}</button>
    </form>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
    <div class="org">
      <button v-if="atlas" class="agent-card atlas-card" @click="emit('open', atlas.id)">
        <Avatar :avatar="atlas.avatar" :name="atlas.name" />
        <span class="agent-identity"><strong>{{ atlas.name }}</strong><small>Assistente principal. Delega para todos abaixo.</small></span>
      </button>
      <p v-if="!leads.length" class="directory-empty">Seus agentes aparecem aqui. Comece por um modelo abaixo ou descreva o seu.</p>
      <ul v-else class="org-leads">
        <li v-for="p in leads" :key="p.id">
          <div class="org-card">
            <button class="agent-card" @click="emit('open', p.id)">
              <Avatar :avatar="p.avatar" :name="p.name" />
              <span class="agent-identity">
                <strong>{{ p.name }}</strong>
                <small>{{ p.specialty || p.description || "Sem especialidade" }}</small>
              </span>
              <i class="state-dot" :class="stateOf(p.id)"></i>
            </button>
            <div class="org-meta">
              <span class="chip">{{ connectionNames[p.connection] ?? p.connection }}</span>
              <span v-if="p.skillIds.length" class="chip">{{ p.skillIds.length }} skill(s)</span>
              <span v-if="p.autoSubagents" class="chip">Cria subagentes</span>
              <span v-if="p.workspace" class="chip">Pasta de trabalho</span>
              <button class="icon-button" :aria-label="'Editar ' + p.name" @click="emit('edit', p)"><Icon name="settings" /></button>
            </div>
          </div>
          <ul class="org-children">
            <li v-for="c in children(p.id)" :key="c.id">
              <button class="agent-card small" @click="emit('open', c.id)">
                <Avatar :avatar="c.avatar" :name="c.name" />
                <span class="agent-identity"><strong>{{ c.name }}</strong><small>{{ c.specialty }}</small></span>
                <i class="state-dot" :class="stateOf(c.id)"></i>
              </button>
            </li>
            <li><button class="quiet-button add-child" @click="emit('create', { parentId: p.id, connection: p.connection, model: p.model })"><Icon name="plus" /> Subagente</button></li>
          </ul>
        </li>
      </ul>
    </div>
    <h2 class="block-title">Começar de um modelo</h2>
    <div class="template-grid">
      <button v-for="{ hint, ...t } in templates" :key="t.name" class="template" @click="emit('create', t)">
        <Avatar :avatar="t.avatar!" aria-hidden="true" /><strong>{{ t.name }}</strong><small>{{ hint }}</small>
      </button>
    </div>
  </section>
</template>
