<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { computed, nextTick, ref, watch } from "vue";
import Avatar from "./Avatar.vue";
import type { Found } from "./domain";
import Icon from "./Icon.vue";
export interface Command {
  id: string;
  title: string;
  hint?: string;
  icon?: string;
  avatar?: string;
  run: () => unknown;
}
const props = defineProps<{ commands: Command[]; nameOf: (id: string) => string }>();
const emit = defineEmits<{ message: [Found]; ask: [string] }>();
const dialog = ref<HTMLDialogElement>(), list = ref<HTMLElement>();
const text = ref(""), at = ref(0), messages = ref<Found[]>([]);
const plain = (s: string) => s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
const rows = computed<Command[]>(() => {
  const words = plain(text.value).split(/\s+/).filter(Boolean);
  const score = (c: Command) => (plain(c.title).startsWith(words[0] ?? "") ? 0 : 1);
  const found = props.commands
    .filter((c) => words.every((w) => plain(`${c.title} ${c.hint ?? ""}`).includes(w)))
    .sort((a, b) => score(a) - score(b));
  if (!words.length) return found;
  return [
    ...found,
    ...messages.value.slice(0, 6).map((m) => ({ id: "m-" + m.id, title: m.text, hint: (m.role === "user" ? "Você, para " : "") + props.nameOf(m.agentId), icon: "chat", run: () => emit("message", m) })),
    { id: "ask", title: `Pedir ao Atlas: ${text.value.trim()}`, icon: "spark", run: () => emit("ask", text.value.trim()) },
  ];
});
let timer: ReturnType<typeof setTimeout> | undefined;
watch(text, (query) => {
  at.value = 0;
  clearTimeout(timer);
  if (query.trim().length < 3) return void (messages.value = []);
  timer = setTimeout(async () => {
    const hits = await invoke<Found[]>("search_messages", { query }).catch(() => []);
    if (text.value === query) messages.value = hits;
  }, 150);
});
function move(by: number) {
  at.value = (at.value + by + rows.value.length) % Math.max(1, rows.value.length);
  void nextTick(() => list.value?.children[at.value]?.scrollIntoView({ block: "nearest" }));
}
function choose(row?: Command) {
  if (!row) return;
  dialog.value?.close();
  row.run();
}
function toggle() {
  if (dialog.value?.open) return dialog.value.close();
  // Never over another window that is waiting for an answer.
  if (document.querySelector("dialog[open]")) return;
  text.value = "";
  messages.value = [];
  at.value = 0;
  dialog.value?.showModal();
}
defineExpose({ toggle });
</script>
<template>
  <dialog ref="dialog" class="palette" aria-label="Busca rápida" @click.self="dialog?.close()">
    <label class="palette-field"><Icon name="search" /><input v-model="text" autofocus role="combobox" aria-expanded="true" aria-controls="palette-list" :aria-activedescendant="rows[at] && 'p-' + rows[at].id" aria-label="Buscar ou pedir" placeholder="Ir para, buscar ou pedir ao Atlas"
      @keydown.down.prevent="move(1)" @keydown.up.prevent="move(-1)" @keydown.enter.prevent="choose(rows[at])" /></label>
    <ul id="palette-list" ref="list" role="listbox">
      <li v-for="(row, i) in rows" :id="'p-' + row.id" :key="row.id" role="option" :aria-selected="i === at" @mousemove="at = i" @click="choose(row)">
        <Avatar v-if="row.avatar" :avatar="row.avatar" aria-hidden="true" /><span v-else class="palette-icon"><Icon :name="row.icon ?? 'arrow'" /></span>
        <strong>{{ row.title }}</strong><small v-if="row.hint">{{ row.hint }}</small>
      </li>
    </ul>
  </dialog>
</template>
