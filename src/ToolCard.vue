<script setup lang="ts">
import { computed } from "vue";
import type { Activity } from "./domain";
import Icon from "./Icon.vue";
import { useSharedChat } from "./chat";
const props = defineProps<{ activity: Activity }>();
const { answerTool, profiles } = useSharedChat();
const names: Record<string, [string, string]> = {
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
};
const states = {
  pending: "Aguardando você",
  running: "Executando…",
  done: "Concluído",
  denied: "Recusado",
  failed: "Não concluído",
};
const a = computed(() => props.activity);
const delegated = computed(() => ["delegate_agent", "delegate_codex", "delegate_to_agent"].includes(a.value.name));
const details = computed(() => {
  const args = a.value.args;
  if (delegated.value)
    return [args.provider, args.agent || profiles.value.find((p) => p.id === args.agentId)?.name || "Agente", args.task]
      .filter(Boolean)
      .join(" · ");
  if (a.value.name === "save_answer") return String(args.path ?? "");
  return Object.entries(args)
    .filter(([key, value]) => !["motivo", "agentId"].includes(key) && value !== "" && value != null)
    .map(([, value]) => (typeof value === "object" ? JSON.stringify(value) : String(value)))
    .join(" · ");
});
const opens = computed(() => ["open_application", "open_app"].includes(a.value.name));
</script>
<template>
  <div class="tool-activity" :class="a.status">
    <div class="tool-activity-title">
      <span class="tool-glyph"><Icon :name="names[a.name]?.[1] ?? 'cpu'" /></span>
      <strong>{{ names[a.name]?.[0] ?? a.name }}</strong>
      <small>{{ states[a.status] }}</small>
    </div>
    <p v-if="details" class="tool-arguments">{{ details }}</p>
    <pre v-if="a.status === 'pending' && a.name === 'save_answer'">{{ a.args.content }}</pre>
    <p v-if="a.status === 'pending' && a.args.motivo" class="tool-reason">{{ a.args.motivo }}</p>
    <p v-if="a.status === 'pending' && a.name === 'web_search' && !a.args.destino && !a.args.motivo" class="tool-reason">
      Envia a consulta acima ao Bing. Se necessário, consulta a Wikipédia em português.
    </p>
    <p v-if="a.status === 'pending' && a.name === 'delegate_agent'" class="tool-reason">
      A tarefa e as instruções do agente, incluindo skills, serão enviadas sem memória, histórico ou anexos.
      <template v-if="a.args.connection === 'claude-code'">Usa os limites da sua assinatura Claude.</template>
    </p>
    <p v-if="a.status === 'pending' && a.name === 'delegate_codex'" class="tool-reason">
      O ChatGPT receberá a tarefa e as instruções do agente, incluindo skills, via Codex. Usa os limites da sua conta.
    </p>
    <div v-if="a.status === 'pending'" class="approval-actions">
      <button class="primary-button" @click="answerTool(a.callId, true)">
        {{ opens ? "Abrir aplicativo" : "Permitir esta ação" }}
      </button>
      <button class="secondary-button" @click="answerTool(a.callId, false)">Recusar</button>
    </div>
    <details v-if="a.output">
      <summary>Ver resultado</summary>
      <pre>{{ a.output }}</pre>
    </details>
    <img v-if="a.screenshot" class="tool-screenshot" :src="a.screenshot" alt="Captura da tela atual" />
  </div>
</template>
