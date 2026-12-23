<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { computed, onMounted, onUnmounted, ref } from "vue";
import { PRINCIPAL_ID, type AppSettings } from "./domain";
import {
  checkClaudeCode, checkCodex, claudeModels, claudeStatus, cliChecking, cliReady, cliSigningIn, cliStatus, signInClaude, codexStatus, nimAvailable, updateNim,
} from "./connections";
import { useSharedChat } from "./chat";
import OwnerVoice from "./OwnerVoice.vue";
import Icon from "./Icon.vue";
const settings = defineModel<AppSettings>({ required: true });
defineProps<{ theme: "auto" | "light" | "dark" }>();
defineEmits<{ close: []; edit: []; workflows: []; memory: []; tools: []; diagnostics: []; theme: ["auto" | "light" | "dark"] }>();
const themes = [["auto", "Sistema"], ["light", "Claro"], ["dark", "Escuro"]] as const;
const { current, profiles, desktop, saveProfile, profileWorking } = useSharedChat();
const atlas = computed(() => profiles.value.find((p) => p.id === PRINCIPAL_ID));
/** Atlas and every agent still on Codex, so one click moves the whole team. */
const movable = computed(() =>
  profiles.value.filter((p) => p.connection === "codex" || (p.id === PRINCIPAL_ID && p.connection !== "claude-code")),
);
async function moveToClaude() {
  for (const p of [...movable.value]) if (!(await saveProfile({ ...p, connection: "claude-code", model: "sonnet" }))) break;
}
const settingError = ref("");
const city = ref(settings.value.city);
const reminders = ref<[number, string, string][]>([]);
const loadReminders = async () => {
  reminders.value = await invoke<[number, string, string][]>("pending_reminders").catch(() => []);
};
onMounted(() => {
  if (!desktop) return;
  void checkCodex();
  void changeFolder(null);
  void loadReminders();
});
async function change(key: string, value: string) {
  settingError.value = "";
  try {
    await invoke("set_setting", { key, value });
    settings.value = await invoke<AppSettings>("get_settings");
  } catch (cause) {
    settingError.value = String(cause);
  }
}
const toggle = (key: string, on: boolean) => change(key, on ? "1" : "0");
async function dismiss(id: number) {
  await invoke("dismiss_reminder", { id }).catch((cause) => (settingError.value = String(cause)));
  await loadReminders();
}
const folderPath=ref(""), folderGranted=ref(""), folderError=ref(""),folderBusy=ref(false)
async function changeFolder(value:string|null){
  folderBusy.value=true
  folderError.value=""
  try {
    folderGranted.value=await invoke<string>("atlas_folder",{value})
    folderPath.value=folderGranted.value
  } catch(e){folderError.value=String(e)}
  finally{folderBusy.value=false}
}
const revealNode = ref<HTMLElement>();
const showingKey = ref(false);
const requestingKey = ref(false);
const revealError = ref(false);
let revealTimer: number | undefined;
let revealSequence = 0;
function conceal() {
  ++revealSequence;
  window.clearTimeout(revealTimer);
  if (revealNode.value) revealNode.value.textContent = "";
  showingKey.value = requestingKey.value = revealError.value = false;
}
async function toggleKey(event: MouseEvent) {
  if (!event.isTrusted) return;
  if (showingKey.value || requestingKey.value) return conceal();
  const button = event.currentTarget as HTMLButtonElement;
  button.focus();
  if (!document.hasFocus() || !vaultPresent.value || vaultBusy.value) return;
  const id = ++revealSequence;
  requestingKey.value = true;
  revealError.value = false;
  try {
    const secret = await invoke<string>("nim_reveal_key");
    if (id !== revealSequence) return;
    if (document.activeElement !== button || !document.hasFocus() || !revealNode.value || !button.closest("details[open]")) return conceal();
    revealNode.value.textContent = secret;
    showingKey.value = true;
    revealTimer = window.setTimeout(conceal, 10000);
  } catch {
    if (id === revealSequence) revealError.value = true;
  } finally { if (id === revealSequence) requestingKey.value = false; }
}
onMounted(() => {
  window.addEventListener("blur",conceal);
  document.addEventListener("visibilitychange",conceal);
});
onUnmounted(() => {
  conceal();
  window.removeEventListener("blur",conceal);
  document.removeEventListener("visibilitychange",conceal);
});
const nimField = ref<HTMLInputElement>();
const vaultPresent = ref<boolean | null>(null);
const vaultBusy = ref(false);
const vaultError = ref("");
const confirmRemoval = ref(false);
async function manageVault(action: "check" | "save" | "remove") {
  if (!desktop || vaultBusy.value) return;
  conceal();
  vaultBusy.value = true;
  vaultError.value = "";
  confirmRemoval.value = false;
  try {
    if (action === "save") {
      const input = nimField.value;
      if (!input?.value.trim()) {
        vaultError.value = "Cole a chave antes de salvar.";
        return;
      }
      const saved = invoke<void>("nim_save_key", { value: input.value });
      input.value = "";
      await saved;
    } else if (action === "remove") {
      await invoke<void>("nim_remove_key");
    }
    vaultPresent.value = await invoke<boolean>("nim_vault_present");
    await updateNim();
  } catch (error) {
    vaultPresent.value = null;
    vaultError.value = typeof error === "string" && error.startsWith("Confira a chave")
      ? "Confira a chave e tente novamente."
      : "Cofre do Linux indisponível ou bloqueado. Desbloqueie o cofre e tente novamente.";
  } finally {
    if (nimField.value) nimField.value.value = "";
    vaultBusy.value = false;
  }
}
function connectionToggle(event: Event) {
  conceal();
  confirmRemoval.value = false;
  if (nimField.value) nimField.value.value = "";
  if ((event.target as HTMLDetailsElement).open) void manageVault("check");
}
</script>
<template>
  <section class="page settings-page" aria-labelledby="settings-title">
    <header class="page-header">
      <div><h1 id="settings-title">Ajustes</h1></div>
      <button class="quiet-button" @click="$emit('close')">Voltar à conversa</button>
    </header>

    <h2 class="block-title">Conta Claude</h2>
    <div class="settings-group claude-account">
      <div class="setting">
        <span><strong>{{ cliReady ? "Claude conectado" : "Conectar o Claude" }}</strong><small class="cli-status">{{ cliStatus }}</small></span>
        <button v-if="cliReady" class="quiet-button cli-check" :disabled="cliChecking" @click="checkClaudeCode">Verificar</button>
        <button v-else class="primary-button cli-login" :disabled="cliSigningIn || cliChecking || !desktop" @click="signInClaude">{{ cliSigningIn ? "Aguardando o navegador…" : "Entrar com Claude" }}</button>
      </div>
      <div v-if="cliReady && movable.length" class="setting">
        <span><strong>Usar o Claude na equipe</strong><small>Troca o modelo de {{ movable.map((p) => p.name).join(", ") }}. Instruções, skills e histórico continuam iguais.</small></span>
        <button class="quiet-button move-claude" :disabled="profileWorking" @click="moveToClaude">Trocar</button>
      </div>
    </div>

    <h2 class="block-title">Assistente</h2>
    <div class="settings-group">
      <label class="setting">
        <span><strong>Modo assistente</strong><small>O Atlas encadeia ações, usa o computador e delega sem pedir a cada mensagem. Seus pedidos, a conversa recente e os resultados vão para o provedor escolhido, Claude ou NVIDIA. Tela, arquivos, texto copiado e memórias continuam pedindo sua confirmação. Durante uma chamada de voz, janelas, tela, busca de arquivos e memórias ficam liberadas.</small></span>
        <span class="switch"><input type="checkbox" class="assistant-mode" :checked="settings.assistantMode" @change="toggle('assistant_mode', !settings.assistantMode)" /><span></span></span>
      </label>
      <p v-if="settings.assistantMode && !['nim', 'claude-code'].includes(atlas?.connection ?? '')" class="hint inset">
        O encadeamento de ações precisa do Claude ou do Nemotron. Escolha um deles no topo da conversa do Atlas. Com outros modelos, os comandos diretos continuam funcionando.
      </p>
      <label class="setting">
        <span><strong>Gmail e Google Agenda</strong><small>O Atlas consulta e-mails e compromissos pelo Claude, só para leitura. Precisa do modo assistente, de um modelo Claude e dos conectores do Google ligados na sua conta em claude.ai.</small></span>
        <span class="switch"><input type="checkbox" class="google-access" :checked="settings.google" @change="toggle('claude_google', !settings.google)" /><span></span></span>
      </label>
      <label class="setting">
        <span><strong>Ler respostas em voz alta</strong><small>Usa uma voz deste computador, sem internet.</small></span>
        <span class="switch"><input type="checkbox" :checked="settings.speak" @change="toggle('speak', !settings.speak)" /><span></span></span>
      </label>
      <label class="setting">
        <span><strong>Chamada só com a palavra “Atlas”</strong><small>Na chamada, ele só responde quando você disser “Atlas”. Útil com outras pessoas por perto ou som ligado.</small></span>
        <span class="switch"><input type="checkbox" class="wake-only" :checked="settings.wakeOnly" @change="toggle('call_wake', !settings.wakeOnly)" /><span></span></span>
      </label>
      <OwnerVoice v-if="desktop" />
      <label class="setting">
        <span><strong>Atalho Ctrl + Alt + A</strong><small>Chama o Atlas de qualquer programa. O aplicativo precisa estar aberto e a sessão ser X11.</small></span>
        <span class="switch"><input type="checkbox" class="hotkey" :checked="settings.hotkey" @change="toggle('hotkey', !settings.hotkey)" /><span></span></span>
      </label>
      <label class="setting">
        <span><strong>Avisos do computador</strong><small>Quando você está em outro programa, avisa que um agente terminou ou precisa de você. O aviso não mostra o conteúdo.</small></span>
        <span class="switch"><input type="checkbox" class="notify" :checked="settings.notify" @change="toggle('notify', !settings.notify)" /><span></span></span>
      </label>
      <label class="setting">
        <span><strong>Contar tempo de uso dos aplicativos</strong><small>Guarda neste computador só o nome do programa e os minutos. Depois pergunte “quanto tempo usei cada aplicativo?”.</small></span>
        <span class="switch"><input type="checkbox" class="track-apps" :checked="settings.trackApps" @change="toggle('track_apps', !settings.trackApps)" /><span></span></span>
      </label>
      <label class="setting">
        <span><strong>Lembrar a conversa nos outros agentes</strong><small>Envia as últimas mensagens a cada pedido para agentes do ChatGPT, Claude e NVIDIA. Desligado, cada pedido vai sozinho.</small></span>
        <span class="switch"><input type="checkbox" :checked="settings.shareHistory" @change="toggle('share_history', !settings.shareHistory)" /><span></span></span>
      </label>
      <label class="setting">
        <span><strong>Sua cidade</strong><small>Para o clima e o resumo do dia.</small></span>
        <input v-model="city" class="city" maxlength="80" placeholder="Cidade" @change="change('city', city)" />
      </label>
      <div v-if="reminders.length" class="setting stacked">
        <strong>Lembretes</strong>
        <p v-for="[id, when, text] in reminders" :key="id" class="reminder"><Icon name="clock" /><span>{{ text }}<small>{{ when }}</small></span>
          <button class="icon-button" :aria-label="'Cancelar ' + text" @click="dismiss(id)"><Icon name="close" /></button></p>
      </div>
    </div>
    <p v-if="settingError" class="error" role="alert">{{ settingError }}</p>

    <h2 class="block-title">Acesso e contas</h2>
    <div class="settings-group settings-list">
      <details class="connection-settings atlas-folder">
        <summary class="nav-item"><Icon name="book"/> Pasta do Atlas <Icon name="chevron"/></summary>
        <div>
          <p>Com Nemotron, o Atlas pode listar, localizar, ler, criar documentos vazios e renomear arquivos .txt, .md e .csv nesta pasta. Cada ação pede confirmação. O resultado fica no histórico local.</p>
          <p>Use uma pasta própria sem escrita para terceiros, dentro da sua pasta pessoal ou de /tmp. Exemplo de pedido no chat — “Liste a pasta autorizada”.</p>
          <label>Caminho absoluto <input class="folder-path" v-model="folderPath" :disabled="folderBusy" placeholder="/home/usuario/Documentos/Atlas"/></label>
          <button class="primary-button folder-grant" :disabled="folderBusy || !folderPath.trim()" @click="changeFolder(folderPath)">Autorizar pasta</button>
          <p class="folder-active" role="status">{{folderGranted || "Nenhuma pasta autorizada"}}</p>
          <button v-if="folderGranted" class="quiet-button folder-revoke" :disabled="folderBusy" @click="changeFolder('')">Revogar acesso</button>
          <p v-if="folderError" role="alert">{{ folderError }}</p>
        </div>
      </details>
      <details class="connection-settings" @toggle="connectionToggle">
        <summary class="nav-item"><Icon name="lock" /> Conexões e credenciais <Icon name="chevron" /></summary>
        <div>
          <p>Não cole chaves no chat. A chave NVIDIA fica no cofre do Linux.</p>
          <dl>
            <dt>ChatGPT · Codex</dt>
            <dd>{{codexStatus}} <button class="quiet-button" @click="checkCodex">Verificar</button></dd>
            <dt>Anthropic API · cobrança separada</dt>
            <dd>{{ claudeModels.length ? "Modelos disponíveis na conversa" : claudeStatus }}<br><code>ORQUESTRA_ANTHROPIC_API_KEY</code></dd>
            <dt>OpenAI API</dt>
            <dd><code>ORQUESTRA_OPENAI_API_KEY</code></dd>
            <dt>NVIDIA NIM</dt>
            <dd class="nim-vault">
              <span role="status" class="vault-status">{{ vaultBusy ? "Aguarde…" : vaultError || (vaultPresent ? "Chave salva no cofre" : nimAvailable ? "Chave disponível no ambiente" : "Chave não configurada") }}</span>
              <div v-if="vaultPresent && !vaultError && !vaultBusy && !confirmRemoval" class="stored-key">
                <span v-show="!showingKey" aria-hidden="true">••••••••</span>
                <span ref="revealNode" class="vault-revealed" v-show="showingKey"></span>
                <button type="button" class="icon-button vault-eye" :aria-label="showingKey ? 'Ocultar chave NVIDIA' : 'Mostrar chave NVIDIA por dez segundos'" :aria-pressed="showingKey" @click="toggleKey" @blur="conceal" @keydown.esc="conceal"><Icon :name="showingKey ? 'hidden' : 'eye'"/></button>
                <span v-if="revealError">Não foi possível exibir a chave.</span>
              </div>
              <button v-if="vaultError" class="quiet-button vault-retry" @click="manageVault('check')">Tentar novamente</button>
              <div class="vault-controls" v-else-if="!confirmRemoval">
                <input ref="nimField" type="password" autocomplete="off" autocapitalize="none" :spellcheck="false" maxlength="1024"
                  aria-label="Chave NVIDIA NIM" placeholder="Cole a chave NVIDIA" :disabled="vaultBusy || vaultPresent===null"
                  @keydown.enter.prevent="manageVault('save')"/>
                <button class="primary-button vault-save" :disabled="vaultBusy || vaultPresent===null" @click="manageVault('save')">{{ vaultPresent ? "Substituir" : "Salvar" }}</button>
                <button v-if="vaultPresent" class="quiet-button vault-remove" :disabled="vaultBusy" @click="confirmRemoval=true">Remover</button>
              </div>
              <div v-else class="vault-controls">
                <span>Remover a chave do cofre?</span>
                <button class="quiet-button" @click="confirmRemoval=false">Cancelar</button>
                <button class="quiet-button vault-confirm" @click="manageVault('remove')">Confirmar remoção</button>
              </div>
            </dd>
          </dl>
          <p>O uso de APIs pode gerar cobranças separadas das assinaturas.</p>
        </div>
      </details>
    </div>

    <h2 class="block-title">Aparência</h2>
    <div class="settings-group">
      <div class="setting">
        <span><strong>Tema</strong><small>“Sistema” acompanha o tema do computador.</small></span>
        <div class="segmented" role="group" aria-label="Tema"><button v-for="[id, name] in themes" :key="id" :aria-pressed="theme === id" @click="$emit('theme', id)">{{ name }}</button></div>
      </div>
    </div>

    <h2 class="block-title">Aplicativo</h2>
    <div class="settings-group settings-list">
      <button class="nav-item edit-profile" :disabled="!current" @click="$emit('edit')"><Icon name="users" /> Editar perfil de {{ current?.name }}</button>
      <button class="nav-item memory-nav" @click="$emit('memory')"><Icon name="brain" /> Memória de {{ current?.name }}</button>
      <button class="nav-item workflow-open" @click="$emit('workflows')"><Icon name="link" /> Fluxos</button>
      <button class="nav-item tools-nav" @click="$emit('tools')"><Icon name="cpu" /> Verificar ferramentas</button>
      <button class="nav-item diagnostics-button" @click="$emit('diagnostics')"><Icon name="refresh" /> Diagnóstico</button>
    </div>
  </section>
</template>
