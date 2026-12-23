import type { Allow, Compiled, Pattern, RepeatInfo } from "./compile.ts";
import type { Issue } from "./labels.ts";
import { clean, isBlank, loose, plain, shorten, type Cell, type Item, type Outline, type Paragraph } from "./model.ts";
import { isField, matchSegments, onlyField, sameIgnoringCase, show } from "./segments.ts";

/** A paragraph inside a free-form content area. */
export interface ContentBlock {
  kind: "text" | "title" | "bullet" | "number";
  /** Indent level, 0 is outermost. */
  level?: number;
  /** This numbered item opens a new list that starts again from 1. */
  restart?: boolean;
  text: string;
}

export type Value = string | ContentBlock[];

/** What to fill into a template: field → value, repeat → list. */
export interface Data {
  [name: string]: Value | Data[];
}

export interface MatchResult {
  data: Data;
  /** How many instances of each repeat were found. */
  counts: Map<string, number>;
  issues: Issue[];
}

/** Matches a file against the pattern and extracts its content. On failure, points at the first mismatch. */
export function match(outline: Outline, compiled: Compiled): MatchResult {
  const issues: Issue[] = [];
  const events: Event[] = [];
  for (const part of outline.parts) {
    const patterns = compiled.parts.get(part.id);
    if (!patterns) continue;
    const items = part.items.filter((item) => !compiled.ignored.has(item.id));
    const result = matchSequence(patterns, items, { ignored: compiled.ignored, inCell: false });
    if ("events" in result) events.push(...result.events);
    else issues.push({ level: "error", message: explain(result.failure, part.title), ...(result.failure.id ? { id: result.failure.id } : {}) });
  }
  const { data, counts } = collect(events, compiled, issues);
  if (issues.every((issue) => issue.level !== "error")) {
    checkExamples(events, compiled, issues);
    findStrays(outline, compiled, issues);
  }
  return { data, counts, issues };
}

type Event = { type: "value"; field: string; value: Value; upper: boolean; id: string } | { type: "enter"; repeat: RepeatInfo; id: string } | { type: "leave"; repeat: RepeatInfo; id: string };

interface Failure {
  /** How far the match got, outermost level first. The furthest failure is closest to the real mistake. */
  progress: number[];
  id?: string;
  found: string;
  expected: string[];
  /** Innermost repeat being matched at that point. */
  repeat?: RepeatInfo;
}

type Outcome = { events: Event[] } | { failure: Failure };

interface Context {
  ignored: Set<string>;
  inCell: boolean;
  /** Only the beginning has to match. */
  prefix?: boolean;
}

type One = Extract<Pattern, { op: "para" | "table" | "row" }>;
type Content = Extract<Pattern, { op: "content" }>;

type Instruction = { op: "one"; pattern: One } | { op: "any"; pattern: Content } | { op: "split"; first: number; second: number } | { op: "jump"; to: number } | { op: "enter" | "leave"; repeat: RepeatInfo } | { op: "done" };

interface Program {
  code: Instruction[];
  /** Innermost repeat of each instruction. */
  owners: (RepeatInfo | undefined)[];
  /** Fixed text that stands alone in a paragraph. Free-form content must not swallow these. */
  landmarks: Set<string>;
}

const programs = new WeakMap<readonly Pattern[], Program>();

function programOf(patterns: readonly Pattern[]): Program {
  let program = programs.get(patterns);
  if (program) return program;
  program = { code: [], owners: [], landmarks: new Set() };
  const { code, owners, landmarks } = program;
  const emit = (list: readonly Pattern[], owner?: RepeatInfo): void => {
    for (const pattern of list) {
      if (pattern.op === "content") {
        // Take as few paragraphs as possible, but prefer at least one.
        const start = code.length;
        code.push({ op: "split", first: start + 1, second: start + 3 }, { op: "any", pattern }, { op: "split", first: start + 3, second: start + 1 });
      } else if (pattern.op === "repeat") {
        const split: Instruction = { op: "split", first: code.length + 1, second: -1 };
        const start = code.push(split) - 1;
        code.push({ op: "enter", repeat: pattern.repeat });
        emit(pattern.body, pattern.repeat);
        code.push({ op: "leave", repeat: pattern.repeat }, { op: "jump", to: start });
        split.second = code.length;
      } else {
        if (pattern.op === "para" && pattern.segments.length > 0 && !pattern.segments.some(isField)) landmarks.add(loose(show(pattern.segments)));
        owners[code.length] = owner;
        code.push({ op: "one", pattern });
      }
    }
  };
  emit(patterns);
  code.push({ op: "done" });
  programs.set(patterns, program);
  return program;
}

/**
 * Matches a list of items against a list of patterns, like a regular expression over paragraphs.
 * Every state (instruction, position) is tried only once, so long documents stay fast.
 */
function matchSequence(patterns: readonly Pattern[], all: readonly Item[], context: Context): Outcome {
  const { code, owners, landmarks } = programOf(patterns);
  const items = all.filter((item) => !isBlank(item) && !context.ignored.has(item.id));
  const width = items.length + 1;
  const parents = new Map<number, number>();
  const inner = new Map<number, Event[]>();
  const stack: { pc: number; at: number; from: number }[] = [{ pc: 0, at: 0, from: -1 }];
  let failure: Failure = { progress: [-1], found: "", expected: [] };

  while (stack.length > 0) {
    const { pc, at, from } = stack.pop()!;
    const key = pc * width + at;
    if (parents.has(key)) continue;
    parents.set(key, from);
    const step = code[pc]!;
    const item = items[at];
    if (step.op === "split") stack.push({ pc: step.second, at, from: key }, { pc: step.first, at, from: key });
    else if (step.op === "jump") stack.push({ pc: step.to, at, from: key });
    else if (step.op === "enter" || step.op === "leave") stack.push({ pc: pc + 1, at, from: key });
    else if (step.op === "any") {
      if (item && accepts(step.pattern.allow, item, landmarks)) stack.push({ pc: pc + 1, at: at + 1, from: key });
    } else if (step.op === "one") {
      const result = item ? matchOne(step.pattern, item, context) : undefined;
      if (result && "events" in result) {
        inner.set(key, result.events);
        stack.push({ pc: pc + 1, at: at + 1, from: key });
      } else {
        const owner = owners[pc];
        const problem = result ? { ...result.failure, progress: [at, ...result.failure.progress] } : { progress: [at], found: "hết nội dung", expected: [describe(step.pattern)] };
        failure = further(failure, { ...(owner ? { repeat: owner } : {}), ...problem });
      }
    } else if (item && !context.prefix) failure = further(failure, { progress: [at], id: item.id, found: plain(item), expected: [] });
    else return { events: trace(key) };
  }
  return { failure };

  function trace(last: number): Event[] {
    const path: number[] = [];
    let listId: string | undefined;
    for (let key = last; key !== -1; key = parents.get(key)!) path.push(key);
    const events: Event[] = [];
    for (const key of path.reverse()) {
      const step = code[Math.floor(key / width)]!;
      const at = key % width;
      if (step.op === "one") events.push(...inner.get(key)!);
      else if (step.op === "enter") events.push({ type: "enter", repeat: step.repeat, id: items[at]?.id ?? "" });
      else if (step.op === "leave") events.push({ type: "leave", repeat: step.repeat, id: items[at - 1]?.id ?? "" });
      else if (step.op === "any" && step.pattern.field !== undefined) {
        const item = items[at] as Paragraph;
        const last = events.at(-1);
        const same = last?.type === "value" && last.field === step.pattern.field && last.id === step.pattern.id && Array.isArray(last.value) ? last.value : undefined;
        if (!same) listId = undefined;
        const block = toContent(item);
        if (item.list === "number") {
          if (listId !== undefined && listId !== item.listId) block[0]!.restart = true;
          listId = item.listId;
        }
        if (same) same.push(...block);
        else events.push({ type: "value", field: step.pattern.field, value: block, upper: false, id: step.pattern.id });
      }
    }
    return events;
  }
}

function accepts(allow: Allow, item: Item, landmarks: Set<string>): boolean {
  if (item.type !== "p") return false;
  if (item.heading && !allow.headings.has(item.heading)) return false;
  return !landmarks.has(loose(item.text)) || allow.texts.has(clean(item.text));
}

function matchOne(pattern: One, item: Item, context: Context): Outcome {
  if (pattern.op === "para") return matchParagraph(pattern, item, context);
  if (pattern.op === "table") return item.type === "table" ? matchSequence(pattern.rows, item.rows, context) : mismatch(item, pattern);
  if (item.type !== "row") return mismatch(item, pattern);

  const events: Event[] = [];
  const count = Math.max(pattern.cells.length, item.cells.length);
  const extra = item.cells.slice(pattern.cells.length).some((cell) => !cell.items.every(isBlank));
  const missing = pattern.cells.slice(item.cells.length).some((cell) => cell.length > 0);
  if (extra || missing) return mismatch(item, pattern, `dòng có ${pattern.cells.length} ô như ${pattern.item.id}`);
  for (let i = 0; i < count; i++) {
    const expected = pattern.cells[i] ?? [];
    const cell = item.cells[i];
    if (!cell) continue;
    const result = matchCell(expected, cell, context, pattern.item.cells[i]);
    if ("failure" in result) return { failure: { ...result.failure, progress: [i, ...result.failure.progress] } };
    events.push(...result.events);
  }
  return { events };
}

function matchCell(patterns: readonly Pattern[], cell: Cell, context: Context, example: Cell | undefined): Outcome {
  const [first] = patterns;
  const filled = cell.items.filter((item) => !isBlank(item));
  if (!first) {
    if (filled.length === 0) return { events: [] };
    return { failure: { progress: [0], id: cell.id, found: plain(cell), expected: [`ô trống như ${example?.id ?? "bản mẫu"} (nếu ô này cần điền, hãy gán nhãn cho ${example?.id ?? "ô của bản mẫu"})`] } };
  }
  const field = patterns.length === 1 && first.op === "para" ? onlyField(first.segments) : undefined;
  if (field && !filled.some((item) => item.type !== "p" || item.fixed === "image" || item.fixed === "other")) {
    // The whole cell is one field: other cells may be empty or have more paragraphs than the example.
    return { events: [{ type: "value", field: field.field, value: filled.map((item) => clean((item as Paragraph).text)).join("\n"), upper: field.upper ?? false, id: cell.id }] };
  }
  return matchSequence(patterns, cell.items, { ...context, inCell: true });
}

function matchParagraph(pattern: Extract<Pattern, { op: "para" }>, item: Item, context: Context): Outcome {
  if (item.type !== "p") return mismatch(item, pattern);
  const { segments } = pattern;
  if (pattern.item.fixed) {
    if (item.fixed !== pattern.item.fixed) return mismatch(item, pattern);
    const field = onlyField(segments);
    return { events: field ? [{ type: "value", field: field.field, value: "", upper: false, id: item.id }] : [] };
  }
  if (item.fixed && item.fixed !== "formula") return mismatch(item, pattern);
  // The pattern is almost only fields, so text alone cannot identify the paragraph. Compare its look too.
  if (!context.inCell && item.look !== pattern.item.look && letters(segments) < 2) return mismatch(item, pattern, `${describe(pattern)} với kiểu "${pattern.item.look}", nhưng đoạn này có kiểu "${item.look}"`);
  const values = matchSegments(segments, item.text);
  if (!values) return mismatch(item, pattern);
  return { events: values.map(({ segment, value }) => ({ type: "value", field: segment.field, value, upper: segment.upper ?? false, id: item.id })) };
}

function letters(segments: Extract<Pattern, { op: "para" }>["segments"]): number {
  return segments.map((s) => (isField(s) ? "" : s.replace(/[^\p{L}]/gu, ""))).join("").length;
}

function toContent(item: Item): ContentBlock[] {
  if (item.type !== "p" || item.fixed) return [];
  const text = clean(item.text);
  if (item.list) return [{ kind: item.list, level: item.level ?? 0, text }];
  return [{ kind: item.bold || item.heading ? "title" : "text", text }];
}

function describe(pattern: One): string {
  if (pattern.op === "para") return pattern.item.fixed ? `${plain(pattern.item)} như ở ${pattern.item.id}` : `"${shorten(show(pattern.segments), 60)}" (${pattern.item.id})`;
  return pattern.op === "table" ? `một bảng như ${pattern.item.id}` : `một dòng như ${pattern.item.id}`;
}

function mismatch(item: Item, pattern: One, expected = describe(pattern)): Outcome {
  return { failure: { progress: [], id: item.id, found: plain(item), expected: [expected] } };
}

function further(a: Failure, b: Failure): Failure {
  const length = Math.max(a.progress.length, b.progress.length);
  for (let i = 0; i < length; i++) {
    const difference = (b.progress[i] ?? -1) - (a.progress[i] ?? -1);
    if (difference > 0) return b;
    if (difference < 0) return a;
  }
  return { ...a, expected: [...new Set([...a.expected, ...b.expected])] };
}

function explain(failure: Failure, where: string): string {
  const expected = failure.expected.length ? ` Theo nhãn thì chỗ này phải là ${failure.expected.slice(0, 3).join(" hoặc ")}.` : " Theo nhãn thì tới đây đã hết.";
  const { repeat } = failure;
  const context = repeat ? ` Đang đối chiếu phần lặp "${repeat.name}", bản mẫu ${idAt(repeat, repeat.example.from)}–${idAt(repeat, repeat.example.to)}.` : "";
  return `${where}: không khớp ở ${failure.id ?? "cuối phần"} "${shorten(failure.found)}".${expected}${context}`;
}

function idAt(repeat: RepeatInfo, index: number): string {
  return repeat.example.siblings[index]!.id;
}

/** Puts each value into the repeat instance it belongs to. */
function collect(events: Event[], compiled: Compiled, issues: Issue[]): { data: Data; counts: Map<string, number> } {
  const data: Data = {};
  const counts = new Map<string, number>(compiled.repeats.map((r) => [r.name, 0]));
  const scopes: Data[] = [data];
  const origin = new Map<Data, Map<string, { id: string; upper: boolean }>>();
  for (const event of events) {
    if (event.type === "enter") {
      const list = (scopes.at(-1)![event.repeat.name] ??= []) as Data[];
      const entry: Data = {};
      list.push(entry);
      scopes.push(entry);
      counts.set(event.repeat.name, (counts.get(event.repeat.name) ?? 0) + 1);
    } else if (event.type === "leave") scopes.pop();
    else {
      const info = compiled.fields.get(event.field)!;
      const target = scopes[info.scope.length]!;
      const seen = origin.get(target) ?? new Map<string, { id: string; upper: boolean }>();
      origin.set(target, seen);
      const before = target[event.field];
      const from = seen.get(event.field);
      if (from === undefined || before === "") {
        target[event.field] = event.value;
        seen.set(event.field, event);
      } else if (typeof before === "string" && typeof event.value === "string") {
        if (event.value === "" || event.value === before) continue;
        if (!sameIgnoringCase(before, event.value)) {
          issues.push({
            level: "error",
            id: event.id,
            message: `Trường "${event.field}" có hai giá trị khác nhau: "${shorten(before, 50)}" ở ${from.id} và "${shorten(event.value, 50)}" ở ${event.id}. Nếu là hai thông tin khác nhau thì tách thành hai trường; nếu trường thuộc về từng lần lặp thì không dùng nó ngoài phần lặp.`,
          });
        } else if (from.upper && !event.upper) {
          target[event.field] = event.value;
          seen.set(event.field, event);
        }
      } else if (JSON.stringify(before) !== JSON.stringify(event.value)) issues.push({ level: "error", id: event.id, message: `Trường "${event.field}" được dùng cho hai vùng nội dung khác nhau (${from.id} và ${event.id}). Hãy tách thành hai trường.` });
    }
  }
  for (const field of compiled.fields.values()) if (field.everywhere && field.name in data) data[field.name] = field.everywhere;
  return { data, counts };
}

/** The example must be recognised as exactly one instance. Shifted boundaries mean the pattern is ambiguous. */
function checkExamples(events: Event[], compiled: Compiled, issues: Issue[]): void {
  for (const repeat of compiled.repeats) {
    const items = repeat.example.siblings.slice(repeat.example.from, repeat.example.to + 1).filter((item) => !isBlank(item));
    const first = items[0]?.id;
    const last = items.at(-1)?.id;
    const found: string[] = [];
    let start = "";
    let exact = false;
    for (const event of events) {
      if (event.type === "value" || event.repeat !== repeat) continue;
      if (event.type === "enter") start = event.id;
      else {
        if (start === first && event.id === last) exact = true;
        if (start === first || event.id === last) found.push(`${start}–${event.id}`);
      }
    }
    if (!exact) issues.push({ level: "error", ...(first ? { id: first } : {}), message: `Phần lặp "${repeat.name}": bản mẫu là ${first}–${last} nhưng khi đối chiếu lại nhận ra ${found.join(", ") || "chỗ khác"}. Ranh giới giữa các lần lặp chưa rõ, hãy kiểm tra lại vùng và bản mẫu.` });
  }
}

/**
 * An instance outside its region would stay in every new document as fixed text. Refilling the sample
 * cannot reveal that, so look for kept content that has the structure of a repeat.
 */
function findStrays(outline: Outline, compiled: Compiled, issues: Issue[]): void {
  const bodies = [...compiled.parts.values()].flatMap(repeatsIn).filter(({ body }) => fixedLetters(body) >= 4);
  const context: Context = { ignored: compiled.ignored, inCell: false, prefix: true };
  const scan = (siblings: readonly Item[], patterns: readonly Pattern[]): void => {
    const kept = new Set(patterns.flatMap((pattern) => (pattern.op === "para" || pattern.op === "table" || pattern.op === "row" ? [pattern.item.id] : [])));
    for (let i = 0; i < siblings.length; i++) {
      if (!kept.has(siblings[i]!.id)) continue;
      const found = bodies.find(({ body, repeat }) => {
        const inside = repeat.region.siblings === siblings && i >= repeat.region.from && i <= repeat.region.to;
        return !inside && "events" in matchSequence(body, siblings.slice(i), context);
      });
      if (!found) continue;
      const { repeat } = found;
      const text = `Nội dung từ ${siblings[i]!.id} "${shorten(plain(siblings[i]!), 60)}" có cấu trúc của phần lặp "${repeat.name}" nhưng nằm ngoài vùng ${idAt(repeat, repeat.region.from)}–${idAt(repeat, repeat.region.to)}, nên sẽ nằm lại trong mọi tài liệu mới. Hãy mở rộng vùng lặp, hoặc dùng remove nếu không cần nữa.`;
      issues.push({ level: "error", id: siblings[i]!.id, message: text });
      return;
    }
  };
  const visit = (siblings: readonly Item[], patterns: readonly Pattern[]): void => {
    scan(siblings, patterns);
    for (const pattern of patterns) {
      if (pattern.op === "table") visit(pattern.item.rows, pattern.rows);
      else if (pattern.op === "repeat") visit(pattern.repeat.example.siblings, pattern.body);
      else if (pattern.op === "row") pattern.cells.forEach((cell, i) => visit(pattern.item.cells[i]?.items ?? [], cell));
    }
  };
  for (const part of outline.parts) visit(part.items, compiled.parts.get(part.id) ?? []);
}

function repeatsIn(patterns: readonly Pattern[]): Extract<Pattern, { op: "repeat" }>[] {
  return patterns.flatMap((pattern) => {
    if (pattern.op === "repeat") return [pattern, ...repeatsIn(pattern.body)];
    if (pattern.op === "table") return repeatsIn(pattern.rows);
    return pattern.op === "row" ? pattern.cells.flatMap(repeatsIn) : [];
  });
}

function fixedLetters(patterns: readonly Pattern[]): number {
  let count = 0;
  for (const pattern of patterns) {
    if (pattern.op === "para") count += letters(pattern.segments);
    else if (pattern.op === "table") count += fixedLetters(pattern.rows);
    else if (pattern.op === "row") count += pattern.cells.reduce((sum, cell) => sum + fixedLetters(cell), 0);
  }
  return count;
}
