import type { ContentBlock } from "./match.ts";

// Tag syntax inside templates. People see and edit these tags when they open a template in Word or Excel:
//   «ten_du_an»              a single value
//   «ten_du_an:hoa»          the same value in ALL CAPS
//   «mo_ta» «mo_ta:gach»     sample paragraphs of a content area: plain, bulleted, numbered...
//   «#use_case» «/use_case»  start and end of a repeat

export type Delimiters = [start: string, end: string];

const CHOICES: Delimiters[] = [["«", "»"], ["⟦", "⟧"], ["{{", "}}"]];

/** Picks a pair of delimiters the sample does not use. */
export function pickDelimiters(text: string): Delimiters | undefined {
  return CHOICES.find(([start, end]) => !text.includes(start) && !text.includes(end));
}

export interface Tag {
  kind: "open" | "close" | "field";
  name: string;
  variant?: string;
  /** Position in the string. */
  start: number;
  end: number;
}

export function writeTag([start, end]: Delimiters, kind: Tag["kind"], name: string, variant?: string): string {
  return `${start}${{ open: "#", close: "/", field: "" }[kind]}${name}${variant ? `:${variant}` : ""}${end}`;
}

export function readTags(delimiters: Delimiters, text: string): Tag[] {
  const [start, end] = delimiters.map((d) => d.replace(/[{}]/g, "\\$&"));
  const pattern = new RegExp(`${start}\\s*([#/]?)\\s*([a-z][a-z0-9_]*)(?::([a-z0-9]+))?\\s*${end}`, "g");
  return [...text.matchAll(pattern)].map((match) => ({
    kind: match[1] === "#" ? "open" : match[1] === "/" ? "close" : "field",
    name: match[2]!,
    ...(match[3] ? { variant: match[3] } : {}),
    start: match.index,
    end: match.index + match[0].length,
  }));
}

/** The whole string is exactly one tag. */
export function onlyTag(delimiters: Delimiters, text: string): Tag | undefined {
  const tags = readTags(delimiters, text);
  return tags.length === 1 && text.slice(0, tags[0]!.start).trim() === "" && text.slice(tags[0]!.end).trim() === "" ? tags[0] : undefined;
}

export const UPPER = "hoa";

/** Look of a paragraph in a content area: "" is plain, then "dam", "gach", "gach2", "so", "so2"... */
export function variantOf(block: Pick<ContentBlock, "kind" | "level">): string {
  if (block.kind === "text") return "";
  if (block.kind === "title") return "dam";
  return `${block.kind === "bullet" ? "gach" : "so"}${block.level ? block.level + 1 : ""}`;
}

/** The closest look the template offers when new content uses one the sample does not have. */
export function nearestVariant(block: Pick<ContentBlock, "kind" | "level">, available: readonly string[]): string {
  const wanted = variantOf(block);
  if (available.includes(wanted)) return wanted;
  const family = (variant: string): string => variant.replace(/\d+$/, "");
  const level = (variant: string): number => Number(/\d+$/.exec(variant)?.[0] ?? 1);
  const same = available.filter((v) => family(v) === family(wanted)).sort((a, b) => Math.abs(level(a) - level(wanted)) - Math.abs(level(b) - level(wanted)));
  return same[0] ?? (available.includes("") ? "" : available[0]!);
}

/** The variant shows bullets or numbers by itself. */
export function isListVariant(variant: string): boolean {
  return /^(gach|so)\d*$/.test(variant);
}
