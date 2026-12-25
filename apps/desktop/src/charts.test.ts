import { expect, test } from "vitest";
import {
  chartOf,
  chartText,
  chartTitle,
  columnsOf,
  gridText,
  isDrawable,
  lookOf,
  planOf,
  planText,
  sortingOf,
  standingOut,
  tableIn,
  titleFor,
  withBlock,
  withLook,
  withPicture,
  written,
} from "./charts";

const lines = (...all: string[]) => all.join("\n");
const table = (text: string) => tableIn(text, 1, text.split("\n").length)!;
const columns = (text: string) => columnsOf(table(text));
const figures = (...cells: string[]) => columns(lines("| Mục | Số |", "|---|---|", ...cells.map((cell, at) => `| Dòng ${at} | ${cell} |`)))[1]!.figures;

const RESULTS = lines(
  "| Module | Tổng | Pass | Fail | Blocked | Tỷ lệ pass (%) |",
  "|---|---:|---:|---:|---:|---:|",
  "| Mượn trả [[a.xlsx:3]] | 126 | 118 | 6 | 2 | 93,7 |",
  "| **Bạn đọc** | 80 | 77 | 3 | 0 | 96,3 |",
  "| Báo cáo | 44 | 40 | 0 | 4 | 90,9 |",
  "| **Tổng cộng** | **250** | **235** | **9** | **6** | **94** |",
);

test("cells are read without marks and sources", () => {
  const { head, rows } = table(lines("| Mã | Tên \\| nhóm |", "|---|---|", "| `UC01` | *Mượn*<br>trả [[SRS.docx:4-6]] |", "| UC02 |"));
  expect(head).toEqual(["Mã", "Tên | nhóm"]);
  expect(rows).toEqual([
    ["UC01", "Mượn trả"],
    ["UC02", ""],
  ]);
  expect(tableIn("| A |\n| B |", 1, 2)).toBeNull();
});

test("only rows with cells count, not the names of the table and of groups", () => {
  const { head, rows } = table(lines("| Kết quả | |", "|---|---|", "| **Module** | **Pass** |", "| # Đợt 1 | |", "| A | 12 |", "| ## Bổ sung |", "| B | 7 |"));
  expect(head).toEqual(["Module", "Pass"]);
  expect(rows).toEqual([
    ["A", "12"],
    ["B", "7"],
  ]);
  // The first column of a comparison has no name.
  expect(table(lines("| | Bản cũ |", "|---|---|", "| **Tổng** | **3** |")).rows).toEqual([["Tổng", "3"]]);
});

test("figures are read as the whole column writes them", () => {
  expect(figures("1.250", "980", "2.100")).toEqual([1250, 980, 2100]);
  expect(figures("1,250", "980", "2,100")).toEqual([1250, 980, 2100]);
  expect(figures("0,125", "1,250")).toEqual([0.125, 1.25]);
  expect(figures("12,5", "1.250,75")).toEqual([12.5, 1250.75]);
  expect(figures("1,250.5", "12")).toEqual([1250.5, 12]);
  expect(figures("1 250 000", "-3", "+4")).toEqual([1250000, -3, 4]);
  expect(figures("118 (94%)", "–", "", "7")).toEqual([118, null, null, 7]);
});

test("columns with other things hold no figures", () => {
  for (const cells of [
    ["3/5", "4/5"],
    ["05/01/2026", "06/01/2026"],
    ["≤ 2 giây", "3 giây"],
    ["3 ngày", "2 tuần"],
    ["1, 2, 3", "4"],
    ["UC01", "UC02"],
    ["12", "chờ xác nhận"],
    ["", "-"],
  ]) {
    expect(figures(...cells), cells.join()).toBeNull();
  }
});

test("a unit stands in the name of a column or behind each figure", () => {
  const units = (head: string, ...cells: string[]) => {
    const { name, unit } = columns(lines(`| Mục | ${head} |`, "|---|---|", ...cells.map((cell) => `| A | ${cell} |`)))[1]!;
    return [name, unit];
  };
  expect(units("Chi phí (triệu đồng)", "12", "15")).toEqual(["Chi phí", "triệu đồng"]);
  expect(units("Pass (vòng 1)", "12", "15")).toEqual(["Pass (vòng 1)", ""]);
  expect(units("Thời gian", "12 ms", "15 ms")).toEqual(["Thời gian", "ms"]);
  expect(units("Độ phủ", "95%", "0")).toEqual(["Độ phủ", "%"]);
  expect(units("% hoàn thành", "95", "20")).toEqual(["% hoàn thành", "%"]);
});

test("results become a chart of their parts, without the sums", () => {
  const all = columns(RESULTS);
  const { choice, look } = chartOf(all)!;
  expect(look.form).toBe("cột chồng");
  expect(chartText(all, choice, look)).toBe(
    lines("Kiểu: cột chồng", "Nhóm: Pass | Fail | Blocked", "Mượn trả: 118 | 6 | 2", "Bạn đọc: 77 | 3 | 0", "Báo cáo: 40 | 0 | 4"),
  );
  expect(chartTitle(all, choice)).toBe("Pass, fail, blocked theo module");
  expect(chartText(all, { ...choice, figures: [5], sorted: true }, { ...look, form: "thanh", unit: "%", bright: "Báo cáo", limit: "95", goal: "Mục tiêu" })).toBe(
    lines("Kiểu: thanh", "Đơn vị: %", "Nổi bật: Báo cáo", "Mốc: 95 | Mục tiêu", "Bạn đọc: 96,3", "Mượn trả: 93,7", "Báo cáo: 90,9"),
  );
});

test("the form follows from what the figures are about", () => {
  const form = (...all: string[]) => {
    const found = chartOf(columns(lines(...all)));
    return found && [found.look.form, found.choice.swapped];
  };
  expect(form("| Mức độ | Số lỗi |", "|---|---|", "| Critical | 2 |", "| Major | 7 |", "| Minor | 12 |")).toEqual(["tỷ lệ", false]);
  expect(form("| Tháng | Số lượt |", "|---|---|", "| T1/2026 | 200 |", "| T2/2026 | 240 |", "| T3/2026 | 190 |")).toEqual(["đường", false]);
  expect(form("| Năm | Số lượt |", "|---|---|", "| 2024 | 200 |", "| 2025 | 240 |", "| 2026 | 190 |")).toEqual(["đường", false]);
  expect(form("| Kết quả | Vòng 1 | Vòng 2 | Vòng 3 |", "|---|---|---|---|", "| Pass | 200 | 230 | 245 |", "| Fail | 40 | 15 | 3 |")).toEqual(["đường", true]);
  expect(form("| STT | Phòng ban | Số người |", "|---|---|---|", "| 1 | Kho | 4 |", "| 2 | Đọc | 6 |", "| 3 | Mượn | 9 |")).toEqual(["cột", false]);
  expect(form("| Mã | Yêu cầu | Số lỗi |", "|---|---|---|", "| UC01 | Đăng ký thẻ bạn đọc mới | 4 |", "| UC02 | Gia hạn thẻ đã hết hạn | 6 |")).toEqual(["thanh", false]);
  expect(form("| Mã | Tên | Độ dài |", "|---|---|---|", "| T1 | Họ tên | 50 |", "| T2 | Email | 255 |")).toBeNull();
  expect(form("| Mã | Tên |", "|---|---|", "| UC01 | Mượn |", "| UC02 | Trả |")).toBeNull();
  expect(form("| Mục | Số |", "|---|---|", "| A | 4 |", "| Tổng cộng | 4 |")).toBeNull();
  expect(form("| Mục | Ghi chú |", "|---|---|", "| A | 4 |", "| B | |")).toBeNull();
});

test("rows and columns can trade places", () => {
  const all = columns(lines("| Kết quả | Vòng 1 | Vòng 2 | Vòng 3 |", "|---|---|---|---|", "| Pass | 200 | 230 | 245 |", "| Fail | 40 | - | 3 |"));
  const { choice, look } = chartOf(all)!;
  expect(chartText(all, choice, look)).toBe(lines("Kiểu: đường", "Nhóm: Pass | Fail", "Vòng 1: 200 | 40", "Vòng 2: 230 | -", "Vòng 3: 245 | 3"));
  expect(chartText(all, { ...choice, swapped: false }, { ...look, form: "cột" })).toBe(
    lines("Kiểu: cột", "Nhóm: Vòng 1 | Vòng 2 | Vòng 3", "Pass: 200 | 230 | 245", "Fail: 40 | - | 3"),
  );
});

test("figures are written so that none can be taken for thousands", () => {
  expect([1250, 95.5, 1.125, 0.125, -3, null].map(written)).toEqual(["1250", "95,5", "1,1250", "0,1250", "-3", "-"]);
});

test("the look of a chart changes, but not its figures", () => {
  const text = lines("Kiểu: thanh", "Nhóm: Pass | Fail", "Mốc: 90 | Mục tiêu", "Mốc: 50", "Mượn trả: 118 | 6", "10:30: 3 | 4");
  expect(lookOf(text)).toEqual({ look: { form: "thanh", unit: "", bright: "", limit: "90", goal: "Mục tiêu" }, groups: ["Pass", "Fail"], rows: ["Mượn trả", "10:30"] });
  expect(withLook(text, { form: "tỷ lệ", unit: "ca", bright: "Fail", limit: "", goal: "Mục tiêu" })).toBe(
    lines("Kiểu: tỷ lệ", "Đơn vị: ca", "Nổi bật: Fail", "Nhóm: Pass | Fail", "Mốc: 50", "Mượn trả: 118 | 6", "10:30: 3 | 4"),
  );
  expect(lookOf("Kiểu: Tỉ lệ\nA: 1").look.form).toBe("tỷ lệ");
  expect(lookOf("Kiểu: pie\nA: 1").look.form).toBeNull();
});

test("only what can stand out in a chart is offered", () => {
  const [groups, rows] = [
    ["Pass", "Fail"],
    ["Mượn trả", "Bạn đọc"],
  ];
  expect(standingOut("cột", groups, rows)).toEqual(groups);
  expect(standingOut("cột", [], rows)).toEqual(rows);
  expect(standingOut("đường", groups, rows)).toEqual(groups);
  expect(standingOut("đường", [], rows)).toEqual([]);
});

test("a table of work with its days becomes a plan", () => {
  const all = columns(
    lines(
      "| Giai đoạn | Công việc | Bắt đầu | Kết thúc | Tiến độ | Người làm |",
      "|---|---|---|---|---|---|",
      "| Khảo sát: vòng 1 | Phỏng vấn | 05/01/2026 | 09/01/2026 | 100% | BA, Tester |",
      "| | Viết BRD | 12/01/2026 | 23/01/2026 | Đang làm | BA |",
      "| Nghiệm thu | Ký biên bản | 27/02/2026 | 27/02/2026 | Chưa làm | - |",
    ),
  );
  const plan = planOf(all)!;
  expect(plan).toEqual({ name: 1, phase: 0, from: 2, to: 3, done: 4, who: 5, today: false });
  expect(planText(all, { ...plan, today: true }, new Date(2026, 0, 19))).toBe(
    lines(
      "Ngày báo cáo: 19/01/2026",
      "Khảo sát: vòng 1:",
      "Phỏng vấn: 05/01/2026 - 09/01/2026 | 100% | BA, Tester",
      "Viết BRD: 12/01/2026 - 23/01/2026 | BA",
      "Nghiệm thu",
      "Ký biên bản: 27/02/2026 | 0%",
    ),
  );
  expect(chartOf(all)).toBeNull();
});

test("a plan may have its time in one column, and rows that only name a phase", () => {
  const all = columns(
    lines("| STT | Hạng mục | Thời gian |", "|---|---|---|", "| 1 | Chuẩn bị | |", "| 1.1 | Khảo sát | 05/01 - 09/01 |", "| 1.2 | Demo | 12/01 |", "| 2 | Trống | |"),
  );
  const text = planText(all, planOf(all)!, new Date(2026, 5, 1));
  expect(text).toBe(lines("Năm: 2026", "Chuẩn bị", "Khảo sát: 05/01 - 09/01", "Demo: 12/01"));
  const counted = columns(lines("| Việc | Thời gian |", "|---|---|", "| Khảo sát | Tuần 1 - Tuần 2 |", "| Demo | Tuần 3 |"));
  expect(planText(counted, planOf(counted)!)).toBe(lines("Khảo sát: Tuần 1 - Tuần 2", "Demo: Tuần 3"));
  // Figures are no days.
  expect(planOf(columns(lines("| Việc | Giờ |", "|---|---|", "| A | 12.5 |", "| B | 10.5 |")))).toBeNull();
});

test("a table of risks becomes a grid", () => {
  const all = columns(
    lines(
      "| Mã | Rủi ro | Khả năng xảy ra | Ảnh hưởng | Ứng phó |",
      "|---|---|---|---|---|",
      "| R-01 | Chưa quen máy | Cao | Cao (4) | Tập huấn |",
      "| R-02 | Mất điện | thấp | Cao | UPS |",
    ),
  );
  const sorting = sortingOf(all)!;
  expect(sorting).toEqual({ kind: "rủi ro", id: 0, name: 1, up: 2, across: 3 });
  expect(gridText(all, sorting)).toBe(
    lines(
      "Kiểu: rủi ro",
      "Dọc: Khả năng xảy ra = Thấp | Trung bình | Cao",
      "Ngang: Ảnh hưởng = Thấp | Trung bình | Cao",
      "R-01 Chưa quen máy: Cao | Cao",
      "R-02 Mất điện: Thấp | Cao",
    ),
  );
});

test("levels can be numbers, and two are enough for other grids", () => {
  const numbers = columns(lines("| Rủi ro | Xác suất | Tác động |", "|---|---|---|", "| Trễ | 3 - Có thể | 5 |", "| Mất điện | 1 | 2 |"));
  expect(gridText(numbers, sortingOf(numbers)!)).toBe(
    lines("Kiểu: rủi ro", "Dọc: Xác suất = 1 | 2 | 3. Có thể", "Ngang: Tác động = 1 | 2 | 3 | 4 | 5", "Trễ: 3. Có thể | 5", "Mất điện: 1 | 2"),
  );
  const people = columns(lines("| Stakeholder | Ảnh hưởng | Quan tâm |", "|---|---|---|", "| Giám đốc | Cao | Thấp |", "| Thủ thư | Thấp | Cao |"));
  expect(gridText(people, sortingOf(people)!)).toBe(
    lines("Kiểu: stakeholder", "Dọc: Ảnh hưởng = Thấp | Cao", "Ngang: Quan tâm = Thấp | Cao", "Giám đốc: Cao | Thấp", "Thủ thư: Thấp | Cao"),
  );
});

test("only tables with something to draw are offered", () => {
  expect(isDrawable(table(RESULTS))).toBe(true);
  expect(isDrawable(table(lines("| Mã | Mô tả |", "|---|---|", "| A | B |", "| C | D |")))).toBe(false);
  expect(isDrawable(null)).toBe(false);
});

const DOCUMENT = lines(
  "# Báo cáo",
  "Theo Hình 1 và ảnh [[Hình 2.png:1]] thì ổn, chi tiết ở Hình 2.",
  "",
  "```flowchart",
  "Bắt đầu -> Hình 2",
  "```",
  "*Hình 1. Quy trình*",
  "",
  "**Bảng 1. Kết quả theo module**",
  "",
  "| Module | Pass |",
  "|---|---|",
  "| A | 1 |",
  "| B | 2 |",
  "## Khác",
  "![Hình 2](Hình 2.png)",
  "*Hình 2. Màn hình*",
);
const TABLE = tableIn(DOCUMENT, 11, 14)!;
const picture = { kind: "chart", text: "A: 1\nB: 2", caption: "Kết quả theo module", above: false };

test("a picture below a table takes its number, and later ones move on", () => {
  expect(titleFor(DOCUMENT, TABLE, "Khác")).toBe("Kết quả theo module");
  const { text, line } = withPicture(DOCUMENT, TABLE, picture);
  const found = text.split("\n");
  expect(line).toBe(16);
  expect(found.slice(13, 23)).toEqual(["| B | 2 |", "", "```chart", "A: 1", "B: 2", "```", "", "*Hình 2. Kết quả theo module*", "", "## Khác"]);
  expect(found[1]).toBe("Theo Hình 1 và ảnh [[Hình 2.png:1]] thì ổn, chi tiết ở Hình 3.");
  expect(found[4]).toBe("Bắt đầu -> Hình 2");
  expect(found.slice(23)).toEqual(["![Hình 3](Hình 2.png)", "*Hình 3. Màn hình*"]);
});

test("a picture above a table stands before its caption", () => {
  const { text, line } = withPicture(DOCUMENT, TABLE, { ...picture, above: true });
  expect(line).toBe(9);
  expect(text.split("\n").slice(6, 17)).toEqual([
    "*Hình 1. Quy trình*",
    "",
    "```chart",
    "A: 1",
    "B: 2",
    "```",
    "",
    "*Hình 2. Kết quả theo module*",
    "",
    "**Bảng 1. Kết quả theo module**",
    "",
  ]);
});

test("figures that are numbered in another way keep their numbers", () => {
  const caption = (text: string) =>
    withPicture(text, tableIn(text, 1, 4)!, picture)
      .text.split("\n")
      .find((line) => line.includes("Kết quả"));
  const own = "| M | P |\n|---|---|\n| A | 1 |\n| B | 2 |\n\n";
  expect(caption(own)).toBe("*Hình 1. Kết quả theo module*");
  expect(caption(`${own}*Hình 2.1. Sơ đồ*`)).toBe("*Kết quả theo module*");
  expect(caption(`${own}*Hình 3. Sơ đồ*`)).toBe("*Kết quả theo module*");
  expect(caption(`${own}*Hình 1. Sơ đồ*\n*Hình 2. Luồng*\nXem hình 1 và 2.`)).toBe("*Kết quả theo module*");
  expect(withPicture(own, tableIn(own, 1, 4)!, { ...picture, caption: "" }).text).not.toContain("*");
});

test("a table in a list keeps its place there", () => {
  const text = "- Kết quả:\n\n  | M | P |\n  |---|---|\n  | A | 1 |\n  | B | 2 |\n- Sau";
  const { text: next } = withPicture(text, tableIn(text, 3, 6)!, { ...picture, caption: "" });
  expect(next.split("\n").slice(5)).toEqual(["  | B | 2 |", "", "  ```chart", "  A: 1", "  B: 2", "  ```", "", "- Sau"]);
  expect(withBlock(next, 8, 11, "B: 3")).toBe(next.replace("  A: 1\n  B: 2", "  B: 3"));
});
