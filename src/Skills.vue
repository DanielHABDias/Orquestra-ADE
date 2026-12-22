<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { computed, onMounted, ref } from "vue";
import type { Skill } from "./domain";
import { useSharedChat } from "./chat";
import Icon from "./Icon.vue";
import Markdown from "./markdown";
const { profiles, desktop } = useSharedChat();
const skills = ref<Skill[]>([]);
const found = ref<[string, Skill][]>();
const folder = ref("");
const search = ref("");
const working = ref(false);
const error = ref("");
const opened = ref<Skill>();
const removing = ref("");
const picker = ref<HTMLInputElement>();
const users = (id: string) => profiles.value.filter((p) => p.skillIds.includes(id)).map((p) => p.name);
const visible = computed(() => {
  const term = search.value.toLowerCase();
  return (found.value ?? []).filter(([, s]) => (s.name + s.description).toLowerCase().includes(term));
});
const installed = (s: Skill) => skills.value.some((k) => k.id === s.id && k.body === s.body);
async function guard(action: () => Promise<unknown>) {
  working.value = true;
  error.value = "";
  try {
    await action();
    skills.value = await invoke<Skill[]>("list_skills");
  } catch (cause) {
    error.value = String(cause);
  } finally {
    working.value = false;
  }
}
onMounted(() => desktop && guard(async () => {}));
const add = (name: string, content: string) => invoke("import_skill", { name, content });
function importFiles(event: Event) {
  const input = event.target as HTMLInputElement;
  const files = [...(input.files ?? [])];
  void guard(async () => {
    for (const file of files) await add(file.name, await file.text());
  }).then(() => (input.value = ""));
}
const discover = () =>
  guard(async () => {
    found.value = await invoke<[string, Skill][]>("discover_skills", { folder: folder.value });
  });
const install = (s: Skill) =>
  guard(() => add(s.name, `---\nname: ${s.name}\ndescription: ${s.description.replace(/\s+/g, " ")}\n---\n${s.body}`));
const remove = (id: string) =>
  guard(async () => {
    await invoke("delete_skill", { id });
    removing.value = "";
    if (opened.value?.id === id) opened.value = undefined;
  });
</script>
<template>
  <section class="page skills-page" aria-labelledby="skills-title">
    <header class="page-header">
      <div><h1 id="skills-title">Skills</h1><p>Instruções reutilizáveis que você liga nos agentes. Aceita o mesmo SKILL.md do Claude Code e do Codex.</p></div>
      <input ref="picker" type="file" hidden multiple accept=".md,.txt" @change="importFiles" />
      <button class="primary-button" :disabled="working || !desktop" @click="picker?.click()"><Icon name="plus" /> Importar SKILL.md</button>
    </header>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
    <div class="card-list">
      <article v-for="s in skills" :key="s.id" class="row-card">
        <button class="row-main" :aria-expanded="opened?.id === s.id" @click="opened = opened?.id === s.id ? undefined : s">
          <strong>{{ s.name }}</strong>
          <small>{{ s.description }}</small>
        </button>
        <span class="chip">{{ users(s.id).length ? users(s.id).join(", ") : "Sem agente" }}</span>
        <template v-if="s.id.startsWith('lib-')">
          <button v-if="removing !== s.id" class="icon-button" :aria-label="'Remover ' + s.name" @click="removing = s.id"><Icon name="trash" /></button>
          <button v-else class="danger-button" @click="remove(s.id)">Remover</button>
        </template>
        <div v-if="opened?.id === s.id" class="row-body"><Markdown :text="s.body" /></div>
      </article>
    </div>
    <h2 class="block-title">Procurar neste computador</h2>
    <form class="creator" @submit.prevent="discover">
      <Icon name="search" />
      <input v-model="folder" aria-label="Pasta de skills" placeholder="Pasta com skills. Vazio procura nas do Claude Code e do Codex" />
      <button class="primary-button discover" :disabled="working || !desktop">{{ working ? "Procurando…" : "Procurar" }}</button>
    </form>
    <template v-if="found">
      <input v-if="found.length > 6" v-model="search" class="filter" aria-label="Filtrar skills" placeholder="Filtrar pelo nome ou assunto" />
      <p v-if="!found.length" class="directory-empty">Nenhum SKILL.md encontrado.</p>
      <div class="card-list">
        <article v-for="[path, s] in visible" :key="path" class="row-card found-skill">
          <div class="row-main"><strong>{{ s.name }}</strong><small>{{ s.description || path }}</small></div>
          <button class="quiet-button" :disabled="working || installed(s)" @click="install(s)">{{ installed(s) ? "Adicionada" : "Adicionar" }}</button>
        </article>
      </div>
    </template>
    <p class="footnote"><Icon name="lock" /> O texto da skill segue junto das instruções para o provedor do agente. Skills não executam nada e não dão permissões.</p>
  </section>
</template>
