// Writes documents by talking to the AI in the real app, with a scripted model instead of a real account.
// node e2e/run.mjs <app> <web driver> [folder for screenshots]
// Set WINDOW to something like 1000x680 to use a window of that size.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { openApp } from "./driver.mjs";
import { KEY, startFakeModel } from "./fake-model.mjs";

const [app, driver, pictures] = process.argv.slice(2);
const folder = mkdtempSync(join(tmpdir(), "Fuku thử nghiệm "));
const data = join(folder, "data");
const model = await startFakeModel(pictures ? 400 : 100);
const profile = join(folder, "web view");
const env = { ...process.env, FUKU_DATA: data, TAURI_WEBVIEW_AUTOMATION: "true", XDG_DATA_HOME: profile, WEBVIEW2_USER_DATA_FOLDER: profile };
const page = await openApp(resolve(app), driver, env);
const size = process.env.WINDOW?.split("x").map(Number);
if (size) await page.resize(...size);
let count = 0;
const picture = async (name) => {
  if (!pictures) return;
  mkdirSync(pictures, { recursive: true });
  await page.screenshot(join(pictures, `${++count}-${name}.png`));
};
const start = Date.now();
const step = (name) => console.log(`- ${name} (${Math.round((Date.now() - start) / 1000)} s)`);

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

  step("open a project");
  const project = join(folder, "Đặt lịch khám");
  const put = (path, text) => {
    mkdirSync(dirname(join(project, path)), { recursive: true });
    writeFileSync(join(project, path), text);
  };
  put("Biên bản họp.txt", "Phòng khám An Tâm cần trang web đặt lịch.\n\nMỗi ca khám dài 20 phút.\n\nChỉ bác sĩ phụ trách xem được hồ sơ.\n");
  put("src/booking.ts", "// Rules for appointments\nexport const CANCEL_BEFORE_HOURS = 24;\n");
  put(".env", "PASSWORD=1\n");
  // The dialog of the system cannot be tested. The app opens the last project when it starts.
  await page.command("open_project", { folder: project });
  await page.script("location.reload()");
  await page.see("Bạn cần tài liệu gì cho Đặt lịch khám?");
  await picture("new-chat");

  step("write a document with a skill");
  const message = '//textarea[@aria-label="Tin nhắn"]';
  const send = '//button[@aria-label="Gửi"]';
  await page.type(message, "/srs");
  await page.clickOn('//*[@role="option"][contains(., "Viết SRS")]');
  await page.see("Kỹ năng: Viết SRS");
  await picture("skill-chosen");
  await page.clickOn(send);
  await page.see("Đặc tả yêu cầu: Đặt lịch khám An Tâm");
  await picture("writing");
  await page.see("Bệnh nhân có được đổi lịch");
  await page.find(send);
  await picture("written");
  const asked = JSON.stringify(model.requests);
  assert(asked.includes("CANCEL_BEFORE_HOURS") && !asked.includes("PASSWORD"), "the agent sees the project but no passwords");

  step("look at a diagram");
  await page.find('//aside//img[contains(@alt, "Bệnh nhân: UC01 Đặt lịch khám, UC02 Hủy lịch khám. Dịch vụ email: UC01")]');
  await page.script('document.querySelector("aside .diagram").scrollIntoView({ block: "center" });');
  await page.shown("aside .diagram img");
  await picture("diagram");
  await page.clickOn('//aside//button[@title="Phóng to"]');
  await page.shown("dialog img");
  await picture("diagram-large");
  await page.clickOn('//dialog//button[@aria-label="Đóng"]');
  await page.clickOn('//aside//button[@title="Yêu cầu sửa sơ đồ này"]');
  await page.see("Đoạn đã chọn: “Hệ thống: Đặt lịch khám An Tâm");
  await page.clickOn('//div[@class="attached"]//button');

  step("look at a source");
  await page.clickOn('//aside//button[contains(@class, "cite")][contains(., "booking.ts")]');
  await page.find('//li[@class="chosen"][contains(., "CANCEL_BEFORE_HOURS")]');
  await picture("source");
  await page.clickOn('//aside//header//button[contains(., "Tài liệu")]');

  step("change a selected part");
  await page.find('//aside//li[contains(., "chọn ca và xác nhận")]');
  await page.script(
    'const item = [...document.querySelectorAll("aside li")].find((one) => one.textContent.includes("chọn ca và xác nhận")); getSelection().selectAllChildren(item);',
  );
  await page.click("Yêu cầu sửa đoạn này");
  await page.see("Đoạn đã chọn");
  await page.type(message, "Thêm email xác nhận");
  await picture("quote");
  await page.clickOn(send);
  await page.see("Hệ thống gửi email xác nhận.");
  await page.see("Bản 2/2");
  await page.see("Đã thêm bước gửi email");
  await page.find('//main//button[@aria-label="Gửi"]');
  await page.clickOn('//button[@aria-label="Bản trước"]');
  await page.see("Đây là bản cũ");
  await picture("old-version");

  step("change a document without the AI");
  const document = '//button[@aria-label="Thêm việc với tài liệu"]';
  const item = (text) => page.clickOn(`//*[@role="menuitem"][contains(., "${text}")]`);
  await page.clickOn('//button[@aria-label="Bản sau"]');
  await page.gone("Đây là bản cũ");
  await page.clickOn(document);
  await item("Tự sửa");
  const editor = '//textarea[@aria-label="Nội dung tài liệu"]';
  await page.find(editor);
  // Drivers do not agree where typing starts in a field that has the focus already.
  await page.script("const field = document.activeElement; field.setSelectionRange(field.value.length, field.value.length);");
  await page.type(editor, "\uE007\uE007Ban giám đốc đã duyệt.");
  await picture("editor");
  await page.click("Lưu bản mới");
  await page.see("Bản 3/3");
  await page.clickOn(document);
  await item("So sánh các bản");
  await page.find('//*[contains(@class, "changes")]//*[@class="added"][contains(., "Ban giám đốc đã duyệt.")]');
  await picture("compare");
  await page.click("Xong");
  await page.clickOn('//button[@aria-label="Mục lục"]');
  await picture("outline");
  await item("UC02");

  step("set rules for the project");
  await page.clickOn('//nav//button[contains(., "Quy ước dự án")]');
  await page.type('//textarea[@aria-label="Quy ước dự án"]', "Gọi bệnh nhân là khách hàng");
  await page.click("Lưu quy ước");
  await page.see("AI áp dụng từ tin nhắn tiếp theo");
  await picture("instructions");

  step("write test cases, in a new conversation");
  await page.click("Cuộc trò chuyện mới");
  await page.type(message, "Viết test case cho SRS.docx");
  await page.clickOn(send);
  await page.see("Mọi yêu cầu đều có test.");
  await page.clickOn('//*[@role="tab"][contains(., "Hủy lịch")]');
  await page.see("TC_HL_001");
  await picture("test-cases");
  assert(JSON.stringify(model.requests.at(-1)).includes("Gọi bệnh nhân là khách hàng"), "the agent knows the rules of the project");
  await page.clickOn(document);
  await item("Kiểm tra tài liệu");
  await page.see("Yêu cầu chưa có test (0): không có");
  await picture("check");
  await page.click("Xong");

  step("write a professional document");
  await page.clickOn('//button[@aria-pressed][contains(., "Chuyên nghiệp")]');
  await page.type(message, "Viết quy trình đặt lịch");
  await page.clickOn(send);
  await page.see("Đã viết Quy trình.pdf.");
  const talk = JSON.stringify(model.requests.at(-1));
  assert(talk.includes("chế độ chuyên nghiệp") && talk.includes("Dòng 5: Dấu { ở dòng này"), "the agent is told how to write LaTeX and what is wrong");
  const words = (text) => `//aside//*[@class="textLayer"]//*[contains(., "${text}")]`;
  await page.find(words("Quy trình đặt lịch khám"));
  await picture("pdf-cover");
  await page.clickOn('//button[@aria-label="Mục lục"]');
  await item("Quy tắc");
  await page.find(words("Sơ đồ use case"));
  await page.find('//div[@class="pager"][contains(., "Trang 3/3")]');
  await picture("pdf");
  await page.clickOn('(//aside//button[@title="Xem nguồn"])[last()]');
  await page.find('//li[@class="chosen"][contains(., "CANCEL_BEFORE_HOURS")]');
  await page.clickOn('//aside//header//button[contains(., "Tài liệu")]');
  await page.find(words("Quy trình đặt lịch khám"));
  await page.script(
    'const word = [...document.querySelectorAll("aside .textLayer span")].find((one) => one.textContent.includes("đặt lịch khám")); getSelection().selectAllChildren(word);',
  );
  await page.click("Yêu cầu sửa đoạn này");
  await page.see("Đoạn đã chọn: “Quy trình đặt lịch khám”");
  await page.clickOn('//div[@class="attached"]//button');

  step("make a mistake in a professional document");
  await page.clickOn(document);
  await item("Tự sửa");
  await page.find(editor);
  await page.script("const field = document.activeElement; field.setSelectionRange(field.value.length, field.value.length);");
  await page.type(editor, "\uE007Xem \\input{khac}.");
  await page.click("Lưu bản mới");
  await page.see("chưa dựng được PDF");
  await page.see("\\input");
  await picture("pdf-mistake");
  await page.click("Nhờ AI sửa");
  assert((await page.script('return document.querySelector("main textarea").value')).includes("Quy trình.pdf"), "the request to the agent names the document");
  await page.type(message, "\uE009a\uE000\uE003");
  await page.clickOn('//button[@aria-label="Bản trước"]');
  await page.find(words("Quy trình đặt lịch khám"));
  await page.click("Dùng lại bản này");
  await page.gone("Đây là bản cũ");
  await page.find(words("Quy trình đặt lịch khám"));
  await page.clickOn('//button[@aria-pressed="true"]');

  step("stop an answer, and go on");
  await page.type(message, "Kể chuyện dài");
  await page.clickOn(send);
  await page.see("Ngày xưa có một dự án");
  await page.clickOn('//button[@aria-label="Dừng"]');
  await page.see("Bạn đã dừng câu trả lời này.");
  await page.click("Thử lại");
  await page.see("Ngày xưa có một dự án");
  await page.clickOn('//button[@aria-label="Dừng"]');
  await page.see("Bạn đã dừng câu trả lời này.");
  await page.type(message, "Lưu mẫu này thành kỹ năng");
  await page.clickOn(send);
  await page.see("Đã lưu kỹ năng.");
  const again = JSON.stringify(model.requests.at(-1));
  assert(again.includes("Cuộc trò chuyện từ trước tới giờ") && again.includes("Viết test case cho SRS.docx"), "a new agent knows what was said before");
  await picture("stopped");

  step("take back an old message");
  await page.type(message, "@bien ban");
  await page.clickOn('//*[@role="option"][contains(., "Biên bản họp.txt")]');
  await page.find('//button[@aria-label="Bỏ Biên bản họp.txt"]');
  await page.clickOn('(//button[@aria-label="Sửa và gửi lại"])[1]');
  await page.type('//textarea[@aria-label="Sửa tin nhắn"]', " lần nữa");
  await picture("change-message");
  await page.click("Gửi lại");
  await page.see("Viết test case cho SRS.docx lần nữa");
  await page.see("Mọi yêu cầu đều có test.");
  await page.gone("Ngày xưa có một dự án");
  await page.find(send);

  step("find, name and pin conversations");
  await page.clickOn('//nav//button[contains(., "Tìm kiếm")]');
  await page.type('//input[@aria-label="Tìm mọi thứ"]', "duoc doi lich");
  await page.find('//*[@role="option"][contains(., "Bệnh nhân có được đổi lịch")]');
  await picture("search");
  await page.clickOn('//*[@role="option"][contains(., "Bệnh nhân có được đổi lịch")]');
  await page.see("Đã thêm bước gửi email");
  const newest = '(//nav//button[starts-with(@aria-label, "Tùy chọn cho")])[1]';
  await page.clickOn(newest);
  await item("Đổi tên");
  await page.type('//input[@aria-label="Tên mới"]', "Kiểm thử đợt 2\uE007");
  await page.clickOn('//nav//div[@class="past"][contains(., "Kiểm thử đợt 2")]//button[@aria-haspopup]');
  await item("Ghim lên đầu");
  await page.see("Đã ghim");
  await picture("pinned");

  step("other pages");
  await page.clickOn('//nav//button[@aria-label="Cài đặt"]');
  await page.click("Tối");
  await picture("settings");
  await page.click("Theo máy tính");
  await page.clickOn('//nav//button[contains(., "Kỹ năng")]');
  await page.see("SRS mẫu An Tâm");
  await picture("skills");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.see("src/booking.ts");
  await picture("library");
  await page.clickOn('//nav//button[@aria-label="Dự án"]');
  await page.see("Đang mở");
  await picture("projects");
  await page.clickOn('//nav//button[@title="Viết SRS cho dự án này"]');
  await page.see("Bệnh nhân có được đổi lịch");

  step("export");
  for (const name of ["SRS.docx", "Test case.xlsx", "Quy trình.pdf"]) {
    const file = join(folder, name);
    await page.command("export_document", { folder: project, name, version: null, file });
    assert.equal(readFileSync(file).subarray(0, 2).toString(), name.endsWith(".pdf") ? "%P" : "PK");
    if (pictures) writeFileSync(join(pictures, name), readFileSync(file));
  }
  assert(readFileSync(join(folder, "SRS.docx")).includes("word/media/image1.png"), "the diagram is in the Word file");
  console.log("Documents were written in a conversation.");
} catch (error) {
  await page.screenshot(join(pictures ?? ".", "failure.png")).catch(() => undefined);
  const text = await page.script("return document.body.innerText").catch(String);
  console.log(`After ${Math.round((Date.now() - start) / 1000)} s and ${model.requests.length} requests to the model, the app showed:\n${text}`);
  throw error;
} finally {
  await page.close();
  model.stop();
  try {
    rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
  } catch (error) {
    // The app may still be writing while it closes. That says nothing about the documents.
    console.log(`The temporary folder is left behind: ${error.message}`);
  }
}
