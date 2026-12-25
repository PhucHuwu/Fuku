import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { expect, test } from "vitest";
import { fold, groupsAround, groupsOf, hasGroups, isSigned, isSteps, tableRows, type Written } from "./grid";
import { documentMarks } from "./logic";

const lines = (...all: string[]) => all.join("\n");

/** The tables of a text as they reach the page. */
function drawn(text: string): { html: string; tables: Written[] } {
  const tables: Written[] = [];
  const table = ({ node, children }: { node?: unknown; children?: React.ReactNode }) => {
    tables.push(node as Written);
    return createElement("table", { className: isSteps(node as Written) ? "numbered" : undefined }, children);
  };
  const plugins = { remarkPlugins: [remarkGfm, documentMarks], rehypePlugins: [tableRows], components: { table, button: () => null } };
  const html = renderToStaticMarkup(createElement(Markdown, plugins, text));
  return { html: html.replace(/>\s+</g, "><"), tables };
}

/** Each row in short: what it is, the lines it comes from, and its cells. */
const rows = (html: string) =>
  [...html.matchAll(/<tr([^>]*)>(.*?)<\/tr>/gs)].map(([, about, cells]) => {
    const kind = /data-row="(\w+)"/.exec(about!)?.[1] ?? /data-level="(\d)"/.exec(about!)?.[1] ?? (cells!.startsWith("<th") ? "head" : "cells");
    const words = [...cells!.matchAll(/<t[dh]([^>]*)>(.*?)<\/t[dh]>/gs)].map(
      ([, span, text]) => (/colSpan="(\d+)"/i.exec(span!)?.[1] ?? "") + text!.replace(/<[^>]+>/g, ""),
    );
    return `${kind} ${/data-lines="([\d-]+)"/.exec(about!)?.[1]} ${words.join("|")}`;
  });

test("rows can name the group that follows", () => {
  const { html, tables } = drawn(
    lines(
      "| Mã | Mục đích | Kết quả |",
      "|---|---|---|",
      "| ## Giao diện |",
      "| #### Textbox **Email** | | |",
      "| TC_01 | Bỏ trống | Báo lỗi |",
      "| | #### Nút Lưu | |",
      "| TC_02 | #1 | |",
    ),
  );
  expect(rows(html)).toEqual([
    "head 1-1 Mã|Mục đích|Kết quả",
    "0 3-3 3Giao diện",
    "1 4-4 3Textbox Email",
    "cells 5-5 TC_01|Bỏ trống|Báo lỗi",
    "1 6-6 3Nút Lưu",
    "cells 7-7 TC_02|#1|",
  ]);
  expect(html).toContain("<strong>Email</strong>");
  expect(hasGroups(tables[0]!)).toBe(true);
  // A table may do without names of columns.
  const bare = drawn(lines("| # Đăng nhập | |", "|---|---|", "| Email | Bắt buộc |")).html;
  expect(rows(bare)).toEqual(["0 1-1 2Đăng nhập", "cells 3-3 Email|Bắt buộc"]);
  expect(bare).toContain("<colgroup><col/><col/></colgroup>");
});

test("other rows with a hash or with one cell stay as they are", () => {
  const { html, tables } = drawn(
    lines("| Mã | Tên | Số |", "|---|---|---|", "| #1 | | |", "| # | | |", "| `# x` | | |", "| ####### x | | |", "| # A | b | |", "| **Tổng** | | |"),
  );
  expect(rows(html).slice(1)).toEqual(["cells 3-3 #1||", "cells 4-4 #||", "cells 5-5 # x||", "cells 6-6 ####### x||", "cells 7-7 # A|b|", "cells 8-8 Tổng||"]);
  expect(hasGroups(tables[0]!)).toBe(false);
  expect(rows(drawn(lines("| Việc |", "|---|", "| # A |")).html)).toEqual(["head 1-1 Việc", "cells 3-3 # A"]);
});

test("a table can have a name above its columns", () => {
  const { html } = drawn(lines("| Request body | | |", "|---|---|---|", "| **STT** | **Tên trường** | **Kiểu** |", "| 1 | email | String |"));
  expect(rows(html)).toEqual(["title 1-1 3Request body", "head 3-3 STT|Tên trường|Kiểu", "cells 4-4 1|email|String"]);
  expect(rows(drawn(lines("| Đầu vào | |", "|---|---|", "| email | String |")).html)).toEqual(["title 1-1 2Đầu vào", "cells 3-3 email|String"]);
  // Nobody writes a row without words on purpose, but the first column of a comparison has no name.
  expect(rows(drawn(lines("| | |", "|---|---|", "| Dự án | An Tâm |")).html)).toEqual(["cells 3-3 Dự án|An Tâm"]);
  expect(rows(drawn(lines("| | Bản cũ |", "|---|---|", "| Hạn hủy | 24 giờ |")).html)[0]).toBe("head 1-1 |Bản cũ");
});

test("a numbered list below the names of two columns is a table of steps", () => {
  const text = lines(
    "| STT | Xử lý |",
    "|---|---|",
    "",
    "3. Kiểm tra `email`:",
    "   - Bỏ trống: báo lỗi.",
    "",
    "   | Mã | Lỗi |",
    "   |---|---|",
    "   | 01 | Trống |",
    "4. Lưu.",
    "",
    "Xong.",
  );
  const { html, tables } = drawn(text);
  expect(tables.map(isSteps)).toEqual([true, false]);
  expect(html).toContain('<tr data-lines="1-1"><th>STT</th><th>Xử lý</th></tr>');
  expect(html).toContain('<tr data-lines="4-9"><td>3</td><td><p data-lines="4-4">Kiểm tra <code>email</code>:</p><ul>');
  expect(html).toMatch(/<tr data-lines="10-10"><td>4<\/td><td><p[^>]*>Lưu.<\/p><\/td><\/tr><\/tbody><\/table><p[^>]*>Xong/);
  // Other lists stay below their table.
  expect(drawn(lines("| STT | Xử lý |", "|---|---|", "", "- Lưu.")).tables.map(isSteps)).toEqual([false]);
  expect(drawn(lines("| STT | Xử lý |", "|---|---|", "| 1 | Lưu |", "", "1. Gửi.")).tables.map(isSteps)).toEqual([false]);
});

test("a table for signatures is known by its row of notes", () => {
  const table = (...rows: string[]) => drawn(lines(rows[0]!, "|---|---|", ...rows.slice(1))).tables.map(isSigned)[0];
  expect(table("| BÊN A | BÊN B |", "| (Ký, ghi rõ họ tên) | (ký tên) |")).toBe(true);
  expect(table("| Mã | Tên |", "| (Ký) | Đặt lịch |")).toBe(false);
  expect(table("| (Ký) | (Ký) |")).toBe(false);
  expect(rows(drawn(lines("| Người lập | |", "|---|---|", "| (Ký, ghi rõ họ tên) | (Ký) |")).html)[0]).toBe("head 1-1 Người lập|");
});

test("groups fold with all that they hold", () => {
  const row = (words: string, level?: string) => {
    const fold = { open: "", setAttribute: (_: string, open: string) => (fold.open = open) };
    return { textContent: words, dataset: { level }, hidden: false, fold, contains: (other: unknown) => other === words, querySelector: () => fold };
  };
  const all = [row("0"), row("Giao diện", "0"), row("1"), row("Email", "1"), row("2"), row("Email", "1"), row("3"), row("Bảo mật", "0"), row("4")];
  const table = { tBodies: [{ rows: all }] } as unknown as HTMLTableElement;
  const shown = () => all.filter((one) => !one.hidden).map((one) => one.textContent + (one.dataset.level && one.fold.open === "false" ? "+" : ""));
  const groups = groupsOf(table);
  // Two groups can have the same name.
  expect(new Set(groups).size).toBe(4);
  fold(table, new Set([groups[2]!]));
  expect(shown()).toEqual(["0", "Giao diện", "1", "Email", "2", "Email+", "Bảo mật", "4"]);
  fold(table, new Set(groups));
  expect(shown()).toEqual(["0", "Giao diện+", "Bảo mật+"]);
  expect(groupsAround(table, "3" as unknown as Node)).toEqual([groups[0], groups[2]]);
  expect(groupsAround(table, "0" as unknown as Node)).toEqual([]);
  fold(table, new Set());
  expect(shown()).toHaveLength(9);
});
