import { expect, it } from "vitest";
import { corrects, questionOf, sentences, yesOrNo } from "./call";
import type { Activity } from "./domain";

it("treats only a clear phrase as a yes", () => {
  for (const t of ["Sim.", "Pode sim", "Claro, pode clicar", "ok, vai"]) expect(yesOrNo(t), t).toBe(true);
  for (const t of ["Não", "não pode", "espera, sim", "cancela"]) expect(yesOrNo(t), t).toBe(false);
  for (const t of ["pode ser que chova", "sim mas abre outro site antes", "que horas são", ""]) expect(yesOrNo(t), t).toBeUndefined();
});
it("speaks whole sentences as they arrive and skips code", () => {
  const first = sentences("Abri a calculadora. O resul", 0, false);
  expect(first.ready).toEqual(["Abri a calculadora."]);
  expect(sentences("Abri a calculadora. O resultado é 56.", first.next, true).ready).toEqual(["O resultado é 56."]);
  expect(sentences("Pronto, veja o exemplo.\n```\nx = 1.\n", 0, false).ready).toEqual(["Pronto, veja o exemplo."]);
  expect(sentences("Antes do código.\n```\nx\n```\nDepois dele.", 0, true).ready).toEqual(["Antes do código.", "Depois dele."]);
});
it("asks in plain words and tells corrections apart", () => {
  const a = { callId: "1", name: "click_element", args: { app: "Gmail", alvo: "Enviar" }, status: "pending", output: "" } as Activity;
  expect(questionOf(a)).toBe("Posso clicar em Enviar em Gmail?");
  expect(corrects("Não, o outro botão") && corrects("Atlas, espera")).toBe(true);
  expect(corrects("Parabéns, agora abre o editor") || corrects("naquele site, role")).toBe(false);
});
