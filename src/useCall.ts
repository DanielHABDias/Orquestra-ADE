import { invoke } from "@tauri-apps/api/core";
import { emitTo, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { computed, onMounted, onUnmounted, ref, watch, type InjectionKey } from "vue";
import { corrects, questionOf, resultOf, sentences, stepOf, yesOrNo, type CallView, type Phase } from "./call";
import type { useChat } from "./chat";
import { cliReady } from "./connections";
import { PRINCIPAL_ID, type AppSettings } from "./domain";

/** A voice call with Atlas: what was heard, what it is doing and what it says back. */
export function useCall(chat: ReturnType<typeof useChat>, settings: () => AppSettings, reload: () => Promise<void>, prepare: (text: string) => string) {
  const { profiles, threads, stateOf, sendTo, stop, answerTool, saveProfile, finished } = chat;
  const active = ref(false);
  const intro = ref(false);
  const starting = ref(false);
  const muted = ref(false);
  const listening = ref(false);
  const ear = ref<"ready" | "hearing" | "thinking">("ready");
  const speaking = ref(false);
  const level = ref(0);
  const heard = ref("");
  const problem = ref("");
  /** Someone else spoke and was ignored. */
  const stranger = ref(false);
  const atlas = computed(() => profiles.value.find((p) => p.id === PRINCIPAL_ID));
  const thread = computed(() => threads[PRINCIPAL_ID]);
  const answer = computed(() => {
    const last = thread.value?.messages.at(-1);
    return last?.role === "assistant" ? last : undefined;
  });
  const pending = computed(() => (thread.value?.active ? answer.value?.tools?.find((a) => a.status === "pending") : undefined));
  const steps = computed(() => (thread.value?.active ? (answer.value?.tools ?? []) : []).slice(-4).map((a) => ({ id: a.callId, status: a.status, text: stepOf(a) })));
  const phase = computed<Phase>(() => {
    if (pending.value) return "confirm";
    if (ear.value === "hearing" && listening.value) return "hearing";
    if (speaking.value) return "speaking";
    if (stateOf(PRINCIPAL_ID) === "working") return "working";
    if (muted.value) return "muted";
    if (!listening.value) return "starting";
    return ear.value === "thinking" ? "thinking" : "ready";
  });
  const question = computed(() => (pending.value ? questionOf(pending.value) : ""));
  /** Atlas can only chain actions with one of these models. */
  const capable = computed(() => ["claude-code", "nim"].includes(atlas.value?.connection ?? "") && (atlas.value?.connection !== "claude-code" || cliReady.value));

  const say = (text: string, more = false) => void invoke("speak", { text, more }).catch((e) => (problem.value = String(e)));

  async function open() {
    problem.value = "";
    if (localStorage.getItem("orquestra-call") === "1" && capable.value && settings().assistantMode) return begin();
    intro.value = true;
  }
  async function begin() {
    if (starting.value || !atlas.value) return;
    starting.value = true;
    problem.value = "";
    try {
      if (!capable.value) {
        if (!cliReady.value) throw "Entre com sua conta Claude para o Atlas usar o computador.";
        if (!(await saveProfile({ ...atlas.value, connection: "claude-code", model: "sonnet" }))) throw "Não consegui trocar o modelo do Atlas. Espere a resposta atual terminar.";
      }
      if (!settings().assistantMode) {
        await invoke("set_setting", { key: "assistant_mode", value: "1" });
        await reload();
      }
      listening.value = muted.value = speaking.value = false;
      ear.value = "ready";
      heard.value = "";
      await invoke("start_call", { wakeOnly: settings().wakeOnly });
      localStorage.setItem("orquestra-call", "1");
      active.value = true;
      intro.value = false;
    } catch (e) {
      problem.value = String(e);
      intro.value = true;
    } finally {
      starting.value = false;
    }
  }
  function ended() {
    active.value = listening.value = speaking.value = muted.value = false;
    level.value = 0;
  }
  async function end() {
    ended();
    await invoke("end_call").catch(() => {});
  }
  async function mute() {
    try {
      await invoke("mute_call", { muted: !muted.value });
      muted.value = !muted.value;
      listening.value = false;
      ear.value = "ready";
      level.value = 0;
    } catch (e) {
      problem.value = String(e);
    }
  }
  function halt() {
    void invoke("stop_speaking");
    speaking.value = false;
    if (thread.value?.active) void stop(PRINCIPAL_ID, true);
  }
  function reply(allow: boolean) {
    if (pending.value) void answerTool(pending.value.callId, allow);
  }

  function command(text: string) {
    ear.value = "ready";
    stranger.value = false;
    heard.value = text;
    if (pending.value) {
      const allow = yesOrNo(text);
      if (allow === undefined) say(`Responda sim ou não. ${question.value}`);
      else reply(allow);
      return;
    }
    if (thread.value?.active && corrects(text)) {
      halt();
      // A bare "não" only stops. Anything after it is the new request.
      if (text.trim().split(/\s+/).length < 3) return;
    }
    void sendTo(PRINCIPAL_ID, prepare(text));
  }

  // Speaks each sentence as soon as it is written.
  let spokenId = "", spoken = 0;
  function follow(done: boolean) {
    const message = answer.value;
    if (!active.value || !message) return;
    if (spokenId !== message.id) {
      // Joining in the middle of an old answer would read it from the start.
      if (!thread.value?.active && !done) return;
      spokenId = message.id;
      spoken = 0;
    }
    const { ready, next } = sentences(message.text, spoken, done);
    spoken = next;
    for (const s of ready) say(s, true);
  }
  watch(() => answer.value?.text, () => thread.value?.active && follow(false));
  const onFinished = (id: string, message: NonNullable<typeof answer.value>) => {
    if (id !== PRINCIPAL_ID || !active.value) return;
    follow(true);
    const direct = resultOf(message);
    if (direct) say(direct, true);
    else if (message.status === "failed") say("Não consegui concluir. O motivo está na tela.", true);
  };
  finished.add(onFinished);
  watch(() => pending.value?.callId, (id) => id && active.value && say(question.value, true));

  // The floating window follows from here.
  const view = computed<CallView>(() => ({
    phase: phase.value,
    level: level.value,
    text: phase.value === "working" ? (steps.value.at(-1)?.text ?? heard.value) : (answer.value?.text.replace(/[#*`_>|]/g, "").trim() || heard.value).slice(-160),
    question: question.value,
  }));
  const share = () => active.value && void emitTo("call", "call-view", view.value).catch(() => {});
  watch(view, share);

  const off: UnlistenFn[] = [];
  onMounted(async () => {
    if (!chat.desktop) return;
    off.push(
      await listen<{ kind: string; text?: string; level?: number }>("voice", ({ payload }) => {
        const kind = payload.kind;
        if (kind === "speaking") speaking.value = true;
        else if (kind === "quiet") speaking.value = false;
        else if (kind === "mute") problem.value = "Instale o speech-dispatcher para ouvir as respostas.";
        if (!active.value) return;
        if (kind === "level") {
          listening.value = true;
          level.value = payload.level ?? 0;
        } else if (kind === "off") {
          if (!muted.value) {
            ended();
            void invoke("end_call").catch(() => {});
          }
        } else if (kind === "stranger") {
          ear.value = "ready";
          stranger.value = true;
        } else if (kind === "stop") {
          ear.value = "ready";
          halt();
        } else if (kind === "wake") {
          ear.value = "ready";
          say("Pode falar.");
        } else if (kind === "command" && payload.text) command(payload.text);
        else if (kind === "ready" || kind === "hearing" || kind === "thinking") {
          listening.value = true;
          ear.value = kind;
        }
      }),
      await listen<{ action: string }>("call-action", ({ payload: { action } }) => {
        if (action === "hello") share();
        else if (action === "open") void invoke("show_main");
        else if (action === "yes" || action === "no") reply(action === "yes");
        else if (action === "stop") halt();
        else if (action === "mute") void mute();
        else if (action === "end") void end();
      }),
    );
  });
  onUnmounted(() => {
    finished.delete(onFinished);
    off.forEach((f) => f());
    if (active.value) void end();
  });
  return { active, intro, starting, muted, phase, level, heard, answer, pending, question, steps, problem, stranger, atlas, capable, open, begin, end, mute, halt, reply, say };
}
export type Call = ReturnType<typeof useCall>;
export const callKey: InjectionKey<Call> = Symbol("call");
