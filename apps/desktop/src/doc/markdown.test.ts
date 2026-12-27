import type { Node } from "prosemirror-model";
import { Transform } from "prosemirror-transform";
import { expect, test } from "vitest";
import { read, write } from "./markdown";
import { schema, type Paper } from "./schema";

const { nodes, marks } = schema;

const TEXT = `# SRS: Thư viện

[TOC]

## 1. Giới thiệu
Mỗi lượt mượn được gia hạn **1 lần** [[bien-ban.txt:19]],
theo *quy định* chung.

- Học sinh tự gia hạn;
- Thủ thư xem lại:
  1. tại quầy
  2. qua điện thoại

  Rồi báo lại.

|  STT | Mã   | Quy tắc            |
|-----:|:-----|:------------------:|
|  1 | BR01 | Mượn tối đa 3 cuốn |
| 2 | BR02 | Gia hạn 7 ngày<br>một lần [[bien-ban.txt:20-21]] |

\`\`\`states
Đang mượn -> Đã trả
\`\`\`

*Hình 1. Vòng đời*

> Hỏi lại thủ thư.

---

1) Một
2) Hai

Hết &amp; cảm ơn.
`;

const all = (doc: Node, type: string): Node[] => {
  const found: Node[] = [];
  doc.descendants((node) => void (node.type.name === type && found.push(node)));
  return found;
};

/** The place where some text begins. */
function find(doc: Node, text: string): number {
  let found = -1;
  doc.descendants((node, at) => {
    const index = node.isText ? node.text!.indexOf(text) : -1;
    if (found < 0 && index >= 0) found = at + index;
  });
  if (found < 0) throw new Error(`${text} is not there`);
  return found;
}

/** The text after something was done to the document. */
function after(paper: Paper, change: (all: Transform) => void): string {
  const all = new Transform(paper.doc);
  change(all);
  return write(all.doc, paper);
}

/** The lines that only one of two texts has. */
function different(before: string, now: string): [string[], string[]] {
  const [old, own] = [before.split("\n"), now.split("\n")];
  return [old.filter((line) => !own.includes(line)), own.filter((line) => !old.includes(line))];
}

const one = (...content: Node[]) => write(nodes.doc!.create(null, content), { doc: nodes.doc!.create(null, content), sources: new Map(), lead: "" });
const words = (text: string, ...signs: string[]) =>
  schema.text(
    text,
    signs.map((sign) => marks[sign]!.create()),
  );
const line = (...content: Node[]) => nodes.paragraph!.create(null, content);

test("a text that nobody has changed stays as it is, letter by letter", () => {
  const paper = read(TEXT);
  expect(write(paper.doc, paper)).toBe(TEXT);
  expect(paper.doc.children.map(({ type }) => type.name)).toEqual(
    "heading contents heading paragraph bullets table diagram paragraph frame page_break numbers paragraph".split(" "),
  );
  paper.doc.check();
});

test("empty documents have a line to write in", () => {
  for (const text of ["", "\n\n"]) {
    const paper = read(text);
    expect(paper.doc.childCount).toBe(1);
    expect(write(paper.doc, paper).trim()).toBe("");
  }
  const paper = read("");
  expect(after(paper, (all) => all.insert(1, words("Chào")))).toBe("Chào\n");
});

test("only the line of a cell is written anew", () => {
  const paper = read(TEXT);
  const text = after(paper, (all) => {
    const at = find(all.doc, "3 cuốn");
    all.replaceWith(at, at + 1, words("5"));
  });
  expect(different(TEXT, text)).toEqual([["|  1 | BR01 | Mượn tối đa 3 cuốn |"], ["| 1 | BR01 | Mượn tối đa 5 cuốn |"]]);
});

test("a change in a list leaves its other items alone", () => {
  const paper = read(TEXT);
  const text = after(paper, (all) => all.insert(find(all.doc, "qua điện thoại"), words("hoặc ")));
  expect(different(TEXT, text)).toEqual([["  2. qua điện thoại"], ["  2. hoặc qua điện thoại"]]);
});

test("signs of Markdown that somebody types are only letters", () => {
  const texts = [
    "# Không phải tiêu đề",
    "- gạch",
    "1. số",
    "a*b*c và _x_",
    "[[a]]",
    "x | y",
    "<b>đậm</b>",
    "2 < 3 & 4 > 1",
    "a\\b",
    "~~x~~",
    "`mã`",
    "&amp;",
    "---",
    "+ thêm",
  ];
  for (const text of texts) {
    const again = read(one(line(words(text)))).doc;
    expect(again.childCount, text).toBe(1);
    expect(again.firstChild!.type.name, text).toBe("paragraph");
    expect(again.textContent, text).toBe(text);
    const cell = (text?: string) => nodes.cell!.create(null, text ? words(text) : null);
    const table = nodes.table!.create(null, [nodes.row!.create(null, [cell("Mã"), cell("Tên")]), nodes.row!.create(null, [cell(text), cell("y")])]);
    const [, row] = all(read(one(table)).doc, "row").slice(-2);
    expect(row!.firstChild!.textContent, text).toBe(text);
  }
  // Nothing is written with a stroke that needs none.
  expect(one(line(words("Phí 5% * 2 = 10 (xem mục 3.1) - #A_1")))).toBe("Phí 5% * 2 = 10 (xem mục 3.1) - #A_1\n");
});

test("bold and italic letters are found again wherever they end", () => {
  const texts = [
    [words("Bấm "), words("Lưu ", "strong"), words("rồi đóng")],
    [words("đậm", "strong"), words("nghiêng", "em")],
    [words("cả "), words("hai", "strong", "em"), words(" cách")],
    [words("bỏ", "strike"), words(" và "), words("x*y", "strong")],
  ];
  for (const content of texts) {
    const text = one(line(...content));
    const paper = read(text);
    const told = (nodes: readonly Node[]) =>
      nodes.flatMap((node) => [...node.text!].filter((letter) => letter.trim()).map((letter) => letter + node.marks.map(({ type }) => type.name[0]).sort())).join(" ");
    // What stands between words is the same, only spaces at the edges are not bold any more.
    expect(paper.doc.textContent).toBe(content.map(({ text }) => text).join(""));
    expect(told(paper.doc.firstChild!.children), text).toBe(told(content));
  }
  // Markdown has no way to write this bracket in bold. Everything else stays.
  expect(one(line(words("Tên", "strong"), words(" là "), words("(", "strong"), words("a)")))).toBe("**Tên** là (a)\n");
});

test("a new table has names for its columns, or an empty line in their place", () => {
  const cell = (type: string, text: string, attrs = {}) => nodes[type]!.create(attrs, text ? words(text) : null);
  const row = (...cells: Node[]) => nodes.row!.create(null, cells);
  const named = nodes.table!.create(null, [row(cell("head", "Mã"), cell("head", "Tên", { align: "center" })), row(cell("cell", "A"), cell("cell", ""))]);
  expect(one(named)).toBe("| Mã | Tên |\n|---|:---:|\n| A |  |\n");
  const plain = nodes.table!.create(null, [row(cell("cell", "A"), cell("cell", "B"))]);
  expect(one(plain)).toBe("|  |  |\n|---|---|\n| A | B |\n");
  expect(all(read(one(plain)).doc, "row")).toHaveLength(1);
});

test("names of groups stay over all columns, also when there is one more", () => {
  const text = "| STT | Tên |\n|---|---|\n| ## Đăng nhập | |\n| 1 | Đúng mật khẩu |\n| ### Khóa | |\n";
  const paper = read(text);
  expect(all(paper.doc, "row").map(({ attrs }) => attrs.group)).toEqual([0, 2, 0, 3]);
  expect(write(paper.doc, paper)).toBe(text);
  const wider = after(paper, (all) => {
    const rows: [Node, number][] = [];
    all.doc.descendants((node, at) => void (node.type === nodes.row && rows.push([node, at])));
    for (const [row, at] of rows.reverse()) {
      if (row.attrs.group) all.setNodeAttribute(at + 1, "colspan", 3);
      else all.insert(at + row.nodeSize - 1, row.firstChild!.type.create(null, words("x")));
    }
  });
  expect(wider).toBe("| STT | Tên | x |\n|---|---|---|\n| ## Đăng nhập |\n| 1 | Đúng mật khẩu | x |\n| ### Khóa |\n");
  expect(all(read(wider).doc, "row").map(({ attrs }) => attrs.group)).toEqual([0, 2, 0, 3]);
});

test("two lists below each other stay two", () => {
  const list = (kind: string, ...texts: string[]) =>
    nodes[kind]!.create(
      null,
      texts.map((text) => nodes.item!.create(null, line(words(text)))),
    );
  for (const kind of ["bullets", "numbers"]) {
    const { doc } = read(one(list(kind, "a", "b"), list(kind, "c")));
    expect(doc.children.map(({ type, childCount }) => [type.name, childCount])).toEqual([
      [kind, 2],
      [kind, 1],
    ]);
  }
  expect(one(list("bullets", "a", "b"))).toBe("- a\n- b\n");
});

test("what stands in an item belongs to it", () => {
  const item = (...content: Node[]) => nodes.item!.create(null, content);
  const inner = nodes.numbers!.create(null, [item(line(words("x"))), item(line(words("y")), line(words("z")))]);
  const text = one(nodes.bullets!.create(null, [item(line(words("a")), inner), item(line(words("b")))]));
  expect(text).toBe("- a\n  1. x\n  2. y\n\n     z\n- b\n");
  const { doc } = read(text);
  expect(doc.childCount).toBe(1);
  expect(all(doc, "item")).toHaveLength(4);
});
