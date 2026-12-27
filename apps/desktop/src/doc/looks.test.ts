import type { Node } from "prosemirror-model";
import type { Decoration } from "prosemirror-view";
import { expect, test } from "vitest";
import { setStyle, stylesOf, type Kind } from "./commands";
import { desk, type Desk } from "./desk";
import { countingFor, looksOf } from "./looks";
import { numbersOf } from "./numbers";
import { partAt } from "./parts";

type Look = { type: { attrs: Record<string, string> } };

/** What stands around the text: the words of each part, with its classes and what the style sheet puts there. */
function looks({ doc, work, kind }: Desk): string[] {
  const set = looksOf(doc, kind, partAt(work.state, kind)).find() as (Decoration & Look)[];
  const words = (node: Node | null) => (node?.textContent ?? "").slice(0, 12);
  return set
    .toSorted((one, other) => one.from - other.from)
    .map(({ from, type: { attrs } }) =>
      [words(doc.nodeAt(from)), ...Object.entries(attrs).map(([name, value]) => (name === "class" ? value : `${name}=${value}`))].join(" | "),
    );
}
const numbers = (text: string, kind: Kind) => numbersOf(desk(text, kind).doc, countingFor(kind)).map(({ node, text }) => `${text} ${node.textContent}`);

test("parts of a professional document have the numbers that they get in the PDF", () => {
  const table = (name: string) => `\\begin{datatable}[${name}]{X|X}{\\textbf{A} & \\textbf{B}}\n1 & 2 \\\\\\hline\n\\end{datatable}`;
  const text = [
    "\\section{Một}\n\\subsection{Trong một}\n\\subsection{Nữa}\n\\section*{Không số}\n\\section{Hai}\n\\subsection{Trong hai}",
    table("Quyền"),
    table(""),
    "\\begin{figure}[H]\\centering\n\\begin{states}\nA -> B\n\\end{states}\n\\caption{Trạng thái}\n\\end{figure}",
    "\\appendix\n\\section{Thêm}\n\\subsection{Trong phụ lục}",
  ].join("\n\n");
  expect(numbers(text, "pdf")).toEqual([
    "1. Một",
    "1.1. Trong một",
    "1.2. Nữa",
    "2. Hai",
    "2.1. Trong hai",
    "Bảng 1. Quyền",
    "Hình 1. Trạng thái",
    "A. Thêm",
    "A.1. Trong phụ lục",
  ]);
  // Those of a Word document stand in its text.
  expect(numbers("# 1. Một\n\n## 1.1. Hai\n", "word")).toEqual([]);
});

test("slides are counted", () => {
  expect(numbers("# Bìa\n\nNgười trình bày\n\n## Vì sao\n\n### Thẻ\nchữ\n", "slides")).toEqual(["Slide 1 Bìa", "Slide 2 Vì sao"]);
  // What stands above the first title is a slide, too, unless nobody sees anything there.
  expect(numbers("Chào\n\n## Vì sao\n", "slides")).toEqual(["Slide 2 Vì sao"]);
  expect(numbers("<!-- ghi chú -->\n\n## Vì sao\n", "slides")).toEqual(["Slide 1 Vì sao"]);
});

test("the title of a document stands in the middle, with what is above it", () => {
  const paper = desk("CÔNG TY\n\nDự án\n\n# SRS\n\n## Một\n\nChữ.\n");
  expect(looks(paper)).toEqual(["CÔNG TY | above", "Dự án | above", "SRS | main"]);
  expect(stylesOf(paper.doc, "word").map(({ level, name }) => `${level} ${name}`)).toEqual([
    "0 Văn bản thường",
    "2 Tiêu đề 1",
    "3 Tiêu đề 2",
    "4 Tiêu đề 3",
    "5 Tiêu đề 4",
    "1 Tên tài liệu",
  ]);
  // Chapters are no titles when there are several.
  const chapters = desk("Mở đầu\n\n# Một\n\n# Hai\n");
  expect(looks(chapters)).toEqual([]);
  expect(stylesOf(chapters.doc, "word")[1]).toEqual({ level: 1, name: "Tiêu đề 1" });
  expect(stylesOf(desk("| A |\n|---|\n| 1 |\n", "excel").doc, "excel")).toEqual([]);
});

test("something empty says what belongs there", () => {
  expect(looks(desk(""))).toEqual([' | hollow | style=--hint: "Gõ nội dung vào đây"']);
  expect(looks(desk("Một.\n").at("Một.").type("<Enter>"))).toEqual([]);
  expect(looks(desk("# Tên\n\n## Một\n\nHai.\n").mark("Tên").type("<Delete>").mark("Một").type("<Delete>"))).toEqual([
    " | main",
    ' | hollow | style=--hint: "Tên tài liệu"',
    ' | hollow | style=--hint: "Tiêu đề"',
  ]);
  const deck = desk("## Một\n\n### Hai\nba\n", "slides");
  expect(looks(deck.mark("Một").type("<Delete>").mark("Hai").type("<Delete>"))).toEqual([
    ' | counted | style=--number: "Slide 1"',
    ' | hollow | style=--hint: "Tiêu đề slide"',
    ' | hollow | style=--hint: "Tên thẻ"',
  ]);
  expect(looks(desk("## Một\n\n> Nói chậm.\n", "slides")).at(-1)).toBe('Nói chậm. | prompter | style=--label: "Ghi chú của người nói"');
});

test("only one sheet of a workbook is in sight, without its name", () => {
  const book = desk("# Một\n\n| A | B |\n|---|---|\n| a1 | b1 |\n\n# Hai\n\n| C | D |\n|---|---|\n| c1 | d1 |\n", "excel");
  expect(looks(book.at("a1"))).toEqual(["Một | elsewhere", "Hai | elsewhere", "CDc1d1 | elsewhere"]);
  expect(looks(book.at("d1"))).toEqual(["Một | elsewhere", "ABa1b1 | elsewhere", "Hai | elsewhere"]);
});

test("rows with numbers, titles and groups look like what they are", () => {
  const text = "| Kết quả | | |\n|---|---|---|\n| **STT** | **Tên** | **Đạt** |\n| # Mượn | | |\n| 1 | a | x |\n| ### Trả | | |\n| 2 | b | x |\n";
  expect(looks(desk(text)).filter((one) => !one.includes("numbered"))).toEqual([
    "Kết quả | data-row=title",
    "Mượn | data-level=0 | style=--level: 0",
    // A level between them that nobody uses does not count.
    "Trả | data-level=1 | style=--level: 1",
  ]);
  expect(looks(desk("| STT | Tên |\n|---|---|\n| 1 | a |\n| 2 | b |\n"))).toEqual(["STTTên1a2b | numbered"]);
  expect(looks(desk("| Mã | Tên |\n|---|---|\n| BR01 | a |\n"))).toEqual([]);
});

test("a heading that is chosen by its name gets the right level", () => {
  const paper = desk("# Tên\n\n## Một\n\nHai.\n");
  const [, , second] = stylesOf(paper.doc, "word");
  expect(paper.at("Hai.").do(setStyle(second!.level)).text).toBe("# Tên\n\n## Một\n\n### Hai.\n");
});
