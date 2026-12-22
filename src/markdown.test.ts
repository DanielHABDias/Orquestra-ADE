import { expect, it } from "vitest";
import type { VNode } from "vue";
import { render } from "./markdown";

it("builds blocks and only links http addresses", () => {
  const nodes = render("# Oi\n- a\n- b\n\n|x|y|\n|--|--|\n|1|2|\n\n[z](javascript:alert(1)) <b>k</b>", () => {}) as VNode[];
  expect(nodes.map((n) => n.type)).toEqual(["h3", "ul", "div", "p"]);
  expect(nodes[3].children).toEqual(["[z](javascript:alert(1)) <b>k</b>"]);
  const opened: string[] = [];
  const [p] = render("veja https://a.org/x.", (u) => opened.push(u)) as VNode[];
  const link = (p.children as VNode[])[1];
  expect([link.type, link.props!.href]).toEqual(["a", "https://a.org/x"]);
  link.props!.onClick({ preventDefault() {} });
  expect(opened).toEqual(["https://a.org/x"]);
});
