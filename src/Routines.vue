<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { onMounted, ref } from "vue";
import { PRINCIPAL_ID, type Routine } from "./domain";
import { useSharedChat } from "./chat";
import Avatar from "./Avatar.vue";
import Icon from "./Icon.vue";
const { profiles, desktop, sendTo } = useSharedChat();
const routines = ref<Routine[]>([]);
const editing = ref<Routine>();
const kind = ref("daily"), time = ref("09:00"), every = ref(60);
const error = ref("");
const load = async () => {
  try { routines.value = await invoke<Routine[]>("list_routines"); }
  catch (cause) { error.value = String(cause); }
};
onMounted(() => desktop && load());
function edit(r?: Routine) {
  editing.value = r ? { ...r } : { id: crypto.randomUUID(), agentId: PRINCIPAL_ID, title: "", prompt: "", schedule: "daily 09:00", enabled: true, nextRun: 0, lastRun: 0 };
  const [k, value] = editing.value.schedule.split(" ");
  kind.value = k;
  if (k === "interval") every.value = Number(value);
  else time.value = value;
}
async function save(r: Routine) {
  error.value = "";
  try {
    await invoke("save_routine", { routine: r });
    editing.value = undefined;
    await load();
  } catch (cause) { error.value = String(cause); }
}
const submit = () =>
  editing.value && save({ ...editing.value, schedule: kind.value === "interval" ? `interval ${every.value}` : `${kind.value} ${time.value}` });
async function remove(id: string) {
  await invoke("delete_routine", { id }).catch((cause) => (error.value = String(cause)));
  editing.value = undefined;
  await load();
}
const agent = (id: string) => profiles.value.find((p) => p.id === id);
const when = (r: Routine) => {
  const [k, v] = r.schedule.split(" ");
  return k === "interval" ? `A cada ${v} min` : `${k === "daily" ? "Todo dia" : "Dias úteis"} às ${v}`;
};
const date = (stamp: number) => new Date(stamp * 1000).toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "short" });
</script>
<template>
  <section class="page routines-page" aria-labelledby="routines-title">
    <header class="page-header">
      <div><h1 id="routines-title">Rotinas</h1><p>Tarefas que um agente faz sozinho no horário, com o aplicativo aberto.</p></div>
      <button class="primary-button new-routine" :disabled="!desktop" @click="edit()"><Icon name="plus" /> Nova rotina</button>
    </header>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
    <form v-if="editing" class="panel-form routine-form" @submit.prevent="submit">
      <label>Nome<input v-model="editing.title" class="routine-title" maxlength="80" required placeholder="Resumo da manhã" /></label>
      <label>Agente<select v-model="editing.agentId"><option v-for="p in profiles.filter((p) => !p.draft)" :key="p.id" :value="p.id">{{ p.name }}</option></select></label>
      <label class="wide">Tarefa<textarea v-model="editing.prompt" class="routine-prompt" rows="3" maxlength="4000" required placeholder="O que ele deve fazer toda vez"></textarea></label>
      <label>Quando<select v-model="kind"><option value="daily">Todo dia</option><option value="weekdays">Dias úteis</option><option value="interval">Intervalo</option></select></label>
      <label v-if="kind === 'interval'">Minutos<input v-model.number="every" type="number" min="5" max="10080" /></label>
      <label v-else>Horário<input v-model="time" type="time" required /></label>
      <p class="hint wide">Se a tarefa pedir uma ação com confirmação, ela espera por você.</p>
      <div class="form-actions wide">
        <button v-if="routines.some((r) => r.id === editing?.id)" type="button" class="danger-button" @click="remove(editing.id)">Excluir</button>
        <span class="grow"></span>
        <button type="button" class="quiet-button" @click="editing = undefined">Cancelar</button>
        <button class="primary-button">Salvar rotina</button>
      </div>
    </form>
    <div v-if="!routines.length && !editing" class="empty"><Icon name="clock" /><p>Nenhuma rotina ainda. Crie uma para receber um resumo todo dia, por exemplo.</p></div>
    <div class="card-list">
      <article v-for="r in routines" :key="r.id" class="row-card">
        <Avatar :avatar="agent(r.agentId)?.avatar ?? 'puff'" aria-hidden="true" />
        <button class="row-main" @click="edit(r)">
          <strong>{{ r.title }}</strong>
          <small>{{ agent(r.agentId)?.name }} · {{ when(r) }} · próxima {{ date(r.nextRun) }}</small>
        </button>
        <button class="quiet-button" title="Executar agora" @click="sendTo(r.agentId, r.prompt)"><Icon name="play" /> Executar</button>
        <label class="switch"><input type="checkbox" :checked="r.enabled" :aria-label="'Ativar ' + r.title" @change="save({ ...r, enabled: !r.enabled })" /><span></span></label>
      </article>
    </div>
  </section>
</template>
