import { expect, test } from "vitest";
import { compare, type Comparison } from "./changes";

/** The changes in one line each, with the number of their unit. */
const told = ({ changes }: Comparison) =>
  changes.map(({ mark, parts, unit }) => {
    const text = parts.map((part) => (part.mark ? `<${part.mark} ${part.text}>` : part.text)).join("");
    return mark ? `${mark} ${unit}: ${text}` : text;
  });

test("versions are compared word by word", () => {
  const before = "# SRS\n\nMột\n\nHai\n\nBa\n\n| UC01 | Đặt lịch |\n|---|---|\n| UC02 | Hủy trước 24 giờ [[a.txt:1]] |";
  const after = before.replace("24 giờ", "12 giờ") + "\n\nThêm mới";
  const found = compare(before, after);
  expect(told(found)).toEqual(["", "Ba", "UC01 | Đặt lịch", "changed 0: UC02 | Hủy trước <removed 24><added 12> giờ (a.txt:1)", "added 1: Thêm mới"]);
  expect(found.units).toBe(2);
  expect(compare(before, before)).toMatchObject({ changes: [], units: 0 });
  expect(told(compare("Bệnh nhân chọn ca", "Kết quả"))).toEqual(["removed 0: Bệnh nhân chọn ca", "added 0: Kết quả"]);
});

test("changes in LaTeX are shown without most of its commands", () => {
  const text = (word: string) => String.raw`\subsection{UC01}
Một \textbf{${word}} & 5\% \\\hline`;
  expect(told(compare(text("hai"), text("ba"), true))).toEqual(["UC01", "changed 0: Một <removed hai><added ba> | 5%"]);
});

test("each change can be taken back without the others", () => {
  const before = "# SRS\n\nMỗi ca dài 20 phút.\n\n| Mã | Quy tắc |\n|---|---|\n| BR01 | Hủy trước 24 giờ |\n| BR02 | Đổi được 2 lần |\n\nHết.\n";
  const after =
    "# SRS\n\nMỗi ca dài 30 phút.\n\n| Mã | Quy tắc |\n|---|---|\n| BR01 | Hủy trước 24 giờ |\n| BR03 | Nhắc lịch qua email |\n| BR04 | Khách mới trả trước |\n\n## Phụ lục\n\nBảng giá.\n\nHết.\n";
  const found = compare(before, after);
  expect(told(found).filter((line) => /^\w+ \d/.test(line))).toEqual([
    "changed 0: Mỗi ca dài <removed 20><added 30> phút.",
    "removed 1: BR02 | Đổi được 2 lần",
    "added 1: BR03 | Nhắc lịch qua email",
    "added 1: BR04 | Khách mới trả trước",
    "added 1: Phụ lục",
    "added 1: Bảng giá.",
  ]);
  expect(found.without(new Set())).toBe(after);
  expect(found.without(new Set([0, 1]))).toBe(before);
  expect(found.without(new Set([0]))).toBe(after.replace("30 phút", "20 phút"));
  expect(found.without(new Set([1]))).toBe(before.replace("20 phút", "30 phút"));
});

test("rows of a table and items of a list stand for themselves", () => {
  const head = "| Mã | Quy tắc |\n|---|---|\n| BR01 | Hủy trước 24 giờ |\n";
  const before = `${head}| BR02 | Đổi được 2 lần |\n\n- An\n- Bình\n\nHết.`;
  const after = `${head}| BR05 | Nhắc lịch qua email |\n| BR06 | Khách mới trả trước |\n\n- An\n- Bình\n- Chi\n- Dung\n\nHết.`;
  const found = compare(before, after);
  expect(found.units).toBe(5);
  // The row that comes back stands in the table, not below it.
  expect(found.without(new Set([0, 2, 3]))).toBe(`${head}| BR02 | Đổi được 2 lần |\n| BR05 | Nhắc lịch qua email |\n\n- An\n- Bình\n- Dung\n\nHết.\n`);
  // What was there keeps its place, also when something new is gone from below it.
  expect(found.without(new Set([3, 4]))).toBe(after.replace("- Chi\n- Dung\n", "") + "\n");
});

test("a diagram is changed as a whole", () => {
  const drawn = (lines: string) => `Mở đầu\n\n\`\`\`usecase\n${lines}\n\`\`\`\n\n*Hình 1*\n\nHết.\n`;
  const before = drawn("Khách -> UC01\nUC01: Đặt lịch");
  const after = drawn("Hệ thống: An Tâm\nKhách -> UC01, UC02\nUC01: Đặt lịch\nUC02: Hủy lịch").replace("Hết.", "Kết thúc.");
  const found = compare(before, after);
  expect(found.units).toBe(2);
  expect(found.without(new Set([0]))).toBe(before.replace("Hết.", "Kết thúc."));
  expect(found.without(new Set([1]))).toBe(after.replace("Kết thúc.", "Hết."));
  const lines = found.places.map(({ unit, line }) => `${unit}: ${after.split("\n")[line - 1]}`);
  expect(lines).toEqual(["0: Hệ thống: An Tâm", "0: Khách -> UC01, UC02", "0: UC02: Hủy lịch", "1: Kết thúc."]);
  const added = compare("Mở đầu\n\nHết.\n", before);
  expect(added.units).toBe(1);
  const latex = (lines: string) => String.raw`\begin{usecase}
${lines}
\end{usecase}

Hết.`;
  expect(compare(latex("A -> UC01\nUC01: Đặt"), latex("B -> UC01\nUC01: Đặt\nUC02: Hủy"), true).units).toBe(1);
});

test("lines are recognised after something was put between them", () => {
  const before = "1. Mở trang đặt lịch\n2. Chọn bác sĩ và ca khám\n3. Xác nhận lịch hẹn";
  const after = "1. Mở trang đặt lịch\n2. Đăng nhập\n3. Chọn bác sĩ và ca khám\n4. Xác nhận lịch hẹn";
  expect(told(compare(before, after)).slice(1)).toEqual([
    "added 0: 2. Đăng nhập",
    "changed 1: <removed 2.><added 3.> Chọn bác sĩ và ca khám",
    "changed 2: <removed 3.><added 4.> Xác nhận lịch hẹn",
  ]);
});

test("the places of changes are lines of the newer text", () => {
  const before = "# SRS\n\nMột\n\nHai\n\nBa\n\nBốn\n";
  const after = "# SRS\n\nMột\n\nBa nữa là ba\n\nBốn\n";
  const line = (text: string) => after.split("\n").indexOf(text) + 1;
  // What is gone was above the next line.
  expect(compare("Đầu\n\n# SRS\n", "# SRS\n").places).toEqual([{ unit: 0, line: 1, gone: true }]);
  expect(compare("# SRS\n\nCuối\n", "# SRS\n").places).toEqual([{ unit: 0, line: 1, gone: true }]);
  const found = compare(before, after);
  expect(found.places).toEqual([
    { unit: 0, line: line("Ba nữa là ba"), gone: true },
    { unit: 1, line: line("Ba nữa là ba"), gone: false },
  ]);
  expect(compare(before, "").places).toEqual([]);
});
