<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { computed, inject } from "vue";
import { phaseLabels } from "./call";
import { cliReady, cliSigningIn, signInClaude } from "./connections";
import type { AppSettings } from "./domain";
import Icon from "./Icon.vue";
import Markdown from "./markdown";
import Orb from "./Orb.vue";
import { callKey } from "./useCall";
const settings = defineModel<AppSettings>({ required: true });
defineEmits<{ chat: []; link: [string] }>();
const call = inject(callKey)!;
const { active, intro, starting, muted, phase, level, heard, answer, pending, question, steps, problem, stranger, atlas, capable } = call;
const provider = computed(() => (capable.value && atlas.value?.connection === "nim" ? "NVIDIA" : "Anthropic"));
async function wake(on: boolean) {
  await invoke("set_setting", { key: "call_wake", value: on ? "1" : "0" }).catch((e) => (problem.value = String(e)));
  settings.value = await invoke<AppSettings>("get_settings");
}
</script>
<template>
  <section class="call-stage" :class="phase" aria-label="Chamada com o Atlas">
    <template v-if="!active && intro">
      <Orb phase="ready" :level="0" />
      <h1>Falar com o Atlas</h1>
      <p class="call-lead">Peça em voz alta e ele usa o computador por você, até encerrar a chamada.</p>
      <ul class="call-terms">
        <li><Icon name="screen" /><span>Ele vê e usa as janelas abertas sem pedir a cada passo. O que aparece nelas, seus pedidos, a conversa recente e nomes de arquivos encontrados vão para a {{ provider }}. Sua voz é transcrita neste computador.</span></li>
        <li><Icon name="lock" /><span>Antes de enviar, apagar, comprar, fechar programas ou desligar, ele pergunta. Responda “sim” ou “não”.</span></li>
        <li><Icon name="square" /><span>Para interromper, diga “pare” ou aperte Esc duas vezes.</span></li>
      </ul>
      <label class="call-wake"><span class="switch"><input type="checkbox" :checked="settings.wakeOnly" @change="wake(!settings.wakeOnly)" /><span></span></span> Só responder quando eu disser “Atlas”</label>
      <p v-if="!capable && cliReady" class="hint">O Atlas passa a usar o Claude, com os limites da sua assinatura.</p>
      <p v-if="problem" class="error" role="alert">{{ problem }}</p>
      <div class="call-actions">
        <button class="quiet-button" @click="intro = false">Agora não</button>
        <button v-if="!capable && !cliReady" class="primary-button" :disabled="cliSigningIn" @click="signInClaude">{{ cliSigningIn ? "Aguardando o navegador…" : "Entrar com Claude" }}</button>
        <button v-else class="primary-button call-begin" :disabled="starting" @click="call.begin()"><Icon name="phone" /> {{ starting ? "Ligando…" : "Iniciar chamada" }}</button>
      </div>
    </template>
    <template v-else>
      <Orb :phase="phase" :level="level" />
      <p class="call-phase" role="status">{{ phaseLabels[phase] }}</p>
      <div class="call-words">
        <p v-if="heard" class="call-heard">“{{ heard }}”</p>
        <div v-if="pending" class="call-question">
          <strong>{{ question }}</strong>
          <small v-if="pending.args.motivo">{{ pending.args.motivo }}</small>
          <span><button class="primary-button" @click="call.reply(true)">Sim</button><button class="secondary-button" @click="call.reply(false)">Não</button></span>
        </div>
        <ul v-else-if="steps.length" class="call-steps"><li v-for="s in steps" :key="s.id" :class="s.status"><i></i>{{ s.text }}</li></ul>
        <Markdown v-if="answer?.text && heard && !pending" class="call-answer" :text="answer.text" @open="$emit('link', $event)" />
        <p v-if="stranger" class="hint" role="status">Ouvi uma voz diferente da sua e ignorei.</p>
        <p v-if="!heard" class="call-tips">Experimente: “abre a calculadora e soma 12 com 30”, “o que está na minha tela?” ou “desce a página”.</p>
        <p v-if="problem" class="error" role="alert">{{ problem }}</p>
      </div>
      <div class="call-controls">
        <button class="call-round" :class="{ off: muted }" :aria-pressed="muted" @click="call.mute()"><Icon :name="muted ? 'micoff' : 'mic'" /><span>{{ muted ? "Ligar" : "Mudo" }}</span></button>
        <button v-if="phase === 'working' || phase === 'speaking'" class="call-round" @click="call.halt()"><Icon name="square" /><span>Parar</span></button>
        <button class="call-round" @click="$emit('chat')"><Icon name="chat" /><span>Conversa</span></button>
        <button class="call-round end" @click="call.end()"><Icon name="hangup" /><span>Encerrar</span></button>
      </div>
    </template>
  </section>
</template>
