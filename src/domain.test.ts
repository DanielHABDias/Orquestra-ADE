import { describe, expect, it } from "vitest";
import {
  applyRunEvent,
  nextPrincipalRoute,
  principalPolicy,
  type ActiveRun,
  type Message,
  type RunEvent,
} from "./domain";

describe("stream lifecycle", () => {
  it("cancels pending actions and ignores late tool results", () => {
    const active: ActiveRun = {
      runId: "r",
      sessionId: "s",
      messageId: "m",
      sequence: -1,
    };
    const message: Message = {
      id: "m",
      role: "assistant",
      text: "",
      status: "streaming",
    };
    const activity = {
      callId: "a",
      name: "open_application",
      args: { desktopId: "app.desktop" },
      status: "pending" as const,
      output: "",
    };
    applyRunEvent(active, message, {
      runId: "r",
      sessionId: "s",
      messageId: "m",
      sequence: 0,
      type: "tool_request",
      activity,
    });
    applyRunEvent(active, message, {
      runId: "r",
      sessionId: "s",
      messageId: "m",
      sequence: 1,
      type: "cancelled",
    });
    expect(message.tools?.[0].status).toBe("denied");
    expect(
      applyRunEvent(active, message, {
        runId: "r",
        sessionId: "s",
        messageId: "m",
        sequence: 2,
        type: "tool_result",
        activity: { ...activity, status: "done" },
      }),
    ).toBe(false);
  });
  it("preserves partial text and rejects late events after stop", () => {
    const active: ActiveRun = {
      runId: "r1",
      sessionId: "s1",
      messageId: "m1",
      sequence: -1,
    };
    const message: Message = {
      id: "m1",
      role: "assistant",
      text: "",
      status: "streaming",
    };
    const event = (
      sequence: number,
      type: "delta" | "cancelled" = "delta",
    ): RunEvent => ({
      runId: "r1",
      sessionId: "s1",
      messageId: "m1",
      sequence,
      type,
      text: "Olá 🌞",
    });
    expect(applyRunEvent(active, message, event(0))).toBe(true);
    expect(applyRunEvent(active, message, event(0))).toBe(false);
    expect(applyRunEvent(active, message, { ...event(1), runId: "old" })).toBe(
      false,
    );
    expect(
      applyRunEvent(active, message, { ...event(1), sessionId: "other" }),
    ).toBe(false);
    expect(applyRunEvent(active, message, event(1, "cancelled"))).toBe(true);
    expect(applyRunEvent(active, message, event(2))).toBe(false);
    expect(message).toMatchObject({ text: "Olá 🌞", status: "cancelled" });
  });
});

describe("principal routing policy", () => {
  it("prefers local even when APIs are earlier or quotas exhausted", () => {
    const routes = [
      {
        id: "api-a",
        kind: "free-api" as const,
        available: true,
        quotaExhausted: false,
      },
      {
        id: "local",
        kind: "local" as const,
        available: true,
        quotaExhausted: true,
      },
    ];
    expect(nextPrincipalRoute(routes)?.id).toBe("local");
    expect(principalPolicy.allowPaid).toBe(false);
    expect(principalPolicy.memoryOwner).toBe("sol");
  });
  it("skips exhausted and previously attempted APIs without changing memory owner", () => {
    const routes = [
      {
        id: "local",
        kind: "local" as const,
        available: false,
        quotaExhausted: false,
      },
      {
        id: "a",
        kind: "free-api" as const,
        available: true,
        quotaExhausted: true,
      },
      {
        id: "b",
        kind: "free-api" as const,
        available: true,
        quotaExhausted: false,
      },
      {
        id: "c",
        kind: "free-api" as const,
        available: true,
        quotaExhausted: false,
      },
    ];
    expect(nextPrincipalRoute(routes)?.id).toBe("b");
    expect(nextPrincipalRoute(routes, ["b"])?.id).toBe("c");
    expect(nextPrincipalRoute(routes, ["b", "c"])).toBeUndefined();
  });
});
