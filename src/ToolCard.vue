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
/** There is something to show when the line opens. */
const opened = computed(() => !!(details.value || a.value.output || a.value.screenshot));
const opens = computed(() => ["open_application", "open_app"].includes(a.value.name));
</script>
<template>
  <!-- Waiting for the person: a card with the question. Otherwise one quiet line that opens on click. -->
  <component :is="a.status === 'pending' || !opened ? 'div' : 'details'" class="tool-activity" :class="a.status">
    <component :is="a.status === 'pending' || !opened ? 'div' : 'summary'" :key="a.status" class="tool-activity-title">
      <Icon :name="names[a.name]?.[1] ?? 'cpu'" />
      <strong>{{ names[a.name]?.[0] ?? a.name }}</strong>
      <small :class="{ 'sr-only': a.status === 'done' || a.status === 'pending' }">{{ states[a.status] }}</small>
      <Icon v-if="a.status !== 'pending' && opened" class="tool-more" name="chevron" />
    </component>
    <p v-if="details" class="tool-arguments">{{ details }}</p>
    <template v-if="a.status === 'pending'">
      <pre v-if="a.name === 'save_answer'">{{ a.args.content }}</pre>
      <p v-if="a.args.motivo" class="tool-reason">{{ a.args.motivo }}</p>
      <p v-if="a.name === 'web_search' && !a.args.destino && !a.args.motivo" class="tool-reason">
        Envia a consulta acima ao Bing. Se necessário, consulta a Wikipédia em português.
      </p>
      <p v-if="a.name === 'delegate_agent'" class="tool-reason">
        A tarefa e as instruções do agente, incluindo skills, serão enviadas sem memória, histórico ou anexos.
        <template v-if="a.args.connection === 'claude-code'">Usa os limites da sua assinatura Claude.</template>
      </p>
      <p v-if="a.name === 'delegate_codex'" class="tool-reason">
        O ChatGPT receberá a tarefa e as instruções do agente, incluindo skills, via Codex. Usa os limites da sua conta.
      </p>
      <div class="approval-actions">
        <button class="primary-button" @click="answerTool(a.callId, true)">{{ opens ? "Abrir aplicativo" : "Permitir" }}</button>
        <button class="secondary-button" @click="answerTool(a.callId, false)">Recusar</button>
      </div>
    </template>
    <pre v-if="a.output">{{ a.output }}</pre>
    <img v-if="a.screenshot" class="tool-screenshot" :src="a.screenshot" alt="Captura da tela atual" />
  </component>
</template>
