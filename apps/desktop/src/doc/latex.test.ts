import { expect, test } from "vitest";
import { columnsOf, read, rough, write } from "./latex";
import { schema } from "./schema";
import type { Node } from "prosemirror-model";

const TEXT = `\\cover{title={Tài liệu giải pháp}, project={Thư viện}, version=1.0, date={\\today}}
\\tableofcontents
\\clearpage

% Chỉ người viết thấy dòng này
\\section{Giới thiệu}\\label{sec:gioithieu}
Mỗi lượt mượn được gia hạn 1 lần [[bien-ban.txt:19]], theo \\autoref{tab:quytac} và \\autoref{sec:gioithieu}.
Tỉ lệ đạt là $\\geq 99{,}5\\%$, cột \\texttt{han\\_tra} giữ \\textbf{ngày \\emph{hạn trả}}.

\\begin{itemize}
\\item Học sinh tự gia hạn;
\\item Thủ thư xem lại:
  \\begin{enumerate}[label=\\alph*)]
  \\item tại quầy
  \\end{enumerate}
\\end{itemize}

\\subsection*{Quy tắc}
\\begin{datatable}[Các quy tắc\\label{tab:quytac}]{W{.12}|X|W{.2}}{\\textbf{Mã} & \\textbf{Quy tắc} & \\textbf{Áp dụng}}
BR01 & Mượn tối đa 3 cuốn & UC01 \\\\\\hline
BR02 & Gia hạn 7 ngày \\newline một lần & UC03 \\\\\\hline
\\end{datatable}

\\begin{callout}[Lưu ý]
Sách \\textcolor{red}{quá hạn} không được gia hạn.
\\end{callout}

\\begin{figure}[H]\\centering
\\begin{states}
Đang mượn -> Đã trả
\\end{states}
\\caption{Vòng đời}\\label{fig:vongdoi}
\\end{figure}

\\begin{tikzpicture}
\\node {A};
\\end{tikzpicture}
`;

/** All nodes of one kind. */
function all(doc: Node, type: string): Node[] {
  const found: Node[] = [];
  doc.descendants((node) => void (node.type.name === type && found.push(node)));
  return found;
}

/** The document with the text of its first node of a kind changed. */
function changed(doc: Node, type: string, which: (node: Node) => boolean, make: (node: Node) => Node): Node {
  const walk = (node: Node): Node => {
    if (node.type.name === type && which(node)) return make(node);
    return node.isText || node.childCount === 0
      ? node
      : node.copy(schema.nodes.doc!.create(null, []).content.append(node.type.create(node.attrs, node.children.map(walk)).content));
  };
  return walk(doc);
}

const says = (words: string) => (node: Node) => node.textContent.includes(words);

test("LaTeX that nobody has changed stays as it is, letter by letter", () => {
  const paper = read(TEXT);
  paper.doc.check();
  expect(write(paper.doc, paper)).toBe(TEXT);
});

test("a professional document is read as people see it, without any command", () => {
  const { doc } = read(TEXT);
  expect(doc.children.map(({ type }) => type.name)).toEqual([
    "cover",
    "contents",
    "page_break",
    "unseen",
    "heading",
    "paragraph",
    "bullets",
    "heading",
    "titled",
    "frame",
    "figure",
    "other",
  ]);
  expect(
    doc
      .child(0)
      .children.filter(({ childCount }) => childCount > 0)
      .map(({ attrs, textContent }) => [attrs.key, textContent.replace(/[\d/]{8,}/, "today")]),
  ).toEqual([
    ["title", "Tài liệu giải pháp"],
    ["project", "Thư viện"],
    ["version", "1.0"],
    ["date", "today"],
  ]);
  const text = doc
    .child(5)
    .children.map((node) => node.text ?? node.type.spec.leafText?.(node) ?? "")
    .join("");
  expect(text).toBe("Mỗi lượt mượn được gia hạn 1 lần bien-ban.txt · 19, theo Bảng 1 và mục 1. Tỉ lệ đạt là ≥ 99,5%, cột han_tra giữ ngày hạn trả.");
  expect(all(doc, "numbers")[0]!.attrs.style).toBe("lower-alpha");
  const table = all(doc, "table")[0]!;
  expect(table.children.map((row) => row.children.map(({ textContent }) => textContent))).toEqual([
    ["Mã", "Quy tắc", "Áp dụng"],
    ["BR01", "Mượn tối đa 3 cuốn", "UC01"],
    ["BR02", "Gia hạn 7 ngày\nmột lần", "UC03"],
  ]);
  expect(doc.child(9).firstChild!.type.name).toBe("caption");
  expect(doc.child(10).attrs).toMatchObject({ kind: "states", text: "Đang mượn -> Đã trả", label: "\\label{fig:vongdoi}" });
  // Whoever reads the document never sees what only LaTeX understands.
  doc.descendants((node) => void (["other", "sign"].includes(node.type.name) && expect(node.attrs.label).toMatch(/^[^\\{}$]+$/)));
});

test("an address keeps its percent signs", () => {
  const text = "Xem \\url{https://a.vn/x%20y?b=1#z} và \\href{https://a.vn/c%2Fd}{trang này}.\n\nHết.\n";
  const { doc } = read(text);
  expect(doc.childCount).toBe(2);
  expect(doc.firstChild!.child(1).attrs.label).toBe("https://a.vn/x%20y?b=1#z");
  expect(doc.firstChild!.textContent).toBe("Xem https://a.vn/x%20y?b=1#z và trang này.");
});

test("only what was changed is written anew, with its special characters", () => {
  const paper = read(TEXT);
  const row = changed(paper.doc, "cell", says("Mượn tối đa"), (cell) => cell.type.create(cell.attrs, schema.text("Tối đa 50% & 3_cuốn #1 {a} ~ \\ ^")));
  expect(write(row, paper)).toBe(TEXT.replace("Mượn tối đa 3 cuốn", "Tối đa 50\\% \\& 3\\_cuốn \\#1 \\{a\\} \\textasciitilde{} \\textbackslash{} \\textasciicircum{}"));
  const name = changed(paper.doc, "caption", says("Các quy tắc"), (caption) => caption.type.create(caption.attrs, schema.text("Quy tắc mượn")));
  expect(write(name, paper)).toBe(TEXT.replace("[Các quy tắc\\label", "[Quy tắc mượn\\label"));
  const drawing = changed(
    paper.doc,
    "figure",
    () => true,
    (figure) => figure.type.create(figure.attrs, schema.text("Vòng đời của lượt mượn")),
  );
  expect(write(drawing, paper)).toBe(TEXT.replace("\\caption{Vòng đời}", "\\caption{Vòng đời của lượt mượn}"));
  const item = changed(paper.doc, "item", says("Học sinh tự"), (item) =>
    item.type.create(item.attrs, schema.nodes.paragraph!.create(null, schema.text("[Mới] Học sinh"))),
  );
  expect(write(item, paper)).toBe(TEXT.replace("Học sinh tự gia hạn;", "{[}Mới] Học sinh"));
  const heading = changed(paper.doc, "heading", says("Quy tắc"), (heading) => heading.type.create({ ...heading.attrs, level: 1 }, schema.text("Quy định")));
  expect(write(heading, paper)).toBe(TEXT.replace("\\subsection*{Quy tắc}", "\\section*{Quy định}"));
  const note = changed(paper.doc, "caption", says("Lưu ý"), (caption) => caption.type.create(caption.attrs, schema.text("Chú ý")));
  expect(write(note, paper)).toBe(TEXT.replace("[Lưu ý]", "[Chú ý]"));
});

test("a document that is written anew says the same", () => {
  const { doc, lead } = read(TEXT);
  const text = write(doc, { doc, lead, sources: new Map() });
  const plain = (doc: Node) => JSON.stringify(doc.toJSON(), (key, value: unknown) => (key === "origin" ? undefined : value));
  expect(plain(read(text).doc)).toBe(plain(doc));
});

test("square brackets belong to the text, except where an environment takes them", () => {
  const shown = (text: string) => read(text).doc.firstChild!.children.map(({ textContent }) => textContent);
  expect(shown("\\begin{callout}[Nhớ]\n[x] Một\n\\end{callout}\n")).toEqual(["Nhớ", "[x] Một"]);
  // The title that the PDF has when there is none in the text.
  expect(shown("\\begin{callout}\nMột\n\\end{callout}\n")).toEqual(["Lưu ý", "Một"]);
  expect(shown("\\begin{center}\n[x] Một\n\\end{center}\n")).toEqual(["[x] Một"]);
  expect(shown("\\begin{itemize}[leftmargin=*]\n\\item[-][x] Một\n\\end{itemize}\n")).toEqual(["- [x] Một"]);
  const anew = (text: string) => {
    const paper = read(text);
    return write(paper.doc, { ...paper, sources: new Map() });
  };
  expect(anew("\\begin{callout}\nMột\n\\end{callout}\n")).toContain("[Lưu ý]");
  expect(anew("\\begin{center}\n[x] Một\n\\end{center}\n")).toContain("{}[x] Một");
});

test("a term in a list is what stands in bold before a space", () => {
  const list = (item: string) => {
    const paper = read(`\\begin{description}\n\\item[Ca] Một\n${item}\n\\end{description}\n`);
    return write(paper.doc, { ...paper, sources: new Map() });
  };
  expect(list("\\item \\textbf{Vé} Hai")).toContain("\\item[Vé] Hai");
  expect(list("\\item \\textbf{Lượt m}ượn")).toContain("\\item \\textbf{Lượt m}ượn");
});

test("tables that LaTeX has besides those of Fuku keep their lines and their joined cells", () => {
  const table = `\\begin{table}[H]
\\centering
\\caption{Kết quả}
\\label{tab:kq}
\\begin{tabular}{|l|c|r|}
\\hline
\\textbf{Nhóm} & \\multicolumn{2}{c|}{\\textbf{Số lượng}} \\\\ \\hline
\\multirow{2}{*}{Mượn} & Học sinh & 3 \\\\ \\cline{2-3}
 & Giáo viên & 10 \\\\ \\hline
\\end{tabular}
\\end{table}
`;
  const paper = read(table);
  expect(write(paper.doc, paper)).toBe(table);
  const [titled] = paper.doc.children;
  expect(titled!.type.name).toBe("titled");
  const [head, first, second] = titled!.child(1).children;
  expect(head!.children.map(({ type, attrs }) => [type.name, attrs.colspan])).toEqual([
    ["head", 1],
    ["head", 2],
  ]);
  expect(first!.child(0).attrs.rowspan).toBe(2);
  expect(second!.children.map(({ textContent }) => textContent)).toEqual(["Giáo viên", "10"]);
  const more = changed(paper.doc, "cell", says("Giáo viên"), (cell) => cell.type.create(cell.attrs, schema.text("Thầy cô")));
  expect(write(more, paper)).toBe(table.replace(" & Giáo viên", " & Thầy cô"));
  const joined = changed(paper.doc, "cell", says("Mượn"), (cell) => cell.type.create(cell.attrs, schema.text("Trả")));
  expect(write(joined, paper)).toBe(table.replace("{Mượn}", "{Trả}"));
});

test("a new column takes what is left of the width", () => {
  const paper = read(TEXT);
  const { cell, head } = schema.nodes;
  const wider = changed(
    paper.doc,
    "table",
    () => true,
    (table) =>
      table.type.create(
        table.attrs,
        table.children.map((row, at) =>
          row.type.create(row.attrs, [...row.children, (at === 0 ? head! : cell!).create(null, schema.text(at === 0 ? "Ghi chú" : `${at}`))]),
        ),
      ),
  );
  const text = write(wider, paper);
  expect(text).toContain("{W{.12}|X|W{.2}|X}{\\textbf{Mã} & \\textbf{Quy tắc} & \\textbf{Áp dụng} & \\textbf{Ghi chú}}");
  expect(text).toContain("BR01 & Mượn tối đa 3 cuốn & UC01 & 1 \\\\\\hline\n");
});

test("columns are found with everything that belongs to them", () => {
  expect(columnsOf("|l|>{\\centering\\arraybackslash}p{3cm}|*{2}{c|}")).toEqual({ columns: ["|l", "|>{\\centering\\arraybackslash}p{3cm}", "|c", "|c"], tail: "|" });
  expect(columnsOf("W{.12}|X").columns).toEqual(["W{.12}", "|X"]);
  expect(columnsOf("@{}lr@{}")).toEqual({ columns: ["@{}l", "r"], tail: "@{}" });
});

test("formulas are shown in signs that people know", () => {
  expect(rough("$71{,}5 / (22 \\times 13) \\times 100\\%$")).toBe("71,5 / (22 × 13) × 100%");
  expect(rough("\\[\\text{Tỉ lệ} = \\frac{a + b}{c} \\leq 5^{\\circ}\\]")).toBe("Tỉ lệ = (a + b)/c ≤ 5°");
});

test("broken LaTeX is still read, and kept", () => {
  for (const text of [
    "\\begin{itemize}\n\\item một\n",
    "\\textbf{hở",
    "a } b",
    "\\end{table} x",
    "\\section",
    "$ 5 đồng",
    "\\begin{datatable}{X}\nA\n\\end{datatable}\n",
    "\\",
    "",
  ]) {
    const paper = read(text);
    paper.doc.check();
    expect(write(paper.doc, paper).trimEnd(), text).toBe(text.trimEnd());
  }
});
