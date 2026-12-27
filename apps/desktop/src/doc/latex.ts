// Reads the LaTeX of a document in professional mode, and writes what somebody has changed. It knows the commands of
// `latex-guide.md`, which the AI writes. Everything else keeps its text and shows words that come close to what is printed.
import { Fragment, type Mark, type Node } from "prosemirror-model";
import { DIAGRAMS } from "../diagrams";
import { t } from "../i18n";
import { CITATION } from "../logic";
import { gapOf, newOrigin, rawOf, schema, sourceOf, withBreaks, type Paper, type Source, type Sources } from "./schema";

const { nodes, marks } = schema;

type Token = { from: number; to: number } & (
  | { type: "text" | "comment" | "math" | "cite" }
  | { type: "space"; breaks: number }
  /** One of & ~ [ ] */
  | { type: "sign" }
  | { type: "command"; name: string }
  | { type: "group"; inner: Token[] }
  /** Its content lies between `start` and `end`. */
  | { type: "environment"; name: string; start: number; end: number; inner: Token[] }
);
type Command = Extract<Token, { type: "command" }>;
type Group = Extract<Token, { type: "group" }>;
type Environment = Extract<Token, { type: "environment" }>;

const DRAWN = ["tikzpicture", "forest", "axis", "semilogxaxis", "semilogyaxis", "loglogaxis", "ganttchart"];
const LITERAL = ["code", "verbatim"];
const FORMULAS = ["equation", "equation*", "align", "align*", "gather", "gather*", "multline", "multline*", "displaymath", "math"];
const TABLES = ["datatable", "tabular", "tabular*", "tabularx", "longtable", "xltabular"];
const isKept = (name: string) => name in DIAGRAMS || DRAWN.includes(name) || LITERAL.includes(name) || FORMULAS.includes(name);

const PATTERNS = {
  text: /[^\\{}$%&~[\]\s]+/y,
  space: /\s+/y,
  // It takes the end of its line with it, unless an empty line follows.
  comment: /%[^\n]*(?:\n[^\S\n]*(?=\S))?/y,
  math: /\$\$(?:\\[^]|[^\\])*?\$\$|\$(?:\\[^]|[^\\$])*\$|\\\([^]*?\\\)|\\\[[^]*?\\\]/y,
  cite: new RegExp(CITATION.source, "y"),
  address: /\{[^{}\n]*\}/y,
  begin: /\\begin\s*\{([a-zA-Z]+\*?)\}/y,
  end: /\\end\s*\{([a-zA-Z]+\*?)\}/y,
  command: /\\(?:[a-zA-Z@]+\*?|[^]?)/y,
};

function tokensOf(text: string): Token[] {
  let at = 0;
  const open: string[] = [];
  const match = (name: keyof typeof PATTERNS) => {
    const pattern = PATTERNS[name];
    pattern.lastIndex = at;
    return pattern.exec(text);
  };
  const inside = (grouped: boolean): Token[] => {
    const found: Token[] = [];
    while (at < text.length) {
      const from = at;
      const take = (length: number) => ({ from, to: (at = from + length) });
      if (text[at] === "}" && grouped) break;
      const end = match("end");
      if (end && open.includes(end[1]!)) break;
      const begin = match("begin");
      if (begin) {
        found.push(environment(from, begin));
        continue;
      }
      if (text[at] === "{") {
        at += 1;
        const inner = inside(true);
        at = Math.min(at + 1, text.length);
        found.push({ type: "group", from, to: at, inner });
        continue;
      }
      const space = match("space");
      if (space) found.push({ type: "space", breaks: space[0].split("\n").length - 1, ...take(space[0].length) });
      else {
        const type = (["comment", "math", "cite", "text"] as const).find((name) => match(name));
        const command = type ? null : match("command");
        if (type) found.push({ type, ...take(match(type)![0].length) });
        else if (command) {
          found.push({ type: "command", name: command[0].slice(1), ...take(command[0].length) });
          // A percent sign belongs to an address. Everywhere else, a remark begins there.
          const address = /^\\(url|href)$/.test(command[0]) ? match("address") : null;
          if (address) {
            const start = at;
            at += address[0].length;
            found.push({ type: "group", from: start, to: at, inner: [{ type: "text", from: start + 1, to: at - 1 }] });
          }
        } else found.push({ type: "sign", ...take(1) });
      }
    }
    return found;
  };
  const environment = (from: number, [begin, name]: RegExpExecArray): Token => {
    at = from + begin!.length;
    const start = at;
    let inner: Token[] = [];
    if (isKept(name!)) at = Math.max(at, text.indexOf(`\\end{${name}}`, at)) || text.length;
    else {
      open.push(name!);
      inner = inside(false);
      open.pop();
    }
    const end = at;
    const last = match("end");
    if (last && last[1] === name) at += last[0].length;
    return { type: "environment", name: name!, from, to: at, start, end, inner };
  };
  return inside(false);
}

const SYMBOLS: Record<string, string> = {
  ...{ times: "×", cdot: "·", div: "÷", pm: "±", mp: "∓", le: "≤", leq: "≤", ge: "≥", geq: "≥", ne: "≠", neq: "≠", approx: "≈", equiv: "≡", sim: "~", infty: "∞" },
  ...{ rightarrow: "→", to: "→", leftarrow: "←", gets: "←", Rightarrow: "⇒", implies: "⇒", Leftarrow: "⇐", leftrightarrow: "↔", Leftrightarrow: "⇔", iff: "⇔" },
  ...{ uparrow: "↑", downarrow: "↓", sum: "∑", prod: "∏", int: "∫", partial: "∂", nabla: "∇", in: "∈", notin: "∉", subset: "⊂", subseteq: "⊆", cup: "∪", cap: "∩" },
  ...{ forall: "∀", exists: "∃", neg: "¬", land: "∧", wedge: "∧", lor: "∨", vee: "∨", emptyset: "∅", circ: "°", bullet: "•", star: "⋆", angle: "∠", triangle: "△" },
  ...{
    alpha: "α",
    beta: "β",
    gamma: "γ",
    delta: "δ",
    epsilon: "ε",
    varepsilon: "ε",
    eta: "η",
    theta: "θ",
    lambda: "λ",
    mu: "μ",
    pi: "π",
    rho: "ρ",
    sigma: "σ",
    tau: "τ",
  },
  ...{ varphi: "φ", phi: "φ", omega: "ω", Gamma: "Γ", Delta: "Δ", Theta: "Θ", Lambda: "Λ", Pi: "Π", Sigma: "Σ", Phi: "Φ", Omega: "Ω", dots: "…", ldots: "…", cdots: "…" },
  ...{ checkmark: "✓", quad: " ", qquad: " ", max: "max", min: "min", log: "log", ln: "ln", exp: "exp", sin: "sin", cos: "cos", tan: "tan", bmod: "mod" },
};

/** What a formula or something unknown comes close to in words. */
export function rough(text: string): string {
  let words = text
    .replace(/^(\$\$?|\\[([])|(\$\$?|\\[)\]])$/g, "")
    .replace(/\\(?:begin|end|label)\s*\{[^}]*\}/g, " ")
    .replace(/(^|[^\\])%[^\n]*/g, "$1 ");
  for (let before = ""; before !== words; ) {
    before = words;
    words = words
      .replace(/\\[dt]?frac\s*\{([^{}]*)\}\s*\{([^{}]*)\}/g, (_, one: string, other: string) =>
        [one, other].map((part) => (/[\s+-]/.test(part.trim()) ? `(${part})` : part)).join("/"),
      )
      .replace(/\\sqrt\s*\{([^{}]*)\}/g, "√($1)")
      .replace(/\\(?:text|math|operator)[a-z]*\s*\{([^{}]*)\}/g, "$1")
      .replace(/([_^])\s*\{([^{}]*)\}/g, (_, sign: string, part: string) => (part.length > 1 && !/^\\\w+$/.test(part) ? `${sign}(${part})` : sign + part));
  }
  return words
    .replace(/\\item\b/g, " • ")
    .replace(/\^\s*\\circ\b/g, "°")
    .replace(/\\([a-zA-Z]+)\*?/g, (_, name: string) => SYMBOLS[name] ?? " ")
    .replace(/\\([%&_#${}])/g, "$1")
    .replace(/\\./g, " ")
    .replace(/[{}]/g, "")
    .replace(/[~&]/g, " ")
    .replace(/\^2(?!\d)/g, "²")
    .replace(/\^3(?!\d)/g, "³")
    .replace(/\s+/g, " ")
    .trim();
}

const HEADINGS = ["section", "subsection", "subsubsection", "paragraph", "subparagraph"];
const headingOf = (name: string) => HEADINGS.indexOf(name.replace("*", "")) + 1;

/** Commands that stand between paragraphs, with what people see of them. */
const LONE: Record<string, () => string> = {
  appendix: () => t("Phụ lục bắt đầu từ đây"),
  listoffigures: () => t("Danh sách hình được tạo khi xuất file"),
  listoftables: () => t("Danh sách bảng được tạo khi xuất file"),
  setup: () => t("Cỡ chữ, lề và giãn dòng của tài liệu"),
  ...Object.fromEntries(
    [
      ...[
        "newcommand",
        "providecommand",
        "renewcommand",
        "def",
        "newenvironment",
        "definecolor",
        "colorlet",
        "tikzset",
        "tikzstyle",
        "pgfplotsset",
        "forestset",
        "ganttset",
      ],
      ...[
        "setlength",
        "addtolength",
        "setlist",
        "setcounter",
        "addtocounter",
        "setstretch",
        "rowcolors",
        "arrayrulecolor",
        "pagestyle",
        "thispagestyle",
        "phantomsection",
      ],
      ...["addcontentsline", "vspace", "vspace*", "smallskip", "medskip", "bigskip", "vfill", "sloppy", "fussy", "centering", "raggedright", "raggedleft", "nopagebreak"],
    ].map((name) => [name, () => ""]),
  ),
};
const BREAKS = ["clearpage", "newpage", "pagebreak"];
const isLone = (name: string) => name in LONE || BREAKS.includes(name) || ["tableofcontents", "cover", "caption"].includes(name);

/** An environment that only takes what stands in square brackets. */
const OPTION = 0.5;

/** Environments that hold other parts of the text, with how many arguments they have. */
const FRAMES: Record<string, { look: string; groups: number }> = {
  callout: { look: "callout", groups: OPTION },
  quote: { look: "quote", groups: 0 },
  quotation: { look: "quote", groups: 0 },
  abstract: { look: "quote", groups: 0 },
  center: { look: "center", groups: 0 },
  flushright: { look: "right", groups: 0 },
  flushleft: { look: "plain", groups: 0 },
  minipage: { look: "plain", groups: 1 },
  spacing: { look: "plain", groups: 1 },
  multicols: { look: "plain", groups: 1 },
  samepage: { look: "plain", groups: 0 },
  landscape: { look: "plain", groups: 0 },
};

type Reader = {
  text: string;
  sources: Sources;
  /** Where each line begins. */
  starts: number[];
  /** What \autoref and the like print, by the name that they give. */
  places: Map<string, string>;
  /** The commands that the document defines. */
  own: Map<string, string>;
};

export function read(text: string): Paper {
  const tokens = tokensOf(text);
  const starts = [0, ...[...text.matchAll(/\n/g)].map(({ index }) => index + 1)];
  const own = new Map(
    [...text.matchAll(/\\(?:new|provide|renew)command\*?\s*\{?\s*\\([a-zA-Z]+)\}?(?:\[\d\])?\{((?:[^{}]|\{[^{}]*\})*)\}/g)].map(([, name, meaning]) => [name!, meaning!]),
  );
  const reader: Reader = { text, sources: new Map(), starts, places: placesOf(tokens, text), own };
  const blocks = blocksOf(reader, tokens, text.length);
  const first = tokens.find(({ type }) => type !== "space");
  return {
    doc: nodes.doc!.create(null, blocks.length > 0 ? blocks : [nodes.paragraph!.create()]),
    sources: reader.sources,
    lead: text.slice(0, first?.from ?? text.length),
  };
}

const rawText = (text: string, { from, to }: { from: number; to: number }) => text.slice(from, to);
const isSpace = (token: Token | undefined) => token?.type === "space" || token?.type === "comment";

/** The arguments right after a command: as many groups as there are, and what stands in square brackets. With `OPTION`, that is one of these and no group. */
function argumentsAt(text: string, tokens: Token[], from: number, most = Infinity): { groups: Group[]; options: Token[][]; next: number } {
  const groups: Group[] = [];
  const options: Token[][] = [];
  let next = from;
  while (groups.length < most) {
    // Arguments may stand on the next line, but only where one has to come.
    const at = most !== Infinity && isSpace(tokens[next]) ? next + 1 : next;
    const token = tokens[at];
    if (token?.type === "group" && most >= 1) {
      groups.push(token);
      next = at + 1;
    } else if (token?.type === "sign" && text[token.from] === "[" && (most !== OPTION || options.length === 0)) {
      const close = tokens.findIndex((other, place) => place > at && other.type === "sign" && text[other.from] === "]");
      if (close < 0) break;
      options.push(tokens.slice(at + 1, close));
      next = close + 1;
    } else break;
  }
  return { groups, options, next };
}

/** Counts sections, tables and figures as LaTeX does, to know what stands in place of a reference. The words are those of `fuku.sty`. */
function placesOf(tokens: Token[], text: string): Map<string, string> {
  const places = new Map<string, string>();
  const counted = [0, 0, 0];
  let [tables, figures, letters, now] = [0, 0, false, ""];
  const nameOf = (tokens: Token[], at: number) => {
    const [group] = argumentsAt(text, tokens, at + 1, 1).groups;
    return group ? text.slice(group.from + 1, group.to - 1) : "";
  };
  const walk = (tokens: Token[], within: string) =>
    tokens.forEach((token, at) => {
      if (token.type === "group") walk(token.inner, within);
      else if (token.type === "environment") {
        const before = now;
        const named = token.name === "datatable" && text[token.start] === "[";
        if (named) now = `Bảng ${(tables += 1)}`;
        walk(token.inner, ["figure", "table"].includes(token.name) ? token.name : within);
        now = before;
      } else if (token.type === "command") {
        const level = headingOf(token.name);
        if (token.name === "appendix") {
          letters = true;
          counted[0] = 0;
        } else if (level > 0 && level < 4 && !token.name.endsWith("*")) {
          counted[level - 1]! += 1;
          counted.fill(0, level);
          const [first, ...rest] = counted.slice(0, level);
          now = [letters ? String.fromCharCode(64 + first!) : first, ...rest].join(".");
          now = `${letters && level === 1 ? "Phụ lục" : "mục"} ${now}`;
        } else if (token.name === "caption" && within === "table") now = `Bảng ${(tables += 1)}`;
        else if (token.name === "caption" && within === "figure") now = `Hình ${(figures += 1)}`;
        else if (token.name === "label") places.set(nameOf(tokens, at), now);
      }
    });
  walk(tokens, "");
  return places;
}

function keep({ text, sources, starts }: Reader, from: number, to: number, make: (origin: number) => Node, more: Partial<Source> = {}): Node {
  const origin = newOrigin();
  const node = make(origin);
  const lineOf = (place: number) => {
    let [low, high] = [0, starts.length];
    while (high - low > 1) {
      const middle = (low + high) >> 1;
      if (starts[middle]! <= place) low = middle;
      else high = middle;
    }
    return low + 1;
  };
  sources.set(origin, { node, raw: text.slice(from, to), gap: "", next: null, lines: [lineOf(from), lineOf(Math.max(from, to - 1))], ...more });
  return node;
}

type Found = { node: Node; from: number; to: number };

/** Remembers what stands between parts that follow each other. */
function chain({ text, sources }: Reader, found: Found[], end: number) {
  found.forEach(({ node, to }, at) => {
    const source = sourceOf(node, sources)!;
    const next = found[at + 1];
    source.gap = text.slice(to, next?.from ?? end);
    source.next = (next?.node.attrs.origin as number | undefined) ?? null;
  });
}

function blocksOf(reader: Reader, tokens: Token[], end: number): Node[] {
  const found: Found[] = [];
  for (let at = 0; at < tokens.length; ) {
    const from = at;
    if (tokens[at]!.type === "space") {
      at += 1;
      continue;
    }
    const [make, next, more] = blockAt(reader, tokens, at);
    at = next;
    const place = { from: tokens[from]!.from, to: tokens[next - 1]!.to };
    // The end of its line is part of a comment.
    if (tokens[from]!.type === "comment") place.to = place.from + rawText(reader.text, place).trimEnd().length;
    found.push({ ...place, node: keep(reader, place.from, place.to, make, more) });
  }
  chain(reader, found, end);
  return found.map(({ node }) => node);
}

type Made = [make: (origin: number) => Node, next: number, more?: Partial<Source>];

/** Something that Fuku cannot show. Without a label, nobody has to know about it. */
const unknown = (origin: number, source: string, label: string) => (label ? nodes.other!.create({ origin, source, label }) : nodes.unseen!.create({ origin, source }));

const startsBlock = (token: Token) =>
  token.type === "environment" || (token.type === "space" && token.breaks > 1) || (token.type === "command" && (headingOf(token.name) > 0 || isLone(token.name)));

function blockAt(reader: Reader, tokens: Token[], at: number): Made {
  const { text } = reader;
  const token = tokens[at]!;
  const other = (label: string, next = at + 1): Made => {
    const source = text.slice(token.from, tokens[next - 1]!.to).trimEnd();
    return [(origin) => unknown(origin, source, label), next];
  };
  if (token.type === "comment") return other("");
  if (token.type === "math" && /^(\$\$|\\\[)/.test(rawText(text, token))) return other(rough(rawText(text, token)));
  if (token.type === "environment") return environmentAt(reader, token, at);
  if (token.type === "command") {
    const level = headingOf(token.name);
    if (level > 0) return headingAt(reader, tokens, at, level);
    if (token.name === "tableofcontents") return [(origin) => nodes.contents!.create({ origin }), at + 1];
    if (BREAKS.includes(token.name)) return [(origin) => nodes.page_break!.create({ origin }), argumentsAt(text, tokens, at + 1).next];
    if (token.name === "cover") return coverAt(reader, tokens, at);
    if (token.name === "caption") {
      const { groups, next } = argumentsAt(text, tokens, at + 1, 1);
      const [content, label] = labelled(text, groups[0]?.inner ?? []);
      return [(origin) => nodes.caption!.create({ origin, label }, inlineOf(reader, content)), next];
    }
    if (token.name in LONE) {
      // \newcommand\name{…} has a command for an argument.
      const named = /(command|def)$/.test(token.name) && tokens[at + 1]?.type === "command" ? 2 : 1;
      return other(LONE[token.name]!(), argumentsAt(text, tokens, at + named).next);
    }
  }
  let next = at + 1;
  while (next < tokens.length && !startsBlock(tokens[next]!)) next += 1;
  while (next > at + 1 && tokens[next - 1]!.type === "space") next -= 1;
  return [(origin) => nodes.paragraph!.create({ origin }, inlineOf(reader, tokens.slice(at, next))), next];
}

/** Takes the names for references out of a text. They stand behind it when it is written. */
function labelled(text: string, tokens: Token[]): [Token[], string] {
  let label = "";
  const rest = tokens.filter((token, at) => {
    const before = tokens[at - 1];
    if (token.type === "group" && before?.type === "command" && before.name === "label") label += `\\label${rawText(text, token)}`;
    else return !(token.type === "command" && token.name === "label");
    return false;
  });
  return [rest, label];
}

/** The names for references that stand behind something, and where they end. */
function labelsBehind(text: string, tokens: Token[], from: number): [string, number] {
  let [label, next] = ["", from];
  for (;;) {
    const space = tokens[next];
    const at = space?.type === "space" && space.breaks < 2 ? next + 1 : next;
    const token = tokens[at];
    if (token?.type !== "command" || token.name !== "label") return [label, next];
    const { groups, next: end } = argumentsAt(text, tokens, at + 1, 1);
    if (!groups[0]) return [label, next];
    label += `\\label${rawText(text, groups[0])}`;
    next = end;
  }
}

function headingAt(reader: Reader, tokens: Token[], at: number, level: number): Made {
  const { text } = reader;
  const { name } = tokens[at] as Command;
  const { groups, options, next } = argumentsAt(text, tokens, at + 1, 1);
  const [content, inside] = labelled(text, groups[0]?.inner ?? []);
  const [behind, end] = labelsBehind(text, tokens, next);
  const short = options[0]?.length ? `[${text.slice(options[0][0]!.from, options[0].at(-1)!.to)}]` : "";
  const attrs = { level, label: inside + behind, star: name.endsWith("*") };
  return [(origin) => nodes.heading!.create({ origin, ...attrs }, inlineOf(reader, content)), end, { around: { short } }];
}

function environmentAt(reader: Reader, token: Environment, at: number): Made {
  const { text } = reader;
  const { name, start, end } = token;
  const next = at + 1;
  const other = (label: string): Made => [(origin) => unknown(origin, rawText(text, token), label), next];
  const written = text.slice(start, end).replace(/^[^\S\n]*\n|\n[^\S\n]*$/g, "");
  if (name in DIAGRAMS) return [(origin) => nodes.diagram!.create({ origin, kind: name, text: written }), next];
  if (LITERAL.includes(name)) return [(origin) => nodes.listing!.create({ origin }, written ? schema.text(written) : null), next, { around: { name } }];
  if (DRAWN.includes(name)) return other(t("Hình vẽ này hiện khi dựng PDF"));
  if (FORMULAS.includes(name)) return other(rough(written));
  if (["itemize", "enumerate", "description"].includes(name)) return listAt(reader, token, next);
  if (TABLES.includes(name)) return tableAt(reader, token, next) ?? other(rough(written));
  if (name === "figure") return figureAt(reader, token, next) ?? frameAt(reader, token, next, "center", OPTION);
  if (name === "table") return titledAt(reader, token, next) ?? frameAt(reader, token, next, "center", OPTION);
  const frame = FRAMES[name];
  return frame ? frameAt(reader, token, next, frame.look, frame.groups) : other(rough(written));
}

function frameAt(reader: Reader, token: Environment, next: number, look: string, count: number): Made {
  const { text } = reader;
  const { options, next: first } = argumentsAt(text, token.inner, 0, count);
  const inner = token.inner.slice(first);
  const content = inner.slice(inner.findIndex(({ type }) => type !== "space"));
  const blocks = content.length > 0 ? blocksOf(reader, content, content.at(-1)!.to) : [];
  if (blocks.length === 0) blocks.push(nodes.paragraph!.create());
  const title = look === "callout" ? options[0] : undefined;
  // Without a title, `fuku.sty` prints this one.
  if (look === "callout") blocks.unshift(nodes.caption!.create(null, title ? inlineOf(reader, title) : schema.text("Lưu ý")));
  const open = text.slice(token.from, title ? token.start : (content[0]?.from ?? token.end));
  const close = text.slice(content.filter(({ type }) => type !== "space").at(-1)?.to ?? token.end, token.to);
  return [(origin) => nodes.frame!.create({ origin, look }, blocks), next, { around: { open, close } }];
}

const STYLES: Record<string, string> = { alph: "lower-alpha", Alph: "upper-alpha", roman: "lower-roman", Roman: "upper-roman", arabic: "decimal" };

function listAt(reader: Reader, token: Environment, next: number): Made {
  const { text } = reader;
  const { name, inner } = token;
  const { options, next: first } = argumentsAt(text, inner, 0, OPTION);
  const starts = inner.flatMap((token, at) => (at >= first && token.type === "command" && token.name === "item" ? [at] : []));
  const found = starts.map((at, place): Found => {
    let end = starts[place + 1] ?? inner.length;
    while (end > at + 1 && inner[end - 1]!.type === "space") end -= 1;
    const { options, next } = argumentsAt(text, inner, at + 1, OPTION);
    const content = inner.slice(next, end);
    const blocks = blocksOf(reader, content, content.at(-1)?.to ?? 0);
    // A paragraph always comes first.
    if (blocks[0]?.type !== nodes.paragraph) blocks.unshift(nodes.paragraph!.create());
    const term = options[0] ? inlineOf(reader, options[0], [marks.strong!.create()]) : [];
    if (term.length > 0) blocks[0] = blocks[0]!.replace(0, 0, schemaSlice([...term, ...(blocks[0]!.childCount > 0 ? [schema.text(" ")] : [])]));
    const [from, to] = [inner[at]!.from, inner[end - 1]!.to];
    return { node: keep(reader, from, to, (origin) => nodes.item!.create({ origin }, blocks)), from, to };
  });
  if (found.length === 0) return [(origin) => unknown(origin, rawText(text, token), rough(text.slice(token.start, token.end))), next];
  chain(reader, found, found.at(-1)!.to);
  const written = options[0]?.length ? text.slice(options[0][0]!.from, options[0].at(-1)!.to) : "";
  const style = /\\(alph|Alph|roman|Roman|arabic)\b/.exec(written)?.[1];
  const items = found.map(({ node }) => node);
  const around = { name, open: text.slice(token.from, found[0]!.from), close: text.slice(found.at(-1)!.to, token.to) };
  return [
    (origin) =>
      name === "enumerate"
        ? nodes.numbers!.create(
            { origin, start: Number(/\bstart\s*=\s*(\d+)/.exec(written)?.[1] ?? 1), style: style && style !== "arabic" ? STYLES[style] : null },
            items,
          )
        : nodes.bullets!.create({ origin, style: name === "description" ? "terms" : null }, items),
    next,
    { around },
  ];
}

const schemaSlice = (content: Node[]) => schema.node("paragraph", null, content).slice(0);

/** The columns of a table as they are written, each with what stands before it. What is left stands behind the last one. */
export function columnsOf(written: string): { columns: string[]; tail: string } {
  let text = written.trim();
  for (let before = ""; before !== text; ) {
    before = text;
    text = text.replace(/\*\s*\{(\d+)\}\s*\{((?:[^{}]|\{[^{}]*\})*)\}/, (_, times: string, part: string) => part.repeat(Number(times)));
  }
  const columns = [
    ...text.matchAll(/(?:[|\s]|[@!>]\s*\{(?:[^{}]|\{(?:[^{}]|\{[^{}]*\})*\})*\})*(?:[pmbW]\s*\{(?:[^{}]|\{[^{}]*\})*\}|[a-zA-Z])(?:\s*<\s*\{(?:[^{}]|\{[^{}]*\})*\})?/g),
  ];
  const last = columns.at(-1);
  return { columns: columns.map(([column]) => column.trim()), tail: last ? text.slice(last.index + last[0].length) : text };
}

const RULES = [
  "hline",
  "toprule",
  "midrule",
  "bottomrule",
  "cline",
  "cmidrule",
  "cmidrule*",
  "addlinespace",
  "endhead",
  "endfirsthead",
  "endfoot",
  "endlastfoot",
  "arrayrulecolor",
];

type Row = { from: number; to: number; cells: Token[][]; before: string; after: string };

/** The rows of a table, with the lines between them. `top` are those above the first row. */
function rowsOf(text: string, tokens: Token[]): { top: string; rows: Row[]; foot: string } {
  const rows: Row[] = [];
  const rules = (from: number): number => {
    let end = from;
    for (let at = from; at < tokens.length; ) {
      const token = tokens[at]!;
      if (token.type === "space") at += 1;
      else if (token.type === "command" && RULES.includes(token.name)) {
        at = argumentsAt(text, tokens, at + 1).next;
        // \cmidrule(lr){2-3}
        if (tokens[at]?.type === "text" && text[tokens[at]!.from] === "(") at = argumentsAt(text, tokens, at + 1).next;
        end = at;
      } else break;
    }
    return end;
  };
  const between = (from: number, to: number) => (to > from ? text.slice(tokens[from]!.from, tokens[to - 1]!.to) : "");
  let at = tokens.findIndex(({ type }) => type !== "space");
  if (at < 0) return { top: "", rows, foot: "" };
  const start = at;
  at = rules(at);
  const top = between(start, at);
  let foot = "";
  while (at < tokens.length) {
    while (tokens[at]?.type === "space") at += 1;
    if (at >= tokens.length) break;
    const from = at;
    const cells: Token[][] = [[]];
    while (at < tokens.length) {
      const token = tokens[at]!;
      if (token.type === "command" && (token.name === "\\" || token.name === "tabularnewline")) break;
      if (token.type === "sign" && text[token.from] === "&") cells.push([]);
      else cells.at(-1)!.push(token);
      at += 1;
    }
    let last = at;
    while (last > from && tokens[last - 1]!.type === "space") last -= 1;
    if (at < tokens.length) {
      // \\*[3pt]
      const { next } = argumentsAt(text, tokens, at + 1, OPTION);
      at = rules(next);
    }
    const words = between(from, last);
    const all = between(from, Math.max(last, at));
    let after = all.slice(words.length);
    const end = /\s*\\bottomrule\s*$/.exec(after);
    if (end) {
      foot = end[0].trim();
      after = after.slice(0, end.index);
    }
    rows.push({ from: tokens[from]!.from, to: tokens[from]!.from + words.length + after.length, cells: cells.map(bare), before: "", after });
  }
  return { top, rows, foot };
}

/** Without the space at both ends. */
function bare(tokens: Token[]): Token[] {
  let [from, to] = [0, tokens.length];
  while (tokens[from]?.type === "space") from += 1;
  while (to > from && tokens[to - 1]!.type === "space") to -= 1;
  return tokens.slice(from, to);
}

type Cell = { content: Token[]; colspan: number; rowspan: number; width: string | null };

/** \multicolumn and \multirow say how many cells one takes, when they are all that a cell has. */
function cellOf(text: string, tokens: Token[]): Cell {
  const [first] = tokens;
  if (first?.type === "command" && (first.name === "multicolumn" || first.name === "multirow")) {
    const { groups, next } = argumentsAt(text, tokens, 1, 3);
    if (groups.length === 3 && next === tokens.length) {
      const [count, width, content] = groups as [Group, Group, Group];
      const inner = cellOf(text, bare(content.inner));
      const number = Math.max(1, Number(rawText(text, count).slice(1, -1)) || 1);
      return first.name === "multicolumn" ? { ...inner, colspan: number, width: rawText(text, width).slice(1, -1) } : { ...inner, rowspan: number };
    }
  }
  return { content: tokens, colspan: 1, rowspan: 1, width: null };
}

function tableAt(reader: Reader, token: Environment, next: number): Made | null {
  const { text } = reader;
  const { name, inner } = token;
  const count = { datatable: 2, tabularx: 2, "tabular*": 2, xltabular: 2 }[name] ?? 1;
  const { groups, options, next: first } = argumentsAt(text, inner, 0, count);
  if (groups.length < count) return null;
  const spec = groups[name === "datatable" ? 0 : count - 1]!;
  const { columns, tail } = columnsOf(rawText(text, spec).slice(1, -1));
  const { top, rows, foot } = rowsOf(text, inner.slice(first));
  const width = columns.length;
  if (width === 0) return null;
  const covered: number[] = Array.from({ length: width }, () => 0);
  const rowNode = (cells: Token[][], head: boolean) => {
    const found: Node[] = [];
    let column = 0;
    for (const tokens of cells) {
      const cell = cellOf(text, tokens);
      if (column >= width) break;
      if (covered[column]! > 0 && cell.content.length === 0) {
        for (const end = column + cell.colspan; column < end; column += 1) covered[column]! -= 1;
        continue;
      }
      const colspan = Math.min(cell.colspan, width - column);
      const type = head ? nodes.head! : nodes.cell!;
      const align = /\\centering|(^|[|}\s])c\b/.test(cell.width ?? columns[column]!)
        ? "center"
        : /\\raggedleft|(^|[|}\s])r\b/i.test(cell.width ?? columns[column]!)
          ? "right"
          : null;
      found.push(type.create({ colspan, rowspan: cell.rowspan, align, width: cell.width ?? columns[column] }, inlineOf(reader, cell.content)));
      for (const end = column + colspan; column < end; column += 1) covered[column] = cell.rowspan - 1;
    }
    while (column < width) {
      if (covered[column]! > 0) covered[column]! -= 1;
      else found.push((head ? nodes.head! : nodes.cell!).create({ width: columns[column] }));
      column += 1;
    }
    return found;
  };
  const isBold = ({ content }: Cell) =>
    content.length === 0 || (content[0]!.type === "command" && content[0]!.name === "textbf" && argumentsAt(text, content, 1, 1).next === content.length);
  const made: Found[] = [];
  if (name === "datatable") {
    const { from, to, inner } = groups[1]!;
    const cells = rowsOf(text, inner).rows[0]?.cells ?? [];
    made.push({ from, to, node: keep(reader, from, to, (origin) => nodes.row!.create({ origin }, rowNode(cells, true)), { around: { head: "yes" } }) });
  }
  rows.forEach(({ from, to, cells, after }, at) => {
    const head =
      name !== "datatable" &&
      at === 0 &&
      rows.length > 1 &&
      /rule|hline|endhead/.test(after) &&
      (/toprule/.test(top) || cells.every((cell) => isBold(cellOf(text, cell))));
    made.push({ from, to, node: keep(reader, from, to, (origin) => nodes.row!.create({ origin }, rowNode(cells, head)), { around: { after } }) });
  });
  if (made.length === 0) return null;
  // A cell that reaches below the last row would break the table.
  const nodesOf = made.map(({ node }) => node);
  if (covered.some((left) => left > 0)) return null;
  const table = (origin: number) => nodes.table!.create({ origin }, nodesOf);
  chain(reader, made, made.at(-1)!.to);
  const around: Record<string, string> = {
    name,
    open: text.slice(token.from, spec.from),
    spec: rawText(text, spec),
    tail,
    // Between the columns and the first row.
    top: text.slice(name === "datatable" ? groups[1]!.to : spec.to, rows[0]?.from ?? token.end),
    close: (foot && `\n${foot}`) + text.slice(inner.filter(({ type }) => type !== "space").at(-1)?.to ?? token.end, token.to),
  };
  if (name !== "datatable" || !options[0]) return [table, next, { around }];
  const [content, label] = labelled(text, options[0]);
  const place = options[0].length > 0 ? { from: options[0][0]!.from, to: options[0].at(-1)!.to } : { from: token.start, to: token.start };
  const caption = keep(reader, place.from, place.to, (origin) => nodes.caption!.create({ origin, label }, inlineOf(reader, content)));
  const whole = keep(reader, token.from, token.to, table, { raw: null, around: { ...around, open: `\\begin{${name}}` } });
  return [(origin) => nodes.titled!.create({ origin }, [caption, whole]), next];
}

/** A caption, the names for references behind it, and where both are. */
function captionIn(reader: Reader, tokens: Token[]): { from: number; to: number; at: number; next: number; content: Token[]; label: string } | null | undefined {
  const { text } = reader;
  const places = tokens.flatMap((token, at) => (token.type === "command" && token.name === "caption" ? [at] : []));
  if (places.length === 0) return undefined;
  if (places.length > 1) return null;
  const at = places[0]!;
  const { groups, next } = argumentsAt(text, tokens, at + 1, 1);
  if (!groups[0]) return null;
  const [content, inside] = labelled(text, groups[0].inner);
  const [behind, end] = labelsBehind(text, tokens, next);
  return { from: tokens[at]!.from, to: tokens[end - 1]!.to, at, next: end, content, label: inside + behind };
}

/** Whether nothing but these parts can be seen. */
function isAll(text: string, tokens: Token[], parts: [number, number][]): boolean {
  return tokens.every((token, at) => {
    if (isSpace(token) || parts.some(([from, to]) => at >= from && at < to)) return true;
    // [H] and \centering
    if (token.type === "sign" || (token.type === "text" && /^[!htbpH]+$/.test(rawText(text, token)))) return true;
    return token.type === "command"
      ? ["centering", "small", "footnotesize", "label"].includes(token.name)
      : tokens[at - 1]?.type === "command" && (tokens[at - 1] as Command).name === "label";
  });
}

function figureAt(reader: Reader, token: Environment, next: number): Made | null {
  const { text } = reader;
  const { inner } = token;
  const caption = captionIn(reader, inner);
  const drawings = inner.flatMap((one, at): [number, number][] => {
    if (one.type === "environment") return [[at, at + 1]];
    if (one.type === "command" && one.name === "includegraphics") return [[at, argumentsAt(text, inner, at + 1, 1).next]];
    return [];
  });
  const [drawing] = drawings;
  if (caption === null || drawings.length !== 1 || !drawing) return null;
  if (!isAll(text, inner, [drawing, ...(caption ? [[caption.at, caption.next] as [number, number]] : [])])) return null;
  const drawn = inner[drawing[0]]!;
  const [from, to] = [drawn.from, inner[drawing[1] - 1]!.to];
  let [kind, words] = ["drawing", text.slice(from, to)];
  if (drawn.type === "environment" && drawn.name in DIAGRAMS) [kind, words] = [drawn.name, text.slice(drawn.start, drawn.end).replace(/^[^\S\n]*\n|\n[^\S\n]*$/g, "")];
  else if (drawn.type === "command") [kind, words] = ["picture", rawText(text, argumentsAt(text, inner, drawing[0] + 1, 1).groups[0]!).slice(1, -1)];
  else if (!DRAWN.includes((drawn as Environment).name)) return null;
  const parts = holes(text, token, { from, to }, caption);
  return [
    (origin) => nodes.figure!.create({ origin, kind, text: words, label: caption?.label ?? "" }, caption ? inlineOf(reader, caption.content) : null),
    next,
    { around: { ...parts, drawing: text.slice(from, to) } },
  ];
}

/** What stands before, between and after the content of an environment and its caption. */
function holes(text: string, token: Token, content: { from: number; to: number }, caption: { from: number; to: number } | null | undefined): Record<string, string> {
  if (!caption) return { first: "content", start: text.slice(token.from, content.from), middle: "", end: text.slice(content.to, token.to), caption: "" };
  const [one, other] = caption.from < content.from ? [caption, content] : [content, caption];
  return {
    first: one === caption ? "caption" : "content",
    start: text.slice(token.from, one.from),
    middle: text.slice(one.to, other.from),
    end: text.slice(other.to, token.to),
    caption: "yes",
  };
}

function titledAt(reader: Reader, token: Environment, next: number): Made | null {
  const { text } = reader;
  const { inner } = token;
  const caption = captionIn(reader, inner);
  const tables = inner.flatMap((one, at) => (one.type === "environment" ? [at] : []));
  if (caption === null || tables.length !== 1) return null;
  const at = tables[0]!;
  const table = inner[at] as Environment;
  if (!TABLES.includes(table.name) || !isAll(text, inner, [[at, at + 1], ...(caption ? [[caption.at, caption.next] as [number, number]] : [])])) return null;
  const made = tableAt(reader, table, 0);
  if (!made) return null;
  const whole = keep(reader, table.from, table.to, made[0], made[2]);
  if (whole.type !== nodes.table) return null;
  const name = caption
    ? keep(reader, caption.from, caption.to, (origin) => nodes.caption!.create({ origin, label: caption.label }, inlineOf(reader, caption.content)))
    : nodes.caption!.create();
  return [(origin) => nodes.titled!.create({ origin }, [name, whole]), next, { around: holes(text, token, table, caption) }];
}

/** What the title page can tell, in the order that it has there. */
const FACTS: Record<string, () => string> = {
  title: () => t("Tên tài liệu"),
  kind: () => t("Loại tài liệu"),
  organisation: () => t("Đơn vị"),
  project: () => t("Tên dự án"),
  projectcode: () => t("Mã dự án"),
  customer: () => t("Khách hàng"),
  code: () => t("Mã tài liệu"),
  version: () => t("Phiên bản"),
  date: () => t("Ngày"),
  status: () => t("Trạng thái"),
  author: () => t("Người viết"),
  reviewer: () => t("Người review"),
  approver: () => t("Người duyệt"),
};

function coverAt(reader: Reader, tokens: Token[], at: number): Made {
  const { text } = reader;
  const { groups, next } = argumentsAt(text, tokens, at + 1, 1);
  const inner = groups[0]?.inner ?? [];
  const known = new Map<string, Token[]>();
  let key = "";
  for (const token of inner) {
    const written = rawText(text, token);
    if (token.type === "group" && key && known.get(key)?.length === 0) known.set(key, token.inner);
    else if (token.type === "text") {
      // `version=1.0, date=` may come without spaces.
      for (const part of written.split(/(,|[a-z]+\s*=)/)) {
        if (part === ",") key = "";
        else if (part.endsWith("=")) known.set((key = part.slice(0, -1).trim()), []);
        else if (part && key)
          known
            .get(key)!
            .push(token.from === token.to ? token : { type: "text", from: token.from + written.indexOf(part), to: token.from + written.indexOf(part) + part.length });
      }
    } else if (key && token.type !== "space") known.get(key)?.push(token);
  }
  const facts = Object.entries(FACTS).map(([name, label]) => nodes.fact!.create({ key: name, label: label() }, inlineOf(reader, bare(known.get(name) ?? []))));
  return [(origin) => nodes.cover!.create({ origin }, facts), next];
}

const ESCAPED = "%&_#${}";
/** Commands that only stand for a letter. */
const LETTERS: Record<string, string> = {
  ...{ textbackslash: "\\", textasciitilde: "~", textasciicircum: "^", textbar: "|", textless: "<", textgreater: ">", textendash: "–", textemdash: "—" },
  ...{
    textbullet: "•",
    textellipsis: "…",
    dots: "…",
    ldots: "…",
    textdegree: "°",
    textregistered: "®",
    texttrademark: "™",
    copyright: "©",
    slash: "/",
    thinspace: "\u2009",
  },
};
/** Commands that change how the text between their brackets looks, with the number of arguments before it. */
const LOOKS: Record<string, { groups?: number; style?: string }> = {
  underline: { style: "text-decoration: underline" },
  uline: { style: "text-decoration: underline" },
  textsc: { style: "font-variant: small-caps" },
  textsuperscript: { style: "vertical-align: super; font-size: smaller" },
  textsubscript: { style: "vertical-align: sub; font-size: smaller" },
  MakeUppercase: { style: "text-transform: uppercase" },
  MakeLowercase: { style: "text-transform: lowercase" },
  footnote: { style: "font-size: smaller; opacity: 0.75" },
  textcolor: { groups: 1 },
  colorbox: { groups: 1 },
  fcolorbox: { groups: 2 },
  hyperref: {},
  hyperlink: { groups: 1 },
  hypertarget: { groups: 1 },
  makecell: {},
  thead: {},
  fbox: { style: "border: 1px solid currentColor; padding: 0 0.2em" },
  framebox: { style: "border: 1px solid currentColor; padding: 0 0.2em" },
  parbox: { groups: 1 },
  raisebox: { groups: 1 },
  resizebox: { groups: 2 },
  scalebox: { groups: 1 },
  rotatebox: { groups: 1 },
  ...Object.fromEntries(["mbox", "makebox", "textnormal", "textrm", "textsf", "textmd", "textup", "ensuremath", "RaggedRight"].map((name) => [name, {}])),
};
const SIMPLE: Record<string, keyof typeof marks> = { textbf: "strong", textit: "em", emph: "em", textsl: "em", sout: "strike", texttt: "code" };
/** Commands that change how everything after them in the group looks. */
const SWITCHES: Record<string, string> = {
  bfseries: "font-weight: bold",
  itshape: "font-style: italic",
  em: "font-style: italic",
  slshape: "font-style: italic",
  scshape: "font-variant: small-caps",
  ttfamily: "font-family: monospace",
  tiny: "font-size: 0.6em",
  scriptsize: "font-size: 0.7em",
  footnotesize: "font-size: 0.8em",
  small: "font-size: 0.9em",
  large: "font-size: 1.2em",
  Large: "font-size: 1.44em",
  LARGE: "font-size: 1.7em",
  huge: "font-size: 2em",
  Huge: "font-size: 2.4em",
  ...Object.fromEntries(
    ["normalfont", "mdseries", "upshape", "rmfamily", "sffamily", "normalsize", "centering", "raggedright", "noindent", "color"].map((name) => [name, ""]),
  ),
};
const COLORS: Record<string, string> = { accent: "#1f3a5f", faint: "#6b7280", soft: "#e9eef5" };

const colorOf = (written: string) => COLORS[written] ?? (/^(red|green|blue|orange|purple|brown|gray|teal|olive|magenta|cyan|violet|black)$/.test(written) ? written : "");

const today = () => {
  const now = new Date();
  return `${now.getDate()}/${now.getMonth() + 1}/${now.getFullYear()}`;
};

function inlineOf(reader: Reader, tokens: Token[], own: readonly Mark[] = []): Node[] {
  const { text } = reader;
  const found: Node[] = [];
  const say = (words: string) => words && found.push(schema.text(words, own));
  const sign = (source: string, label: string) => found.push(label ? nodes.sign!.create({ source, label }, null, own) : nodes.unseen_sign!.create({ source }, null, own));
  const inside = (content: Token[], mark: Mark) => found.push(...inlineOf(reader, content, mark.addToSet(own)));
  for (let at = 0; at < tokens.length; ) {
    const token = tokens[at]!;
    const written = rawText(text, token);
    at += 1;
    switch (token.type) {
      case "text":
        say(written.replace(/---/g, "—").replace(/--/g, "–").replace(/``/g, "“").replace(/''/g, "”"));
        break;
      case "space":
        if (token.breaks > 0) found.push(nodes.soft_break!.create(null, null, own));
        else say(" ");
        break;
      case "comment":
        sign(written, "");
        break;
      case "math":
        sign(written, rough(written));
        break;
      case "cite": {
        const [match] = written.matchAll(CITATION);
        const first = Number(match![2]);
        found.push(nodes.cite!.create({ path: match![1]!.trim(), first, last: Number(match![3] ?? first) }, null, own));
        break;
      }
      case "sign":
        say(written === "~" ? "\u00a0" : written);
        break;
      case "environment":
        sign(written, rough(written));
        break;
      case "group": {
        const [mark, rest] = switched(reader, token);
        if (mark) inside(rest, mark);
        else found.push(...inlineOf(reader, token.inner, own));
        break;
      }
      case "command":
        at = commandAt(token, at);
    }
  }
  return [...Fragment.fromArray(found).content];

  function commandAt({ name, from, to }: Command, at: number): number {
    // Space behind the name of a command does not count.
    const isWord = /^[a-zA-Z]/.test(name);
    const behind = tokens[at];
    const swallowed = isWord && ((behind?.type === "space" && behind.breaks < 2) || (behind?.type === "group" && behind.inner.length === 0)) ? at + 1 : at;
    if (name === "\\" || name === "\\*" || name === "newline" || name === "linebreak") {
      const { options, next } = argumentsAt(text, tokens, at, OPTION);
      const isLength = options[0] && /^\s*-?[\d.]+\s*[a-z]{2}/.test(text.slice(options[0][0]?.from ?? 0, options[0].at(-1)?.to ?? 0));
      const end = isLength ? next : swallowed;
      // Nor does the space before the end of a line.
      const last = found.at(-1);
      if (last?.type === nodes.soft_break || (last?.isText && !last.text!.trimEnd())) found.pop();
      else if (last?.isText) found.splice(-1, 1, schema.text(last.text!.trimEnd(), last.marks));
      found.push(nodes.line_break!.create(null, null, own));
      return tokens[end]?.type === "space" ? end + 1 : end;
    }
    if (name.length === 1 && ESCAPED.includes(name)) return (say(name), at);
    if (name === " " || name === "\n") return (say(" "), at);
    if (name === ",") return (say("\u2009"), at);
    if (name === "-") return (say("\u00ad"), at);
    if (!isWord) return (sign(`\\${name}`, /[;:]/.test(name) ? " " : ""), at);
    if (name in LETTERS) return (say(LETTERS[name]!), swallowed);
    if (name === "today") return (sign("\\today{}", today()), swallowed);
    if (name in SIMPLE) {
      const { groups, next } = argumentsAt(text, tokens, at, 1);
      if (groups[0]) return (inside(groups[0].inner, marks[SIMPLE[name]!]!.create()), next);
    }
    const look = LOOKS[name];
    if (look) {
      const count = (look.groups ?? 0) + 1;
      const { groups, next } = argumentsAt(text, tokens, at, count);
      const last = groups[count - 1];
      if (last) {
        const color = name === "textcolor" ? colorOf(rawText(text, groups[0]!).slice(1, -1)) : "";
        inside(last.inner, marks.look!.create({ open: text.slice(from, last.from + 1), close: "}", style: look.style ?? (color && `color: ${color}`) }));
        return next;
      }
    }
    if (name === "includegraphics") {
      const { groups, options, next } = argumentsAt(text, tokens, at, 1);
      const size = options[0]?.length ? text.slice(options[0][0]!.from, options[0].at(-1)!.to) : "";
      if (groups[0]) return (found.push(nodes.image!.create({ path: rawText(text, groups[0]).slice(1, -1), size }, null, own)), next);
    }
    if (["autoref", "ref", "pageref", "nameref", "eqref"].includes(name)) {
      const { groups, next } = argumentsAt(text, tokens, at, 1);
      if (groups[0]) {
        const place = reader.places.get(rawText(text, groups[0]).slice(1, -1)) ?? "?";
        return (sign(text.slice(from, groups[0].to), name === "autoref" ? place : place.replace(/^\S+(\s+lục)?\s+/, "")), next);
      }
    }
    if (name === "url") {
      const { groups, next } = argumentsAt(text, tokens, at, 1);
      if (groups[0])
        return (
          sign(
            text.slice(from, groups[0].to),
            rawText(text, groups[0])
              .slice(1, -1)
              .replace(/\\([%#_&~])/g, "$1"),
          ),
          next
        );
    }
    if (name in SWITCHES || name === "label") {
      const { groups, next } = argumentsAt(text, tokens, at, name === "label" || name === "color" ? 1 : 0);
      const end = groups.length > 0 ? next : swallowed;
      return (sign(text.slice(from, tokens[end - 1]?.to ?? to), ""), end);
    }
    const { groups, next } = argumentsAt(text, tokens, at);
    const meaning = reader.own.get(name);
    const source = text.slice(from, tokens[next - 1]?.to ?? to);
    if (meaning !== undefined) {
      const words = meaning.replace(/#(\d)/g, (_, number: string) => (groups[Number(number) - 1] ? rawText(text, groups[Number(number) - 1]!).slice(1, -1) : ""));
      return (sign(source, rough(words)), next);
    }
    const label = SYMBOLS[name] ?? (groups.length > 0 ? rough(rawText(text, groups.at(-1)!).slice(1, -1)) : "");
    return (sign(source, label), next > at ? next : at);
  }
}

/** How a group looks that begins with commands such as \bfseries, and its text without them. */
function switched({ text }: Reader, { from, inner }: Group): [Mark | null, Token[]] {
  const styles: string[] = [];
  let at = 0;
  for (;;) {
    while (isSpace(inner[at])) at += 1;
    const token = inner[at];
    if (token?.type !== "command" || !(token.name in SWITCHES)) break;
    const { groups, next } = argumentsAt(text, inner, at + 1, token.name === "color" ? 1 : 0);
    const color = token.name === "color" && groups[0] ? colorOf(rawText(text, groups[0]).slice(1, -1)) : "";
    styles.push(color ? `color: ${color}` : SWITCHES[token.name]!);
    at = next;
  }
  if (styles.length === 0) return [null, inner];
  while (inner[at]?.type === "space") at += 1;
  const rest = inner.slice(at);
  const open = text.slice(from, rest[0]?.from ?? from + 1);
  if (/^\{\\bfseries\s*$/.test(open)) return [marks.strong!.create(), rest];
  if (/^\{\\(itshape|em)\s*$/.test(open)) return [marks.em!.create(), rest];
  return [marks.look!.create({ open, close: "}", style: styles.filter(Boolean).join("; ") }), rest];
}

type Writer = { sources: Sources };

/** The text of a document. All parts that nobody has changed come out as they were. */
export function write(doc: Node, { sources, lead }: Paper): string {
  const text = blocks({ sources }, doc.children);
  return lead + (text.endsWith("\n") ? text : `${text}\n`);
}

const isEmpty = (node: Node) =>
  (node.type === nodes.paragraph || node.type === nodes.heading) &&
  node.children.every((child) => (child.isText ? !child.text!.trim() : child.type === nodes.soft_break || child.type === nodes.line_break));

function blocks(writer: Writer, content: readonly Node[], gap = "\n\n"): string {
  const all = content.filter((node) => !isEmpty(node) || rawOf(node, writer.sources));
  return all
    .map((node, at) => {
      const text = rawOf(node, writer.sources) ?? block(writer, node);
      const next = all[at + 1];
      return text + (gapOf(node, next, writer.sources) ?? (next ? gap : ""));
    })
    .join("");
}

function block(writer: Writer, node: Node): string {
  const { attrs } = node;
  const around = sourceOf(node, writer.sources)?.around ?? {};
  switch (node.type) {
    case nodes.heading:
      return `\\${HEADINGS[Math.min(attrs.level as number, 5) - 1]}${attrs.star ? "*" : ""}${around.short ?? ""}{${inline(node, "line")}}${attrs.label}`;
    case nodes.bullets:
    case nodes.numbers:
      return list(writer, node, around);
    case nodes.frame: {
      const title = node.firstChild?.type === nodes.caption && attrs.look === "callout" ? node.firstChild : null;
      const name = { quote: "quote", callout: "callout", center: "center", right: "flushright" }[attrs.look as string] ?? "samepage";
      const named = name === "callout" ? `\\begin{callout}${bracketed(title ? inline(title, "line") : "")}\n` : undefined;
      const text = blocks(writer, title ? node.children.slice(1) : node.children).trimEnd();
      // An environment could take what stands in square brackets for its own.
      const open = named ?? `${around.open ?? `\\begin{${name}}\n`}${text.startsWith("[") ? "{}" : ""}`;
      return open + text + (around.close ?? `\n\\end{${name}}`);
    }
    case nodes.listing: {
      const name = around.name ?? "code";
      return `\\begin{${name}}\n${node.textContent.replaceAll(`\\end{${name}}`, `\\end {${name}}`)}\n\\end{${name}}`;
    }
    case nodes.diagram:
      return `\\begin{${attrs.kind}}\n${attrs.text}\n\\end{${attrs.kind}}`;
    case nodes.contents:
      return "\\tableofcontents";
    case nodes.page_break:
      return "\\clearpage";
    case nodes.other:
    case nodes.unseen:
      return attrs.source as string;
    case nodes.cover: {
      const facts = node.children.flatMap((fact) => {
        const text = inline(fact, "line");
        return text ? [`${fact.attrs.key}={${text}}`] : [];
      });
      return `\\cover{${facts.join(", ")}}`;
    }
    case nodes.table:
      return table(writer, node);
    case nodes.titled:
      return titled(writer, node, around);
    case nodes.figure:
      return figure(node, around);
    case nodes.caption:
      return `\\caption{${inline(node, "line")}}${attrs.label}`;
    default:
      return inline(node, "text");
  }
}

function list(writer: Writer, node: Node, around: Record<string, string>): string {
  const { start, style } = node.attrs;
  const name = node.type === nodes.numbers ? "enumerate" : style === "terms" ? "description" : "itemize";
  const letter = Object.keys(STYLES).find((key) => STYLES[key] === style);
  const options = node.type === nodes.numbers ? [...(letter ? [`label=\\${letter}*)`] : []), ...(start > 1 ? [`start=${start}`] : [])] : [];
  const known = around.name === name;
  const open = known ? around.open! : `\\begin{${name}}${options.length > 0 ? `[${options.join(", ")}]` : ""}\n`;
  const close = known ? around.close! : `\n\\end{${name}}`;
  const items = node.children.map((item, at) => {
    const raw = rawOf(item, writer.sources);
    const [first, ...rest] = item.children;
    // A term is what stands in bold at the beginning, with a space behind it.
    const bold = name === "description" ? first!.children.findIndex((child) => !marks.strong!.isInSet(child.marks)) : 0;
    const isApart = bold > 0 && (/\s$/.test(first!.child(bold - 1).textContent) || /^\s/.test(first!.child(bold).textContent));
    const count = bold < 0 ? first!.childCount : isApart ? bold : 0;
    const term =
      count > 0
        ? bracketed(
            render(
              first!.children.slice(0, count).map((child) => child.mark(marks.strong!.removeFromSet(child.marks))),
              "line",
            ).trim(),
          )
        : "";
    const words = render(first!.children.slice(count), "text", true).trim();
    const text = raw ?? [`\\item${term} ${words}`.trimEnd(), ...(rest.length > 0 ? [blocks(writer, rest)] : [])].join(rest[0]?.type === nodes.paragraph ? "\n\n" : "\n");
    const next = node.children[at + 1];
    return next ? text + (gapOf(item, next, writer.sources) ?? "\n") : text;
  });
  return open + items.join("") + close;
}

function titled(writer: Writer, node: Node, around: Record<string, string>): string {
  const [caption, inner] = node.children as [Node, Node];
  const name = inline(caption, "line");
  const known = sourceOf(inner, writer.sources)?.around?.name;
  const raw = rawOf(caption, writer.sources);
  if (!known || known === "datatable") return table(writer, inner, name && (raw ? `[${raw}]` : bracketed(name, caption.attrs.label as string)));
  const { first, start, middle, end } = around as Record<string, string>;
  const text = rawOf(inner, writer.sources) ?? table(writer, inner);
  const above = raw ?? (name || caption.attrs.label ? `\\caption{${name}}${caption.attrs.label}` : "");
  if (start === undefined) return `\\begin{table}[H]\\centering\n${above}\n${text}\n\\end{table}`;
  if (around.caption) return first === "caption" ? start + above + middle + text + end : start + text + middle + above + end;
  return above ? `${start}${above}\n${text}${end}` : start + text + end;
}

function figure(node: Node, around: Record<string, string>): string {
  const { kind, text, label } = node.attrs;
  const name = inline(node, "line");
  const caption = name || label ? `\\caption{${name}}${label}` : "";
  const known = around.drawing;
  const drawn =
    kind === "drawing" ? (text as string) : kind === "picture" ? `\\includegraphics[width=0.8\\linewidth]{${text}}` : `\\begin{${kind}}\n${text}\n\\end{${kind}}`;
  const drawing = known !== undefined && known.includes(text as string) ? known : drawn;
  if (around.start === undefined) return `\\begin{figure}[H]\\centering\n${drawing}\n${caption && `${caption}\n`}\\end{figure}`;
  const { first, start, middle, end } = around as Record<string, string>;
  if (around.caption) return first === "caption" ? start + caption + middle + drawing + end : start + drawing + middle + caption + end;
  return caption ? `${start}${drawing}\n${caption}${end}` : start + drawing + end;
}

/** `name` is the name of the table with its square brackets. */
function table(writer: Writer, node: Node, name = ""): string {
  const around = sourceOf(node, writer.sources)?.around;
  const isLong = !around || around.name === "datatable";
  const rows = node.children;
  const { columns, grid } = layoutOf(rows);
  let spec = columns.map((column) => column ?? (isLong ? "X" : "l"));
  if (isLong) {
    spec = spec.map((column) => column.replace(/^\|+/, ""));
    // At least one column takes the rest of the width.
    if (!spec.some((column) => /\bX\b/.test(column))) spec[spec.length - 1] = "X";
  } else if (around.name === "tabularx" && !spec.some((column) => /\bX\b/.test(column))) spec[spec.length - 1] = `${/^\|/.test(spec.at(-1)!) ? "|" : ""}X`;
  const same = around && columnsOf(around.spec!.slice(1, -1)).columns.join() === columns.join();
  const written = same ? around.spec! : `{${spec.join(isLong ? "|" : "")}${isLong ? "" : around!.tail}}`;
  const raw = (row: Node) => (row.childCount > 0 && rowFits(row, columns.length, grid) ? rawOf(row, writer.sources) : null);
  const cells = (row: Node) => cellsOf(row, grid.get(row)!, columns.length).join(" & ").trimStart();
  if (isLong) {
    const [head, ...body] = rows as [Node, ...Node[]];
    const isHead = (row: Node) => sourceOf(row, writer.sources)?.around?.head;
    const names = (isHead(head) && raw(head)) || `{${cells(head)}}`;
    const lines = body.map((row) => ((!isHead(row) && raw(row)) || `${cells(row)} \\\\\\hline`) + gapAfter(writer, row, body));
    return `\\begin{datatable}${name}${written}${names}${around?.top ?? "\n"}${lines.join("")}${around?.close ?? "\n\\end{datatable}"}`;
  }
  const usual = rows.map((row) => sourceOf(row, writer.sources)?.around?.after).findLast((after) => after !== undefined && !/midrule/.test(after)) ?? " \\\\";
  const lines = rows.map((row, at) => {
    const after = sourceOf(row, writer.sources)?.around?.after ?? (usual || " \\\\");
    // Only the last row may do without an end.
    const end = after.includes("\\\\") || at === rows.length - 1 ? after : ` \\\\${after}`;
    const text = raw(row);
    return (text !== null && end === after ? text : `${cells(row)}${end || (at < rows.length - 1 ? " \\\\" : "")}`) + gapAfter(writer, row, rows);
  });
  return around.open + written + around.top + lines.join("") + around.close;
}

function gapAfter(writer: Writer, row: Node, rows: readonly Node[]): string {
  const next = rows[rows.indexOf(row) + 1];
  return next ? (gapOf(row, next, writer.sources) ?? "\n") : "";
}

type Layout = { columns: (string | null)[]; grid: Map<Node, number[]> };

/** In which column each cell of a row begins, and what is written about each column. */
function layoutOf(rows: readonly Node[]): Layout {
  const taken: number[] = [];
  const grid = new Map<Node, number[]>();
  const columns: (string | null)[] = [];
  for (const row of rows) {
    const places: number[] = [];
    let column = 0;
    for (const cell of row.children) {
      while ((taken[column] ?? 0) > 0) column += 1;
      places.push(column);
      const { colspan, rowspan, width } = cell.attrs as { colspan: number; rowspan: number; width: string | null };
      if (colspan === 1) columns[column] ??= width;
      for (let at = column; at < column + colspan; at += 1) taken[at] = rowspan;
      column += colspan;
    }
    grid.set(row, places);
    for (let at = 0; at < taken.length; at += 1) taken[at] = Math.max(0, (taken[at] ?? 0) - 1);
  }
  return { columns: Array.from({ length: taken.length }, (_, at) => columns[at] ?? null), grid };
}

/** Whether a row still has as many columns as the table. */
function rowFits(row: Node, width: number, grid: Map<Node, number[]>): boolean {
  const places = grid.get(row)!;
  const last = row.lastChild!;
  return places.at(-1)! + (last.attrs.colspan as number) <= width;
}

function cellsOf(row: Node, places: number[], width: number): string[] {
  const written: string[] = [];
  let column = 0;
  const skip = (to: number) => {
    for (; column < to; column += 1) written.push("");
  };
  row.children.forEach((cell, at) => {
    skip(places[at]!);
    const { colspan, rowspan, width: spec } = cell.attrs as { colspan: number; rowspan: number; width: string | null };
    let text = inline(cell, "cell");
    const isBold = cell.children.every((child) => marks.strong!.isInSet(child.marks) || !child.isText || !child.text!.trim());
    if (cell.type === nodes.head && text && !isBold) text = `\\textbf{${text}}`;
    if (rowspan > 1) text = `\\multirow{${rowspan}}{*}{${text}}`;
    if (colspan > 1) text = `\\multicolumn{${colspan}}{${spec && !/^\|*[WX]/.test(spec) ? spec : "l"}}{${text}}`;
    written.push(text);
    column += colspan;
  });
  skip(width);
  return written;
}

/** Where a text stands. Only some places can have a new line. */
type Place = "text" | "cell" | "line";

const inline = (node: Node, place: Place) => render(withBreaks(node.children), place).trim();

const NAMES: Record<string, string> = { strong: "textbf", em: "textit", strike: "sout", code: "texttt" };

/** `first` is whether the text follows a command that could take square brackets. */
function render(content: readonly Node[], place: Place, first = false, done: readonly Mark[] = []): string {
  let text = "";
  for (let at = 0; at < content.length; ) {
    const node = content[at]!;
    // The one that holds the most comes first.
    const runs = node.marks.filter((mark) => mark.type !== marks.link && !mark.isInSet(done)).map((mark) => ({ mark, to: runOf(content, at, mark) }));
    const run = runs.reduce<(typeof runs)[number] | null>((best, one) => (best && best.to >= one.to ? best : one), null);
    if (!run) {
      const next = leaf(node, place, content[at + 1], done);
      const open = next.startsWith("[") && !next.startsWith("[[") && (/\\\\\s*$/.test(text) || (first && !text));
      text += open ? `{[}${next.slice(1)}` : next;
      at += 1;
      continue;
    }
    const { mark, to } = run;
    const inner = render(content.slice(at, to), place, false, [...done, mark]);
    const name = NAMES[mark.type.name];
    text += name ? `\\${name}{${inner}}` : (mark.attrs.open as string) + inner + (mark.attrs.close as string);
    at = to;
  }
  return text;
}

function runOf(content: readonly Node[], from: number, mark: Mark): number {
  let to = from;
  while (to < content.length && mark.isInSet(content[to]!.marks)) to += 1;
  return to;
}

function leaf(node: Node, place: Place, next: Node | undefined, done: readonly Mark[]): string {
  const { attrs } = node;
  switch (node.type) {
    case nodes.line_break:
      if (done.some(({ attrs }) => /^\\(makecell|thead)/.test((attrs.open as string | undefined) ?? ""))) return "\\\\ ";
      return place === "text" ? " \\\\\n" : place === "cell" ? " \\newline " : " ";
    case nodes.soft_break:
      return place === "text" ? "\n" : " ";
    case nodes.cite:
      return `[[${attrs.path}:${attrs.first}${attrs.last > attrs.first ? `-${attrs.last}` : ""}]]`;
    case nodes.image:
      return `\\includegraphics[${attrs.size || "width=0.8\\linewidth"}]{${attrs.path}}`;
    case nodes.sign:
    case nodes.unseen_sign: {
      const source = attrs.source as string;
      // A letter would become part of the command, and a space would get lost.
      const words = next?.isText ? next.text! : "";
      return /\\[a-zA-Z]+$/.test(source) && /^[a-zA-Z\s]/.test(words) ? `${source}{}` : source;
    }
  }
  return escaped(node.text!);
}

export const escaped = (text: string) =>
  text
    .replace(/[\\%&_#${}~^\u00a0\u2009\u00ad]/g, (sign) => ESCAPES[sign] ?? `\\${sign}`)
    .replace(/([-`'])(?=\1)/g, "$1{}")
    // Nobody writes a citation by hand.
    .replace(/\[(?=\[[^\]\n]+:\d+(-\d+)?\]\])/g, "[{}");

/** What a command takes in square brackets. Its own ones must not end it. */
const bracketed = (text: string, label = "") => (/[[\]]/.test(text) ? `[{${text}}${label}]` : `[${text}${label}]`);

const ESCAPES: Record<string, string> = {
  "\\": "\\textbackslash{}",
  "~": "\\textasciitilde{}",
  "^": "\\textasciicircum{}",
  "\u00a0": "~",
  "\u2009": "\\,",
  "\u00ad": "\\-",
};
