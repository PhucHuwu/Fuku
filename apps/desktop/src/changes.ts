// What is different between two versions of a document. Both are put together into one, in which everything that is gone
// and everything that is new is marked. So it can be shown like the document itself.
import { diffArrays } from "diff";
import type { Mark, Node } from "prosemirror-model";
import { schema, sourceOf, type Change, type Source, type Sources } from "./doc/schema";
import { read, write, type Language } from "./doc/text";

const { nodes, marks } = schema;

/** A part of the newer version that is different. Or the one before which something is gone. */
export type Place = {
  unit: number;
  /** Its first line in the text, from 1. */
  line: number;
  gone: boolean;
  /** Its longest words, by which it can be found where nobody knows the lines. */
  words: string;
};

export type Comparison = {
  /** Both versions in one. */
  doc: Node;
  /** How many places are different. Each of them can be taken back without the others. */
  units: number;
  /** Whether nothing at all is different, also nothing that cannot be seen here. */
  same: boolean;
  places: Place[];
  /** The text of the newer version without some of what is different. */
  without: (units: ReadonlySet<number>) => string;
};

/** What tells parts of a kind from each other, besides the words in them. Nobody sees how something is called for references. */
const SEEN: Record<string, string[]> = {
  heading: ["level", "star"],
  bullets: ["style"],
  numbers: ["start", "style"],
  frame: ["look"],
  figure: ["kind", "text"],
  diagram: ["kind", "text"],
  other: ["source"],
  unseen: ["source"],
  row: ["group"],
  cell: ["colspan", "rowspan"],
  head: ["colspan", "rowspan"],
  fact: ["key"],
  cite: ["path", "first", "last"],
  image: ["path"],
  sign: ["source"],
  unseen_sign: ["source"],
};

const isHidden = (node: Node) => node.type === nodes.unseen || node.type === nodes.unseen_sign;
const isBlank = (node: Node) => node.type === nodes.soft_break || (node.isText && !node.text!.trim());

const attrsOf = (node: Node) => (SEEN[node.type.name] ?? []).map((name) => String(node.attrs[name]).replace(/\s+/g, " ").trim()).join("\u0001");

/** How words look. Where a link leads to is nowhere to be seen. */
const looks = (own: readonly Mark[]) =>
  own
    .filter(({ type }) => type !== marks.link)
    .map(({ type, attrs }) => type.name + (attrs.open ?? ""))
    .join("\u0001");

const keys = new WeakMap<Node, string>();

/** Is the same for all parts that look the same, wherever they were read. */
function keyOf(node: Node): string {
  const known = keys.get(node);
  if (known !== undefined) return known;
  let inside: string;
  if (node.isText) inside = node.text!;
  else if (node.inlineContent) {
    let [text, look] = ["", ""];
    for (const child of node.children) {
      if (isHidden(child)) continue;
      const next = isBlank(child) ? look : looks(child.marks);
      if (next !== look) text += `\u0002${(look = next)}\u0003`;
      text += isBlank(child) ? " " : child.isText ? child.text : keyOf(child);
    }
    inside = text.replace(/\s+/g, " ").trim();
  } else
    inside = node.children
      .filter((child) => !isHidden(child))
      .map(keyOf)
      .join("\u0004");
  const key = `${node.type.name}\u0005${attrsOf(node)}\u0006${inside}\u0007`;
  keys.set(node, key);
  return key;
}

type Count = { size: number; words: Map<string, number> };
const counts = new WeakMap<Node, Count>();

/** The words in a part, and how often they are there. */
function countOf(node: Node): Count {
  const known = counts.get(node);
  if (known) return known;
  const count: Count = { size: 0, words: new Map() };
  const drawn = [nodes.diagram, nodes.figure, nodes.other, nodes.unseen].includes(node.type) ? ((node.attrs.text ?? node.attrs.source) as string) : "";
  for (const word of `${drawn} ${node.textBetween(0, node.content.size, " ")}`.split(/\s+/)) {
    if (!word) continue;
    count.size += word.length;
    count.words.set(word, (count.words.get(word) ?? 0) + 1);
  }
  counts.set(node, count);
  return count;
}

/** How many letters of the words of two parts are the same. */
function common(one: Node, other: Node): number {
  const [few, many] = [countOf(one).words, countOf(other).words].sort((one, other) => one.size - other.size) as [Count["words"], Count["words"]];
  let same = 0;
  for (const [word, times] of few) same += word.length * Math.min(times, many.get(word) ?? 0);
  return same;
}

/** How much two parts have in common, from 0 to 1. Too little for one that was changed counts as nothing. */
function likeness(one: Node, other: Node): number {
  if (one.type !== other.type) {
    // A table can get a name, or lose it.
    const [table, titled] = one.type === nodes.titled ? [other, one] : [one, other];
    return table.type === nodes.table && titled.type === nodes.titled ? likeness(table, titled.child(1)) : 0;
  }
  if (one.type === nodes.row && one.attrs.group !== other.attrs.group) return 0;
  const [size, other_size] = [countOf(one).size, countOf(other).size];
  const same = common(one, other);
  return same * 3 > Math.min(size, other_size) ? same / Math.max(1, size, other_size) : 0;
}

/** Comparing each part with each other one takes too long for more than this. */
const MOST_PAIRS = 20_000;
/** Milliseconds to look for what stayed the same. A long document that was written anew has nearly nothing. */
const LONGEST = 400;

/** Which of the removed parts became which of the added ones, in their order. */
function pairs(removed: Node[], added: Node[], alike = likeness): [number, number][] {
  if (removed.length * added.length > MOST_PAIRS) {
    return removed.slice(0, added.length).flatMap((node, at): [number, number][] => (alike(node, added[at]!) > 0 ? [[at, at]] : []));
  }
  const likes = removed.map((one) => added.map((other) => alike(one, other)));
  /** The best that is possible with the parts from here on. */
  const best = Array.from({ length: removed.length + 1 }, () => new Float64Array(added.length + 1));
  for (let row = removed.length - 1; row >= 0; row -= 1) {
    for (let column = added.length - 1; column >= 0; column -= 1) {
      best[row]![column] = Math.max(best[row + 1]![column]!, best[row]![column + 1]!, best[row + 1]![column + 1]! + likes[row]![column]!);
    }
  }
  const found: [number, number][] = [];
  for (let row = 0, column = 0; row < removed.length && column < added.length; ) {
    if (best[row]![column] === best[row + 1]![column]) row += 1;
    else if (best[row]![column] === best[row]![column + 1]) column += 1;
    else found.push([row++, column++]);
  }
  return found;
}

/** A column of numbers that only count the rows, by its place in a table that shows both versions. */
type Counted = { column: number; restarts: boolean };

type Work = {
  units: number;
  /** What a part of the newer version was before, by its number. */
  olds: Map<number, Node>;
  counted: Map<number, Counted>;
};

type Kind = Change["mark"];
const own = (node: Node, attrs: Record<string, unknown>, content: readonly Node[] = node.children) => node.type.create({ ...node.attrs, ...attrs }, content, node.marks);
const marked = (node: Node, mark: Kind, unit: number, content?: readonly Node[]) => own(node, { change: { mark, unit } }, content);

/** Goes through what stands in two versions, in its order. Gets what stayed, and what is gone or new between that. */
function align<T>(olds: T[], news: T[], key: (one: T, isOld: boolean) => string, same: (old: T, now: T) => void, other: (removed: T[], added: T[]) => void) {
  const [before, after] = [olds.map((one) => key(one, true)), news.map((one) => key(one, false))];
  const steps = diffArrays(before, after, { timeout: LONGEST });
  if (!steps) return other(olds, news);
  let [first, second] = [0, 0];
  for (let at = 0; at < steps.length; ) {
    if (!steps[at]!.added && !steps[at]!.removed) {
      for (let count = steps[at]!.count; count > 0; count -= 1) same(olds[first++]!, news[second++]!);
      at += 1;
      continue;
    }
    const [from, to] = [first, second];
    for (; steps[at]?.added || steps[at]?.removed; at += 1) {
      if (steps[at]!.added) second += steps[at]!.count;
      else first += steps[at]!.count;
    }
    other(olds.slice(from, first), news.slice(to, second));
  }
}

const remember = ({ olds }: Work, old: Node, now: Node) => void (typeof now.attrs.origin === "number" && olds.set(now.attrs.origin, old));

/** Parts below each other. `each` is for those that mean something without the others, such as the items of a list. */
function together(work: Work, olds: readonly Node[], news: readonly Node[], each: boolean): Node[] {
  const found: Node[] = [];
  /** What nobody sees stays where it is in the newer version. */
  const above = new Map<Node, Node[]>();
  let hidden: Node[] = [];
  const seen = news.filter((node) => {
    if (isHidden(node)) return void hidden.push(node);
    above.set(node, hidden);
    hidden = [];
    return true;
  });
  const put = (now: Node, made: Node[]) => found.push(...above.get(now)!, ...made);
  const alone = (removed: Node[], added: Node[]) => {
    const as = (parts: Node[], mark: "added" | "removed", unit: () => number) =>
      parts.forEach((node) => (mark === "added" ? put(node, [marked(node, mark, unit())]) : found.push(marked(node, mark, unit()))));
    if (each) {
      as(removed, "removed", () => work.units++);
      as(added, "added", () => work.units++);
      return;
    }
    const [old, now] = [sectionsOf(removed), sectionsOf(added)];
    if (old[0]!.length + now[0]!.length > 0) {
      const unit = work.units++;
      as(old[0]!, "removed", () => unit);
      as(now[0]!, "added", () => unit);
    }
    for (const [sections, mark] of [[old, "removed"] as const, [now, "added"] as const]) {
      for (const section of sections.slice(1)) {
        const unit = work.units++;
        as(section, mark, () => unit);
      }
    }
  };
  align(
    olds.filter((node) => !isHidden(node)),
    seen,
    keyOf,
    (old, now) => {
      remember(work, old, now);
      put(now, [now]);
    },
    (removed, added) => {
      let [from, to] = [0, 0];
      for (const [row, column] of pairs(removed, added)) {
        const [old, now] = [removed[row]!, added[column]!];
        // It is only known afterwards whether the two belong together.
        const [units, length] = [work.units, found.length];
        alone(removed.slice(from, row), added.slice(to, column));
        const made = changed(work, old, now);
        if (!made) {
          [work.units, found.length] = [units, length];
          continue;
        }
        remember(work, old, now);
        put(now, made);
        [from, to] = [row + 1, column + 1];
      }
      alone(removed.slice(from), added.slice(to));
    },
  );
  return [...found, ...hidden];
}

/** What stands before the first heading, and then one section after the other. */
function sectionsOf(parts: Node[]): Node[][] {
  const levels = parts.filter(({ type }) => type === nodes.heading).map(({ attrs }) => attrs.level as number);
  const top = Math.min(...levels);
  const sections: Node[][] = [[]];
  for (const node of parts) {
    if (node.type === nodes.heading && node.attrs.level === top) sections.push([]);
    sections.at(-1)!.push(node);
  }
  return sections;
}

/** A part that was changed, or both what it was and what it is. Nothing when they have too little in common. */
function changed(work: Work, old: Node, now: Node): Node[] | null {
  const both = () => {
    const unit = work.units++;
    return [marked(old, "removed", unit), marked(now, "added", unit)];
  };
  if (old.type !== now.type) return named(work, old, now);
  if (attrsOf(old) !== attrsOf(now)) return both();
  switch (now.type) {
    case nodes.table: {
      const made = table(work, old, now);
      return made ? [made] : both();
    }
    case nodes.titled: {
      const [name, inner] = [words(work, old.child(0), now.child(0), true)!, table(work, old.child(1), now.child(1))];
      remember(work, old.child(1), now.child(1));
      return inner ? [own(now, {}, [name, inner])] : both();
    }
    case nodes.bullets:
    case nodes.numbers:
      return [own(now, {}, together(work, old.children, now.children, true))];
    case nodes.cover: {
      const factOf = (cover: Node, { attrs }: Node) => cover.children.find((fact) => fact.attrs.key === attrs.key);
      const facts = now.children.map((fact) => {
        const before = factOf(old, fact);
        return before ? words(work, before, fact, true)! : marked(fact, "added", work.units++);
      });
      const gone = old.children.filter((fact) => !factOf(now, fact)).map((fact) => marked(fact, "removed", work.units++));
      return [own(now, {}, [...facts, ...gone])];
    }
    case nodes.item: {
      const first = words(work, old.child(0), now.child(0), true)!;
      return [own(now, {}, [first, ...together(work, old.children.slice(1), now.children.slice(1), false)])];
    }
    case nodes.frame:
      return [own(now, {}, together(work, old.children, now.children, false))];
  }
  if (!now.inlineContent) return both();
  const made = words(work, old, now, now.type === nodes.figure || now.type === nodes.caption);
  return made && [made];
}

/** A table that got a name, or lost it. */
function named(work: Work, old: Node, now: Node): Node[] | null {
  const isNew = now.type === nodes.titled;
  const unit = work.units++;
  const [caption, before, after] = isNew ? [now.child(0), old, now.child(1)] : [old.child(0), old.child(1), now];
  const inner = table(work, before, after);
  if (!inner) return null;
  remember(work, before, after);
  const whole = isNew ? now : old;
  return [nodes.titled!.create({ origin: whole.attrs.origin }, [marked(caption, isNew ? "added" : "removed", unit), inner])];
}

/** A word, a space or signs between words, or something else that stands in a line. */
type Word = { node: Node; key: string; hidden?: boolean };

const WORDS = /\s+|[^\s\p{P}]+(?:\p{P}+[^\s\p{P}]+)*|\p{P}+/gu;
const isWord = ({ node }: Word) => !isBlank(node) && !(node.isText && /^\p{P}+$/u.test(node.text!));

const wordsOf = (node: Node): Word[] =>
  node.children.flatMap((child): Word[] => {
    if (isHidden(child)) return [{ node: child, key: "", hidden: true }];
    if (!child.isText) return [{ node: child, key: isBlank(child) ? " " : keyOf(child) + looks(child.marks) }];
    const look = looks(child.marks);
    return child.text!.match(WORDS)!.map((text) => ({ node: schema.text(text, child.marks), key: text.trim() ? text + look : " " }));
  });

const sizeOf = (all: Word[]) => all.reduce((sum, { node }) => sum + (isBlank(node) ? 0 : (node.text?.length ?? 1)), 0);

/** Two versions of a text in one. `always` is for what cannot stand twice, such as a cell. */
function words(work: Work, old: Node, now: Node, always: boolean, unit = -1): Node | null {
  remember(work, old, now);
  if (keyOf(old) === keyOf(now)) return now;
  const [before, all] = [wordsOf(old).filter(({ hidden }) => !hidden), wordsOf(now)];
  const after = all.filter(({ hidden }) => !hidden);
  /** What is gone and what is new, followed by what stayed. */
  const steps: { gone: Word[]; fresh: Word[]; kept: Word[] }[] = [{ gone: [], fresh: [], kept: [] }];
  align(
    before,
    after,
    ({ key }) => key,
    (_, word) => steps.at(-1)!.kept.push(word),
    (gone, fresh) => steps.push({ gone, fresh, kept: [] }),
  );
  const kept = steps.reduce((sum, step) => sum + sizeOf(step.kept), 0);
  const isLike = kept * 3 > Math.min(sizeOf(before), sizeOf(after));
  if (!isLike && !always) return null;
  const joined = isLike ? withoutScraps(steps) : [{ gone: before, fresh: after, kept: [] }];
  const number = unit < 0 ? work.units++ : unit;
  const [added, removed] = [marks.added!.create({ unit: number }), marks.removed!.create({ unit: number })];
  const content: Node[] = [];
  let at = 0;
  const put = (word: Word, mark: (node: Node) => Node) => {
    for (; all[at]!.hidden; at += 1) content.push(all[at]!.node);
    content.push(mark(word.node));
    at += 1;
  };
  for (const { gone, fresh, kept } of joined) {
    content.push(...gone.map(({ node }) => node.mark(removed.addToSet(node.marks))));
    fresh.forEach((word) => put(word, (node) => node.mark(added.addToSet(node.marks))));
    kept.forEach((word) => put(word, (node) => node));
  }
  content.push(...all.slice(at).map(({ node }) => node));
  return marked(now, "changed", number, content);
}

type Step = { gone: Word[]; fresh: Word[]; kept: Word[] };

/** Several words that were changed next to each other are easier to read as one place than word by word. */
function withoutScraps(steps: Step[]): Step[] {
  const joined: Step[] = [];
  for (const step of steps) {
    const last = joined.at(-1);
    if (last && last.gone.length + last.fresh.length > 0 && !last.kept.some(isWord)) {
      last.gone = [...last.gone, ...last.kept, ...step.gone];
      last.fresh = [...last.fresh, ...last.kept, ...step.fresh];
      last.kept = step.kept;
    } else joined.push({ ...step });
  }
  return joined;
}

const spanOf = (cell: Node) => cell.attrs.colspan as number;
export const widthOf = (rows: readonly Node[]) => Math.max(0, ...rows.map((row) => row.children.reduce((sum, cell) => sum + spanOf(cell), 0)));
/** One cell over all columns, such as the name of a group of rows. */
const isFull = (row: Node, width: number) => row.childCount === 1 && width > 1;
/** Whether each row has a cell for each column, or only one. */
const isPlain = (rows: readonly Node[], width: number) =>
  rows.every((row) => row.children.every((cell) => cell.attrs.rowspan === 1) && (row.childCount === width || (row.childCount === 1 && spanOf(row.child(0)) === width)));

type Column = { old: number | null; now: number | null };

/** Two versions of a table in one, or nothing when its form is another one. */
function table(work: Work, old: Node, now: Node): Node | null {
  if (keyOf(old) === keyOf(now)) return now;
  const [before, after] = [old.children, now.children];
  const [width, next] = [widthOf(before), widthOf(after)];
  if (!isPlain(before, width) || !isPlain(after, next)) return joinedCells(work, old, now);
  const columns = columnsOf(before, after, width, next);
  if (columns.filter(({ old, now }) => old !== null && now !== null).length * 2 < Math.min(width, next)) return null;
  const isOther = columns.some(({ old, now }) => old === null || now === null);
  /** All that happened to columns is one place, as each row has something of it. */
  const unit = isOther ? work.units++ : -1;
  const shared = columns.filter((column): column is { old: number; now: number } => column.old !== null && column.now !== null);
  const counting = shared.find((column) => countsRows(before, column.old, width) && countsRows(after, column.now, next));
  const shown = (row: Node, isOld: boolean) => {
    if (isFull(row, isOld ? width : next)) return `\u0008${row.attrs.group}${keyOf(row.child(0)).replace(/\u0005[^\u0006]*/, "")}`;
    return shared
      .map((column) => (column === counting && isCount(row, isOld ? column.old : column.now) ? "" : keyOf(row.child(isOld ? column.old : column.now))))
      .join("");
  };
  const empty = (of: Node | undefined) => (of?.child(0).type ?? nodes.cell!).create();
  const row = (old: Node | null, now: Node | null, change: Change | null): Node => {
    const base = (now ?? old)!;
    const place = change && { change: change.mark === "changed" ? change : { mark: change.mark, unit: change.unit } };
    if (isFull(base, now ? next : width)) {
      const cell = old && now ? words(work, old.child(0), now.child(0), true, change?.unit)! : base.child(0);
      return own(base, { ...place }, [own(cell, { colspan: columns.length, change: null })]);
    }
    const cells = columns.map((column) => {
      const [was, is] = [column.old === null ? null : old?.child(column.old), column.now === null ? null : now?.child(column.now)];
      if (column.now === null) return marked(was ?? empty(base), "removed", unit);
      if (column.old === null) return marked(is ?? empty(base), "added", unit);
      if (!was || !is) return (is ?? was)!;
      return column === counting && isCount(now!, column.now) ? is : words(work, was, is, true, change?.unit)!;
    });
    return own(base, { ...place }, cells);
  };
  const rows: Node[] = [];
  const alone = (removed: Node[], added: Node[]) => {
    removed.forEach((one) => rows.push(row(one, null, { mark: "removed", unit: work.units++ })));
    added.forEach((one) => rows.push(row(null, one, { mark: "added", unit: work.units++ })));
  };
  /** Rows are often known by what stands in their first cell. */
  const alike = (one: Node, other: Node) => {
    const [full, also] = [isFull(one, width), isFull(other, next)];
    if (full !== also) return 0;
    const known = !full && shared[0] !== counting && shared[0] && keyOf(one.child(shared[0].old)) === keyOf(other.child(shared[0].now));
    return Math.max(likeness(one, other), known && countOf(one.child(shared[0]!.old)).size > 0 ? 0.5 : 0);
  };
  align(
    [...before],
    [...after],
    shown,
    (one, other) => {
      remember(work, one, other);
      rows.push(isOther ? row(one, other, null) : other);
    },
    (removed, added) => {
      let [from, to] = [0, 0];
      for (const [first, second] of pairs(removed, added, alike)) {
        alone(removed.slice(from, first), added.slice(to, second));
        remember(work, removed[first]!, added[second]!);
        rows.push(row(removed[first]!, added[second]!, { mark: "changed", unit: work.units++ }));
        [from, to] = [first + 1, second + 1];
      }
      alone(removed.slice(from), added.slice(to));
    },
  );
  if (counting) work.counted.set(now.attrs.origin as number, { column: columns.indexOf(counting), restarts: after.some((row) => isFull(row, next)) });
  return own(now, {}, rows);
}

/** Which columns of two versions are the same, by what stands above them. */
function columnsOf(before: readonly Node[], after: readonly Node[], width: number, next: number): Column[] {
  const names = (rows: readonly Node[], width: number) => {
    const head = rows.find((row) => !isFull(row, width));
    return Array.from({ length: width }, (_, at) => ({ at, name: head?.maybeChild(at)?.textContent.trim().toLowerCase() ?? "" }));
  };
  const columns: Column[] = [];
  align(
    names(before, width),
    names(after, next),
    ({ name }) => name,
    (old, now) => columns.push({ old: old.at, now: now.at }),
    (removed, added) => {
      for (let at = 0; at < Math.max(removed.length, added.length); at += 1) columns.push({ old: removed[at]?.at ?? null, now: added[at]?.at ?? null });
    },
  );
  return columns;
}

const numberIn = (row: Node, column: number) => row.maybeChild(column)?.textContent.trim() ?? "";
const isCount = (row: Node, column: number) => /^\d+$/.test(numberIn(row, column));

/** Whether a column only counts the rows, from 1 on. It can begin anew below the name of a group. */
export function countsRows(rows: readonly Node[], column: number, width: number): boolean {
  let [last, count, isNew] = [0, 0, false];
  for (const [at, row] of rows.entries()) {
    if (isFull(row, width)) isNew = true;
    else if (isCount(row, column)) {
      const number = Number(numberIn(row, column));
      if (number !== last + 1 && !(isNew && number === 1)) return false;
      [last, count, isNew] = [number, count + 1, false];
    } else if (count > 0 || at > 1) return false;
  }
  return count > 1;
}

/** A table with cells over several rows or columns. Only what stands in them can be compared. */
function joinedCells(work: Work, old: Node, now: Node): Node | null {
  const form = (table: Node) => table.children.map((row) => row.children.map(({ attrs }) => `${attrs.colspan}x${attrs.rowspan}`).join(" ")).join("\n");
  if (form(old) !== form(now)) return null;
  const rows = now.children.map((row, at) => {
    const before = old.child(at);
    remember(work, before, row);
    if (keyOf(before) === keyOf(row)) return row;
    const unit = work.units++;
    return marked(
      row,
      "changed",
      unit,
      row.children.map((cell, place) => words(work, before.child(place), cell, true, unit)!),
    );
  });
  return own(now, {}, rows);
}

/** What is different between two versions of a document. */
export function compare(before: string, after: string, language: Language = "markdown"): Comparison {
  const [old, now] = [read(before, language), read(after, language)];
  const work: Work = { units: 0, olds: new Map(), counted: new Map() };
  const sources: Sources = new Map([...old.sources, ...now.sources]);
  const doc = before === after ? now.doc : own(now.doc, {}, together(work, old.doc.children, now.doc.children, false));
  return {
    doc,
    units: work.units,
    same: before === after,
    places: placesOf(doc, now.sources),
    without: (dropped) => {
      if (dropped.size === 0) return after;
      if (dropped.size === work.units) return before;
      const left = resolved(doc, dropped, work, now.sources)!;
      return write(left, { doc: left, lead: now.lead, sources: linked(left, sources, work.olds) }, language);
    },
  };
}

/** One of the two versions, or something between them: what is left when some of what is different is taken back. */
function resolved(node: Node, dropped: ReadonlySet<number>, work: Work, sources: Sources): Node | null {
  const change = node.attrs.change as Change | null;
  if (change && change.mark !== "changed" && dropped.has(change.unit) === (change.mark === "added")) return null;
  let content: Node[] = [];
  if (node.inlineContent) {
    for (const child of node.children) {
      const mark = child.marks.find(({ type }) => type === marks.added || type === marks.removed);
      if (!mark) content.push(child);
      else if (dropped.has(mark.attrs.unit as number) === (mark.type === marks.removed)) content.push(child.mark(mark.removeFromSet(child.marks)));
    }
  } else {
    const counted = node.type === nodes.table ? work.counted.get(node.attrs.origin as number) : undefined;
    content = counted ? recounted(node, dropped, work, sources, counted) : node.children.flatMap((child) => resolved(child, dropped, work, sources) ?? []);
    if (content.length === 0 && !node.isAtom) return null;
    if (node.type === nodes.titled && content.length === 1) return content[0]!.type === nodes.table ? content[0]! : null;
    if (node.type === nodes.item && content[0]!.type !== nodes.paragraph) content.unshift(nodes.paragraph!.create());
    if (node.type === nodes.table) content = fitted(content);
  }
  const made = own(node, { change: null }, content);
  const origin = node.attrs.origin as number;
  // Whatever is as it was in one of the versions keeps the text that it had there.
  const [is, was] = [sources.get(origin)?.node, work.olds.get(origin)];
  return is && keyOf(is) === keyOf(made) ? is : was && keyOf(was) === keyOf(made) ? was : made;
}

/** The rows of a table with their numbers from 1 on, also when some of them are gone or back. */
function recounted(node: Node, dropped: ReadonlySet<number>, work: Work, sources: Sources, { column, restarts }: Counted): Node[] {
  let count = 0;
  return node.children.flatMap((row) => {
    const kept = resolved(row, dropped, work, sources);
    if (!kept) return [];
    if (row.childCount === 1 && restarts) count = 0;
    const cell = row.maybeChild(column);
    if (!cell || !isCount(row, column)) return [kept];
    count += 1;
    // Other columns before it may be gone.
    const place = row.children.slice(0, column).filter((cell) => resolved(cell, dropped, work, sources)).length;
    if (numberIn(kept, place) === String(count)) return [kept];
    const number = schema.text(String(count), cell.firstChild?.marks);
    return [
      own(
        kept,
        {},
        kept.children.map((cell, at) => (at === place ? own(cell, {}, [number]) : cell)),
      ),
    ];
  });
}

/** Rows with one cell for all columns, after there are more or less of them. */
function fitted(rows: Node[]): Node[] {
  const width = Math.max(1, ...rows.map(({ childCount }) => childCount));
  if (width === 1) return rows;
  return rows.map((row) => {
    if (row.childCount !== 1 || spanOf(row.child(0)) === width) return row;
    return own(row, {}, [own(row.child(0), { colspan: width })]);
  });
}

/** Knows what stands between two parts, also when they come from different versions. */
function linked(doc: Node, sources: Sources, olds: Map<number, Node>): Sources {
  const same = new Map<number, number>();
  for (const [now, old] of olds) {
    same.set(now, old.attrs.origin as number);
    same.set(old.attrs.origin as number, now);
  }
  const all: Sources = new Map(sources);
  const isNext = (source: Source | undefined, next: number | null) =>
    source && (source.next === next || (next !== null && source.next !== null && same.get(source.next) === next));
  const walk = (parent: Node) =>
    parent.children.forEach((node, at) => {
      const next = (parent.maybeChild(at + 1)?.attrs.origin as number | undefined) ?? null;
      const origin = node.attrs.origin as number;
      const source = sourceOf(node, sources);
      const known = source && [source, sources.get(same.get(origin) ?? -1)].find((one) => isNext(one, next));
      if (known) all.set(origin, { ...source, gap: known.gap, next });
      if (!node.isTextblock && node.type !== nodes.row) walk(node);
    });
  walk(doc);
  return all;
}

/** Where the newer version is different, in its order. */
function placesOf(doc: Node, sources: Sources): Place[] {
  const found: Place[] = [];
  /** What is gone, and stands before what comes next. */
  let gone: number[] = [];
  let last: Pick<Place, "line" | "words"> | null = null;
  const longest = (node: Node) => {
    const parts: string[] = [""];
    node.descendants((child) => {
      if (child.isText && !child.marks.some(({ type }) => type === marks.removed)) parts.push(parts.pop()! + child.text);
      else if (child.type === nodes.soft_break) parts.push(`${parts.pop()} `);
      else if (!child.isText) parts.push("");
    });
    return parts.reduce((longest, part) => (part.length > longest.length ? part : longest)).trim();
  };
  const leaf = (node: Node, unit: number | null) => {
    const line = sourceOf(node, sources)?.lines[0];
    if (line === undefined) return;
    last = { line, words: longest(node) };
    gone.forEach((unit) => found.push({ unit, gone: true, ...last! }));
    gone = [];
    if (unit !== null) found.push({ unit, gone: false, ...last });
  };
  const walk = (node: Node, unit: number | null) => {
    const change = node.attrs.change as Change | null;
    if (change?.mark === "removed") return void gone.push(change.unit);
    const own = change ? change.unit : unit;
    if (node.isTextblock || node.isAtom) return leaf(node, own);
    if (node.type === nodes.row) {
      const units = new Set([own, ...node.children.map((cell) => (cell.attrs.change as Change | null)?.unit ?? null)]);
      const [first, ...others] = [...units].filter((unit) => unit !== null);
      leaf(node, first ?? null);
      others.forEach((unit) => found.push({ unit, gone: false, ...last! }));
      return;
    }
    node.children.forEach((child) => walk(child, own));
  };
  doc.children.forEach((node) => walk(node, null));
  if (last) for (const unit of gone) found.push({ unit, gone: true, ...(last as Pick<Place, "line" | "words">) });
  // What is replaced by something else is not gone.
  const there = new Set(found.filter(({ gone }) => !gone).map(({ unit }) => unit));
  const told = new Set<number>();
  return found.filter(({ unit, gone }) => {
    if (!gone) return true;
    if (there.has(unit) || told.has(unit)) return false;
    told.add(unit);
    return true;
  });
}
