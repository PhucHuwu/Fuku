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

export function ago(seconds: number, now = Date.now()): string {
  const days = Math.floor((new Date(now).setHours(0, 0, 0, 0) - new Date(seconds * 1000).setHours(0, 0, 0, 0)) / 86_400_000 + 0.5);
  if (days <= 0) return "Hôm nay";
  if (days === 1) return "Hôm qua";
  return days < 7 ? "7 ngày qua" : "Trước đó";
}
