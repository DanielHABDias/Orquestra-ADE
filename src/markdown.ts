import CopyButton from "./CopyButton.vue";
import { h, type FunctionalComponent, type VNodeChild } from "vue";

const INLINE =
  /(`[^`\n]+`)|(\*\*[^*\n]+?\*\*)|(\*[^*\s][^*\n]*?\*)|\[([^\]\n]+)\]\((https?:\/\/[^\s)]+)\)|(https?:\/\/[^\s<>()"”]+[^\s<>()"”.,;:!?])/g;

function inline(text: string, open: (url: string) => void): VNodeChild[] {
  const out: VNodeChild[] = [];
  const link = (label: string, url: string) =>
    h(
      "a",
      {
        href: url,
        title: url,
        onClick: (e: MouseEvent) => {
          e.preventDefault();
          open(url);
        },
      },
      label,
    );
  let at = 0;
  for (const m of text.matchAll(INLINE)) {
    if (m.index > at) out.push(text.slice(at, m.index));
    if (m[1]) out.push(h("code", m[1].slice(1, -1)));
    else if (m[2]) out.push(h("strong", m[2].slice(2, -2)));
    else if (m[3]) out.push(h("em", m[3].slice(1, -1)));
    else if (m[4]) out.push(link(m[4], m[5]));
    else out.push(link(m[6], m[6]));
    at = m.index + m[0].length;
  }
  if (at < text.length) out.push(text.slice(at));
  return out;
}
const cells = (line: string) =>
  line.trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim());

/** Builds elements, never HTML text, so model output cannot inject markup. */
export function render(source: string, open: (url: string) => void): VNodeChild[] {
  const lines = source.replace(/\r/g, "").split("\n");
  const out: VNodeChild[] = [];
  const text = (t: string) => inline(t, open);
  const item = /^(\s*)([-*•]|\d+[.)])\s+(.*)$/;
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    if (!line.trim()) {
      i++;
    } else if (/^\s*```/.test(line)) {
      const code: string[] = [];
      for (i++; i < lines.length && !/^\s*```/.test(lines[i]); i++) code.push(lines[i]);
      i++;
      out.push(h("div", { class: "code-block" }, [h("pre", h("code", code.join("\n"))), h(CopyButton, { text: code.join("\n"), label: "Copiar código" })]));
    } else if (/^#{1,6}\s/.test(line)) {
      const level = Math.min(line.match(/^#+/)![0].length + 2, 6);
      out.push(h("h" + level, text(line.replace(/^#+\s+/, ""))));
      i++;
    } else if (/^\s*([-*_])\s*(\1\s*){2,}$/.test(line)) {
      out.push(h("hr"));
      i++;
    } else if (line.includes("|") && /^\s*\|?\s*:?-{2,}/.test(lines[i + 1] ?? "")) {
      const head = cells(line);
      const rows: string[][] = [];
      for (i += 2; i < lines.length && lines[i].includes("|"); i++) rows.push(cells(lines[i]));
      out.push(
        h("div", { class: "table" }, h("table", [
          h("thead", h("tr", head.map((c) => h("th", text(c))))),
          h("tbody", rows.map((r) => h("tr", r.map((c) => h("td", text(c)))))),
        ])),
      );
    } else if (item.test(line)) {
      const ordered = /^\s*\d/.test(line);
      const start = ordered ? parseInt(line) : undefined;
      const items: VNodeChild[] = [];
      for (; i < lines.length && item.test(lines[i]); i++) {
        const [, pad, mark, body] = lines[i].match(item)!;
        if (!pad && /^\d/.test(mark) !== ordered) break;
        items.push(h("li", { class: pad.length > 1 ? "nested" : undefined }, text(body)));
      }
      out.push(h(ordered ? "ol" : "ul", { start }, items));
    } else if (/^\s*>/.test(line)) {
      const quote: string[] = [];
      for (; i < lines.length && /^\s*>/.test(lines[i]); i++) quote.push(lines[i].replace(/^\s*>\s?/, ""));
      out.push(h("blockquote", render(quote.join("\n"), open)));
    } else {
      const start = i;
      const parts: VNodeChild[] = [];
      for (
        ;
        i < lines.length &&
        lines[i].trim() &&
        (i === start || !(/^\s*(```|>)|^#{1,6}\s/.test(lines[i]) || item.test(lines[i])));
        i++
      ) {
        if (i > start) parts.push(h("br"));
        parts.push(...text(lines[i]));
      }
      out.push(h("p", parts));
    }
  }
  return out;
}

const Markdown: FunctionalComponent<{ text: string }, { open: (url: string) => void }> = (props, { emit }) =>
  h("div", { class: "markdown" }, render(props.text, (url) => emit("open", url)));
Markdown.props = ["text"];
Markdown.emits = ["open"];
export default Markdown;
