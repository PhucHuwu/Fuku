import { Slice } from "prosemirror-model";
import { expect, test } from "vitest";
import type { Kind } from "./commands";
import { desk } from "./desk";
import { fromMarkdown } from "./paste";
import { read } from "./text";

/** All of a document, as somebody has marked and copied it. */
const all = (text: string, kind: Kind = "word") => new Slice(read(text, kind === "pdf" ? "latex" : "markdown").doc.content, 0, 0);
/** What a mark from some words to others takes. */
const part = (text: string, first: string, last = first, kind: Kind = "word") => desk(text, kind).mark(first, last).work.state.selection.content();

const LATEX = String.raw`\cover{title={Giải pháp}, version=1.0}
\tableofcontents
\clearpage
% Không ai thấy
\section{Quy tắc}\label{sec:a}
Từ \textcolor{red}{đỏ} và $\geq 5$ [[a.txt:3]], \underline{gạch}.

\begin{datatable}[Các quy tắc\label{tab:a}]{W{.2}|X}{\textbf{Mã} & \textbf{Tên}}
\multicolumn{2}{l}{\textbf{Mượn}} \\\hline
BR01 & Tối đa 3 cuốn \\\hline
\end{datatable}

\begin{callout}[Lưu ý]
Sách quá hạn.
\end{callout}

\begin{center}
Ở giữa
\end{center}

\begin{figure}[H]\centering
\begin{states}
A -> B
\end{states}
\caption{Vòng đời}\label{fig:a}
\end{figure}

\begin{figure}[H]\centering
\includegraphics[width=0.5\linewidth]{anh/a.png}
\caption{Màn hình}
\end{figure}

\begin{itemize}
\item Một
\end{itemize}
`;

test("a professional document fits into one for Word", () => {
  const pasted = desk("", "word").paste(all(LATEX, "pdf")).text;
  expect(pasted).toBe(
    [
      "Giải pháp\n\n1.0\n\n[TOC]\n\n---\n\n# Quy tắc\n\nTừ đỏ và ≥ 5 [[a.txt:3]], gạch.\n",
      "Các quy tắc\n\n| Mã | Tên |\n|---|---|\n| **Mượn** |  |\n| BR01 | Tối đa 3 cuốn |\n",
      "> **Lưu ý**\n>\n> Sách quá hạn.\n\nỞ giữa\n",
      "```states\nA -> B\n```\n\nVòng đời\n\n![](anh/a.png)\n\nMàn hình\n\n- Một\n",
    ].join("\n"),
  );
  // Notes of slides are for the speaker only.
  expect(desk("## A\n\nMột\n", "slides").at("Một").paste(all("\\begin{callout}[Lưu ý]\nHai.\n\\end{callout}\n", "pdf")).text).not.toContain(">");
});

const WORD = `# Tên

> Trích **đậm** [[a.txt:3]] <!-- ẩn -->

| Mã | Kết quả |
|:-:|---|
| # Mượn sách |
| TC1 | Được |

\`\`\`flowchart
A -> B
\`\`\`
`;

test("a document for Word fits into a professional one", () => {
  const pasted = desk("", "pdf").paste(all(WORD)).text;
  expect(pasted).toBe(
    [
      "\\section{Tên}\n\n\\begin{quote}\nTrích \\textbf{đậm} [[a.txt:3]]\n\\end{quote}\n",
      "\\begin{datatable}{X|X}{\\textbf{Mã} & \\textbf{Kết quả}}\n\\multicolumn{2}{l}{\\textbf{Mượn sách}} \\\\\\hline\nTC1 & Được \\\\\\hline\n\\end{datatable}\n",
      "\\begin{flowchart}\nA -> B\n\\end{flowchart}\n",
    ].join("\n"),
  );
  // There is one title page.
  expect(
    desk(LATEX, "pdf")
      .at("Ở giữa")
      .paste(all(LATEX, "pdf"))
      .text.match(/\\cover/g),
  ).toHaveLength(1);
  expect(
    desk(LATEX, "pdf")
      .type("<Ctrl-a>")
      .paste(all(LATEX, "pdf"))
      .text.match(/\\cover/g),
  ).toHaveLength(1);
});

test("what comes from other programs takes the place it has here", () => {
  const web = all("# Phần\n\n### Mục\n\nXem [trang này](https://a.vn).\n\n> Trích\n");
  // The chapters of a document with a title are one level deeper.
  expect(desk("# Tên\n\n## Chương\n\nMột\n").at("Một").type("<Enter>").paste(web, false).text).toBe(
    "# Tên\n\n## Chương\n\nMột\n\n## Phần\n\n#### Mục\n\nXem trang này.\n\nTrích\n",
  );
  expect(desk("").paste(web, false).text).toBe("# Phần\n\n### Mục\n\nXem trang này.\n\nTrích\n");
  // A heading would begin another slide or another sheet.
  expect(desk("## A\n\nMột\n", "slides").at("Một").type("<Enter>").paste(web, false).text).toBe("## A\n\nMột\n\n**Phần**\n\n**Mục**\n\nXem trang này.\n\nTrích\n");
  expect(desk("# A\n\nMột\n", "excel").at("Một").type("<Enter>").paste(web, false).text).toBe("# A\n\nMột\n\n**Phần**\n\n**Mục**\n\nXem trang này.\n\nTrích\n");
});

test("tables from Excel have names for their columns", () => {
  const sheet = all("|  |  |  |\n|---|---|---|\n| **STT** | **Tên** | **Hạn** |\n| 1 | Vé | 5 |\n");
  expect(desk("").paste(sheet, false).text).toBe("| STT | Tên | Hạn |\n|---|---|---|\n| 1 | Vé | 5 |\n");
  expect(desk("", "pdf").paste(sheet, false).text).toBe(
    "\\begin{datatable}{X|X|X}{\\textbf{STT} & \\textbf{Tên} & \\textbf{Hạn}}\n1 & Vé & 5 \\\\\\hline\n\\end{datatable}\n",
  );
  // A single cell is only its words.
  const cell = all("|  |\n|---|\n| Vé |\n");
  expect(desk("Mua ngay.\n").at("Mua").type(" ").paste(cell, false).text).toBe("Mua Vé ngay.\n");
});

const TABLE = "| A | B |\n|---|---|\n| 1 | x |\n";

test("a cell takes lines, and a table takes cells", () => {
  const text = all("Một\n\n- Hai\n- Ba\n\n1. Bốn\n");
  expect(desk(TABLE).at("x").type(" ").paste(text, false).text).toBe(TABLE.replace("x", "x Một<br>- Hai<br>- Ba<br>1. Bốn"));
  // Cells go below and beside the one with the caret, and the table grows.
  const cells = desk("| C | D |\n|---|---|\n| 2 | y |\n| 3 | z |\n").cells("2", "z").work.state.selection.content();
  expect(desk(TABLE).at("x").paste(cells).text).toBe("| A | B |  |\n|---|---|---|\n| 1 | 2 | y |\n|  | 3 | z |\n");
  // The same words go into all cells that are marked.
  expect(desk(TABLE).cells("1", "x").paste(part("Một hai", "hai")).text).toBe(TABLE.replace("1", "hai").replace("x", "hai"));
});

test("a heading in a list is only bold, and a table keeps its label", () => {
  expect(desk("- a\n- b\n").at("a").paste(all("## Một\n\nHai.\n")).text).toBe("- a\n\n  **Một**\n\n  Hai.\n- b\n");
  // Otherwise nothing in the document could refer to it any more.
  const table = "\\begin{datatable}[Giá\\label{tab:gia}]{X|X}{\\textbf{A} & \\textbf{B}}\n1 & 2 \\\\\\hline\n\\end{datatable}\n";
  expect(desk("Xem.\n", "pdf").at("Xem.").type("<Enter>").paste(all(table, "pdf")).text).toBe(`Xem.\n\n${table}`);
});

test("text in Markdown becomes what it says", () => {
  const text = "## Một\n\n- a\n- **b**\n\n| A | B |\n|---|---|\n| 1 | x |\n";
  expect(desk("").paste(fromMarkdown(text)!, false).text).toBe(text);
  // Words that only look a little like it stay what they are.
  for (const plain of ["Giá 5 * 3 = 15", "Một dòng\nrồi hai dòng", "a_b_c", "- "]) expect(fromMarkdown(plain)).toBe(null);
});

test("some words out of a cell or a caption are only words", () => {
  expect(desk("Một.\n").at("Một").type(" ").paste(part(TABLE, "x")).text).toBe("Một x.\n");
  expect(
    desk("Một.\n")
      .at("Một")
      .type(" ")
      .paste(part(LATEX, "quy tắc", "quy tắc", "pdf")).text,
  ).toBe("Một quy tắc.\n");
  expect(desk(LATEX, "pdf").at("Vòng đời").type(" ").paste(all("a\n\nb\n"), false).text).toBe(LATEX.replace("{Vòng đời}", "{Vòng đời a b}"));
});
