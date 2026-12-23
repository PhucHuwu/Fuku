// Writes a document from start to finish in the real app, with a scripted model instead of a real account.
// node e2e/run.mjs <app> <web driver> [folder for screenshots]
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { openApp } from "./driver.mjs";
import { KEY, startFakeModel } from "./fake-model.mjs";

const [app, driver, pictures] = process.argv.slice(2);
const folder = mkdtempSync(join(tmpdir(), "Fuku thử nghiệm "));
const data = join(folder, "data");
const model = await startFakeModel(pictures ? 700 : 100);
const profile = join(folder, "web view");
const env = { ...process.env, FUKU_DATA: data, TAURI_WEBVIEW_AUTOMATION: "true", XDG_DATA_HOME: profile, WEBVIEW2_USER_DATA_FOLDER: profile };
const page = await openApp(resolve(app), driver, env);
let count = 0;
const picture = async (name) => {
  if (!pictures) return;
  mkdirSync(pictures, { recursive: true });
  await page.screenshot(join(pictures, `${++count}-${name}.png`));
};
const step = (name) => console.log(`- ${name}`);

try {
  step("connect an account");
  await page.see("Kết nối AI");
  await picture("connection");
  await page.clickOn('//label[contains(., "Khóa API hoặc máy chủ riêng")]');
  await page.clickOn('//option[text()="Máy chủ khác"]');
  await page.type("Địa chỉ máy chủ", model.url);
  await page.type("Tên model", "fake");
  await page.type('//input[@type="password"]', "wrong-key");
  await page.click("Lưu và kiểm tra kết nối");
  await page.find('//*[@role="alert"]');
  await picture("connection-refused");
  await page.type('//input[@type="password"]', KEY);
  await page.click("Lưu và kiểm tra kết nối");
  await page.see("Kết nối tốt");
  await picture("connected");
  const settings = readdirSync(data).filter((name) => name.endsWith(".json"));
  assert(!settings.some((name) => readFileSync(join(data, name), "utf8").includes(KEY)), "the key must not be in a file");
  await page.click("Bắt đầu");

  step("create a document");
  await page.type("Tên dự án", "Đặt lịch khám An Tâm");
  await page.type("Người lập", "Lan");
  await picture("new");
  await page.click("Tạo");
  await page.see("Kéo file vào đây");
  await picture("no-sources");
  const [{ id }] = await page.command("projects");
  const notes = join(folder, "Biên bản họp.txt");
  writeFileSync(notes, "Phòng khám An Tâm cần trang web đặt lịch.\n\nMỗi ca khám dài 20 phút.\n\nBệnh nhân hủy lịch trước 24 giờ.\n\nChỉ bác sĩ phụ trách xem được hồ sơ.\n\nPhòng khám nghỉ Chủ nhật.\n");
  writeFileSync(join(folder, "hỏng.docx"), "not a document");
  const problems = await page.command("add_sources", { id, files: [notes, notes, join(folder, "hỏng.docx")] });
  assert.equal(problems.length, 2, String(problems));
  const reopen = async () => {
    await page.click("Tất cả tài liệu");
    await page.click("Đặt lịch khám An Tâm");
  };
  await reopen();
  await page.click("Biên bản họp.txt");
  await page.see("Mỗi ca khám dài 20 phút.");
  await picture("sources");

  step("answer questions");
  await page.click("Cho AI đọc tài liệu");
  await page.see("Những điều cần hỏi bạn");
  await page.click("24 giờ");
  await picture("questions");
  await page.click("Lập danh sách chức năng");

  step("review the outline");
  await page.find('//input[@value="Nhắc lịch khám"]');
  await picture("outline");
  await page.click("Duyệt và viết nội dung");

  step("write, and stop in the middle");
  await page.find('//aside//span[contains(@class, "written")]');
  await picture("writing");
  await page.click("Dừng");
  await page.click("mục còn thiếu");
  await page.find('//aside[not(.//span[contains(@class, "missing")]) and not(.//span[@class="spinner"])]//li');
  await page.clickOn('//button[contains(@class, "entry")][contains(., "Đặt lịch khám")]');
  await page.see("Nguồn của mục này");
  await picture("section");
  await page.type("Mô tả", " Do người dùng thêm.");
  await page.clickOn('//button[contains(@class, "entry")][contains(., "phi chức năng")]');
  await page.see("Cần xác nhận");
  await picture("table");
  await page.clickOn('//button[contains(@class, "entry")][contains(., "Đặt lịch khám")]');
  await page.type('//input[@aria-label="Nhờ AI sửa mục này"]', "Thêm email xác nhận");
  await page.click("Sửa bằng AI");
  await page.find('//button[contains(., "Sửa bằng AI")][@disabled]');
  const written = async () => (await page.command("project", { id })).project.sections["UC01"];
  while ((await written()).version < 3) await new Promise((next) => setTimeout(next, 100));
  await page.see("Đã duyệt 0/6 mục");
  for (let done = 1; done <= 6; done++) {
    await page.clickOn('//article//button[normalize-space(.)="Duyệt"][not(@disabled)]');
    await page.see(`Đã duyệt ${done}/6 mục`);
  }

  step("export");
  await page.clickOn('//nav//button[contains(., "Xuất Word")]');
  await page.see("điểm cần xác nhận");
  await picture("export");
  const file = join(folder, "SRS.docx");
  await page.command("export_project", { id, file });
  assert.equal(readFileSync(file).subarray(0, 2).toString(), "PK");
  if (pictures) writeFileSync(join(pictures, "SRS.docx"), readFileSync(file));
  await page.clickOn('//nav//button[contains(., "Tài liệu nguồn")]');
  await page.see("đoạn chưa được dùng");
  await picture("unused-passages");
  await page.click("Tất cả tài liệu");
  await page.see("Đã viết 6/6 mục");
  await picture("home");
  console.log("The document was written from start to finish.");
} catch (error) {
  await page.screenshot(join(pictures ?? ".", "failure.png")).catch(() => undefined);
  throw error;
} finally {
  await page.close();
  model.stop();
  rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
}
