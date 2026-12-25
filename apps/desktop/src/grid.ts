// What the rows of a table are for, as `grid.rs` has it for files. Most of them hold cells, but some only name what stands
// below them.

/** A part of a text in Markdown. */
export type Node = {
  type: string;
  value?: string;
  url?: string;
  ordered?: boolean | null;
  start?: number | null;
  children?: Node[];
  position?: { start: { line: number }; end: { line: number } };
  data?: { hName?: string; hProperties?: Record<string, unknown> };
};

/** A part of the page that is made from it. */
export type Written = { type: string; tagName?: string; value?: string; properties?: Record<string, unknown>; children?: Written[] };

/** One that Markdown does not know, which becomes the element with this name. */
const node = (hName: string, children: Node[], hProperties: Record<string, unknown> = {}): Node => ({ type: "part", children, data: { hName, hProperties } });

/** A table that only names two columns, and the numbered list right below it, are one table of steps. Each of them can hold
 * all that a page can. */
export function withSteps(nodes: Node[]): Node[] {
  const found: Node[] = [];
  for (const next of nodes) {
    const last = found.at(-1);
    const row = last?.type === "table" && last.children?.length === 1 ? last.children[0]! : null;
    if (next.type === "list" && next.ordered && row?.children?.length === 2) found[found.length - 1] = steps(last!, row, next);
    else found.push(next);
  }
  return found;
}

function steps(table: Node, row: Node, list: Node): Node {
  const cells = row.children!.map((cell) => node("th", cell.children ?? []));
  const rows = list.children!.map((item, at) => {
    const number = { type: "text", value: String((list.start ?? 1) + at) };
    return node("tr", [node("td", [number]), node("td", item.children ?? [])], item.data?.hProperties);
  });
  const parts = [node("thead", [node("tr", cells, row.data?.hProperties)]), node("tbody", rows)];
  const position = table.position && list.position && { start: table.position.start, end: list.position.end };
  return { ...node("table", parts, { className: ["numbered"] }), position };
}

export const isSteps = (table: Written) => [table.properties?.className].flat().includes("numbered");
export const hasGroups = (table: Written) => parts(table, ["tr"]).some((row) => row.properties?.dataLevel !== undefined);

const words = (part: Written): string => part.value ?? (part.children ?? []).map(words).join("");
/** The closest parts with one of these names. */
const parts = (part: Written, names: string[]): Written[] =>
  (part.children ?? []).flatMap((child) => (names.includes(child.tagName ?? "") ? [child] : parts(child, names)));
const cellsOf = (row: Written) => parts(row, ["td", "th"]);
const isFilled = (cell: Written) => words(cell).trim() !== "" || parts(cell, ["img"]).length > 0;

/** Whether a table is where people sign: one of its rows says so in every cell. */
export function isSigned(table: Written): boolean {
  const rows = parts(table, ["tr"]).slice(1);
  return rows.some((row) => {
    const cells = parts(row, ["td"]);
    return cells.length > 0 && cells.every((cell) => /^\(ký/i.test(words(cell).trim()));
  });
}

/** What makes a row the start of a group: a heading in one of its cells, while the others are empty. */
const SIGNS = /^\s*(#{1,6})\s+/;

/** How many signs the name of a group has. They are taken out of it. */
function groupOf(row: Written): { depth: number; name: Written[] } | null {
  const cells = cellsOf(row);
  const [cell, ...others] = cells.filter(isFilled);
  if (!cell || others.length > 0 || cells.length < 2) return null;
  let first = cell;
  while (first.children?.length && first.tagName !== "code") first = first.children[0]!;
  const [all, signs] = SIGNS.exec(first.value ?? "") ?? [];
  if (!signs || !words(cell).slice(all!.length).trim()) return null;
  first.value = first.value!.slice(all!.length);
  return { depth: signs.length, name: cell.children! };
}

/** Whether these are the names of columns: several cells, and all of their words are bold. */
function areNames(row: Written | undefined): boolean {
  const plain = (part: Written): string => (part.tagName === "strong" ? "" : (part.value ?? (part.children ?? []).map(plain).join("")));
  const cells = row ? cellsOf(row).filter(isFilled) : [];
  return cells.length > 1 && cells.every((cell) => plain(cell).trim() === "");
}

const element = (tagName: string, children: Written[], properties: Record<string, unknown> = {}): Written => ({ type: "element", tagName, properties, children });

/** For react-markdown: the name of a table and those of groups go over all columns. */
export function tableRows() {
  const walk = (part: Written) => {
    if (part.tagName === "table" && !isSteps(part) && !isSigned(part)) arrange(part);
    part.children?.forEach(walk);
  };
  return walk;
}

function arrange(table: Written) {
  const [first, ...rest] = parts(table, ["tr"]);
  if (!first) return;
  const colSpan = cellsOf(first).length;
  const filled = cellsOf(first).map(isFilled);
  const count = filled.filter(Boolean).length;
  const top: Written[] = [];
  const opening = groupOf(first);
  if (count === 1 && filled[0] && colSpan > 1 && !opening) {
    const [name] = cellsOf(first);
    top.push(element("tr", [element("th", name!.children!, { colSpan })], { ...first.properties, dataRow: "title" }));
    if (areNames(rest[0])) {
      const names = rest.shift()!;
      cellsOf(names).forEach((cell) => (cell.tagName = "th"));
      top.push(names);
    }
  } else if (count > 0 && !opening) top.push(first);
  // Markdown needs a first row, but one without words says nothing.
  const groups = [...(opening ? [{ row: first, group: opening }] : []), ...rest.map((row) => ({ row, group: groupOf(row) }))];
  const depths = [...new Set(groups.flatMap(({ group }) => group?.depth ?? []))].sort((one, other) => one - other);
  const body = groups.map(({ row, group }) => {
    if (!group) return row;
    // A table may start with `##`, or leave one out.
    const level = depths.indexOf(group.depth);
    const name = element("div", [element("button", []), ...group.name], { style: `--level: ${level}` });
    return element("tr", [element("td", [name], { colSpan })], { ...row.properties, dataLevel: String(level) });
  });
  const columns = Array.from({ length: colSpan }, () => element("col", []));
  table.children = [
    // The first row has no cells to take the widths from.
    ...(top[0] === first ? [] : [element("colgroup", columns)]),
    ...(top.length > 0 ? [element("thead", top)] : []),
    ...(body.length > 0 ? [element("tbody", body)] : []),
  ];
}

/** The groups that a row stands in, from the outer one on, and itself when it starts one. */
type Around = { level: number; path: string }[];

/** Goes through the rows of a table that is on the page. A group is known by its name and those around it. */
function eachRow(table: HTMLTableElement, look: (row: HTMLTableRowElement, around: Around, own: boolean) => void) {
  const known = new Set<string>();
  let around: Around = [];
  for (const row of table.tBodies[0]?.rows ?? []) {
    const own = row.dataset.level !== undefined;
    if (own) {
      const level = Number(row.dataset.level);
      around = around.filter((group) => group.level < level);
      let path = `${around.at(-1)?.path ?? ""}\n${row.textContent.trim()}`;
      while (known.has(path)) path += " ";
      known.add(path);
      around.push({ level, path });
    }
    look(row, around, own);
  }
}

export function groupsOf(table: HTMLTableElement): string[] {
  const found: string[] = [];
  eachRow(table, (_, around, own) => own && found.push(around.at(-1)!.path));
  return found;
}

/** The groups around something in a table. A row that starts a group stands in it as well. */
export function groupsAround(table: HTMLTableElement, target: globalThis.Node): string[] {
  let found: string[] = [];
  eachRow(table, (row, around) => row.contains(target) && (found = around.map(({ path }) => path)));
  return found;
}

/** Hides the rows below the names of folded groups. */
export function fold(table: HTMLTableElement, folded: ReadonlySet<string>) {
  eachRow(table, (row, around, own) => {
    const outer = own ? around.slice(0, -1) : around;
    row.hidden = outer.some(({ path }) => folded.has(path));
    if (own) row.querySelector(".fold")?.setAttribute("aria-expanded", String(!folded.has(around.at(-1)!.path)));
  });
}
