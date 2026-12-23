import { clean, cleanWithMap } from "./model.ts";

/** A piece of a paragraph: fixed text or a field to fill in. */
export type Segment = string | FieldSegment;

export interface FieldSegment {
  field: string;
  /** This occurrence is written in ALL CAPS, e.g. the project name on the cover page. */
  upper?: boolean;
}

export interface SegmentValue {
  segment: FieldSegment;
  value: string;
  /** Position in the original paragraph, before clean-up. */
  start: number;
  end: number;
}

/** Splits "Dự án: {{ten_du_an}}" into text and field pieces. */
export function parseTags(text: string): Segment[] {
  const out: Segment[] = [];
  let last = 0;
  for (const match of text.matchAll(/\{\{\s*([a-z][a-z0-9_]*)\s*\}\}/g)) {
    if (match.index > last) out.push(text.slice(last, match.index));
    out.push({ field: match[1]! });
    last = match.index + match[0].length;
  }
  if (last < text.length) out.push(text.slice(last));
  // Leading and trailing whitespace carries no meaning.
  return out.filter((s, i) => typeof s !== "string" || s.trim() !== "" || (i > 0 && i < out.length - 1));
}

export function isField(segment: Segment): segment is FieldSegment {
  return typeof segment !== "string";
}

/** Returns the field when the paragraph consists of exactly one field. */
export function onlyField(segments: readonly Segment[]): FieldSegment | undefined {
  const [first] = segments;
  return segments.length === 1 && first !== undefined && isField(first) ? first : undefined;
}

export function show(segments: readonly Segment[]): string {
  return clean(segments.map((s) => (isField(s) ? `{{${s.field}}}` : s)).join(""));
}

const compiled = new WeakMap<readonly Segment[], RegExp>();

/** Matches a paragraph against its pattern and extracts field values. Ignores case and trailing punctuation. */
export function matchSegments(segments: readonly Segment[], raw: string): SegmentValue[] | undefined {
  let pattern = compiled.get(segments);
  if (!pattern) compiled.set(segments, (pattern = toRegExp(segments)));
  const target = cleanWithMap(raw);
  const found = pattern.exec(target.text);
  if (!found) return undefined;
  const fields = segments.filter(isField);
  return fields.map((segment, i) => {
    let [start, end] = found.indices![i + 1]!;
    // A field at the end must include its punctuation, which the expression would otherwise drop.
    if (i === fields.length - 1 && isField(segments.at(-1)!)) end = target.text.length;
    while (start < end && /\s/.test(target.text[start]!)) start++;
    while (end > start && /\s/.test(target.text[end - 1]!)) end--;
    const rawStart = start < end ? target.start[start]! : start > 0 ? target.end[start - 1]! : 0;
    return { segment, value: target.text.slice(start, end), start: rawStart, end: start < end ? target.end[end - 1]! : rawStart };
  });
}

function toRegExp(segments: readonly Segment[]): RegExp {
  const source = segments
    .map((segment, i) => {
      if (isField(segment)) return "([\\s\\S]*?)";
      const words = clean(segment).split(/\s+/).filter(Boolean).map(escape).join("\\s+");
      return `${i > 0 ? "\\s*" : ""}${words}${i < segments.length - 1 ? "\\s*" : ""}`;
    })
    .join("");
  return new RegExp(`^${source}[\\s:.;,]*$`, "iud");
}

function escape(text: string): string {
  return text.replace(/[\\^$.*+?()[\]{}|/]/g, "\\$&");
}

/** All upper case, with at least two letters. */
export function isUpper(text: string): boolean {
  const letters = text.replace(/[^\p{L}]/gu, "");
  return letters.length > 1 && text === text.toLocaleUpperCase("vi") && text !== text.toLocaleLowerCase("vi");
}

export function sameIgnoringCase(a: string, b: string): boolean {
  return clean(a).toLocaleLowerCase("vi") === clean(b).toLocaleLowerCase("vi");
}

/** Finds project-wide strings inside fixed text and turns them into fields. */
export function replaceEverywhere(text: string, fields: readonly { name: string; everywhere: string }[]): Segment[] {
  let parts: Segment[] = [text.normalize("NFC")];
  // Longest first, so that "Bệnh viện An Tâm" is not cut by "An Tâm".
  for (const field of [...fields].sort((a, b) => b.everywhere.length - a.everywhere.length)) {
    const words = clean(field.everywhere).split(/\s+/).map(escape).join("\\s+");
    // Never cut inside a word: the code "HT" must not match "HTTP".
    const pattern = new RegExp(`(?<![\\p{L}\\p{N}])${words}(?![\\p{L}\\p{N}])`, "giu");
    parts = parts.flatMap((part): Segment[] => {
      if (isField(part)) return [part];
      const out: Segment[] = [];
      let last = 0;
      for (const match of part.matchAll(pattern)) {
        out.push(part.slice(last, match.index));
        const upper = isUpper(match[0]) && !isUpper(field.everywhere);
        out.push({ field: field.name, ...(upper ? { upper } : {}) });
        last = match.index + match[0].length;
      }
      out.push(part.slice(last));
      return out;
    });
  }
  return parts.filter((part) => part !== "");
}
