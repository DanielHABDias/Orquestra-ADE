<script setup lang="ts">
import { computed } from "vue";
import type { Activity } from "./domain";
import Icon from "./Icon.vue";
import { toolNames as names } from "./call";
import { useSharedChat } from "./chat";
const props = defineProps<{ activity: Activity }>();
const { answerTool, profiles } = useSharedChat();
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
