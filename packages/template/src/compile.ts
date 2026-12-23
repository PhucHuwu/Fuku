import type { Issue, Labels } from "./labels.ts";
import { clean, isBlank, plain, shorten, type Cell, type Item, type Outline, type Paragraph, type Row, type Table } from "./model.ts";
import { isField, isUpper, matchSegments, onlyField, parseTags, replaceEverywhere, sameIgnoringCase, show, type FieldSegment, type Segment } from "./segments.ts";

/**
 * "text" is a short string inside a sentence or cell; "content" is one or more paragraphs;
 * "image" is a placeholder for a picture.
 */
export type FieldType = "text" | "content" | "image";

export interface FieldInfo {
  name: string;
  label: string;
  guide: string;
  type: FieldType;
  /** Repeats that contain this field, outermost first. */
  scope: string[];
  everywhere?: string;
}

/** Consecutive items on the same level. */
export interface Range {
  siblings: readonly Item[];
  from: number;
  to: number;
}

/** Pattern used to match a file. */
export type Pattern =
  | { op: "para"; item: Paragraph; segments: Segment[]; mayBeEmpty?: boolean }
  | { op: "table"; item: Table; rows: Pattern[] }
  | { op: "row"; item: Row; cells: Pattern[][] }
  /** Free-form area. Without `field`, the content is dropped. */
  | { op: "content"; id: string; field?: string; allow: Allow }
  | { op: "repeat"; repeat: RepeatInfo; body: Pattern[] };

/** Things the area contains in the sample, so they may appear in this area of other files as well. */
export interface Allow {
  headings: Set<number>;
  texts: Set<string>;
}

export interface RepeatInfo {
  name: string;
  label: string;
  /** Enclosing repeats. */
  scope: string[];
  region: Range;
  example: Range;
}

export interface Compiled {
  /** Pattern of each part, by part id. */
  parts: Map<string, Pattern[]>;
  fields: Map<string, FieldInfo>;
  repeats: RepeatInfo[];
  contents: { field: string; range: Range }[];
  /** Content left out of the template. */
  removed: Range[];
  /** Irregular items inside a repeated region, skipped when matching. */
  ignored: Set<string>;
  /** Text pattern of every paragraph that stays in the template. */
  segments: Map<string, Segment[]>;
  issues: Issue[];
  /** False when the labels are too broken to be matched against the sample. */
  usable: boolean;
}

interface Entry {
  item: Item | Cell;
  siblings: readonly (Item | Cell)[];
  index: number;
}

type Span =
  | { kind: "content"; range: Range; field: string }
  | { kind: "repeat"; range: Range; example: Range; label: Labels["repeats"][number] }
  | { kind: "remove"; range: Range };

/** Longer paragraphs are prose; shorter ones are values such as a name or a version. */
const PROSE_LENGTH = 80;

/**
 * Checks labels and combines them with the sample into a pattern. Keeps going after errors to report all of
 * them, because an agent fixes many errors in one round much faster than one at a time.
 */
export function compile(outline: Outline, labels: Labels): Compiled {
  return new Compiler(outline, labels).run();
}

class Compiler {
  readonly outline: Outline;
  readonly labels: Labels;
  readonly entries = new Map<string, Entry>();
  readonly blockLabels = new Map<string, Segment[]>();
  readonly spans: Span[] = [];
  readonly opened = new Set<Span>();
  readonly usedBlocks = new Set<string>();
  /** Paragraphs that appear exactly once in every new document. */
  readonly unique = new Set<string>();
  readonly uses = new Map<string, { type: FieldType; scope: string[]; segment?: FieldSegment; value?: string }[]>();
  readonly everywhere: { name: string; everywhere: string }[];
  readonly out: Compiled = { parts: new Map(), fields: new Map(), repeats: [], contents: [], removed: [], ignored: new Set(), segments: new Map(), issues: [], usable: true };

  constructor(outline: Outline, labels: Labels) {
    this.outline = outline;
    this.labels = labels;
    for (const part of outline.parts) this.register(part.items);
    this.everywhere = labels.fields.flatMap((f) => (f.everywhere === undefined ? [] : [{ name: f.name, everywhere: f.everywhere }]));
  }

  run(): Compiled {
    this.readFields();
    this.readSpans();
    this.readBlocks();
    for (const part of this.outline.parts) {
      // Notes only stay when the paragraph they belong to stays, exactly once.
      for (const item of part.items) if (item.type === "p" && item.anchor && !this.unique.has(item.anchor)) this.out.ignored.add(item.id);
      this.out.parts.set(part.id, this.sequence(part.items, []));
    }
    this.reportUnused();
    this.settleFields();
    return this.out;
  }

  error(message: string, id?: string): void {
    this.out.usable = false;
    this.out.issues.push({ level: "error", message, ...(id ? { id } : {}) });
  }

  warn(message: string, id?: string): void {
    this.out.issues.push({ level: "warning", message, ...(id ? { id } : {}) });
  }

  register(siblings: readonly (Item | Cell)[]): void {
    siblings.forEach((item, index) => {
      // In Excel a cell and its text share one id, which refers to the cell.
      if (!this.entries.has(item.id)) this.entries.set(item.id, { item, siblings, index });
      if (item.type === "table") this.register(item.rows);
      else if (item.type === "row") this.register(item.cells);
      else if (item.type === "cell") this.register(item.items);
    });
  }

  range(from: string, to: string, what: string): Range | undefined {
    const a = this.entries.get(from);
    const b = this.entries.get(to);
    if (!a || !b) return void this.error(`${what}: không có mã ${a ? to : from} trong file mẫu.`, a ? to : from);
    if (a.item.type === "cell" || b.item.type === "cell") {
      const hint = this.outline.kind === "xlsx" ? "dòng, ví dụ s1!5" : "đoạn, bảng hoặc dòng của bảng";
      return void this.error(`${what}: ${from}–${to} là ô. Vùng phải tính theo ${hint}.`, from);
    }
    if (a.siblings !== b.siblings) return void this.error(`${what}: ${from} và ${to} không cùng cấp. Hai đầu của một vùng phải cùng là đoạn/bảng ở một nơi, hoặc cùng là dòng của một bảng.`, from);
    if (a.index > b.index) return void this.error(`${what}: ${from} nằm sau ${to}.`, from);
    return { siblings: a.siblings as readonly Item[], from: a.index, to: b.index };
  }

  readFields(): void {
    for (const field of this.labels.fields) {
      if (this.out.fields.has(field.name)) this.error(`Trường "${field.name}" được khai báo hai lần.`);
      this.out.fields.set(field.name, { name: field.name, label: field.label, guide: field.guide, type: "text", scope: [], ...(field.everywhere ? { everywhere: clean(field.everywhere) } : {}) });
    }
    const names = new Set<string>();
    for (const repeat of this.labels.repeats) {
      if (this.out.fields.has(repeat.name)) this.error(`"${repeat.name}" vừa là tên trường vừa là tên phần lặp. Hãy đặt khác nhau.`);
      if (names.has(repeat.name)) this.error(`Phần lặp "${repeat.name}" được khai báo hai lần. Mỗi vùng lặp cần một tên riêng.`);
      names.add(repeat.name);
    }
  }

  readSpans(): void {
    for (const c of this.labels.contents) {
      if (!this.out.fields.has(c.field)) this.error(`Trường "${c.field}" chưa được khai báo trong fields.`, c.from);
      if (this.outline.kind === "xlsx") {
        this.error(`File Excel không dùng contents. Hãy gán từng ô bằng blocks, hoặc dùng repeats cho các dòng ${c.from}–${c.to}.`, c.from);
        continue;
      }
      const range = this.range(c.from, c.to, `Vùng nội dung "${c.field}"`);
      if (!range) continue;
      const table = range.siblings.slice(range.from, range.to + 1).find((item) => item.type !== "p");
      if (table) this.error(`Vùng nội dung "${c.field}" chứa bảng ${table.id}. Hãy tách vùng ra và gán nhãn riêng cho bảng: dòng lặp thì dùng repeats, bảng không cần nữa thì dùng remove.`, table.id);
      this.spans.push({ kind: "content", field: c.field, range });
    }
    for (const r of this.labels.repeats) {
      const range = this.range(r.region_from, r.region_to, `Vùng lặp "${r.name}"`);
      const example = this.range(r.example_from, r.example_to, `Bản mẫu của "${r.name}"`);
      if (!range || !example) continue;
      if (range.siblings !== example.siblings || example.from < range.from || example.to > range.to) {
        this.error(`Phần lặp "${r.name}": bản mẫu ${r.example_from}–${r.example_to} phải nằm trong vùng ${r.region_from}–${r.region_to}.`, r.example_from);
        continue;
      }
      // Empty lines between instances belong to the example, so new documents keep their spacing.
      while (example.to < range.to && isBlank(range.siblings[example.to + 1]!)) example.to++;
      this.spans.push({ kind: "repeat", range, example, label: r });
    }
    for (const r of this.labels.remove) {
      const range = this.range(r.from, r.to, "Phần bỏ đi");
      if (range) this.spans.push({ kind: "remove", range });
    }
  }

  readBlocks(): void {
    for (const block of this.labels.blocks) {
      const entry = this.entries.get(block.id);
      if (!entry) {
        this.error(`Không có mã ${block.id} trong file mẫu.`, block.id);
        continue;
      }
      if (entry.item.type === "table" || entry.item.type === "row") {
        this.error(`${block.id} là ${entry.item.type === "table" ? "bảng" : "dòng"}. Hãy gán nhãn cho từng ô.`, block.id);
        continue;
      }
      const segments = parseTags(block.text);
      const unknown = segments.filter(isField).filter((s) => !this.out.fields.has(s.field));
      for (const s of unknown) this.error(`Trường "${s.field}" ở ${block.id} chưa được khai báo trong fields.`, block.id);
      if (unknown.length) continue;
      if (!segments.some(isField)) {
        if (clean(block.text) !== clean(plain(entry.item))) this.warn(`Nhãn ở ${block.id} không có trường nào nên được bỏ qua.`, block.id);
        continue;
      }
      if (segments.some((s, i) => i > 0 && isField(s) && isField(segments[i - 1]!))) {
        this.error(`${block.id}: hai trường đứng sát nhau, không có chữ ngăn cách nên không tách được. Hãy gộp thành một trường.`, block.id);
        continue;
      }
      this.blockLabels.set(block.id, segments);
    }
  }

  use(type: FieldType, scope: string[], field: string, segment?: FieldSegment, value?: string): void {
    const list = this.uses.get(field) ?? [];
    // Project-wide fields always sit at the top level, even when they occur inside a repeat.
    list.push({ type, scope: this.out.fields.get(field)?.everywhere ? [] : scope, ...(segment ? { segment } : {}), ...(value === undefined ? {} : { value }) });
    this.uses.set(field, list);
  }

  /** Builds patterns for sibling items from `from` to `to`. */
  sequence(siblings: readonly Item[], scope: string[], from = 0, to = siblings.length - 1): Pattern[] {
    const out: Pattern[] = [];
    for (let i = from; i <= to; i++) {
      const item = siblings[i]!;
      if (this.out.ignored.has(item.id)) continue;
      const span = this.spanAt(siblings, i);
      if (span) {
        this.opened.add(span);
        if (span.range.to > to) this.error(`Vùng ${item.id}–${siblings[span.range.to]!.id} chồng lên một vùng khác.`, item.id);
        const pattern = this.openSpan(span, scope);
        if (pattern) out.push(pattern);
        i = Math.min(span.range.to, to);
        continue;
      }
      if (item.type === "p") {
        const pattern = this.paragraph(item, this.takeLabel(item.id), scope, { siblings, from: i, to: i });
        if (pattern) out.push(pattern);
      } else if (item.type === "table") out.push({ op: "table", item, rows: this.sequence(item.rows, scope) });
      else if (!isBlank(item) || item.cells.some((cell) => this.hasLabel(cell))) out.push({ op: "row", item, cells: item.cells.map((cell) => this.cell(cell, scope)) });
    }
    return out;
  }

  spanAt(siblings: readonly Item[], index: number): Span | undefined {
    const order = { repeat: 0, content: 1, remove: 2 };
    // When two areas start at the same item, the wider one encloses the other.
    return this.spans.filter((s) => !this.opened.has(s) && s.range.siblings === siblings && s.range.from === index).sort((a, b) => b.range.to - a.range.to || order[a.kind] - order[b.kind])[0];
  }

  openSpan(span: Span, scope: string[]): Pattern | undefined {
    const { siblings, from, to } = span.range;
    const id = siblings[from]!.id;
    if (span.kind === "remove") {
      this.out.removed.push(span.range);
      return { op: "content", id, allow: allowed(span.range) };
    }
    if (span.kind === "content") {
      this.use("content", scope, span.field);
      this.out.contents.push({ field: span.field, range: span.range });
      const image = siblings.slice(from, to + 1).find((item) => item.type === "p" && item.fixed);
      if (image) this.warn(`${plain(image)} ở ${image.id} nằm trong vùng nội dung "${span.field}" nên sẽ bị bỏ khỏi template.`, image.id);
      return { op: "content", id, field: span.field, allow: allowed(span.range) };
    }
    const { example, label } = span;
    const repeat: RepeatInfo = { name: label.name, label: label.label, scope, region: span.range, example };
    this.out.repeats.push(repeat);
    // Irregular instances the agent marked for removal are not used for matching.
    for (const s of this.spans) {
      const inside = s.kind === "remove" && s.range.siblings === siblings && s.range.from >= from && s.range.to <= to;
      if (!inside || (s.range.to >= example.from && s.range.from <= example.to)) continue;
      this.opened.add(s);
      for (let k = s.range.from; k <= s.range.to; k++) this.out.ignored.add(siblings[k]!.id);
    }
    const body = this.sequence(siblings, [...scope, label.name], example.from, example.to);
    if (body.length === 0) {
      this.error(`Phần lặp "${label.name}": bản mẫu không có nội dung.`, id);
      return undefined;
    }
    return { op: "repeat", repeat, body };
  }

  cell(cell: Cell, scope: string[]): Pattern[] {
    const label = this.takeLabel(cell.id);
    if (!label) return this.sequence(cell.items, scope);
    if (this.outline.kind === "xlsx") return this.compact(this.paragraph(cell.items[0] as Paragraph, label, scope));

    const range: Range = { siblings: cell.items, from: 0, to: cell.items.length - 1 };
    const filled = cell.items.filter((item) => !isBlank(item));
    const only = onlyField(label);
    if (only && filled.length === 1 && filled[0]!.type === "p" && filled[0]!.fixed) return this.compact(this.paragraph(filled[0]!, label, scope));
    if (only && filled.some((item) => item.type === "table")) {
      this.error(`Ô ${cell.id} chứa một bảng con. Hãy gán nhãn cho từng ô của bảng con.`, cell.id);
      return [];
    }
    // When a cell has several paragraphs or bullets, new documents may use them as well.
    if (only && !this.out.fields.get(only.field)!.everywhere && (filled.length > 1 || (filled[0]?.type === "p" && filled[0].list))) {
      this.use("content", scope, only.field, only, filled.map(plain).join("\n"));
      this.out.contents.push({ field: only.field, range });
      return [{ op: "content", id: cell.id, field: only.field, allow: allowed(range) }];
    }
    const target = filled[0] ?? cell.items.find((item) => item.type === "p");
    if (filled.length > 1 || target?.type !== "p") {
      this.error(`Ô ${cell.id} có ${filled.length} đoạn. Hãy gán nhãn riêng cho từng đoạn (${cell.items.map((i) => i.id).join(", ")}), hoặc để cả ô là một trường.`, cell.id);
      return [];
    }
    return this.compact(this.paragraph(target, label, scope));
  }

  paragraph(item: Paragraph, label: Segment[] | undefined, scope: string[], range?: Range): Pattern | undefined {
    if (item.fixed) {
      const only = label && onlyField(label);
      if (label && (!only || item.fixed !== "image")) this.error(`${item.id} là ${plain(item)}, không điền chữ vào được.`, item.id);
      else if (only) {
        this.use("image", scope, only.field);
        this.out.segments.set(item.id, label);
        return { op: "para", item, segments: label, mayBeEmpty: true };
      }
      return { op: "para", item, segments: [] };
    }
    if (!label) {
      if (isBlank(item)) return undefined;
      const segments = replaceEverywhere(item.text, this.everywhere);
      return this.keep(item, segments, scope);
    }
    const only = onlyField(label);
    // Long prose outside repeats: a new document may need more paragraphs than the sample.
    if (only && range && scope.length === 0 && !item.heading && this.outline.kind === "docx" && clean(item.text).length > PROSE_LENGTH && !this.out.fields.get(only.field)!.everywhere) {
      this.use("content", scope, only.field, only, clean(item.text));
      this.out.contents.push({ field: only.field, range });
      return { op: "content", id: item.id, field: only.field, allow: allowed(range) };
    }
    const segments = label.flatMap((s) => (isField(s) ? [{ ...s }] : replaceEverywhere(s, this.everywhere)));
    return this.keep(item, segments, scope);
  }

  /** Records a paragraph that stays in the template, possibly with fields. */
  keep(item: Paragraph, segments: Segment[], scope: string[]): Pattern {
    const values = matchSegments(segments, item.text);
    if (!values) this.error(`${item.id}: "${shorten(show(segments))}" không khớp với nội dung gốc "${shorten(clean(item.text))}". Hãy chép lại nguyên văn nội dung gốc rồi chỉ thay phần cần điền.`, item.id);
    for (const { segment, value } of values ?? []) {
      const { everywhere } = this.out.fields.get(segment.field)!;
      if (everywhere && isUpper(value) && !isUpper(everywhere)) segment.upper = true;
      this.use("text", scope, segment.field, segment, value);
    }
    this.out.segments.set(item.id, segments);
    if (scope.length === 0) this.unique.add(item.id);
    return { op: "para", item, segments, ...(onlyField(segments) ? { mayBeEmpty: true } : {}) };
  }

  compact(pattern: Pattern | undefined): Pattern[] {
    return pattern ? [pattern] : [];
  }

  hasLabel(cell: Cell): boolean {
    return this.blockLabels.has(cell.id) || cell.items.some((item) => this.blockLabels.has(item.id));
  }

  takeLabel(id: string): Segment[] | undefined {
    const label = this.blockLabels.get(id);
    if (label) this.usedBlocks.add(id);
    return label;
  }

  reportUnused(): void {
    for (const span of this.spans) {
      if (this.opened.has(span) || span.kind === "remove") continue;
      const first = span.range.siblings[span.range.from]!.id;
      const name = span.kind === "repeat" ? `Phần lặp "${span.label.name}"` : `Vùng nội dung "${span.field}"`;
      this.error(`${name} (từ ${first}) nằm ngoài bản mẫu của một phần lặp khác, hoặc nằm trong vùng đã bỏ. Trong phần lặp, chỉ gán nhãn bên trong bản mẫu.`, first);
    }
    const unused = [...this.blockLabels.keys()].filter((id) => !this.usedBlocks.has(id));
    if (unused.length) this.warn(`Bỏ qua nhãn ở ${unused.slice(0, 8).join(", ")}${unused.length > 8 ? "…" : ""} vì nằm ngoài bản mẫu của phần lặp hoặc trong vùng đã gán.`);
  }

  /** Settles the type and scope of every field once all of its uses are known. */
  settleFields(): void {
    for (const field of this.out.fields.values()) {
      const uses = this.uses.get(field.name);
      if (!uses) {
        // Does not get in the way of matching, so further problems can be found in the same round.
        this.out.issues.push({
          level: "error",
          message: field.everywhere ? `Không tìm thấy chuỗi "${field.everywhere}" của trường "${field.name}" trong phần giữ lại của file mẫu.` : `Trường "${field.name}" đã khai báo nhưng không dùng ở đâu.`,
        });
        continue;
      }
      const types = new Set(uses.map((u) => u.type));
      if (types.has("image") && types.size > 1) this.error(`Trường "${field.name}" vừa dùng cho hình vừa dùng cho chữ. Hãy tách thành hai trường.`);
      // Standing alone in one place and inside a sentence in another: it can only be a short string.
      field.type = types.has("text") ? "text" : types.has("content") ? "content" : "image";
      field.scope = uses.map((u) => u.scope).reduce(commonPrefix);
      this.markUpperCase(uses);
    }
    this.out.contents = this.out.contents.filter((c) => this.out.fields.get(c.field)?.type === "content");
    for (const [id, patterns] of this.out.parts) this.out.parts.set(id, this.settlePatterns(patterns));
    for (const repeat of this.out.repeats) {
      if (![...this.out.fields.values()].some((field) => field.scope.includes(repeat.name))) this.error(`Phần lặp "${repeat.name}" không có trường nào bên trong nên mọi lần lặp sẽ giống hệt nhau. Hãy gán nhãn cho nội dung của bản mẫu.`, repeat.example.siblings[repeat.example.from]!.id);
    }
  }

  /** Same name in ALL CAPS on the cover page: remember the case instead of reporting two values. */
  markUpperCase(uses: { segment?: FieldSegment; value?: string }[]): void {
    const normal = uses.find((u) => u.value && !isUpper(u.value));
    if (!normal) return;
    for (const u of uses) if (u.segment && u.value && isUpper(u.value) && sameIgnoringCase(u.value, normal.value!)) u.segment.upper = true;
  }

  settlePatterns(patterns: Pattern[]): Pattern[] {
    return patterns.map((pattern): Pattern => {
      if (pattern.op === "table") return { ...pattern, rows: this.settlePatterns(pattern.rows) };
      if (pattern.op === "row") return { ...pattern, cells: pattern.cells.map((cell) => this.settlePatterns(cell)) };
      if (pattern.op === "repeat") return { ...pattern, body: this.settlePatterns(pattern.body) };
      if (pattern.op !== "content" || pattern.field === undefined || this.out.fields.get(pattern.field)?.type !== "text") return pattern;
      const item = this.singleParagraph(pattern.id);
      if (!item) {
        this.error(`Trường "${pattern.field}" vừa nằm trong câu ở chỗ khác vừa là vùng nhiều đoạn ở ${pattern.id}. Hãy tách thành hai trường.`, pattern.id);
        return pattern;
      }
      const upper = this.uses.get(pattern.field)?.some((u) => u.segment?.upper && u.value === clean(item.text));
      const segments: Segment[] = [{ field: pattern.field, ...(upper ? { upper } : {}) }];
      this.out.segments.set(item.id, segments);
      return { op: "para", item, segments, mayBeEmpty: true };
    });
  }

  singleParagraph(id: string): Paragraph | undefined {
    const item = this.entries.get(id)?.item;
    if (item?.type === "p") return item;
    if (item?.type !== "cell") return undefined;
    const filled = item.items.filter((i) => !isBlank(i));
    const only = filled.length === 0 ? item.items[0] : filled[0];
    return filled.length <= 1 && only?.type === "p" ? only : undefined;
  }
}

function allowed(range: Range): Allow {
  const allow: Allow = { headings: new Set(), texts: new Set() };
  for (const item of range.siblings.slice(range.from, range.to + 1)) {
    if (item.type !== "p") continue;
    if (item.heading) allow.headings.add(item.heading);
    allow.texts.add(clean(item.text));
  }
  return allow;
}

function commonPrefix(a: string[], b: string[]): string[] {
  let n = 0;
  while (n < a.length && n < b.length && a[n] === b[n]) n++;
  return a.slice(0, n);
}
