<script setup lang="ts">
import { computed, ref } from "vue";
import { connectionNames, teamOf, type AgentProfile } from "./domain";
import { useSharedChat } from "./chat";
import Avatar from "./Avatar.vue";
import Icon from "./Icon.vue";
import Markdown from "./markdown";
defineEmits<{ close: []; open: [string]; link: [string]; add: [AgentProfile] }>();
const { current, messages, profiles, generating } = useSharedChat();
const work = computed(() => teamOf(messages.value));
const saved = computed(() => profiles.value.filter((p) => p.parentId === current.value?.id));
const waiting = computed(() => saved.value.filter((p) => !work.value.some((a) => a.args.agentId === p.id)));
const opened = ref("");
const label = { pending: "Aguardando", running: "Trabalhando", done: "Entregou", denied: "Interrompido", failed: "Falhou" };
const done = computed(() => work.value.filter((a) => a.status === "done").length);
const lead = computed(
  () => profiles.value.find((p) => p.name === work.value[0]?.args.lead) ?? current.value,
);
const avatarOf = (id: unknown, fallback: unknown) =>
  profiles.value.find((p) => p.id === id)?.avatar ?? (String(fallback || "puff"));
</script>
<template>
  <aside class="team-panel" aria-label="Equipe em ação">
    <header>
      <div>
        <h2>Equipe</h2>
        <small v-if="work.length">{{ done }} de {{ work.length }} entregas</small>
      </div>
      <button class="icon-button" aria-label="Fechar equipe" @click="$emit('close')"><Icon name="close" /></button>
    </header>
    <div class="team-tree">
      <div v-if="lead" class="team-lead">
        <Avatar :avatar="lead.avatar" aria-hidden="true" />
        <span><strong>{{ lead.name }}</strong><small>{{ generating ? "Coordenando" : "Líder" }}</small></span>
      </div>
      <ul>
        <li v-for="a in work" :key="a.callId" class="team-node" :class="a.status">
          <button class="team-card" :aria-expanded="opened === a.callId" @click="opened = opened === a.callId ? '' : a.callId">
            <Avatar :avatar="avatarOf(a.args.agentId, a.args.avatar)" aria-hidden="true" />
            <span class="team-text">
              <strong>{{ a.args.agent }}</strong>
              <small>{{ a.args.task }}</small>
            </span>
            <span class="team-state"><i></i>{{ label[a.status] }}</span>
          </button>
          <div v-if="opened === a.callId" class="team-output">
            <p><b>Tarefa.</b> {{ a.args.task }}</p>
            <Markdown v-if="a.output" :text="a.output" @open="$emit('link', $event)" />
            <p v-else>Ainda sem entrega.</p>
            <button v-if="a.args.agentId" class="quiet-button" @click="$emit('open', String(a.args.agentId))">
              Abrir conversa de {{ a.args.agent }}
            </button>
            <small v-else>Subagente temporário, criado só para este pedido.</small>
          </div>
        </li>
        <li v-for="p in waiting" :key="p.id" class="team-node idle">
          <button class="team-card" @click="$emit('open', p.id)">
            <Avatar :avatar="p.avatar" aria-hidden="true" />
            <span class="team-text"><strong>{{ p.name }}</strong><small>{{ p.specialty || connectionNames[p.connection] }}</small></span>
            <span class="team-state"><i></i>Disponível</span>
          </button>
        </li>
      </ul>
      <button v-if="current" class="quiet-button team-add" @click="$emit('add', current)"><Icon name="plus" /> Novo subagente</button>
    </div>
  </aside>
</template>
