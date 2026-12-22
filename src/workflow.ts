// Legacy v1 sequence for import and the shared Rust delivery contract.
export type Kind = "work" | "human" | "review";
export interface Step {
  title: string;
  kind: Kind;
  agent: string;
  task: string;
  input: string;
  expected: string;
}
export interface Delivery {
  decision: "output" | "approve" | "return";
  feedback: string;
}
export interface Entry extends Delivery {
  index: number;
  owner: string;
}
export interface Flow {
  brief: string;
  steps: Step[];
  index: number;
  log: Entry[];
  state: "edit" | "paused" | "waiting" | "done" | "stopped";
  limit: number;
}
