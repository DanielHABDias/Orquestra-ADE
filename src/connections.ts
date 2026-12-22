import { invoke, isTauri } from "@tauri-apps/api/core";
import { computed, ref } from "vue";
import type { AgentProfile } from "./domain";

// Availability of each provider, shared by the chat, the profile form and the settings page.
export const NIM_MODEL = "nvidia/nemotron-3.5-super-vl-120b-a12b";
export const remoteConnections = ["openai-api", "claude-api", "claude-code", "codex", "nim"];
export const cliModels = ["sonnet", "opus", "haiku"];
export const cliName = (model: string) => "Claude · " + model[0].toUpperCase() + model.slice(1);
export const codexStatus = ref("Verificando login do Codex…");
export const cliReady = ref(false);
export const cliStatus = ref("Verificando a conta Claude…");
export const cliChecking = ref(false);
export const cliSigningIn = ref(false);
export const nimAvailable = ref(false);
export const claudeModels = ref<[string, string][]>([]);
export const claudeStatus = ref("Claude Opus · verificando acesso");
const desktop = isTauri();

export async function checkCodex() {
  if (!desktop) return;
  try {
    await invoke("codex_status");
    codexStatus.value = "ChatGPT conectado pelo Codex CLI.";
  } catch (e) {
    codexStatus.value = String(e);
  }
}
export async function checkClaudeCode() {
  if (!desktop || cliChecking.value) return;
  cliChecking.value = true;
  try {
    await invoke("claude_code_status");
    cliReady.value = true;
    cliStatus.value = "Conectado pela assinatura. Usa os limites da sua conta.";
  } catch (e) {
    cliReady.value = false;
    cliStatus.value = String(e);
  } finally {
    cliChecking.value = false;
  }
}
/** Opens the official sign-in page in the browser and waits for the person to finish there. */
export async function signInClaude() {
  if (!desktop || cliSigningIn.value) return;
  cliSigningIn.value = true;
  cliStatus.value = "Conclua o login na página do Claude que abriu no navegador.";
  try {
    await invoke("claude_code_login");
    await checkClaudeCode();
  } catch (e) {
    cliReady.value = false;
    cliStatus.value = String(e);
  } finally {
    cliSigningIn.value = false;
  }
}
let revision = 0;
export async function updateNim() {
  const mine = ++revision;
  const available = await invoke<boolean>("nim_available").catch(() => false);
  if (mine === revision) nimAvailable.value = available;
}
async function checkClaudeApi() {
  try {
    claudeModels.value = await invoke<[string, string][]>("claude_models");
    claudeStatus.value = "Claude Opus · indisponível nesta conta";
  } catch (e) {
    claudeStatus.value = String(e);
  }
}
export function checkConnections() {
  if (!desktop) return;
  void updateNim();
  void checkClaudeCode();
  void checkClaudeApi();
}

type Choice = Pick<AgentProfile, "connection" | "model"> & { label: string };
export const choiceKey = (p: Pick<AgentProfile, "connection" | "model">) =>
  p.connection === "local" ? p.model : p.connection + ":" + p.model;
export const useModelChoices = (local: () => string[], current: () => AgentProfile | undefined) =>
  computed(() => {
    const choices: Choice[] = [...new Set([...local(), "orquestra-local"])].map((model) => ({
      connection: "local",
      model,
      label: model === "orquestra-local" ? "Qwen · local" : model,
    }));
    if (nimAvailable.value) choices.push({ connection: "nim", model: NIM_MODEL, label: "Nemotron · NVIDIA" });
    for (const model of cliModels) choices.push({ connection: "claude-code", model, label: cliName(model) });
    choices.push({ connection: "codex", model: "auto", label: "ChatGPT · Codex" });
    for (const [model, label] of claudeModels.value)
      choices.push({ connection: "claude-api", model, label: label + " · API paga" });
    const p = current();
    if (p && !choices.some((c) => choiceKey(c) === choiceKey(p)))
      choices.push({ connection: p.connection, model: p.model, label: p.model });
    return choices;
  });
