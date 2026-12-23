export interface Permissions {
  files: boolean;
  internet: boolean;
  applications: boolean;
  screen: boolean;
  folders: string[];
}
export interface AgentProfile {
  id: string;
  name: string;
  specialty: string;
  description: string;
  draft: boolean;
  avatar: string;
  instructions: string;
  connection: "mock" | "local" | "claude" | "codex" | "opencode" | "openai-api" | "claude-api" | "claude-code" | "nim";
  model: string;
  permissions: Permissions;
  skillIds: string[];
  customSkill?: string;
  workspace?: string;
  parentId?: string;
  autoSubagents?: boolean;
}
export interface Skill {
  id: string;
  name: string;
  description: string;
  body: string;
}
export interface Routine {
  id: string;
  agentId: string;
  title: string;
  prompt: string;
  schedule: string;
  enabled: boolean;
  nextRun: number;
  lastRun: number;
}
export interface AppSettings {
  assistantMode: boolean;
  shareHistory: boolean;
  speak: boolean;
  city: string;
  google: boolean;
  trackApps: boolean;
  wakeOnly: boolean;
  notify: boolean;
  hotkey: boolean;
}
/** A request waiting for the agent to finish the current one. */
export interface Waiting {
  id: string;
  text: string;
}
export interface Found {
  id: string;
  agentId: string;
  role: string;
  text: string;
}
export const connectionNames: Record<string, string> = {
  local: "Local",
  nim: "NVIDIA",
  codex: "ChatGPT",
  "claude-code": "Claude",
  "claude-api": "Claude API",
  "openai-api": "OpenAI API",
  mock: "Demonstração",
};
/** Agents that work on real files when they have a folder. */
export const worksInFolder = (connection: string) => connection === "codex" || connection === "claude-code";
/** Subagents reported by the latest answer that used a team. */
export function teamOf(messages: Message[]): Activity[] {
  for (let i = messages.length - 1; i >= 0; i--) {
    const team = (messages[i].tools ?? []).filter((a) => a.name === "subagent");
    if (team.length) return team;
  }
  return [];
}
export const PRINCIPAL_ID = "sol"; // Stable private identity; display name is fully editable.
export const principalPolicy = {
  localFirst: true,
  allowPaid: false,
  memoryOwner: PRINCIPAL_ID,
} as const;
export interface FreeRoute {
  id: string;
  kind: "local" | "free-api";
  available: boolean;
  quotaExhausted: boolean;
}
export function nextPrincipalRoute(
  routes: FreeRoute[],
  attempted: string[] = [],
) {
  const eligible = routes.filter(
    (r) =>
      r.available &&
      !attempted.includes(r.id) &&
      (r.kind === "local" || !r.quotaExhausted),
  );
  return eligible.find((r) => r.kind === "local") ?? eligible[0];
}
export interface RunRequest {
  runId: string;
  sessionId: string;
  messageId: string;
  prompt: string;
  attachment?: string;
  image?: string;
  engine?: "mock" | "local";
  agentId?: string;
}
export interface Attachment {
  name: string;
  text: string;
  /** The photo itself, for models that see. */
  image?: string;
}
export interface Activity {
  callId: string;
  name: string;
  args: Record<string, unknown>;
  status: "pending" | "running" | "done" | "denied" | "failed";
  output: string;
  screenshot?: string;
}
export type RunEvent = Pick<RunRequest, "runId" | "sessionId" | "messageId"> & {
  sequence: number;
} & (
    | { type: "started" }
    | { type: "delta"; text: string }
    | { type: "completed" }
    | { type: "cancelled" }
    | { type: "failed"; message: string }
    | { type: "tool_request"; activity: Activity }
    | { type: "tool_result"; activity: Activity }
  );
export type MessageStatus = "streaming" | "completed" | "cancelled" | "failed";
export interface Message {
  id: string;
  role: "user" | "assistant";
  text: string;
  status: MessageStatus;
  tools?: Activity[];
  /** Milliseconds. Zero or absent in old messages. */
  createdAt?: number;
}
/** "Hoje, 11:27" above a message, when the day changes or an hour has passed. */
export function momentOf(at: number | undefined, before: number | undefined, now = new Date()) {
  if (!at || (before && at - before < 3_600_000 && new Date(at).toDateString() === new Date(before).toDateString())) return "";
  const when = new Date(at);
  const midnight = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((midnight(now) - midnight(when)) / 86_400_000);
  const day = days === 0 ? "Hoje" : days === 1 ? "Ontem" : when.toLocaleDateString("pt-BR", { day: "numeric", month: "long", year: when.getFullYear() === now.getFullYear() ? undefined : "numeric" });
  return `${day}, ${when.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" })}`;
}
export interface ActiveRun {
  runId: string;
  sessionId: string;
  messageId: string;
  sequence: number;
}
export function applyRunEvent(
  active: ActiveRun,
  message: Message,
  event: RunEvent,
): boolean {
  if (
    message.status !== "streaming" ||
    event.runId !== active.runId ||
    event.sessionId !== active.sessionId ||
    event.messageId !== active.messageId ||
    event.sequence <= active.sequence
  )
    return false;
  active.sequence = event.sequence;
  if (event.type === "delta") message.text += event.text;
  if (event.type === "completed" || event.type === "cancelled")
    message.status = event.type;
  if (event.type === "failed") message.status = "failed";
  if (event.type === "tool_request" || event.type === "tool_result") {
    const activities = (message.tools ??= []);
    const index = activities.findIndex(
      (a) => a.callId === event.activity.callId,
    );
    if (index < 0) activities.push(event.activity);
    else activities[index] = event.activity;
  }
  if (message.status !== "streaming")
    for (const activity of message.tools ?? [])
      if (["pending", "running"].includes(activity.status)) {
        activity.status = "denied";
        activity.output = "Execução encerrada antes desta ação.";
      }
  return true;
}
export interface MemoryNote {
  id: string;
  content: string;
  createdAt: number;
}
export interface EmbeddingStatus {
  available: boolean;
  indexed: number;
  model: string;
}
export const avatarChoices = [
  { id: "ceramic", name: "Cerâmica" },
  { id: "puff", name: "Puff" },
  { id: "ember", name: "Brasa" },
  { id: "mint", name: "Broto" },
  { id: "cosmo", name: "Cosmo" },
  { id: "pixel", name: "Pixel" },
  { id: "peach", name: "Pêssego" },
];
