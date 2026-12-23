<script setup lang="ts">
import { onUnmounted, ref } from "vue";
import { copyText } from "./copy";
import Icon from "./Icon.vue";
const props = defineProps<{ text: string; label?: string }>();
const done = ref(false);
let timer: ReturnType<typeof setTimeout> | undefined;
async function copy() {
  done.value = await copyText(props.text);
  clearTimeout(timer);
  timer = setTimeout(() => (done.value = false), 1600);
}
onUnmounted(() => clearTimeout(timer));
</script>
<template>
  <button type="button" class="icon-button copy-button" :class="{ done }" :aria-label="done ? 'Copiado' : (label ?? 'Copiar')" :title="done ? 'Copiado' : (label ?? 'Copiar')" @click="copy"><Icon :name="done ? 'check' : 'copy'" /></button>
</template>
