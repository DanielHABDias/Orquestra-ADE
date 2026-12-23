<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { inject, onMounted, ref } from "vue";
import { callKey } from "./useCall";
/** Teaches Atlas the owner's voice, so a call ignores everyone else. */
const lines = [
  "Atlas, como vai estar o tempo hoje e o que tenho na agenda?",
  "Atlas, abra o navegador e procure as últimas notícias da minha cidade.",
  "Atlas, me lembre daqui a dez minutos de fazer uma pausa e tomar água.",
];
const { active } = inject(callKey)!;
const known = ref({ available: false, learned: false, natural: false });
const step = ref(-1);
const recording = ref(false);
const problem = ref("");
const refresh = async () => (known.value = await invoke("owner_voice"));
onMounted(() => void refresh());
async function record() {
  recording.value = true;
  problem.value = "";
  try {
    if (await invoke<boolean>("learn_voice", { step: step.value })) {
      step.value = -1;
      await refresh();
    } else step.value++;
  } catch (e) {
    problem.value = String(e);
    if (problem.value.startsWith("Comece")) step.value = 0;
  } finally {
    recording.value = false;
  }
}
async function forget() {
  await invoke("forget_voice").catch((e) => (problem.value = String(e)));
  await refresh();
}
</script>
<template>
  <div v-if="known.available" class="setting owner-voice">
    <span>
      <strong>Reconhecer minha voz</strong>
      <small v-if="step < 0">{{ known.learned ? "O Atlas ignora outras vozes na chamada. Palavras muito curtas, como “sim”, não dão para comparar e são aceitas de qualquer pessoa." : "Leia três frases e o Atlas passa a ignorar outras vozes na chamada. A assinatura da voz fica só neste computador." }}</small>
      <template v-else>
        <small>Frase {{ step + 1 }} de 3. Clique em gravar e leia em voz alta. A gravação dura 5 segundos.</small>
        <q>{{ lines[step] }}</q>
      </template>
      <small v-if="problem" class="error" role="alert">{{ problem }}</small>
    </span>
    <span class="owner-actions">
      <template v-if="step >= 0">
        <button class="quiet-button" :disabled="recording" @click="step = -1">Cancelar</button>
        <button class="primary-button record-voice" :disabled="recording" @click="record">{{ recording ? "Gravando…" : "Gravar" }}</button>
      </template>
      <template v-else>
        <button v-if="known.learned" class="quiet-button forget-voice" :disabled="active" @click="forget">Esquecer</button>
        <button class="secondary-button learn-voice" :disabled="active" @click="step = 0; problem = ''">{{ known.learned ? "Ensinar de novo" : "Ensinar minha voz" }}</button>
      </template>
    </span>
  </div>
</template>
