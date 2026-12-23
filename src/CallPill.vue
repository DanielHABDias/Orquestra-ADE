<script setup lang="ts">
import { emit, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { onMounted, onUnmounted, ref } from "vue";
import { phaseLabels, type CallView } from "./call";
import Icon from "./Icon.vue";
const view = ref<CallView>({ phase: "starting", level: 0, text: "", question: "" });
const act = (action: string) => void emit("call-action", { action });
let off: UnlistenFn | undefined;
onMounted(async () => {
  off = await listen<CallView>("call-view", ({ payload }) => (view.value = payload));
  act("hello");
});
onUnmounted(() => off?.());
</script>
<template>
  <div class="call-pill" :class="view.phase" data-tauri-drag-region>
    <button class="pill-orb" title="Abrir o Orquestra" aria-label="Abrir o Orquestra" :style="{ '--level': view.level }" @click="act('open')"><i></i></button>
    <div class="pill-text" data-tauri-drag-region>
      <strong data-tauri-drag-region>{{ phaseLabels[view.phase] }}</strong>
      <span data-tauri-drag-region>{{ view.question || view.text || "Peça algo ao Atlas" }}</span>
    </div>
    <template v-if="view.phase === 'confirm'">
      <button class="pill-yes" @click="act('yes')">Sim</button>
      <button class="pill-no" @click="act('no')">Não</button>
    </template>
    <template v-else>
      <button v-if="['working', 'speaking', 'thinking'].includes(view.phase)" class="pill-round" title="Parar" aria-label="Parar" @click="act('stop')"><Icon name="square" /></button>
      <button v-else class="pill-round" :class="{ off: view.phase === 'muted' }" :title="view.phase === 'muted' ? 'Ligar microfone' : 'Desligar microfone'" :aria-label="view.phase === 'muted' ? 'Ligar microfone' : 'Desligar microfone'" @click="act('mute')"><Icon :name="view.phase === 'muted' ? 'micoff' : 'mic'" /></button>
      <button class="pill-round end" title="Encerrar chamada" aria-label="Encerrar chamada" @click="act('end')"><Icon name="hangup" /></button>
    </template>
  </div>
</template>
