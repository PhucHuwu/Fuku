import type { Node } from "prosemirror-model";
import { expect, test } from "vitest";
import { compare, type Comparison } from "./changes";
import type { Change } from "./doc/schema";
import type { Language } from "./doc/text";

/** Some text with what is gone in [-…-] and what is new in {+…+}. */
const marked = (node: Node): string =>
  node.children
    .map((child) => {
      const mark = child.marks.find(({ type }) => type.name === "added" || type.name === "removed");
      const text = child.isText ? child.text! : (child.type.spec.leafText?.(child) ?? "");
      return mark ? (mark.type.name === "added" ? `{+${text}+}` : `[-${text}-]`) : text;
    })
    .join("")
    .replace(/\+\}\{\+|-\]\[-/g, "");

/** Everything that is different, in one line each, with the number of its place. */
function told({ doc }: Comparison): string[] {
  const lines: string[] = [];
  const walk = (node: Node, above: Change | null) => {
    const change = (node.attrs.change as Change | null) ?? above;
    const sign = change && `${{ added: "+", removed: "-", changed: "~" }[change.mark]}${change.unit}`;
    if (node.type.name === "row") {
      const cells = node.children.map((cell) => {
        const own = cell.attrs.change as Change | null;
        return own && own.mark !== "changed" ? `${{ added: "+", removed: "-", changed: "~" }[own.mark]}${own.unit}(${marked(cell)})` : marked(cell);
      });
      if (sign || cells.some((cell) => /^[+-]\d+\(/.test(cell))) lines.push(`${sign ?? "="} ${cells.join(" | ")}`);
    } else if (node.inlineContent) return void (sign && lines.push(`${sign} ${marked(node)}`));
    else if (node.isAtom) return void (sign && lines.push(`${sign} <${node.type.name} ${String(node.attrs.text ?? "").split("\n")[0]}>`));
    else node.children.forEach((child) => walk(child, change));
  };
  doc.children.forEach((node) => walk(node, null));
  return lines;
}

const all = (count: number) => Array.from({ length: count }, (_, at) => at);

/** Whether both versions come back whole, and each place on its own. */
function comesBack(found: Comparison, before: string, after: string, language: Language = "markdown") {
  expect(found.without(new Set())).toBe(after);
  expect(found.without(new Set(all(found.units)))).toBe(before);
  // Whatever is taken back is not different any more, and everything else still is.
  for (const unit of all(found.units)) {
    const text = found.without(new Set([unit]));
    expect(compare(text, after, language).units, `without ${unit}:\n${text}`).toBe(1);
    expect(compare(before, text, language).units, `without ${unit}:\n${text}`).toBe(found.units - 1);
  }
}

test("versions are compared word by word", () => {
  const before = "# SRS\n\nMột\n\nHai\n\nBa\n\n| Mã | Tên |\n|---|---|\n| UC02 | Hủy trước 24 giờ [[a.txt:1]] |\n";
  const after = before.replace("24 giờ", "12 giờ") + "\nThêm mới\n";
  const found = compare(before, after);
  expect(told(found)).toEqual(["~0 UC02 | Hủy trước [-24-]{+12+} giờ a.txt · 1", "+1 Thêm mới"]);
  comesBack(found, before, after);
  expect(compare(before, before)).toMatchObject({ units: 0, same: true, places: [] });
  expect(told(compare("Bệnh nhân chọn ca", "Kết quả"))).toEqual(["-0 Bệnh nhân chọn ca", "+0 Kết quả"]);
  // Words next to each other are one place.
  expect(told(compare("Khách được hủy lịch trước giờ khám", "Khách phải dời lịch trước giờ khám"))).toEqual(["~0 Khách [-được hủy-]{+phải dời+} lịch trước giờ khám"]);
  expect(told(compare("Phí là 99,5 nghìn đồng.", "Phí là 98,5 nghìn đồng, trả trước."))).toEqual(["~0 Phí là [-99,5-]{+98,5+} nghìn đồng{+, trả trước+}."]);
});

test("words that look different are different, but not how their lines end", () => {
  expect(told(compare("Hủy trước 24 giờ", "Hủy trước **24 giờ**"))).toEqual(["~0 Hủy trước [-24 giờ-]{+24 giờ+}"]);
  const found = compare("Một dòng dài\nở đây.\n", "Một dòng\ndài ở đây.\n");
  expect(found).toMatchObject({ units: 0, same: false });
  expect(compare("## Quy tắc\n", "### Quy tắc\n").units).toBe(1);
  expect(told(compare("- Một\n- Hai\n", "1. Một\n2. Hai\n"))).toEqual(["-0 Một", "-0 Hai", "+0 Một", "+0 Hai"]);
});

test("each place can be taken back without the others", () => {
  const head = "# SRS\n\nMỗi ca dài 20 phút.\n\n| Mã | Quy tắc |\n|---|---|\n| BR01 | Hủy trước 24 giờ |\n";
  const before = `${head}| BR02 | Đổi được 2 lần |\n\n- An\n- Bình\n\nHết.\n`;
  const after = `${head.replace("20 phút", "30 phút")}| BR03 | Nhắc lịch qua email |\n| BR04 | Khách mới trả trước |\n\n- An\n- Bình\n- Chi\n- Dung\n\n## Phụ lục\n\nBảng giá.\n\n## Liên hệ\n\nLễ tân.\n\nHết.\n`;
  const found = compare(before, after);
  expect(told(found)).toEqual([
    "~0 Mỗi ca dài [-20-]{+30+} phút.",
    "-1 BR02 | Đổi được 2 lần",
    "+2 BR03 | Nhắc lịch qua email",
    "+3 BR04 | Khách mới trả trước",
    "+4 Chi",
    "+5 Dung",
    "+6 Phụ lục",
    "+6 Bảng giá.",
    "+7 Liên hệ",
    "+7 Lễ tân.",
  ]);
  comesBack(found, before, after);
  expect(found.without(new Set([0]))).toBe(after.replace("30 phút", "20 phút"));
  // The row that comes back stands where it was.
  expect(found.without(new Set([0, 1, 2, 4, 6, 7]))).toBe(`${head}| BR02 | Đổi được 2 lần |\n| BR04 | Khách mới trả trước |\n\n- An\n- Bình\n- Dung\n\nHết.\n`);
});

test("columns of a table come and go as one place", () => {
  const before = "| Mã | Quy tắc | Ghi chú |\n|---|---|---|\n| BR01 | Hủy trước 24 giờ | cũ |\n| BR02 | Đổi được 2 lần | |\n";
  const after =
    "| Mã | Quy tắc | Nguồn | Mức |\n|---|---|---|---|\n| BR01 | Hủy trước 12 giờ | a.txt | Cao |\n| BR02 | Đổi được 2 lần | b.txt | Thấp |\n| BR03 | Nhắc qua email | c.txt | Thấp |\n";
  const found = compare(before, after);
  expect(told(found)).toEqual([
    "~1 Mã | Quy tắc | [-Ghi chú-]{+Nguồn+} | +0(Mức)",
    "~2 BR01 | Hủy trước [-24-]{+12+} giờ | [-cũ-]{+a.txt+} | +0(Cao)",
    "~3 BR02 | Đổi được 2 lần | {+b.txt+} | +0(Thấp)",
    "+4 BR03 | Nhắc qua email | c.txt | +0(Thấp)",
  ]);
  comesBack(found, before, after);
  const [first, second] = ["| Mã | Tên |\n|---|---|\n| A | Một |\n", "| Mã | Mức | Tên |\n|---|---|---|\n| A | Cao | Một |\n"];
  expect(told(compare(first, second))).toEqual(["= Mã | +0(Mức) | Tên", "= A | +0(Cao) | Một"]);
  expect(told(compare(second, first))).toEqual(["= Mã | -0(Mức) | Tên", "= A | -0(Cao) | Một"]);
  comesBack(compare(second, first), second, first);
});

test("the numbers of steps are not different after a new step", () => {
  const steps = (...names: string[]) => `| Bước | Thao tác |\n|---|---|\n${names.map((name, at) => `| ${at + 1} | ${name} |\n`).join("")}`;
  const before = steps("Mở trang đặt lịch", "Chọn bác sĩ", "Xác nhận");
  const after = steps("Mở trang đặt lịch", "Đăng nhập", "Chọn bác sĩ", "Nhập lý do khám", "Xác nhận");
  const found = compare(before, after);
  expect(told(found)).toEqual(["+0 2 | Đăng nhập", "+1 4 | Nhập lý do khám"]);
  expect(found.without(new Set([0]))).toBe(steps("Mở trang đặt lịch", "Chọn bác sĩ", "Nhập lý do khám", "Xác nhận"));
  comesBack(found, before, after);
  const list = compare("1. Mở trang\n2. Xác nhận lịch\n", "1. Mở trang\n2. Đăng nhập\n3. Xác nhận lịch\n");
  expect(told(list)).toEqual(["+0 Đăng nhập"]);
  expect(list.without(new Set([0]))).toBe("1. Mở trang\n2. Xác nhận lịch\n");
});

test("groups of rows and the name of a table are compared like other rows", () => {
  const table = (name: string, group: string, row: string) =>
    `| ${name} | | |\n|---|---|---|\n| **Mã** | **Bước** | **Kết quả** |\n| # ${group} |\n| TC01 | Mở trang | ${row} |\n`;
  const [before, after] = [table("Đặt lịch", "Giao diện", "Hiện đủ ô"), table("Đặt lịch khám", "Giao diện chung", "Hiện đủ nút")];
  const found = compare(before, after);
  expect(told(found)).toEqual(["~0 Đặt lịch{+ khám+}", "~1 Giao diện{+ chung+}", "~2 TC01 | Mở trang | Hiện đủ [-ô-]{+nút+}"]);
  comesBack(found, before, after);
});

test("a diagram is changed as a whole", () => {
  const drawn = (lines: string) => `Mở đầu\n\n\`\`\`usecase\n${lines}\n\`\`\`\n\n*Hình 1*\n\nHết.\n`;
  const before = drawn("Khách -> UC01\nUC01: Đặt lịch");
  const after = drawn("Hệ thống: An Tâm\nKhách -> UC01, UC02\nUC01: Đặt lịch\nUC02: Hủy lịch").replace("Hết.", "Kết thúc.");
  const found = compare(before, after);
  expect(told(found)).toEqual(["-0 <diagram Khách -> UC01>", "+0 <diagram Hệ thống: An Tâm>", "-1 Hết.", "+1 Kết thúc."]);
  comesBack(found, before, after);
  expect(compare("Mở đầu\n\nHết.\n", before).units).toBe(1);
});

test("changes in LaTeX are the same as in any other document", () => {
  const text = (word: string, more = "") => String.raw`\section{Quy tắc}\label{sec:a}
Hủy trước \textbf{${word}} giờ, xem \autoref{tab:b}.

\begin{datatable}[Các quy tắc\label{tab:b}]{W{.2}|X}{\textbf{Mã} & \textbf{Quy tắc}}
BR01 & Tối đa 5\% \\\hline
${more}\end{datatable}
`;
  const [before, after] = [text("24"), text("12", "BR02 & Nhắc \\texttt{e\\_mail} \\\\\\hline\n")];
  const found = compare(before, after, "latex");
  expect(told(found)).toEqual(["~0 Hủy trước [-24-]{+12+} giờ, xem Bảng 1.", "+1 BR02 | Nhắc e_mail"]);
  comesBack(found, before, after, "latex");
  // A name for references, and what is only written for LaTeX, is nothing that people see.
  expect(compare(before, before.replaceAll("sec:a", "sec:c").replace("Hủy", "% ghi chú\nHủy"), "latex")).toMatchObject({ units: 0, same: false });
});

test("a table can get a name, and lose it", () => {
  const table = (name: string) => String.raw`\begin{datatable}${name}{X|X}{\textbf{Mã} & \textbf{Tên}}
A & Một \\\hline
\end{datatable}
`;
  const [before, after] = [table(""), table("[Danh sách]")];
  const found = compare(before, after, "latex");
  expect(told(found)).toEqual(["+0 Danh sách"]);
  comesBack(found, before, after, "latex");
  comesBack(compare(after, before, "latex"), after, before, "latex");
});

test("the title page is compared fact by fact", () => {
  const cover = (version: string, more = "") => `\\cover{title={Tài liệu}, version=${version}${more}}\n\nMột.\n`;
  const [before, after] = [cover("1.0"), cover("1.1", ", author={An}")];
  const found = compare(before, after, "latex");
  expect(told(found).sort()).toEqual(["~0 [-1.0-]{+1.1+}", "~1 {+An+}"]);
  comesBack(found, before, after, "latex");
});

test("tables with joined cells are compared cell by cell while their form stays", () => {
  const table = (word: string, row = "") => String.raw`\begin{tabular}{|l|c|c|}
\hline
\textbf{Nhóm} & \multicolumn{2}{c|}{\textbf{Số lượng}} \\ \hline
\multirow{2}{*}{Mượn} & Học sinh & ${word} \\ \cline{2-3}
 & Giáo viên & 10 \\ \hline
${row}\end{tabular}
`;
  const [before, after] = [table("3"), table("5")];
  const found = compare(before, after, "latex");
  expect(told(found)).toEqual(["~0 Mượn | Học sinh | [-3-]{+5+}"]);
  comesBack(found, before, after, "latex");
  const more = table("3", "Trả & Học sinh & 7 \\\\ \\hline\n");
  expect(compare(before, more, "latex").units).toBe(1);
  comesBack(compare(before, more, "latex"), before, more, "latex");
});

test("the places of changes are lines of the newer text", () => {
  const before = "# SRS\n\nMột\n\nHai\n\nBa\n\nBốn\n";
  const after = "# SRS\n\nMột\n\nBa nữa là ba\n\nBốn\n";
  const line = (text: string) => after.split("\n").indexOf(text) + 1;
  // What is gone was above the next line.
  expect(compare("Đầu\n\n# SRS\n", "# SRS\n").places).toEqual([{ unit: 0, line: 1, gone: true, words: "SRS" }]);
  expect(compare("# SRS\n\nCuối\n", "# SRS\n").places).toEqual([{ unit: 0, line: 1, gone: true, words: "SRS" }]);
  expect(compare(before, after).places).toEqual([
    { unit: 0, line: line("Ba nữa là ba"), gone: true, words: "Ba nữa là ba" },
    { unit: 1, line: line("Ba nữa là ba"), gone: false, words: "Ba nữa là ba" },
  ]);
  const table = "| Mã | Tên |\n|---|---|\n| A | Một |\n| B | Hai |\n";
  expect(compare("Đầu\n", `Đầu\n\n${table}`).places.map(({ unit, line }) => [unit, line])).toEqual([
    [0, 3],
    [0, 5],
    [0, 6],
  ]);
});
