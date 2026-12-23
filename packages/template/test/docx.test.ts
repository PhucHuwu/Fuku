import assert from "node:assert/strict";
import { describe, test } from "node:test";
import PizZip from "pizzip";
import { checkLabels, readOutline, render, TemplateError, type Data, type Labels, type Template } from "../src/index.ts";
import { fixture, hiddenText, linesOf, partText, rawText } from "./helpers.ts";
import { srsPlain, srsUseCase } from "./labels.ts";

const SAMPLES = [
  { file: "srs-use-case.docx", labels: srsUseCase, counts: { lich_su: 3, ds_thuat_ngu: 3, ds_tac_nhan: 3, phan_he: 2, use_case: 4, phi_chuc_nang: 6, phan_quyen: 3 } },
  { file: "srs-plain.docx", labels: srsPlain, counts: { yeu_cau: 3 } },
];

function build(file: string, labels: Labels): { template: Template; data: Data; refilled: Uint8Array } {
  const { template, data, refilled, issues } = checkLabels(fixture(file), labels);
  assert.ok(template && data && refilled, issues.map((issue) => issue.message).join("\n"));
  return { template, data, refilled };
}

function errorsOf(file: string, labels: Labels): string {
  return checkLabels(fixture(file), labels)
    .issues.filter((issue) => issue.level === "error")
    .map((issue) => issue.message)
    .join("\n");
}

describe("Word round trip", () => {
  for (const { file, labels, counts } of SAMPLES) {
    test(`${file}: refilling the template gives back the sample`, () => {
      const result = checkLabels(fixture(file), labels());
      assert.deepEqual(result.issues.filter((issue) => issue.level === "error"), []);
      assert.deepEqual(result.counts, counts);
      const dropped = ["(hình)", "(mục lục)", "Chi phí tin nhắn"];
      const keep = (lines: string[]): string[] => lines.filter((line) => !dropped.some((d) => line.startsWith(d)) && !line.startsWith("[Chèn hình"));
      assert.deepEqual(keep(linesOf(result.refilled!)), keep(linesOf(fixture(file))));
    });
  }

  test("tracked changes are accepted, comments and authors are dropped", () => {
    const { template, refilled } = build("srs-use-case.docx", srsUseCase());
    assert.ok(linesOf(refilled).some((line) => line.endsWith("làm cơ sở để thiết kế, lập trình và kiểm thử.")));
    for (const text of ["làm cơ sở để lập trình", "Công tác xã hội", "Phạm Thu Hà", "Reviewer", "python-docx"]) assert.ok(!hiddenText(template.file).includes(text), text);
  });

  test("no content of the old project is left in any part of the template", () => {
    for (const { file, labels } of SAMPLES) {
      const { template } = build(file, labels());
      const text = hiddenText(template.file).toLowerCase();
      for (const old of ["an tâm", "đặt lịch", "at-srs", "trần minh anh", "lê quốc huy", "uc-0", "bác sĩ", "nfr-0", "sông xanh", "ngô thị lan", "fr0", "thủ kho", "long an", "sắp hết hạn"]) assert.ok(!text.includes(old), `${file}: ${old}`);
    }
  });

  test("the picture that becomes a placeholder is deleted, the logo is kept", () => {
    const { template } = build("srs-use-case.docx", srsUseCase());
    const pictures = (file: Uint8Array): string[] => Object.keys(new PizZip(file).files).filter((name) => name.startsWith("word/media/") && !name.endsWith("/"));
    assert.equal(pictures(fixture("srs-use-case.docx")).length, 2);
    assert.equal(pictures(template.file).length, 1);
  });
});

describe("filling a Word template", () => {
  const steps = (n: number): Data[string] => Array.from({ length: n }, (_, i) => ({ kind: "number" as const, level: 0, text: `Bước ${i + 1}` }));
  const useCase = (code: string, n: number): Data => ({ ma_uc: code, ten_uc: `Chức năng ${code}`, tac_nhan_uc: "Thủ thư", mo_ta_uc: "Mô tả", tien_dieu_kien: "", luong_chinh: steps(n), luong_thay_the: [], quy_tac: [{ kind: "bullet", level: 0, text: "Quy tắc" }] });
  const content: Data = {
    ten_du_an: "Thư viện số",
    don_vi: "Trường Hoa Sen",
    ma_tai_lieu: "TV-02",
    lich_su: [],
    phan_he: [{ ten_phan_he: "Mượn trả", use_case: [useCase("M1", 5), useCase("M2", 1)] }, { ten_phan_he: "Tra cứu", use_case: [useCase("T1", 2)] }],
    phi_chuc_nang: [{ nhom_yeu_cau: "A", yeu_cau: "x" }, { nhom_yeu_cau: "", yeu_cau: "y" }, { nhom_yeu_cau: "B", yeu_cau: "z" }],
  };
  const fill = (data: Data): Uint8Array => render(build("srs-use-case.docx", srsUseCase()).template, data);

  test("project-wide values reach the cover, header, footer and text box", () => {
    const lines = linesOf(fill(content));
    for (const line of ["THƯ VIỆN SỐ", "TRƯỜNG HOA SEN", "Thư viện số – Đặc tả yêu cầu phần mềm", "Tài liệu nội bộ của Trường Hoa Sen"]) assert.ok(lines.includes(line), line);
    assert.ok(lines.some((line) => line.startsWith("TV-02")));
  });

  test("nested repeats keep their order and empty lists leave only the table header", () => {
    const lines = linesOf(fill(content));
    assert.deepEqual(lines.filter((line) => /^(Mượn trả|Tra cứu|[MT]\d – )/.test(line)), ["Mượn trả", "M1 – Chức năng M1", "M2 – Chức năng M2", "Tra cứu", "T1 – Chức năng T1"]);
    const history = lines.indexOf("Phiên bản | Ngày | Người sửa | Nội dung thay đổi");
    assert.equal(lines[history + 1], "Mục lục");
  });

  test("numbered steps start again from 1 in every use case", () => {
    const file = fill(content);
    const document = partText(file, "word/document.xml");
    const lists = [...document.matchAll(/<w:p>(?:(?!<\/w:p>).)*?<w:numId w:val="(\d+)"\/>(?:(?!<\/w:p>).)*?>Bước 1</gs)].map((m) => m[1]!);
    assert.equal(lists.length, 3);
    assert.equal(new Set(lists).size, 3);
    const numbering = partText(file, "word/numbering.xml");
    for (const id of lists.slice(1)) assert.match(numbering, new RegExp(`<w:num w:numId="${id}">(?:(?!</w:num>).)*<w:startOverride w:val="1"/>`, "s"));
  });

  test("a repeated group cell is merged with the one above when left empty", () => {
    const table = partText(fill(content), "word/document.xml").split("<w:tbl>").find((t) => t.includes(">Nhóm<"))!;
    const merges = table.split("<w:tr").slice(2).map((row) => /<w:vMerge(?: w:val="(\w+)")?\/>/.exec(row)).map((m) => (m ? (m[1] ?? "continue") : "none"));
    assert.deepEqual(merges, ["restart", "continue", "restart"]);
  });

  test("special characters are text, and characters Word cannot open are dropped", () => {
    const file = fill({ ...content, nguoi_lap: 'A & B <w:p> "C"\u0007\u0000\ud800' });
    assert.ok(linesOf(file).some((line) => line.startsWith('Người lập | A & B <w:p> "C"')));
    assert.ok(!/[\u0000-\u0008]/.test(rawText(file)));
  });

  test("a list the sample does not have is typed out instead of losing its order", () => {
    const lines = linesOf(fill({ ...content, pham_vi: [{ kind: "text", text: "Gồm:" }, { kind: "bullet", level: 0, text: "Mượn" }, { kind: "number", level: 0, text: "Một" }, { kind: "number", level: 0, text: "Hai" }] }));
    assert.deepEqual(lines.slice(lines.indexOf("Gồm:"), lines.indexOf("Gồm:") + 4), ["Gồm:", "Mượn", "1. Một", "2. Hai"]);
  });

  test("missing values are left empty instead of failing", () => {
    const file = fill({});
    assert.ok(linesOf(file).includes("Người lập | "));
    assert.ok(!hiddenText(file).includes("«"));
  });
});

describe("wrong labels are explained", () => {
  const change = (edit: (labels: Labels) => void): string => {
    const labels = srsUseCase();
    edit(labels);
    return errorsOf("srs-use-case.docx", labels);
  };
  const block = (labels: Labels, id: string): { id: string; text: string } => labels.blocks.find((b) => b.id === id)!;
  const repeat = (labels: Labels, name: string): Labels["repeats"][number] => labels.repeats.find((r) => r.name === name)!;

  const cases: [string, (labels: Labels) => void, RegExp][] = [
    ["an id that does not exist", (l) => (block(l, "b34").id = "b999"), /b999/],
    ["text that differs from the sample", (l) => (block(l, "b34").text = "Mã {{ma_uc}}: {{ten_uc}}"), /b34: "Mã \{\{ma_uc\}\}: \{\{ten_uc\}\}" không khớp với nội dung gốc "UC-01 – Đăng nhập"/],
    ["a field that is not declared", (l) => (block(l, "b7.r2.c2").text = "{{khong_co}}"), /"khong_co" ở b7\.r2\.c2 chưa được khai báo/],
    ["a field that is never used", (l) => l.blocks.splice(l.blocks.indexOf(block(l, "b7.r2.c2")), 1), /"phien_ban" đã khai báo nhưng không dùng/],
    ["two different values in one field", (l) => (block(l, "b7.r5.c2").text = "{{nguoi_lap}}"), /"nguoi_lap" có hai giá trị khác nhau: "Trần Minh Anh".*"Lê Quốc Huy"/],
    ["a repeat that covers the table header", (l) => (repeat(l, "ds_tac_nhan").region_from = "b27.r1"), /b27\.r1 "STT \| Tác nhân \| Vai trò" in đậm/],
    ["a repeat that stops one item early", (l) => (repeat(l, "phan_he").region_to = "b52"), /từ b53 "UC-04 – Hủy lịch" có cấu trúc của phần lặp "use_case"/],
    ["an example that spans two instances", (l) => (repeat(l, "use_case").example_to = "b40"), /không khớp ở b41.*phần lặp "use_case", bản mẫu b34–b40/],
    ["fixed text inside an example that other instances do not have", (l) => l.blocks.splice(l.blocks.indexOf(block(l, "b35.r2.c2")), 1), /không khớp ở b41\.r2\.c2/],
    ["ends on different levels", (l) => (repeat(l, "ds_tac_nhan").region_to = "b28"), /không cùng cấp/],
    ["a content area over a table", (l) => (l.contents[0]!.to = "b24"), /chứa bảng b24/],
    ["labels on instances other than the example", (l) => (l.contents[1] = { field: "quy_tac", from: "b43", to: "b43" }), /chỉ gán nhãn bên trong bản mẫu/],
    ["the same name for a field and a repeat", (l) => (repeat(l, "phan_he").name = "ten_du_an"), /vừa là tên trường vừa là tên phần lặp/],
  ];
  for (const [name, edit, expected] of cases) test(name, () => assert.match(change(edit), expected));

  test("all problems are reported in one go", () => {
    const text = change((l) => {
      block(l, "b34").text = "Sai {{ma_uc}} – {{ten_uc}}";
      block(l, "b7.r3.c2").id = "b7.r30.c2";
    });
    assert.match(text, /b34/);
    assert.match(text, /b7\.r30\.c2/);
  });

  test("old content that stays in fixed text is pointed out", () => {
    const labels = srsUseCase();
    labels.blocks = labels.blocks.filter((b) => b.id !== "b7.r3.c2");
    labels.fields = labels.fields.filter((f) => f.name !== "ngay_ban_hanh");
    const { issues, kept } = checkLabels(fixture("srs-use-case.docx"), labels);
    assert.ok(issues.some((i) => i.level === "warning" && i.id === "b7.r3.c2.1" && i.message.includes("ngày tháng")), JSON.stringify(issues));
    assert.ok(kept.some((k) => k.text === "15/03/2026"));
  });
});

describe("files that cannot be used", () => {
  const cases: [string, Uint8Array, RegExp][] = [
    ["not an Office file", new TextEncoder().encode("hello"), /không phải .docx, .xlsx/],
    ["the old .doc format or a password", Uint8Array.from([0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1]), /định dạng cũ.*mật khẩu/],
    ["another kind of zip file", new PizZip().file("a.txt", "x").generate({ type: "uint8array" }), /không phải file Word hay Excel/],
  ];
  for (const [name, data, message] of cases)
    test(name, () => assert.throws(() => readOutline(data), (error: Error) => error instanceof TemplateError && message.test(error.message)));
});
