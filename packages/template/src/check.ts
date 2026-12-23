import { compile, type Compiled } from "./compile.ts";
import { buildTemplate, readOutline, render } from "./format.ts";
import type { Issue, Labels } from "./labels.ts";
import { match, type Data } from "./match.ts";
import { clean, isBlank, loose, plain, shorten, walk, type Item, type Outline, type Paragraph, type Row } from "./model.ts";
import { Package } from "./ooxml/package.ts";
import { isField, onlyField, show } from "./segments.ts";
import { itemsOf, type Template } from "./template.ts";

export interface CheckResult {
  outline: Outline;
  issues: Issue[];
  /** Number of instances found for each repeat. */
  counts: Record<string, number>;
  /** Fixed text that will appear in every new document. People should look it over once. */
  kept: { id: string; text: string }[];
  /** Only present when there are no errors. */
  template?: Template;
  /** Content extracted from the sample. */
  data?: Data;
  /** The template filled with the sample's own content. Should look like the sample. */
  refilled?: Uint8Array;
}

/**
 * Builds a template from a sample and proves that it works: the sample's own content is extracted,
 * filled back in and compared with the original, and the template is searched for leftovers of the old project.
 */
export function checkLabels(sample: Uint8Array, labels: Labels): CheckResult {
  const outline = readOutline(sample);
  const compiled = compile(outline, labels);
  const result: CheckResult = { outline, issues: [...compiled.issues], counts: {}, kept: keptText(outline, compiled) };
  if (!compiled.usable) return result;

  const matched = match(outline, compiled);
  result.issues.push(...matched.issues);
  result.counts = Object.fromEntries(matched.counts);
  if (hasErrors(result)) return result;

  const template = buildTemplate(sample, outline.kind, compiled);
  const refilled = render(template, matched.data);
  result.issues.push(...compare(outline, readOutline(refilled), compiled), ...findLeaks(template, compiled, matched.data), ...findSuspects(result.kept));
  if (hasErrors(result)) return result;
  return { ...result, template, data: matched.data, refilled };
}

export function hasErrors({ issues }: { issues: readonly Issue[] }): boolean {
  return issues.some((issue) => issue.level === "error");
}

/** Fixed text that stays in the template, in document order. */
function keptText(outline: Outline, compiled: Compiled): CheckResult["kept"] {
  const kept: CheckResult["kept"] = [];
  for (const part of outline.parts)
    for (const item of walk(part.items)) {
      if (item.type !== "p") continue;
      if (item.fixed === "image" && !compiled.segments.has(item.id) && isKept(item, part.items, compiled)) kept.push({ id: item.id, text: plain(item) });
      const segments = compiled.segments.get(item.id);
      if (segments?.some((s) => !isField(s) && /[\p{L}\p{N}]/u.test(s))) kept.push({ id: item.id, text: show(segments) });
    }
  return kept;
}

function isKept(item: Item, items: readonly Item[], compiled: Compiled): boolean {
  if (!items.includes(item)) return false;
  const index = items.indexOf(item);
  const inside = ({ siblings, from, to }: { siblings: readonly Item[]; from: number; to: number }): boolean => siblings === items && index >= from && index <= to;
  if (compiled.removed.some(inside) || compiled.contents.some((c) => inside(c.range))) return false;
  return compiled.repeats.every((r) => !inside(r.region) || inside(r.example));
}

interface Line {
  id: string;
  key: string;
  text: string;
  look: string;
  /** Rows only: all filled cells are bold, or none of them. */
  weight?: "bold" | "normal";
}

/** Compares the sample with the refilled template, line by line. */
function compare(before: Outline, after: Outline, compiled: Compiled): Issue[] {
  const dropped = new Set(compiled.ignored);
  for (const range of compiled.removed) for (const item of itemsOf(range)) dropped.add(item.id);
  // Pictures inside free-form content are not carried over.
  for (const { range } of compiled.contents) for (const item of itemsOf(range)) if (item.type === "p" && item.fixed) dropped.add(item.id);

  const expected = toLines(before, dropped, compiled);
  const actual = toLines(after, new Set(), undefined);
  const { missing, extra, pairs } = diff(expected, actual);
  const issues: Issue[] = [];
  const report = (lines: Line[], text: string): void => {
    for (const line of lines.slice(0, 8)) issues.push({ level: "error", id: line.id, message: `${text} "${shorten(line.text)}"${text.startsWith("Thiếu") ? ` (${line.id})` : ""}.` });
    if (lines.length > 8) issues.push({ level: "error", message: `${text} ${lines.length - 8} chỗ khác.` });
  };
  report(missing, "Thiếu so với bản gốc khi điền lại nội dung cũ:");
  report(extra, "Thừa so với bản gốc khi điền lại nội dung cũ:");
  const restyled = pairs.filter(([a, b]) => a.look !== b.look);
  for (const [a, b] of restyled.slice(0, 5)) issues.push({ level: "warning", id: a.id, message: `${a.id} "${shorten(a.text, 50)}" đổi kiểu trình bày từ "${a.look}" sang "${b.look}".` });
  // A pattern made of fields only matches any row, including a header row that was put into the region by mistake.
  for (const [a, b] of pairs.filter(([a, b]) => a.weight === "bold" && b.weight === "normal").slice(0, 5))
    issues.push({ level: "error", id: a.id, message: `Dòng ${a.id} "${shorten(a.text, 60)}" in đậm, khác với bản mẫu của phần lặp chứa nó. Nếu đây là dòng tiêu đề hay dòng nhóm, hãy đưa nó ra ngoài vùng lặp. Nếu chỉ là một lần lặp được tô đậm, hãy dùng remove cho riêng dòng này.` });
  return issues;
}

function toLines(outline: Outline, dropped: ReadonlySet<string>, compiled: Compiled | undefined): Line[] {
  const lines: Line[] = [];
  const add = (items: readonly Item[], where: string): void => {
    for (const item of items) {
      if (dropped.has(item.id) || isBlank(item)) continue;
      if (item.type === "table") {
        add(item.rows, where);
        continue;
      }
      const field = compiled && item.type === "p" && item.fixed === "image" ? onlyField(compiled.segments.get(item.id) ?? []) : undefined;
      const text = field ? `[Chèn hình: ${compiled!.fields.get(field.field)!.label}]` : plain(item).replace(/\n+/g, " ⏎ ");
      const weight = item.type === "row" ? weightOf(item) : undefined;
      lines.push({ id: item.id, key: `${where} ${loose(text)}`, text, look: item.type === "p" ? item.look : "", ...(weight ? { weight } : {}) });
    }
  };
  // Text boxes are renumbered when a repeat copies them, so they only share a prefix.
  for (const part of outline.parts) add(part.items, part.id.startsWith("x") ? "x" : part.id);
  return lines;
}

function weightOf(row: Row): Line["weight"] {
  const filled = [...walk(row.cells)].filter((item) => item.type === "p" && !item.fixed && !isBlank(item)) as Paragraph[];
  if (filled.length === 0) return undefined;
  if (filled.every((item) => item.bold)) return "bold";
  return filled.some((item) => item.bold) ? undefined : "normal";
}

/** Longest common subsequence, after trimming what is equal at both ends. */
function diff(a: Line[], b: Line[]): { missing: Line[]; extra: Line[]; pairs: [Line, Line][] } {
  const pairs: [Line, Line][] = [];
  let start = 0;
  while (start < a.length && start < b.length && a[start]!.key === b[start]!.key) pairs.push([a[start]!, b[start++]!]);
  let endA = a.length;
  let endB = b.length;
  while (endA > start && endB > start && a[endA - 1]!.key === b[endB - 1]!.key) pairs.push([a[--endA]!, b[--endB]!]);
  const left = a.slice(start, endA);
  const right = b.slice(start, endB);
  const width = right.length + 1;
  const table = new Uint32Array((left.length + 1) * width);
  for (let i = left.length - 1; i >= 0; i--)
    for (let j = right.length - 1; j >= 0; j--) table[i * width + j] = left[i]!.key === right[j]!.key ? table[(i + 1) * width + j + 1]! + 1 : Math.max(table[(i + 1) * width + j]!, table[i * width + j + 1]!);
  const missing: Line[] = [];
  const extra: Line[] = [];
  let i = 0;
  let j = 0;
  while (i < left.length || j < right.length) {
    if (i < left.length && j < right.length && left[i]!.key === right[j]!.key) pairs.push([left[i++]!, right[j++]!]);
    else if (j >= right.length || (i < left.length && table[(i + 1) * width + j]! >= table[i * width + j + 1]!)) missing.push(left[i++]!);
    else extra.push(right[j++]!);
  }
  return { missing, extra, pairs };
}

/** Searches every part of the template, including hidden ones, for content of the old project. */
function findLeaks(template: Template, compiled: Compiled, data: Data): Issue[] {
  const pkg = Package.open(template.file);
  const texts = pkg.xmlNames().map((name) => ({ name, text: searchable(pkg.text(name)) }));
  const issues: Issue[] = [];
  const search = (value: string, level: Issue["level"], what: string): void => {
    const needle = clean(value).toLocaleLowerCase("vi").replace(/\s+/g, " ");
    const found = texts.find(({ text }) => containsWord(text, needle));
    if (found) issues.push({ level, message: `Template còn sót ${what} "${shorten(value, 60)}" (trong ${found.name}).` });
  };
  for (const field of compiled.fields.values()) if (field.everywhere) search(field.everywhere, "error", `thông tin của dự án cũ`);
  const values = new Set<string>();
  const collect = (entry: Data): void => {
    for (const [name, value] of Object.entries(entry)) {
      if (compiled.fields.get(name)?.everywhere) continue;
      if (typeof value === "string") values.add(value);
      else for (const part of value) "text" in part && "kind" in part ? values.add(String(part.text)) : collect(part as Data);
    }
  };
  collect(data);
  // Short values such as "Cao" or "Email" are often part of the fixed text for good reasons.
  for (const value of values) if (clean(value).length >= 20) search(value, "warning", "nội dung cũ");
  return issues;
}

function searchable(xml: string): string {
  const text = xml
    .replace(/<\/(?:\w+:)?(?:p|si|c|row|Relationship)>/g, "\n")
    // Attribute values can hold old content too, such as alternative text of pictures or link targets.
    .replace(/<[^>]*>/g, (tag) => (/\s(?:descr|title|Target|tooltip|name)="/.test(tag) ? ` ${[...tag.matchAll(/\s(?:descr|title|Target|tooltip|name)="([^"]*)"/g)].map((m) => m[1]).join(" ")} ` : ""))
    .replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&amp;/g, "&");
  return text.normalize("NFC").toLocaleLowerCase("vi").replace(/\s+/g, " ");
}

function containsWord(text: string, needle: string): boolean {
  if (!needle) return false;
  for (let at = text.indexOf(needle); at >= 0; at = text.indexOf(needle, at + 1)) if (!/[\p{L}\p{N}]/u.test(text[at - 1] ?? "") && !/[\p{L}\p{N}]/u.test(text[at + needle.length] ?? "")) return true;
  return false;
}

const SUSPECTS: [RegExp, string][] = [
  [/\b\d{1,2}[/.-]\d{1,2}[/.-](?:\d{4}|\d{2})\b|\b\d{4}-\d{2}-\d{2}\b|tháng\s+\d{1,2}(?:\s*[/,]?\s*(?:năm\s*)?\d{4})/iu, "ngày tháng"],
  [/[\w.+-]+@[\w-]+\.[\w.]+/u, "email"],
  [/(?:https?:\/\/|www\.)\S+/iu, "địa chỉ web"],
  [/(?<!\d)(?:\+84|0)(?:[\s.-]?\d){8,10}(?!\d)/u, "số điện thoại"],
];

/** Fixed text that looks like data of one project. */
function findSuspects(kept: CheckResult["kept"]): Issue[] {
  return kept.flatMap(({ id, text }) => {
    const what = SUSPECTS.filter(([pattern]) => pattern.test(text)).map(([, name]) => name);
    return what.length ? [{ level: "warning" as const, id, message: `${id} có ${what.join(", ")} nhưng đang được giữ nguyên cho mọi tài liệu mới: "${shorten(text)}".` }] : [];
  });
}
