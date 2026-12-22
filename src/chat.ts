import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { computed, onMounted, onUnmounted, ref } from "vue";
import {
  applyRunEvent,
  PRINCIPAL_ID,
  type AgentProfile,
  type ActiveRun,
  type Message,
  type RunRequest,
  type RunEvent,
  type MemoryNote,
  type EmbeddingStatus,
} from "./domain";
export function useChat() {
  const profiles = ref<AgentProfile[]>([]);
  const selectedId = ref(PRINCIPAL_ID);
  const current = computed(() =>
    profiles.value.find((a) => a.id === selectedId.value),
  );
  const sessionId = computed(() => `thread-${selectedId.value}`);
  const messages = ref<Message[]>([]);
  const memories = ref<MemoryNote[]>([]);
  const active = ref<ActiveRun | null>(null);
  const stopping = ref(false);
  const saving = ref(false);
  const loading = ref(false);
  const memoryWorking = ref(false);
  const profileWorking = ref(false);
  const error = ref("");
  const memoryError = ref("");
  const profileError = ref("");
  const desktop = isTauri();
  const engine = ref<"mock" | "local">("local");
  const localAvailable = ref(false);
  const localModels = ref<string[]>([]);
  const probing = ref(false);
  const embedding = ref<EmbeddingStatus>({
    available: false,
    indexed: 0,
    model: "",
  });
  const indexing = ref(false);
  let acknowledged = false,
    disposed = false;
  const generating = computed(() => active.value !== null);
  const busy = computed(
    () => generating.value || saving.value || loading.value,
  );
  async function refreshMemory() {
    const id = selectedId.value;
    const [notes, status] = await Promise.all([
      invoke<MemoryNote[]>("list_memories", { agentId: id }),
      invoke<EmbeddingStatus>("embedding_status", { agentId: id }),
    ]);
    if (id === selectedId.value) {
      memories.value = notes;
      embedding.value = status;
    }
  }
  async function selectAgent(id: string) {
    if (busy.value) return;
    loading.value = true;
    error.value = "";
    try {
      const loaded = await invoke<Message[]>("load_thread", { agentId: id });
      selectedId.value = id;
      messages.value = loaded;
      engine.value =
        profiles.value.find((a) => a.id === id)?.connection === "mock"
          ? "mock"
          : "local";
      await refreshMemory();
    } catch (cause) {
      error.value = String(cause);
    } finally {
      loading.value = false;
    }
  }
  async function probeLocal() {
    if (!desktop || probing.value) return;
    probing.value = true;
    try {
      const s = await invoke<{ available: boolean; models: string[] }>("local_status");
      localAvailable.value = s.available;
      localModels.value = [...new Set(s.models)];
    } catch {
      localAvailable.value = false;
      localModels.value = [];
    } finally {
      probing.value = false;
    }
  }
  function chooseEngine(value: "mock" | "local") {
    if (busy.value) return;
    engine.value = value;
  }
  async function persist() {
    saving.value = true;
    const owner = selectedId.value;
    const snapshot = messages.value
      .slice(-2)
      .map((m) => ({
        ...m,
        tools: (m.tools ?? []).map((a) => ({
          ...a,
          output: a.output.slice(0, 12000),
          screenshot: undefined,
        })),
      }));
    try {
      await invoke("append_turn", { agentId: owner, messages: snapshot });
    } catch {
      error.value = "Não foi possível guardar este turno na memória local.";
    } finally {
      saving.value = false;
    }
  }
  function fail(id: string, cause: unknown) {
    if (disposed || active.value?.runId !== id) return;
    const message = messages.value.find(
      (m) => m.id === active.value?.messageId,
    );
    if (message) message.status = "failed";
    active.value = null;
    stopping.value = false;
    error.value = String(cause);
    void persist();
  }
  async function requestStop(runId: string) {
    try {
      await invoke("cancel_run", { runId });
    } catch (cause) {
      if (!disposed && active.value?.runId === runId) {
        stopping.value = false;
        error.value = String(cause);
      }
    }
  }
  async function send(text: string, attachment?: { name: string; text: string }) {
    const prompt = text.trim();
    if (
      !desktop ||
      busy.value ||
      !prompt ||
      prompt.length > 8000 ||
      disposed ||
      !current.value
    )
      return false;
    error.value = "";
    const request: RunRequest = {
      runId: crypto.randomUUID(),
      sessionId: sessionId.value,
      messageId: crypto.randomUUID(),
      prompt,
      attachment: attachment?.text,
      engine: engine.value,
      agentId: selectedId.value,
    };
    messages.value.push(
      {
        id: crypto.randomUUID(),
        role: "user",
        text: attachment ? `${prompt}\n📎 ${attachment.name}` : prompt,
        status: "completed",
        tools: [],
      },
      {
        id: request.messageId,
        role: "assistant",
        text: "",
        status: "streaming",
        tools: [],
      },
    );
    active.value = { ...request, sequence: -1 };
    acknowledged = false;
    const channel = new Channel<RunEvent>();
    channel.onmessage = (event) => {
      if (disposed || !active.value) return;
      const message = messages.value.find(
        (m) => m.id === active.value?.messageId,
      );
      if (!message || !applyRunEvent(active.value, message, event)) return;
      if (event.type === "tool_result" && event.activity.name === "create_agent" && event.activity.status === "done") {
        void invoke<AgentProfile[]>("list_profiles")
          .then((items) => { if (!disposed) profiles.value = items; })
          .catch(() => { error.value = "O agente foi criado. Reabra o aplicativo para atualizar a lista."; });
      }
      if (message.status !== "streaming") {
        if (event.type === "failed") error.value = event.message;
        active.value = null;
        stopping.value = false;
        void persist();
      }
    };
    try {
      await invoke("start_run", { request, onEvent: channel });
      acknowledged = true;
      if (disposed || (active.value?.runId === request.runId && stopping.value))
        await requestStop(request.runId);
    } catch (cause) {
      fail(request.runId, cause);
    }
    return true;
  }
  async function stop() {
    if (!active.value || stopping.value) return;
    stopping.value = true;
    if (acknowledged) await requestStop(active.value.runId);
  }
  async function answerTool(callId: string, allow: boolean) {
    try {
      await invoke("answer_tool", { callId, allow });
      for (const m of messages.value)
        for (const a of m.tools ?? [])
          if (a.callId === callId && a.status === "pending") a.status = allow ? "running" : "denied";
    } catch (cause) {
      error.value = String(cause);
    }
  }
  async function saveProfile(profile: AgentProfile) {
    if (busy.value || profileWorking.value) return false;
    profileWorking.value = true;
    profileError.value = "";
    try {
      await invoke("save_profile", { profile });
      profiles.value = await invoke<AgentProfile[]>("list_profiles");
      await selectAgent(profile.id);
      return true;
    } catch (cause) {
      profileError.value = String(cause);
      return false;
    } finally {
      profileWorking.value = false;
    }
  }
  async function addMemory(content: string) {
    if (!desktop || memoryWorking.value || !content.trim()) return false;
    memoryWorking.value = true;
    memoryError.value = "";
    try {
      await invoke("add_memory", {
        agentId: selectedId.value,
        id: crypto.randomUUID(),
        content,
      });
      await refreshMemory();
      return true;
    } catch (cause) {
      memoryError.value = String(cause);
      return false;
    } finally {
      memoryWorking.value = false;
    }
  }
  async function deleteMemory(id: string) {
    if (memoryWorking.value) return;
    memoryWorking.value = true;
    try {
      await invoke("delete_memory", { agentId: selectedId.value, id });
      await refreshMemory();
    } catch (cause) {
      memoryError.value = String(cause);
    } finally {
      memoryWorking.value = false;
    }
  }
  async function indexMemory() {
    if (indexing.value) return;
    indexing.value = true;
    memoryError.value = "";
    try {
      await invoke("index_memory", { agentId: selectedId.value });
      await refreshMemory();
    } catch (cause) {
      memoryError.value = String(cause);
    } finally {
      indexing.value = false;
    }
  }
  async function refreshProfiles() {
    if (!desktop || disposed) return;
    try {
      const list = await invoke<AgentProfile[]>("list_profiles");
      if (!disposed) profiles.value = list;
    } catch {
      // The current profile remains usable if a background refresh fails.
    }
  }
  onMounted(async () => {
    if (!desktop) return;
    window.addEventListener("focus", refreshProfiles);
    try {
      profiles.value = await invoke<AgentProfile[]>("list_profiles");
      await selectAgent(PRINCIPAL_ID);
      void probeLocal();
    } catch (cause) {
      error.value = String(cause);
    }
  });
  onUnmounted(() => {
    disposed = true;
    window.removeEventListener("focus", refreshProfiles);
    if (active.value && acknowledged) void requestStop(active.value.runId);
  });
  return {
    profiles,
    selectedId,
    current,
    sessionId,
    messages,
    memories,
    generating,
    busy,
    saving,
    stopping,
    loading,
    error,
    memoryError,
    memoryWorking,
    profileWorking,
    profileError,
    desktop,
    engine,
    localAvailable,
    localModels,
    probing,
    embedding,
    indexing,
    probeLocal,
    chooseEngine,
    send,
    stop,
    selectAgent,
    saveProfile,
    addMemory,
    deleteMemory,
    indexMemory,
    answerTool,
  };
}
