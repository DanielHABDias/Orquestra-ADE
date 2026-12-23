<script setup lang="ts">
import Avatar from "./Avatar.vue";
import CopyButton from "./CopyButton.vue";
import type { Message } from "./domain";
import Icon from "./Icon.vue";
import Markdown from "./markdown";
import ToolCard from "./ToolCard.vue";
/** One message. Apart from the page so that an answer being written redraws only itself. */
defineProps<{ message: Message; avatar: string; stopping: boolean; repeatable: boolean }>();
defineEmits<{ link: [string]; team: []; repeat: []; reuse: [Message] }>();
const teamSummary = (tools: { name: string; status: string }[]) => {
  const list = tools.filter((a) => a.name === "subagent");
  return `${list.filter((a) => a.status === "done").length} de ${list.length} subagentes entregaram`;
};
</script>
<template>
  <article :id="'m-' + message.id" class="message" :class="message.role">
    <template v-if="message.role === 'assistant'">
      <Avatar class="message-avatar" :avatar="avatar" aria-hidden="true" />
      <div class="message-body">
        <template v-for="activity in message.tools ?? []" :key="activity.callId"><ToolCard v-if="activity.name !== 'subagent'" :activity="activity" /></template>
        <button v-if="message.tools?.some((a) => a.name === 'subagent')" class="team-summary" @click="$emit('team')">
          <Icon name="users" /> {{ teamSummary(message.tools) }} <span>Ver equipe</span>
        </button>
        <div v-if="message.text" class="bubble-row">
          <Markdown class="message-text bubble" :text="message.text" @open="$emit('link', $event)" />
          <span v-if="message.status !== 'streaming'" class="message-actions"><CopyButton :text="message.text" label="Copiar resposta" /></span>
        </div>
        <span v-if="message.status === 'streaming' && !message.tools?.some((a) => a.status === 'pending')" class="typing" role="status"><i></i><i></i><i></i><span class="sr-only">{{ stopping ? "Parando" : "Respondendo" }}</span></span>
        <p v-if="message.status === 'cancelled'" class="message-note">Resposta interrompida. Podemos continuar daqui.</p>
        <p v-if="message.status === 'failed'" class="message-note failure">A resposta não foi concluída.</p>
        <button v-if="repeatable && message.status !== 'completed'" type="button" class="quiet-button repeat" @click="$emit('repeat')"><Icon name="refresh" /> Tentar de novo</button>
      </div>
    </template>
    <span v-if="message.role === 'user'" class="message-actions"><button type="button" class="icon-button reuse" aria-label="Editar e enviar de novo" title="Editar e enviar de novo" @click="$emit('reuse', message)"><Icon name="pencil" /></button><CopyButton :text="message.text" label="Copiar mensagem" /></span>
    <div v-if="message.role === 'user'" class="user-bubble"><span class="sr-only">Você: </span><div class="message-text plain">{{ message.text }}</div></div>
  </article>
</template>
