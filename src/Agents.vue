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
const about = (p: AgentProfile) => [p.specialty || p.description, connectionNames[p.connection] ?? p.connection].filter(Boolean).join(" · ");
</script>
<template>
  <section class="page agents-page" aria-labelledby="agents-title">
    <header class="page-header">
      <div><h1 id="agents-title">Agentes</h1></div>
      <button class="primary-button" :disabled="!desktop" @click="emit('create', {})"><Icon name="plus" /> Novo agente</button>
    </header>
    <form class="creator" @submit.prevent="draft">
      <Icon name="spark" />
      <input v-model="describe" maxlength="2000" aria-label="Descreva o agente" placeholder="Descreva um agente e o Atlas monta para você" />
      <button class="primary-button" :disabled="drafting || !describe.trim()">{{ drafting ? "Montando…" : "Montar" }}</button>
    </form>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
    <ul v-if="leads.length" class="card-list">
      <template v-for="p in leads" :key="p.id">
        <li v-for="q in [p, ...children(p.id)]" :key="q.id" class="row-card" :class="{ child: q !== p }">
          <button class="row-main agent-card" @click="emit('open', q.id)">
            <Avatar :avatar="q.avatar" aria-hidden="true" />
            <span class="agent-identity"><strong>{{ q.name }}</strong><small>{{ about(q) }}</small></span>
          </button>
          <i class="state-dot" :class="stateOf(q.id)"></i>
          <button v-if="q === p" class="icon-button add-child" :aria-label="'Novo subagente de ' + p.name" title="Novo subagente" @click="emit('create', { parentId: p.id, connection: p.connection, model: p.model })"><Icon name="plus" /></button>
          <button class="icon-button" :aria-label="'Editar ' + q.name" title="Editar" @click="emit('edit', q)"><Icon name="pencil" /></button>
        </li>
      </template>
    </ul>
    <h2 class="block-title">Sugestões</h2>
    <div class="template-grid">
      <button v-for="{ hint, ...t } in templates" :key="t.name" class="template" @click="emit('create', t)">
        <Avatar :avatar="t.avatar!" aria-hidden="true" /><strong>{{ t.name }}</strong><small>{{ hint }}</small>
      </button>
    </div>
  </section>
</template>
