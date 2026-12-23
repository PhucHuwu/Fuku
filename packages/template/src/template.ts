import type { Compiled, FieldInfo, Range } from "./compile.ts";
import type { Item } from "./model.ts";
import type { Delimiters } from "./tags.ts";

/** Describes a template file: which fields it has and what goes into each of them. */
export interface Manifest {
  version: 1;
  kind: "docx" | "xlsx";
  delimiters: Delimiters;
  fields: FieldInfo[];
  repeats: RepeatSpec[];
}

export interface RepeatSpec {
  name: string;
  label: string;
  /** Enclosing repeats, outermost first. */
  scope: string[];
  /** Numbered lists that belong to this repeat: each instance starts again from 1. */
  ownLists?: string[];
}

export interface Template {
  file: Uint8Array;
  manifest: Manifest;
}

export function describe(compiled: Compiled, kind: Manifest["kind"], delimiters: Delimiters): Manifest {
  return {
    version: 1,
    kind,
    delimiters,
    fields: [...compiled.fields.values()],
    repeats: compiled.repeats.map(({ name, label, scope }) => ({ name, label, scope })),
  };
}

export function itemsOf(range: Range): readonly Item[] {
  return range.siblings.slice(range.from, range.to + 1);
}
