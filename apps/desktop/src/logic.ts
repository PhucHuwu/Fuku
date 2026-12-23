import { diffArrays } from "diff";
import type { ConversationView, Entry, Event, Progress, ToolEntry } from "./api";

export function addEvent(entries: Entry[], event: Event): Entry[] {
  if (event.kind === "document") return entries;
  if (event.kind === "entry") return [...entries, event.entry];
  const last = entries.at(-1);
  if (last?.kind === "agent") return [...entries.slice(0, -1), { ...last, text: last.text + event.text }];
  return [...entries, { kind: "agent", text: event.text }];
}

/** Events that the loaded conversation already contains are left out. */
export function follow(view: ConversationView, progress: Progress): ConversationView {
  const { conversation, number, event } = progress;
  if (conversation !== view.conversation.id || number <= view.number) return view;
  if (!event) return { ...view, number, running: false };
  const entries = addEvent(view.conversation.entries, event);
  return { conversation: { ...view.conversation, entries }, number, running: true };
}

export type Block = Exclude<Entry, ToolEntry> | { kind: "tools"; tools: ToolEntry[] };

/** Puts what the agent did in a row together. */
export function blocks(entries: Entry[]): Block[] {
  const found: Block[] = [];
  for (const entry of entries) {
    const last = found.at(-1);
    if (entry.kind !== "tool") found.push(entry);
    else if (last?.kind === "tools") last.tools.push(entry);
    else found.push({ kind: "tools", tools: [entry] });
  }
  return found;
}

/** Says in one line what the agent did, such as "Đọc 3 file, viết SRS.docx". */
export function summary(tools: ToolEntry[]): string {
  const done = tools.filter((tool) => tool.ok);
  if (done.length === 0) return "Có việc chưa làm được";
  const named = (...actions: string[]) => [...new Set(done.filter((tool) => actions.includes(tool.action)).map((tool) => fileName(tool.target)))];
  const some = (verb: string, names: string[]) => names.length > 0 && `${verb} ${names.length > 1 ? `${names.length} file` : names[0]}`;
  const has = (...actions: string[]) => done.some((tool) => actions.includes(tool.action));
  const parts = [
    has("skill") && `dùng kỹ năng ${named("skill").join(", ")}`,
    some("đọc", named("read", "reread")),
    !has("read", "reread") && has("search", "list") && "xem qua dự án",
    some("viết", named("write")),
    some("sửa", named("edit")),
    has("check", "trace") && "kiểm tra lại",
    has("learn") && `lưu kỹ năng ${named("learn").join(", ")}`,
  ].filter((part) => part !== false);
  const text = parts.join(", ") || "làm xong";
  return text[0]!.toUpperCase() + text.slice(1);
}

/** The documents that the agent wrote or changed. */
export function written(tools: ToolEntry[]): string[] {
  return [...new Set(tools.filter(({ action, ok }) => ok && (action === "write" || action === "edit")).map((tool) => tool.target))];
}

export type Citation = { path: string; first: number; last: number };

const CITATION = /\[\[([^[\]\n]+?):(\d+)(?:\s*[-–]\s*(\d+))?\]\]/g;

type Node = { type: string; value?: string; url?: string; children?: Node[] };

/** Splits text at its citations. */
export function splitCitations(text: string): (string | Citation)[] {
  const parts: (string | Citation)[] = [];
  let end = 0;
  for (const match of text.matchAll(CITATION)) {
    if (match.index > end) parts.push(text.slice(end, match.index));
    const first = Number(match[2]);
    parts.push({ path: match[1]!.trim(), first, last: Number(match[3] ?? first) });
    end = match.index + match[0].length;
  }
  if (end < text.length) parts.push(text.slice(end));
  return parts;
}

const CITE = "#cite:";

export function citationOf(link: string | undefined): Citation | null {
  return link?.startsWith(CITE) ? (JSON.parse(decodeURIComponent(link.slice(CITE.length))) as Citation) : null;
}

/** For react-markdown: citations become links, and <br> a line break. All other HTML stays out. */
export function documentMarks() {
  const walk = (node: Node) => {
    node.children = node.children?.flatMap((child): Node[] => {
      walk(child);
      if (child.type === "html" && /^<br\s*\/?>$/i.test(child.value ?? "")) return [{ type: "break" }];
      if (child.type !== "text") return [child];
      return splitCitations(child.value ?? "").map((part) =>
        typeof part === "string"
          ? { type: "text", value: part }
          : { type: "link", url: CITE + encodeURIComponent(JSON.stringify(part)), children: [{ type: "text", value: fileName(part.path) }] },
      );
    });
  };
  return walk;
}

export type Sheet = { name: string; text: string };

/** Every heading of an Excel document starts a sheet. */
export function sheets(text: string): Sheet[] {
  const found: Sheet[] = [];
  for (const line of text.split("\n")) {
    const heading = /^#{1,6}\s+(.*)$/.exec(line);
    if (heading) found.push({ name: heading[1]!.trim(), text: "" });
    else if (found.length > 0) found.at(-1)!.text += `${line}\n`;
    else if (line.trim()) found.push({ name: "Sheet1", text: `${line}\n` });
  }
  return found.filter((sheet) => sheet.text.trim());
}

export function fileName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}

/** The name without its end, and the end with the dot. */
export function splitName(name: string): [string, string] {
  const dot = name.lastIndexOf(".");
  return [name.slice(0, dot), name.slice(dot)];
}

/** The source behind a link of a PDF. Such links go to a place called `cite-<number of the file>-<first>-<last>`. */
export function citedPlace(target: unknown, sources: string[]): Citation | null {
  const found = typeof target === "string" ? /^cite-(\d+)-(\d+)-(\d+)$/.exec(target) : null;
  const path = found && sources[Number(found[1]) - 1];
  return path ? { path, first: Number(found[2]), last: Number(found[3]) } : null;
}

export function ago(seconds: number, now = Date.now()): string {
  const days = Math.floor((new Date(now).setHours(0, 0, 0, 0) - new Date(seconds * 1000).setHours(0, 0, 0, 0)) / 86_400_000 + 0.5);
  if (days <= 0) return "Hôm nay";
  if (days === 1) return "Hôm qua";
  return days < 7 ? "7 ngày qua" : "Trước đó";
}

/** Without case and accents, so that "dat lich" finds "Đặt lịch". */
export function fold(text: string): string {
  return text.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/g, "d");
}

/** The words after an @ that the user is typing. */
export function mention(text: string, caret: number): { start: number; words: string } | null {
  const found = /(?:^|\s)@([^@\n]{0,40})$/.exec(text.slice(0, caret));
  return found && { start: caret - found[1]!.length - 1, words: found[1]! };
}

export type Part = { text: string; mark: "added" | "removed" | null };
/** No parts for lines that are left out because nothing changed there. */
export type Change = { mark: "added" | "removed" | "changed" | null; parts: Part[] };

/** A line of Markdown or LaTeX as people read it. */
function readable(line: string, latex: boolean): string {
  if (latex) {
    return line
      .replace(/\\(?:sub)*(?:section|paragraph)\*?\{(.*?)\}(?:\\label\{.*?\})?/g, "$1")
      .replace(/\\(?:textbf|textit|emph|texttt)\{([^{}]*)\}/g, "$1")
      .replace(/\s*\\\\(?:\s*\\hline)?\s*$/, "")
      .replace(/^\s*\\item\s*/, "• ")
      .replace(/([^\\])\s*&\s*/g, "$1 | ")
      .replace(/\\([%&_#$])/g, "$1")
      .replace(/\[\[([^\]]+)\]\]/g, "($1)")
      .trim();
  }
  return line
    .replace(/^#+\s+/, "")
    .replace(/^\s*\|\s*|\s*\|\s*$/g, "")
    .replace(/<br\s*\/?>/gi, " / ")
    .replace(/\*\*/g, "")
    .replace(/\[\[([^\]]+)\]\]/g, "($1)")
    .trim();
}

const NEAR = 2;

/** What is different between two versions of a document. Empty when nothing is. */
export function compare(before: string, after: string, latex = false): Change[] {
  const lines = (text: string) =>
    text
      .split("\n")
      .filter((line) => !/^([\s|:-]*|\[TOC\]|```\w*)$/i.test(line))
      .map((line) => readable(line, latex));
  const words = (line: string) => line.split(/(\s+)/);
  const all: Change[] = [];
  const whole = (mark: Change["mark"], text: string) => all.push({ mark, parts: [{ text, mark: null }] });
  const steps = diffArrays(lines(before), lines(after));
  for (let at = 0; at < steps.length; at += 1) {
    const step = steps[at]!;
    const next = steps[at + 1];
    if (!step.added && !step.removed) step.value.forEach((line) => whole(null, line));
    else if (step.removed && next?.added) {
      at += 1;
      // Lines at the same place are one changed line when they have much in common.
      const added: string[] = [];
      for (let row = 0; row < Math.max(step.value.length, next.value.length); row += 1) {
        const [old, now] = [step.value[row], next.value[row]];
        if (old !== undefined && now !== undefined) {
          const parts = diffArrays(words(old), words(now)).map(
            (part): Part => ({ text: part.value.join(""), mark: part.added ? "added" : part.removed ? "removed" : null }),
          );
          const kept = parts.filter((part) => !part.mark).reduce((sum, part) => sum + part.text.length, 0);
          if (kept * 3 > Math.min(old.length, now.length)) {
            added.splice(0).forEach((line) => whole("added", line));
            all.push({ mark: "changed", parts });
            continue;
          }
        }
        if (old !== undefined) whole("removed", old);
        if (now !== undefined) added.push(now);
      }
      added.forEach((line) => whole("added", line));
    } else step.value.forEach((line) => whole(step.added ? "added" : "removed", line));
  }
  if (!all.some((change) => change.mark)) return [];
  const near = all.map((_, index) => all.slice(Math.max(0, index - NEAR), index + NEAR + 1).some((change) => change.mark));
  return all.flatMap((change, index): Change[] => (near[index] ? [change] : near[index - 1] || index === 0 ? [{ mark: null, parts: [] }] : []));
}
