import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { computed, inject, onMounted, onUnmounted, reactive, ref, type InjectionKey } from "vue";
import {
  applyRunEvent,
  PRINCIPAL_ID,
  type ActiveRun,
  type AgentProfile,
  type Attachment,
  type EmbeddingStatus,
  type MemoryNote,
  type Message,
  type RunEvent,
  type RunRequest,
  type Waiting,
} from "./domain";

interface Thread {
  messages: Message[];
  loaded: boolean;
  /** Older messages remain on disk. */
  more: boolean;
  active: ActiveRun | null;
  acknowledged: boolean;
  stopping: boolean;
  saving: boolean;
  unread: boolean;
  error: string;
  queue: Waiting[];
  /** Waits for the person: after a stop, a failure or a restart. */
  paused: boolean;
  /** The request being answered. Closing the app midway keeps it. */
  asked: Waiting | null;
}
const PAGE = 120;
export type AgentState = "waiting" | "working" | "failed" | "unread" | "idle";

export function useChat() {
  const desktop = isTauri();
  const profiles = ref<AgentProfile[]>([]);
  const selectedId = ref(PRINCIPAL_ID);
  const current = computed(() => profiles.value.find((a) => a.id === selectedId.value));
  const threads = reactive<Record<string, Thread>>({});
  const thread = (id: string): Thread =>
    (threads[id] ??= {
      messages: [],
      loaded: false,
      more: false,
      active: null,
      acknowledged: false,
      stopping: false,
      saving: false,
      unread: false,
      error: "",
      queue: [],
      paused: false,
      asked: null,
    });
  thread(PRINCIPAL_ID);
  const open = computed(() => threads[selectedId.value]);
  const messages = computed(() => open.value.messages);
  const generating = computed(() => !!open.value.active);
  const stopping = computed(() => open.value.stopping);
  const loading = ref(false);
  const busy = computed(() => generating.value || open.value.saving || loading.value);
  const error = computed({
    get: () => open.value.error,
    set: (value: string) => {
      open.value.error = value;
    },
  });
  const memories = ref<MemoryNote[]>([]);
  const memoryWorking = ref(false);
  const memoryError = ref("");
  const profileWorking = ref(false);
  const profileError = ref("");
  const engine = ref<"mock" | "local">("local");
  const localAvailable = ref(false);
  const localModels = ref<string[]>([]);
  const probing = ref(false);
  const embedding = ref<EmbeddingStatus>({ available: false, indexed: 0, model: "" });
  const indexing = ref(false);
  const finished = new Set<(agentId: string, message: Message) => void>();
  let disposed = false;

  function stateOf(id: string): AgentState {
    const t = threads[id];
    if (!t) return "idle";
    if (t.active)
      return t.messages.at(-1)?.tools?.some((a) => a.status === "pending") ? "waiting" : "working";
    if (!t.unread) return "idle";
    return t.messages.at(-1)?.status === "failed" ? "failed" : "unread";
  }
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
  /** Opening reads only the end of each conversation, or as much as is already on screen. */
  async function readEnd(id: string) {
    const limit = Math.max(PAGE, thread(id).messages.length);
    const list = await invoke<Message[]>("load_thread", { agentId: id, limit });
    return { list, more: list.length === limit };
  }
  /** Puts older messages before the ones on screen and tells how many came. */
  async function loadEarlier(id: string, all = false) {
    const t = thread(id);
    // The turn in progress may not be saved yet, so two repeated messages may come and are dropped.
    const skip = Math.max(0, t.messages.length - 2), limit = all ? 10_000 : PAGE;
    try {
      const list = await invoke<Message[]>("load_thread", { agentId: id, limit, skip });
      const known = new Set(t.messages.map((m) => m.id));
      const older = list.filter((m) => !known.has(m.id));
      t.messages.unshift(...older);
      t.more = list.length === limit;
      return older.length;
    } catch (cause) {
      t.error = String(cause);
      return 0;
    }
  }
  async function loadThread(id: string) {
    const t = thread(id);
    if (t.active || t.saving) return;
    const { list: loaded, more } = await readEnd(id);
    const waiting = t.loaded ? [] : await invoke<Waiting[]>("load_queue", { agentId: id }).catch(() => []);
    // A run may have started while the history was loading.
    if (t.active || t.saving) return;
    t.messages = loaded;
    t.more = more;
    t.loaded = true;
    if (waiting.length && !t.queue.length) {
      t.queue = waiting;
      t.paused = true;
    }
  }
  async function selectAgent(id: string) {
    const t = thread(id);
    selectedId.value = id;
    t.unread = false;
    engine.value = profiles.value.find((a) => a.id === id)?.connection === "mock" ? "mock" : "local";
    loading.value = !t.loaded;
    try {
      await loadThread(id);
      loading.value = false;
      await refreshMemory();
    } catch (cause) {
      t.error = String(cause);
    } finally {
      if (id === selectedId.value) loading.value = false;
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
    if (!busy.value) engine.value = value;
  }
  async function settle(id: string) {
    const t = thread(id);
    const answer = t.messages.at(-1);
    t.active = null;
    t.stopping = false;
    t.saving = true;
    t.unread = id !== selectedId.value;
    const snapshot = t.messages.slice(-2).map((m) => ({
      ...m,
      tools: (m.tools ?? []).map((a) => ({
        ...a,
        output: a.output.slice(0, 12000),
        screenshot: undefined,
      })),
    }));
    try {
      await invoke("append_turn", { agentId: id, messages: snapshot });
    } catch {
      t.error = "Não foi possível guardar este turno na memória local.";
    } finally {
      t.saving = false;
    }
    if (t.asked) {
      t.asked = null;
      keepQueue(id);
    }
    if (answer) for (const listener of finished) listener(id, answer);
    if (answer?.status !== "completed" && t.queue.length) t.paused = true;
    advance(id);
  }
  function keepQueue(id: string) {
    const t = thread(id);
    void invoke("save_queue", { agentId: id, items: [...(t.asked ? [t.asked] : []), ...t.queue].slice(0, 20) }).catch(() => {
      thread(id).error = "Não consegui guardar a fila. Ela vale só enquanto o aplicativo estiver aberto.";
    });
  }
  function unqueue(id: string, item: string) {
    const t = thread(id);
    const found = t.queue.find((q) => q.id === item);
    t.queue = t.queue.filter((q) => q.id !== item);
    if (!t.queue.length) t.paused = false;
    keepQueue(id);
    return found?.text ?? "";
  }
  function advance(id: string) {
    const t = thread(id);
    if (disposed || t.paused || t.active || t.saving) return;
    const next = t.queue.shift();
    if (!next) return;
    keepQueue(id);
    void sendTo(id, next.text);
  }
  function resumeQueue(id: string) {
    thread(id).paused = false;
    advance(id);
  }
  async function requestStop(id: string, runId: string) {
    try {
      await invoke("cancel_run", { runId });
    } catch (cause) {
      const t = thread(id);
      if (!disposed && t.active?.runId === runId) {
        t.stopping = false;
        t.error = String(cause);
      }
    }
  }
  /** Runs in the agent's own conversation, whether or not it is on screen. */
  async function sendTo(
    id: string,
    text: string,
    attachment?: Attachment,
    mode: "mock" | "local" = "local",
  ) {
    const t = thread(id);
    const prompt = text.trim();
    if (!desktop || disposed || !prompt || prompt.length > 8000 || !profiles.value.some((p) => p.id === id))
      return false;
    if (t.active || t.saving) {
      if (attachment) {
        t.error = "Espere a resposta terminar para enviar um anexo.";
        return false;
      }
      if (t.queue.length >= 20) {
        t.error = "A fila aceita até 20 pedidos.";
        return false;
      }
      t.queue.push({ id: crypto.randomUUID(), text: prompt });
      keepQueue(id);
      return true;
    }
    t.error = "";
    const request: RunRequest = {
      runId: crypto.randomUUID(),
      sessionId: `thread-${id}`,
      messageId: crypto.randomUUID(),
      prompt,
      attachment: attachment?.text,
      image: attachment?.image,
      engine: mode,
      agentId: id,
    };
    // Claimed before the first await, so two quick sends cannot both start.
    t.active = { ...request, sequence: -1 };
    t.acknowledged = false;
    if (!t.loaded)
      try {
        const { list: loaded, more } = await readEnd(id);
        const waiting = await invoke<Waiting[]>("load_queue", { agentId: id });
        t.messages = loaded;
        t.more = more;
        t.loaded = true;
        if (waiting.length) {
          t.queue = [...waiting, ...t.queue];
          t.paused = true;
        }
      } catch (cause) {
        t.active = null;
        t.error = String(cause);
        return false;
      }
    t.messages.push(
      {
        id: crypto.randomUUID(),
        role: "user",
        text: attachment ? `${prompt}\n📎 ${attachment.name}` : prompt,
        status: "completed",
        tools: attachment
          ? [{ callId: crypto.randomUUID(), name: "attachment", args: { name: attachment.name }, status: "done", output: attachment.text }]
          : [],
        createdAt: Date.now(),
      },
      { id: request.messageId, role: "assistant", text: "", status: "streaming", tools: [], createdAt: Date.now() },
    );
    // An attachment is not kept, so its request cannot be repeated later.
    if (mode === "local" && !attachment) {
      t.asked = { id: crypto.randomUUID(), text: prompt };
      keepQueue(id);
    }
    const channel = new Channel<RunEvent>();
    // Models send a few letters at a time. Joining what arrives in 40 ms avoids redrawing for each.
    let held: Extract<RunEvent, { type: "delta" }> | undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const flush = () => {
      clearTimeout(timer);
      timer = undefined;
      const event = held;
      held = undefined;
      if (event) take(event);
    };
    channel.onmessage = (event) => {
      if (event.type === "delta") {
        if (held && event.sequence <= held.sequence) return;
        held = held ? { ...event, text: held.text + event.text } : event;
        timer ??= setTimeout(flush, 40);
        return;
      }
      flush();
      take(event);
    };
    const take = (event: RunEvent) => {
      if (disposed || t.active?.runId !== event.runId) return;
      const message = t.messages.find((m) => m.id === event.messageId);
      if (!message || !applyRunEvent(t.active, message, event)) return;
      if (event.type === "tool_result" && event.activity.status === "done") {
        if (event.activity.name === "create_agent") void refreshProfiles();
        const worker = event.activity.args.agentId;
        if (typeof worker === "string" && worker && worker !== id) {
          thread(worker).unread = worker !== selectedId.value;
          void loadThread(worker).catch(() => {});
        }
      }
      if (message.status !== "streaming") {
        if (event.type === "failed") t.error = event.message;
        void settle(id);
      }
    };
    try {
      await invoke("start_run", { request, onEvent: channel });
      t.acknowledged = true;
      if (disposed || (t.active?.runId === request.runId && t.stopping)) await requestStop(id, request.runId);
    } catch (cause) {
      if (!disposed && t.active?.runId === request.runId) {
        const message = t.messages.find((m) => m.id === request.messageId);
        if (message) message.status = "failed";
        t.error = String(cause);
        void settle(id);
      }
    }
    return true;
  }
  const send = (text: string, attachment?: Attachment) =>
    loading.value ? Promise.resolve(false) : sendTo(selectedId.value, text, attachment, engine.value);
  /** What was waiting stays there, paused. In a call, "pare" drops it too. */
  async function stop(id = selectedId.value, drop = false) {
    const t = thread(id);
    if (t.queue.length) {
      if (drop) t.queue = [];
      t.paused = !drop;
      if (drop) keepQueue(id);
    }
    if (!t.active || t.stopping) return;
    t.stopping = true;
    if (t.acknowledged) await requestStop(id, t.active.runId);
  }
  async function answerTool(callId: string, allow: boolean) {
    try {
      await invoke("answer_tool", { callId, allow });
      for (const t of Object.values(threads))
        for (const a of t.messages.at(-1)?.tools ?? [])
          if (a.callId === callId && a.status === "pending") a.status = allow ? "running" : "denied";
    } catch (cause) {
      error.value = String(cause);
    }
  }
  async function saveProfile(profile: AgentProfile, select = true) {
    if (profileWorking.value) return false;
    if (threads[profile.id]?.active) {
      profileError.value = "Espere este agente terminar a resposta para mudar o perfil.";
      return false;
    }
    profileWorking.value = true;
    profileError.value = "";
    try {
      await invoke("save_profile", { profile });
      profiles.value = await invoke<AgentProfile[]>("list_profiles");
      if (select) await selectAgent(profile.id);
      return true;
    } catch (cause) {
      profileError.value = String(cause);
      return false;
    } finally {
      profileWorking.value = false;
    }
  }
  async function deleteProfile(id: string) {
    if (threads[id]?.active) {
      profileError.value = "Pare a resposta deste agente antes de excluir.";
      return false;
    }
    try {
      await invoke("delete_profile", { id });
      profiles.value = await invoke<AgentProfile[]>("list_profiles");
      if (selectedId.value === id) await selectAgent(PRINCIPAL_ID);
      delete threads[id];
      return true;
    } catch (cause) {
      profileError.value = String(cause);
      return false;
    }
  }
  async function addMemory(content: string) {
    if (!desktop || memoryWorking.value || !content.trim()) return false;
    memoryWorking.value = true;
    memoryError.value = "";
    try {
      await invoke("add_memory", { agentId: selectedId.value, id: crypto.randomUUID(), content });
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
      // The current list remains usable if a background refresh fails.
    }
  }
  onMounted(async () => {
    if (!desktop) return;
    window.addEventListener("focus", refreshProfiles);
    try {
      profiles.value = await invoke<AgentProfile[]>("list_profiles");
      await selectAgent(PRINCIPAL_ID);
      void probeLocal();
      await Promise.all(profiles.value.filter((p) => !thread(p.id).loaded).map((p) => loadThread(p.id)));
    } catch (cause) {
      error.value = String(cause);
    }
  });
  onUnmounted(() => {
    disposed = true;
    window.removeEventListener("focus", refreshProfiles);
    for (const [id, t] of Object.entries(threads))
      if (t.active && t.acknowledged) void requestStop(id, t.active.runId);
  });
  return {
    desktop, profiles, selectedId, current, threads, messages, memories, generating, busy, stopping, loading, error,
    memoryError, memoryWorking, profileWorking, profileError, engine, localAvailable, localModels, probing, embedding,
    indexing, finished, stateOf, refreshMemory, refreshProfiles, probeLocal, chooseEngine, send, sendTo, stop,
    selectAgent, loadEarlier, unqueue, resumeQueue, saveProfile, deleteProfile, addMemory, deleteMemory, indexMemory, answerTool,
  };
}
export const chatKey: InjectionKey<ReturnType<typeof useChat>> = Symbol("chat");
export const useSharedChat = () => inject(chatKey)!;
