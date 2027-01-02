// Writes documents by talking to the AI in the real app, with a scripted model instead of a real account.
// node e2e/run.mjs <app> <web driver> [folder for screenshots]
// Set WINDOW to something like 1000x680 to use a window of that size.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { openApp } from "./driver.mjs";
import { KEY, startFakeModel } from "./fake-model.mjs";
import { NEWER, startFakeService, TOKEN } from "./fake-service.mjs";
import { makePackage, PUBLIC_KEY } from "./package.mjs";

const [app, driver, pictures] = process.argv.slice(2);
const folder = mkdtempSync(join(tmpdir(), "Fuku thử nghiệm "));
const data = join(folder, "data");
/** The first thing that this version tells its users. */
const LATEST = /\*\*(.+?)\.?\*\*/.exec(readFileSync(new URL("../src-tauri/news.md", import.meta.url), "utf8"))[1];
const model = await startFakeModel(pictures ? 400 : 100);
const service = await startFakeService();
const profile = join(folder, "web view");
/** What an update replaces on Linux. On a Mac it is the app itself. */
const program = join(folder, "program");
const own = {
  FUKU_DATA: data,
  FUKU_RELEASES: service.releases,
  FUKU_UPDATE_KEY: PUBLIC_KEY,
  FUKU_PROGRAM: program,
  XDG_DATA_HOME: profile,
  WEBVIEW2_USER_DATA_FOLDER: profile,
};
const env = { ...process.env, ...own, TAURI_WEBVIEW_AUTOMATION: "true" };
const page = await openApp(resolve(app), driver, env);
const size = process.env.WINDOW?.split("x").map(Number);
if (size) await page.resize(...size);
console.log(`The page has ${await page.script("return `${innerWidth} × ${innerHeight}`")}.`);
let count = 0;
const picture = async (name) => {
  // Only parts of the window scroll, never all of it.
  const beyond = await page.script(`
    const { documentElement: whole, body } = document;
    return Math.max(whole.scrollHeight - whole.clientHeight, body.scrollHeight - body.clientHeight, whole.scrollTop, body.scrollTop);
  `);
  assert(beyond <= 1, `${name}: the window scrolls by ${beyond} px`);
  if (!pictures) return;
  await until("return [...document.images].every((one) => one.complete);");
  // What has just come may still be fading in.
  await until("return document.getAnimations().every((one) => one.playState !== 'running' || one.effect.getComputedTiming().endTime === Infinity);");
  mkdirSync(pictures, { recursive: true });
  await page.screenshot(join(pictures, `${++count}-${name}.png`));
};
/** Clicks with the right button. */
const rightClick = async (xpath) => {
  await page.find(xpath);
  await page.script(`
    const at = document.evaluate(${JSON.stringify(xpath)}, document, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null).singleNodeValue;
    at.scrollIntoView({ block: "center" });
    const { left, top } = at.getBoundingClientRect();
    at.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: left + 20, clientY: top + 10 }));
  `);
};
/** Waits until a script returns something. */
const until = async (script) => {
  for (let tries = 0; tries < 100; tries++) {
    // A page that is just being left cannot answer.
    const value = await page.script(script).catch((error) => {
      if (!error.message.includes("no such frame")) throw error;
    });
    if (value) return value;
    await new Promise((done) => setTimeout(done, 100));
  }
  throw new Error(`nothing comes from: ${script}`);
};
/** Loads the page again, and waits until the new one is there. */
const reload = async () => {
  await page.script("window.old = true; location.reload()");
  await until('return !window.old && Boolean(document.querySelector("nav button"))');
};
/** Clicks on something in a list. In a low window, that can have more than one page. */
const clickInList = async (xpath) => {
  await page.find("//main//li");
  for (const way of ["sau", "trước"]) {
    const other = `//main//button[@aria-label="Trang ${way}"][not(@disabled)]`;
    const [here, more] = await Promise.all([xpath, other].map((one) => page.find(one, 1000).catch(() => null)));
    if (!here && more) await page.clickOn(other);
  }
  await page.clickOn(xpath);
};
/** Closes a menu with a click beside it. In the middle of the window the click can hit the menu itself. */
const closeMenu = async () => {
  await page.find('//*[@class="veil"]');
  await page.drag({ x: 4, y: 4 }, { x: 4, y: 4 });
  await until('return !document.querySelector(".veil")');
};
/** Opens a page of the settings. */
const tab = async (name) => {
  await page.clickOn(`//*[@role="tab"][normalize-space(.)="${name}"]`);
  await page.find(`//main//h1[text()="${name}"]`);
  // Colours take a moment to change.
  await new Promise((done) => setTimeout(done, 200));
};
const start = Date.now();
const step = (name) => console.log(`- ${name} (${Math.round((Date.now() - start) / 1000)} s)`);

try {
  /** Pages with many things show them on several pages instead of scrolling. */
  const fits = async () => {
    assert(
      await page.script('const at = document.querySelector("main > .page"); return at.scrollHeight <= at.clientHeight + 1 && at.scrollWidth <= at.clientWidth + 1;'),
      "the page fits the window",
    );
    const apart = await page.script(`
      const cards = [...document.querySelectorAll("main article")].map((card) => card.getBoundingClientRect());
      const meet = (one, other) => one.left < other.right - 1 && other.left < one.right - 1 && one.top < other.bottom - 1 && other.top < one.bottom - 1;
      return !cards.some((card, at) => cards.slice(at + 1).some((other) => meet(card, other)));`);
    assert(apart, "no card lies over another one");
  };
  // Pages of a document are only drawn when they are near, so this turns them until something is there.
  const inPages = async (xpath) => {
    for (let round = 0; round < 60; round++) {
      const found = await page.script(`
        const one = document.evaluate(${JSON.stringify(xpath)}, document, null, 9, null).singleNodeValue;
        if (one) return one.scrollIntoView({ block: "center" }), true;
        const sheets = [...document.querySelectorAll("aside .page-sheet")];
        sheets[${round} % Math.max(sheets.length, 1)]?.scrollIntoView({ block: "center" });
        return false;`);
      if (found) return page.find(xpath);
      await new Promise((done) => setTimeout(done, 250));
    }
    return page.find(xpath);
  };
  const LINE = '//aside//*[contains(@class, "paged")]//*[contains(concat(" ", @class, " "), " line ")]';

  /** The row with all there is to say about a document, and what one of its notes has opened. */
  const STRIP = '//aside//*[@class="strip"]';
  const NOTE = `${STRIP}//*[@class="strip-panel"]`;
  const note = (name) => page.clickOn(`${STRIP}//*[@data-note="${name}"]/button[1]`);

  /** At the edge of a list, something else may lie above it. */
  const clickInMiddle = async (xpath) => {
    await page.find(xpath);
    await page.script(`document.evaluate(${JSON.stringify(xpath)}, document, null, 9).singleNodeValue.scrollIntoView({ block: "center" })`);
    await page.clickOn(xpath);
  };
  /** Opens a document from the list, on whatever page it stands. */
  const openListed = async (name) => {
    const entry = `//main//button[contains(@class, "open")][contains(., "${name}")]`;
    await page.find('//main//button[contains(@class, "open")]');
    for (let turns = 0; turns < 5; turns++) {
      const found = await page.find(entry, 1500).catch(() => null);
      if (found) break;
      await page.clickOn('//main//button[@aria-label="Trang sau"][not(@disabled)]');
    }
    await page.clickOn(entry);
  };

  step("connect an account");
  await page.see("Kết nối AI");
  await picture("connection");
  await page.clickOn('//li[contains(., "Google Gemini miễn phí")]//button');
  await page.find('//form//*[contains(., "Lấy API key Google Gemini miễn phí")]');
  await page.find('//form//button[contains(., "Mở trang của Google Gemini")]');
  await page.find('//*[@role="radio"][@aria-checked="true"][contains(., "Google Gemini")]');
  await picture("free-key");
  await page.clickOn('//*[@role="radio"][contains(., "Anthropic")]');
  await page.gone("Lấy API key Google Gemini miễn phí");
  await page.type("API key", "sk-ant-wrong-key");
  await page.find('//button[contains(., "Lấy API key Anthropic")]');
  await picture("key-recognised");
  await page.clickOn('//*[@role="radio"][contains(., "Custom provider")]');
  await page.type("Base URL", model.url);
  await page.clickOn('//form//button[contains(., "Kết nối")]');
  await page.find('//*[@role="alert"][contains(., "không chấp nhận")]');
  await picture("connection-refused");
  await page.type("API key", "\uE009a\uE000\uE003");
  await page.type("API key", KEY);
  await page.clickOn('//form//button[contains(., "Kết nối")]');
  // Nobody had to type its name.
  await page.see("model fake.");
  await picture("connected");
  await page.clickOn('//button[starts-with(@aria-label, "Đổi model của")]');
  await page.find('//*[@role="menuitem"][contains(., "Fake cũ")][contains(., "200K")]');
  await picture("models");
  await page.clickOn('//*[@role="menuitem"][contains(., "Fake cũ")]');
  await page.find('//button[starts-with(@aria-label, "Đổi model của")][contains(., "fake-old")]');
  await page.clickOn('//button[starts-with(@aria-label, "Đổi model của")]');
  await page.clickOn('//*[@role="menuitem"][contains(., "Fake mới")]');
  await page.find('//nav//button[contains(., "127.0.0.1")]//small[text()="fake"]');
  const settings = readdirSync(data).filter((name) => name.endsWith(".json"));
  assert(!settings.some((name) => readFileSync(join(data, name), "utf8").includes(KEY)), "the key must not be in a file");

  step("hear of a newer version");
  await page.find(`//nav//button[contains(., "Có Fuku ${NEWER}")]`);
  const announced = `//*[@class="toast"][contains(., "Đã có Fuku ${NEWER}")]`;
  await page.find(announced);
  await picture("newer-offered");
  await page.clickOn(`${announced}//button[text()="Xem bản ${NEWER}"]`);
  const news = (title, what) => page.find(`//*[@role="dialog"][starts-with(@aria-label, "${title}")]//li[contains(., "${what}")]`);
  await news(`Đã có Fuku ${NEWER}`, "Viết nhanh hơn");
  await page.gone("Tải file.");
  await picture("newer");
  await page.click("Bỏ qua bản này");
  await page.gone(`Có Fuku ${NEWER}`);

  step("try the sample project");
  await page.clickOn('//nav//button[@aria-label="Dự án"]');
  await page.see("Thử với dự án mẫu");
  await picture("projects-none");
  await page.click("Thử với dự án mẫu");
  await page.see("Bạn cần tài liệu gì cho Đặt lịch khám (mẫu)?");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.find('//button[@title="Biên bản họp khởi động.docx"]');
  await picture("sample");

  step("open a project");
  const project = join(folder, "Đặt lịch khám");
  const put = (path, text) => {
    mkdirSync(dirname(join(project, path)), { recursive: true });
    writeFileSync(join(project, path), text);
  };
  put("Biên bản họp.txt", "Phòng khám An Tâm cần trang web đặt lịch.\n\nMỗi ca khám dài 20 phút.\n\nChỉ bác sĩ phụ trách xem được hồ sơ.\n");
  put("src/booking.ts", "// Rules for appointments\nexport const CANCEL_BEFORE_HOURS = 24;\n");
  put(".env", "PASSWORD=1\n");
  put("Màn hình (1).png", readFileSync(new URL("../../../crates/latex/tests/picture.png", import.meta.url)));
  // The dialog of the system cannot be tested. The app opens the last project when it starts.
  await page.command("open_project", { folder: project });
  await page.script("localStorage.setItem('version', '\"0.0.9\"')");
  await reload();
  await page.see("Bạn cần tài liệu gì cho Đặt lịch khám?");
  await picture("new-chat");
  // It is newer than the last time.
  await page.see("Fuku đã lên bản");
  await picture("updated");
  await page.clickOn('//*[@class="toast"]//button[text()="Có gì mới"]');
  await news("Có gì mới trong Fuku", LATEST);
  await page.clickOn('//*[@role="dialog"]//button[text()="Đóng"]');
  await page.gone(LATEST);

  step("write a document with a skill");
  const message = '//textarea[@aria-label="Tin nhắn"]';
  const send = '//button[@aria-label="Gửi"]';
  await page.type(message, "/srs");
  await page.clickOn('//*[@role="option"][contains(., "Viết SRS")]');
  await page.see("Skill: Viết SRS");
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
  await inPages('//aside//img[contains(@alt, "Bệnh nhân: UC01 Đặt lịch khám, UC02 Hủy lịch khám. Dịch vụ email: UC01")]');
  await page.shown("aside .diagram img");
  await picture("diagram");
  await page.clickOn('//aside//button[@title="Phóng to"]');
  await page.shown("dialog img");
  // All of it is in sight at first. Then it grows, and shrinks again.
  const allSeen = `const [picture, room] = ["dialog .ground img", "dialog .ground"].map((one) => document.querySelector(one).getBoundingClientRect());
    return picture.top >= room.top - 1 && picture.bottom <= room.bottom + 1 && picture.left >= room.left - 1 && picture.right <= room.right + 1;`;
  await until(allSeen);
  await picture("diagram-large");
  const larger = '//dialog//button[@aria-label="Phóng to"]';
  for (let press = 0; press < 4; press++) await page.clickOn(larger);
  await until(allSeen.replace("return ", "return !(").replace(/;$/, ");"));
  await picture("diagram-closer");
  const corner = () => page.script('const { x, y } = document.querySelector("dialog .ground img").getBoundingClientRect(); return [x, y];');
  const start = await corner();
  await page.drag({ x: 400, y: 300 }, { x: 460, y: 340 });
  const end = await corner();
  assert(Math.abs(end[0] - start[0] - 60) < 2 && Math.abs(end[1] - start[1] - 40) < 2, `the picture follows the pointer: ${start} → ${end}`);
  await page.script('document.querySelector("dialog .ground").dispatchEvent(new WheelEvent("wheel", { deltaY: 9000, bubbles: true, cancelable: true }));');
  await until(allSeen);
  await page.clickOn('//dialog//button[@aria-label="Đóng"]');
  await page.clickOn('//aside//button[@title="Yêu cầu sửa sơ đồ này"]');
  await page.see("Hình đã chọn: Use case diagram");
  await page.clickOn('//div[@class="attached"]//button');
  await inPages('//aside//img[contains(@alt, "Hệ thống: B2 Ca còn trống? → Không thì B1, Có thì B3")]');
  await picture("flowchart");
  await inPages('//aside//img[contains(@alt, "Đã đặt → Đã hủy khi Bệnh nhân hủy [trước 24 giờ]")]');
  await picture("states");
  await inPages('//aside//img[contains(@alt, "Nếu ca còn trống. Máy chủ → Trang web: Mã lịch khám")]');
  await picture("sequence");
  await inPages('//aside//img[contains(@alt, "Wireframe Đặt lịch khám. 1 Họ tên *")]');
  await picture("wireframe");

  step("hide the sources in the preview");
  await page.see("File xuất không kèm nguồn");
  await note("sources");
  await picture("sources-shown");
  await page.clickOn(`${NOTE}//button[text()="Ẩn nguồn"]`);
  await until('return !document.querySelector("aside .origin") && !document.querySelector("aside .strip-panel");');
  await inPages(`${LINE}[contains(., "không cần gọi điện.")]`);
  await picture("sources-hidden");
  await page.clickOn('//aside//header//button[@aria-label="Hiện nguồn"]');
  await page.find('//aside//header//button[@aria-label="Ẩn nguồn"]');

  step("look at a source");
  const origin = '//aside//*[@class="origin"][contains(@title, "booking.ts")]';
  await inPages(origin);
  await page.clickOn(origin);
  await page.find('//li[@class="chosen"][contains(., "CANCEL_BEFORE_HOURS")]');
  await picture("source");
  await page.clickOn('//aside//header//button[contains(., "Tài liệu")]');

  step("change a selected part");
  await inPages(`${LINE}[contains(., "chọn ca và xác nhận")]`);
  await page.script(
    'const item = [...document.querySelectorAll("aside .paged .line")].find((one) => one.textContent.includes("chọn ca và xác nhận")); getSelection().selectAllChildren(item);',
  );
  await page.clickOn('//*[@class="ask"]//button[contains(., "Yêu cầu sửa")]');
  await page.see("Đoạn đã chọn");
  await page.type(message, "Thêm email xác nhận");
  await picture("quote");
  await page.clickOn(send);
  await page.see("Hệ thống gửi email xác nhận.");
  await page.see("Bản 2/2");
  await page.see("Đã thêm bước gửi email");
  await page.find('//main//button[@aria-label="Gửi"]');
  await page.clickOn('//button[@aria-label="Bản trước"]');
  await page.see("Bản cũ");
  await picture("old-version");

  step("change a document without the AI");
  const document = '//button[@aria-label="Thêm việc với tài liệu"]';
  const item = (text) => page.clickOn(`//*[@role="menuitem"][contains(., "${text}")]`);
  await page.clickOn('//button[@aria-label="Bản sau"]');
  await page.gone("Bản cũ");
  await page.clickOn(document);
  await item("Tự sửa");
  const editor = '//*[@role="textbox"][@aria-label="Nội dung tài liệu"]';
  /** Puts the caret behind the first place with some words in the document that is being changed, or marks them. */
  const caret = async (words, marked = false) => {
    await page.find(editor);
    const script = `
      const walker = document.createTreeWalker(document.querySelector('aside [role="textbox"]'), NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) {
        const { currentNode: text } = walker;
        const at = text.data.indexOf(${JSON.stringify(words)});
        if (at < 0 || !text.parentElement.offsetParent) continue;
        const end = at + ${words.length};
        getSelection().setBaseAndExtent(text, ${marked} ? at : end, text, end);
        return true;
      }`;
    await until(script);
  };
  await caret("Giới thiệu");
  await page.press("\uE007Ban giám đốc đã duyệt.");
  await caret("Ban giám đốc", true);
  await page.press("b", "\uE009");
  await page.find('//aside//*[@role="textbox"]//strong[text()="Ban giám đốc"]');
  // The key for the next cell makes a new row after the last one, which has its number already.
  await caret("Hủy lịch khám");
  await page.press("\uE004\uE004Đổi lịch khám\uE004Lễ tân");
  await page.find('//aside//*[@role="textbox"]//tr[td[1][text()="UC03"]][td[2][text()="Đổi lịch khám"]][td[3][text()="Lễ tân"]]');
  await picture("editor");
  await page.clickOn('//aside//button[@aria-label="Bảng"]');
  await picture("editor-table");
  await item("Xóa dòng");
  await page.gone("Đổi lịch khám");
  await caret("đã duyệt.");
  await page.clickOn('//aside//button[@aria-label="Chèn bảng"]');
  await page.clickOn('//*[@role="dialog"]//button[@aria-label="Bảng 3 cột, 2 dòng"]');
  await page.press("Việc\uE004Ai làm");
  await page.find('//aside//*[@role="textbox"]//th[contains(., "Ai làm")]');
  // Each click takes back one thing, until the new table is gone.
  const tables = () => page.script('return document.querySelectorAll("aside [role=textbox] table").length');
  for (let clicks = 0; (await tables()) > 2; clicks++) {
    assert(clicks < 10, "everything can be taken back");
    await page.clickOn('//aside//button[@aria-label="Hoàn tác"]');
  }
  await page.click("Lưu bản mới");
  await page.see("Bản 3/3");
  await page.clickOn(document);
  await item("So sánh các bản");
  await page.find('//*[contains(@class, "compared")]//*[contains(@class, "added")][contains(., "Ban giám đốc đã duyệt.")]');
  await picture("compare");
  await page.click("Xong");
  await page.clickOn('//button[@aria-label="Mục lục"]');
  await picture("outline");
  await item("UC02");

  step("set rules for the project");
  await page.clickOn('//nav//button[contains(., "Quy ước dự án")]');
  await page.type('//input[@aria-label="Quy ước mới"]', "Gọi bệnh nhân là khách hàng\uE007");
  await page.see("AI áp dụng từ tin nhắn tiếp theo");
  await page.clickOn('//*[@role="radio"][contains(., "Đánh mã")]');
  await page.clickOn('//button[contains(., "Không dùng lại mã đã xóa.")]');
  await page.find('//ul//li[contains(., "Không dùng lại mã đã xóa.")]');
  // A group of one's own, into which a rule moves.
  await page.click("Thêm nhóm");
  await page.press("Riêng của An Tâm\uE007");
  await page.find('//section[@aria-label="Riêng của An Tâm"]');
  await page.clickOn('//*[@role="radio"][contains(., "Đánh mã")]');
  await page.clickOn('//button[contains(., "Use case đánh mã UC-001")]');
  await page.clickOn('//ul//li[contains(., "Use case đánh mã UC-001")]//button[starts-with(@aria-label, "Chuyển quy ước")]');
  await item("Riêng của An Tâm");
  await page.clickOn('//*[@role="radio"][contains(., "Riêng của An Tâm")]');
  await page.find('//ul//li[contains(., "Use case đánh mã UC-001")]');
  await fits();
  await picture("instructions");

  step("write test cases, in a new conversation");
  await page.click("Cuộc trò chuyện mới");
  await page.type(message, "Viết test case cho SRS.docx");
  await page.clickOn(send);
  await page.see("Mọi yêu cầu đều có test.");
  await page.clickOn('//*[@role="tab"][contains(., "Hủy lịch")]');
  await page.see("TC_HL_001");
  await page.clickOn('//*[@role="tab"][contains(., "Boundary value")]');
  await page.see("Ngay trên mức lớn nhất: 11 chữ số");
  await picture("test-cases");
  assert(JSON.stringify(model.requests.at(-1)).includes("## Cách gọi tên\\n- Gọi bệnh nhân là khách hàng"), "the agent knows the rules of the project");
  // Without the AI, people change them as in Excel.
  await page.clickOn(document);
  await item("Tự sửa");
  await page.clickOn('//aside//*[@role="tab"][contains(., "Đặt lịch")]');
  await caret("Ca không chọn được");
  await page.press("\uE004\uE004UC01\uE004Đặt ca hôm qua");
  await page.find('//aside//*[@role="textbox"]//tr[4]//td[text()="TC_DL_003"]');
  await picture("editor-sheet");
  await page.clickOn('//aside//button[@aria-label="Thêm sheet"]');
  await page.press("TC_ĐL_001");
  await page.clickOn('//aside//button[@aria-label="Việc với sheet"]');
  await item("Đổi tên");
  await page.press("Đổi lịch\uE007");
  await page.find('//aside//*[@role="tab"][@aria-selected="true"][contains(., "Đổi lịch")]');
  await picture("editor-new-sheet");
  await page.click("Bỏ thay đổi");
  await page.click("Bỏ hẳn?");
  await page.gone("TC_DL_003");
  await page.clickOn(document);
  await item("Kiểm tra trước khi bàn giao");
  await page.find('//aside//section[@aria-label="Đã ổn"]//li[contains(., "Yêu cầu có test")]');
  await picture("check");
  await page.click("Xong");

  step("write a professional document");
  await page.clickOn('//button[@aria-pressed][contains(., "Chuyên nghiệp")]');
  await page.type(message, "Viết quy trình đặt lịch");
  await page.clickOn(send);
  // The first PDF on a computer takes much longer than all others.
  await page.see("Đã viết Quy trình.pdf.", 120_000);
  const talk = JSON.stringify(model.requests.at(-1));
  assert(talk.includes("professional mode") && talk.includes("Dòng 5: Dấu { ở dòng này"), "the agent is told how to write LaTeX and what is wrong");
  const words = (text) => `//aside//*[@class="textLayer"]//*[contains(., "${text}")]`;
  await page.find(words("Quy trình đặt lịch khám"));
  await picture("pdf-cover");
  await page.clickOn('//button[@aria-label="Mục lục"]');
  await item("Quy tắc");
  await page.find(words("Use case diagram"));
  await page.find('//div[@class="pager"][contains(., "Trang 3/4")]');
  await picture("pdf");
  await page.clickOn('(//aside//button[@title="Xem nguồn"])[last()]');
  await page.find('//li[@class="chosen"][contains(., "CANCEL_BEFORE_HOURS")]');
  await page.clickOn('//aside//header//button[contains(., "Tài liệu")]');
  await page.find(words("Quy trình đặt lịch khám"));
  // The lowest place in sight, where the number of the page may not cover the buttons.
  await page.find(`(//aside//*[@class="textLayer"])[2]//*[contains(., "Quy trình đặt lịch khám")]`);
  await page.script(
    'const words = [...document.querySelectorAll("aside .textLayer span")].filter((one) => one.textContent.includes("đặt lịch khám") && one.getBoundingClientRect().bottom < innerHeight); getSelection().selectAllChildren(words.at(-1));',
  );
  await page.clickOn('//*[@class="ask"]//button[contains(., "Yêu cầu sửa")]');
  await page.see("Đoạn đã chọn: “Quy trình đặt lịch khám”");
  await page.clickOn('//div[@class="attached"]//button');

  step("make a mistake in a professional document");
  // People only see the document, so signs that mean something in LaTeX are letters like all others.
  await page.clickOn(document);
  await item("Tự sửa");
  await caret("20 phút");
  await page.press(" (10% & a_1)");
  await picture("editor-pdf");
  await page.click("Lưu bản mới");
  await page.find(words("(10% & a_1)"));
  // Only what comes from somewhere else can be wrong.
  const right = await page.command("document", { folder: project, name: "Quy trình.pdf", version: null });
  await page.command("save_document", { folder: project, name: "Quy trình.pdf", version: right.version, text: `${right.text}\nXem \\input{khac}.` });
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await openListed("Quy trình.pdf");
  // The pages of the version before stay, and only the agent has to read what is wrong.
  await page.see("Bản mới còn lỗi");
  await note("problem");
  await page.clickOn('//aside//summary[contains(., "Chi tiết kỹ thuật")]');
  await page.see("\\input");
  await picture("pdf-mistake");
  await page.click("Nhờ AI sửa");
  assert((await page.script('return document.querySelector("main textarea").value')).includes("Quy trình.pdf"), "the request to the agent names the document");
  await page.type(message, "\uE009a\uE000\uE003");
  await page.clickOn('//button[@aria-label="Bản trước"]');
  await page.find(words("Quy trình đặt lịch khám"));
  // The notes move together when this one goes.
  await page.gone("Bản mới còn lỗi");
  await note("old");
  await page.click("Dùng lại bản này");
  await page.gone("Bản cũ");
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
  await page.type(message, "Lưu mẫu này thành skill");
  await page.clickOn(send);
  await page.see("Đã lưu skill.");
  const again = JSON.stringify(model.requests.at(-1));
  assert(again.includes("The conversation until now") && again.includes("Viết test case cho SRS.docx"), "a new agent knows what was said before");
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

  step("answer the questions of the AI");
  const answer = (text) => `//form//button[@aria-checked][contains(., "${text}")]`;
  await page.click("Cuộc trò chuyện mới");
  await page.type(message, "Viết hướng dẫn sử dụng");
  await page.clickOn(send);
  await page.see("Bạn chọn giúp tôi ở trên nhé.");
  await page.find('//section[@aria-label="Các bước"][contains(., "0/3")]');
  await page.clickOn(answer("Bệnh nhân"));
  await page.clickOn(answer("Lễ tân"));
  await page.clickOn(answer("Đặt lịch"));
  await page.type('//input[@aria-label="Ý khác cho: Cần những phần nào?"]', "Liên hệ");
  await picture("questions");
  await page.click("Trả lời");
  await page.see("Ba bước để đặt lịch.");
  await page.find(send);
  const answered = JSON.stringify(model.requests.at(-1));
  assert(answered.includes("→ Lễ tân") && answered.includes("→ Đặt lịch, Liên hệ"), "the agent gets the answers");
  assert(answered.includes("data:image/png;base64,"), "the agent sees the picture");
  await page.find('//section[@aria-label="Các bước"][contains(., "3/3")]');
  await page.shown('aside img[alt="Chọn ca"]');
  await page.clickOn('//aside//img[@alt="Chọn ca"]');
  await page.shown('dialog img[alt="Chọn ca"]');
  await picture("picture-large");
  await page.clickOn('//dialog//button[@aria-label="Đóng"]');
  await picture("answered");

  step("keep an answer as a document");
  await page.clickOn('(//button[@aria-label="Lưu thành tài liệu"])[last()]');
  await page.find('//aside//header[contains(., "Tóm tắt hướng dẫn.docx")]');

  step("draw a region and ask about it");
  // Moves the mouse like a person who draws a box over a picture in the document.
  const draw = async (selector) => {
    const look = () =>
      page.script(
        `const target = document.querySelector(${JSON.stringify(selector)}); target.scrollIntoView({ block: "center" }); const { left, top, width, height } = target.getBoundingClientRect(); return { left, top, width, height };`,
      );
    // A page that has just been drawn may still change its size.
    let box = await look();
    for (let before; JSON.stringify(before) !== JSON.stringify(box); box = await look()) {
      before = box;
      await new Promise((done) => setTimeout(done, 150));
    }
    await page.clickOn('//aside//header//button[@aria-label="Khoanh vùng"]');
    await page.see("Kéo chuột để khoanh");
    await page.drag({ x: box.left + 4, y: box.top + 4 }, { x: box.left + Math.min(box.width, 200), y: box.top + Math.min(box.height, 90) });
  };
  await page.clickOn('//main//button[contains(@class, "made")][contains(., "Hướng dẫn.docx")]');
  await page.find('//aside//*[contains(@class, "paged")]//h1');
  await draw("aside .paged h1");
  await page.type('//textarea[@aria-label="Yêu cầu cho vùng này"]', "Ảnh ở vùng này");
  await picture("region");
  await page.click("Gửi cho AI");
  await page.see("Đã xem vùng bạn khoanh.");
  await page.find(send);
  const drawn = JSON.stringify(model.requests.at(-1));
  assert(drawn.includes("Look at it with read_file first") && drawn.includes("Hướng dẫn đặt lịch"), "the agent knows what the region is and which text is in it");
  const attached = join(project, ".fuku", "attached");
  const region = readdirSync(attached).find((name) => name.startsWith("Vùng khoanh"));
  const colours = await page.later(`
    const image = new Image();
    image.src = "data:image/png;base64,${readFileSync(join(attached, region)).toString("base64")}";
    return image.decode().then(() => {
      const canvas = document.createElement("canvas");
      canvas.width = image.naturalWidth;
      canvas.height = image.naturalHeight;
      const pen = canvas.getContext("2d");
      pen.drawImage(image, 0, 0);
      const { data } = pen.getImageData(0, 0, canvas.width, canvas.height);
      return { width: canvas.width, height: canvas.height, many: new Set(new Uint32Array(data.buffer)).size };
    });`);
  assert(colours.width >= 150 && colours.height >= 15 && colours.many > 10, `the picture shows something: ${JSON.stringify(colours)}`);
  await picture("region-sent");

  step("comment on a document");
  await page.clickOn('//main//button[contains(@class, "made")][contains(., "Hướng dẫn.docx")]');
  const mark = (words) =>
    page.script(
      `const item = [...document.querySelectorAll("aside .paged .line")].find((one) => one.textContent.includes("${words}")); getSelection().selectAllChildren(item);`,
    );
  const comment = async (words, text) => {
    await inPages(`${LINE}[contains(., "${words}")]`);
    await mark(words);
    await page.click("Nhận xét");
    await page.type('//textarea[@aria-label="Nhận xét"]', text);
    await page.click("Lưu nhận xét");
  };
  await comment("Chọn ca khám.", "Phải là ca còn trống");
  await comment("Hướng dẫn đặt lịch", "Tên này được");
  await note("comments");
  await page.see("2 nhận xét chưa gửi");
  await picture("comments");
  await page.clickOn('//button[@aria-label="Bỏ nhận xét 2"]');
  await page.see("1 nhận xét chưa gửi");
  await page.click("Gửi AI sửa");
  await page.see("Đã sửa theo nhận xét.");
  await page.see("Chọn ca khám còn trống.");
  await page.gone("nhận xét chưa gửi");
  assert(JSON.stringify(model.requests.at(-1)).includes("1. Đoạn “Chọn ca khám.”: Phải là ca còn trống"), "the agent gets the comments");
  await page.find(send);

  step("go back with the documents, and change one's mind");
  const lastBubble = (text) => `//div[@class="asked"][contains(., "${text}")]`;
  await page.find(send);
  await rightClick('//div[@class="answer"][contains(., "Đã sửa theo nhận xét.")]');
  await page.find('//*[@role="menuitem"][contains(., "Trả lời lại")]');
  await picture("answer-menu");
  await closeMenu();
  await rightClick(lastBubble("Sửa Hướng dẫn.docx theo các nhận xét"));
  await picture("message-menu");
  await item("Quay lại trước tin nhắn này");
  await page.find('//*[@role="dialog"]//li[contains(., "Hướng dẫn.docx")][contains(., "về bản 1")]');
  await picture("go-back");
  await page.click("Quay lại tất cả");
  await page.see("Đã quay lại, bỏ 1 tin nhắn và đổi 1 tài liệu");
  await page.gone("Đã sửa theo nhận xét.");
  await inPages(`${LINE}[contains(., "Chọn ca khám.")]`);
  await picture("went-back");
  await page.click("Hoàn tác");
  await page.see("Đã sửa theo nhận xét.");
  await page.see("Chọn ca khám còn trống.");

  step("go back with the document only, and see its history");
  const versionOf = (number) => `//ol[@aria-label="Các bản"]/li[contains(., "Bản ${number}")]`;
  await rightClick(lastBubble("Sửa Hướng dẫn.docx theo các nhận xét"));
  await item("Quay lại trước tin nhắn này");
  await page.clickOn('//*[@role="dialog"]//label[contains(., "Tin nhắn")]');
  await page.see("giữ nguyên");
  await page.click("Quay lại phần đã chọn");
  await page.see("Đã đưa 1 tài liệu trở lại, tin nhắn giữ nguyên.");
  await page.see("Đã sửa theo nhận xét.");
  await inPages(`${LINE}[contains(., "Chọn ca khám.")]`);
  await page.clickOn(document);
  await item("Lịch sử phiên bản");
  await page.find(`${versionOf(2)}[contains(., "AI viết")][contains(., "Sửa Hướng dẫn.docx theo các nhận xét")]`);
  await page.find('//ol[@aria-label="Các bản"]/li[1][contains(., "Bạn đưa về bản 1")][contains(., "mới nhất")]');
  await picture("history");
  await page.clickOn(`${versionOf(2)}//button[normalize-space(.)="So sánh"]`);
  await page.find('//*[contains(@class, "compared")]//*[self::ins or self::del or contains(@class, "added") or contains(@class, "removed")]');
  await page.click("Xong");
  await page.clickOn(document);
  await item("Lịch sử phiên bản");
  await page.clickOn(`${versionOf(2)}//button[contains(@class, "cause")]`);
  await page.find('//input[@aria-label="Tìm trong phần đang xem"]');
  await picture("history-message");
  await page.type('//input[@aria-label="Tìm trong phần đang xem"]', "\uE00C");
  await page.click("Hoàn tác");
  await page.see("Chọn ca khám còn trống.");

  step("make room in the model's memory");
  await page.clickOn('//button[contains(@aria-label, "Context đã dùng 10%")]');
  await page.see("trên 200K token");
  await page.find('//*[@class="mind"]//li[contains(., "Mô tả tool")]');
  await page.see("Cả cuộc trò chuyện đã tốn");
  await picture("context");
  await page.click("Thu gọn hội thoại");
  await page.see("Đã thu gọn phần trên");
  await page.find(send);
  await page.type(message, "Đọc rất nhiều");
  await page.clickOn(send);
  await page.see("Đã đọc rất nhiều.");
  // Without being asked, because there is little room left.
  await page.find('(//details[@class="summary"])[2]');
  await page.find(send);
  await picture("compacted");
  const short = JSON.stringify(model.requests.findLast((one) => JSON.stringify(one).includes("Đọc rất nhiều")));
  assert(short.includes("ca khám dài 20 phút") && !short.includes("Bạn chọn giúp tôi ở trên nhé"), "the agent goes on from the summary");

  step("paste a picture");
  await page.script(`
    const canvas = document.createElement("canvas");
    canvas.width = 320; canvas.height = 180;
    const pen = canvas.getContext("2d");
    pen.fillStyle = "#cfe0ff"; pen.fillRect(0, 0, 320, 180);
    pen.fillStyle = "#1c3d7a"; pen.font = "22px sans-serif"; pen.fillText("Chọn ca khám", 90, 96);
    const bytes = Uint8Array.from(atob(canvas.toDataURL("image/png").split(",")[1]), (one) => one.charCodeAt(0));
    const clipboardData = new DataTransfer();
    clipboardData.items.add(new File([bytes], "image.png", { type: "image/png" }));
    document.querySelector('textarea[aria-label="Tin nhắn"]').dispatchEvent(new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true }));
  `);
  await page.find('//div[@class="attached"]//*[contains(., "Ảnh ")]');
  await page.type(message, "Lưu ý ảnh này");
  await page.clickOn(send);
  await page.see("Đã xem ảnh bạn dán.");
  await page.shown(".bubble .thumb img");
  await picture("pasted");
  await page.clickOn('//button[@class="thumb"]');
  await page.shown("aside .photo img");
  await picture("picture-file");
  await page.find(send);

  step("write the next messages while the AI is busy");
  await page.type(message, "Kể chuyện ngắn");
  await page.clickOn(send);
  await page.find('//button[@aria-label="Dừng"]');
  await page.type(message, "Việc kế tiếp");
  await page.clickOn('//button[@aria-label="Xếp hàng"]');
  await page.find('//ul[@aria-label="Tin nhắn đang chờ"][contains(., "Việc kế tiếp")]');
  await page.type(message, "Bỏ việc này");
  await page.clickOn('//button[@aria-label="Xếp hàng"]');
  await picture("waiting");
  await page.clickOn('(//button[@aria-label="Bỏ tin nhắn đang chờ"])[2]');
  await page.see("Đã làm việc kế tiếp.");
  await page.gone("Bỏ việc này");
  await page.find(send);
  // Or the new message stops the answer, if the user prefers that.
  const prefer = (interrupt) => page.script(`localStorage.settings = JSON.stringify({ ...JSON.parse(localStorage.settings ?? "{}"), interrupt: ${interrupt} })`);
  await prefer(true);
  await page.type(message, "Kể chuyện dài");
  await page.clickOn(send);
  await page.see("Ngày xưa có một dự án");
  await page.type(message, "Việc kế tiếp");
  await page.clickOn('//button[@aria-label="Dừng và gửi"]');
  await page.find('(//*[normalize-space(text())="Đã làm việc kế tiếp."])[2]');
  await page.find(send);
  await prefer(false);

  step("keep a message as a prompt, and go on in a branch");
  await page.clickOn('(//button[@aria-label="Lưu thành prompt để dùng lại"])[1]');
  await page.clickOn('(//button[@aria-label="Rẽ nhánh từ đây"])[1]');
  await page.gone("Đã làm việc kế tiếp.");
  await page.see("(nhánh)");
  await page.find('//main//section[@aria-label="Các bước"][contains(., "0/3")]');
  await page.type(message, "/huong dan");
  await page.find('//*[@role="option"][contains(., "Prompt: Viết hướng dẫn sử dụng")]');
  await picture("saved-prompt");
  await page.clickOn('//*[@role="option"][contains(., "Prompt: Viết hướng dẫn sử dụng")]');
  assert.equal(await page.script('return document.querySelector("main textarea").value'), "Viết hướng dẫn sử dụng");
  await page.type(message, "\uE009a\uE000\uE003");

  step("go on after a new start");
  // The page forgets everything but what it has kept, like the app does.
  const restart = async () => {
    // What is typed into a document is kept a moment later.
    await new Promise((done) => setTimeout(done, 500));
    await reload();
    await page.find('//nav//button[contains(., "Đặt lịch khám")]');
  };
  const typed = () => page.script('return document.querySelector("main textarea").value');
  const drafts = () => page.script('return document.querySelectorAll("nav .unsent").length');
  // A file waits in the conversation that was changed above.
  const left = await drafts();
  const unsent = '//nav//div[@class="past"]//button[.//small[text()="Nháp"]]';
  const show = (name) => clickInList(`//main//li//button[contains(@class, "open")][contains(., "${name}")]`);
  await page.type(message, "Còn phần thanh toán thì sao?");
  await page.click("Cuộc trò chuyện mới");
  await page.find(unsent);
  await page.type(message, "Viết biên bản cho buổi họp chiều nay");
  await page.clickOn(unsent);
  await page.see("(nhánh)");
  assert.equal(await typed(), "Còn phần thanh toán thì sao?");
  await page.find('//nav//button[contains(., "Cuộc trò chuyện mới")]//small[text()="Nháp"]');
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  // Opens its menu as soon as it is there, before the document has been loaded. What can be done joins the list later.
  await page.script(`const look = new MutationObserver(() => {
    const top = document.querySelector("aside header");
    const menu = top?.querySelector('[aria-label="Thêm việc với tài liệu"]');
    if (!menu || top.querySelector("strong")?.textContent !== "Hướng dẫn.docx") return;
    look.disconnect();
    menu.click();
    window.early = ![...document.querySelectorAll('[role="menuitem"]')].some((one) => one.textContent.includes("Tự sửa"));
  }); look.observe(document.body, { childList: true, subtree: true, characterData: true });`);
  await show("Hướng dẫn.docx");
  await item("Tự sửa");
  assert.equal(await page.script("return window.early"), true);
  await page.find(editor);
  await page.press("Ghi chú chưa lưu. ");
  await page.clickOn(unsent);
  await page.type('//*[@role="separator"]', "\uE012\uE012\uE012");
  const share = () => page.script('return document.querySelector("aside.preview").clientWidth / document.querySelector(".stage").clientWidth');
  const before = await share();
  await picture("drafts");
  await restart();
  await page.find('//main//*[@class="bar"]//strong[contains(., "(nhánh)")]');
  assert.equal(await typed(), "Còn phần thanh toán thì sao?");
  await page.find(editor);
  await page.find('//aside//*[@role="textbox"][contains(., "Ghi chú chưa lưu.")]');
  assert(Math.abs((await share()) - before) < 0.01, "the window is divided as before");
  await picture("drafts-again");
  await page.click("Bỏ thay đổi");
  await page.click("Bỏ hẳn?");
  await page.find('//aside//*[contains(@class, "body")]');
  await page.type(message, "\uE009a\uE000\uE003");
  await page.click("Cuộc trò chuyện mới");
  assert.equal(await typed(), "Viết biên bản cho buổi họp chiều nay");
  await page.type(message, "\uE009a\uE000\uE003");
  // The letters of the whole app.
  await page.type(message, "\uE009=\uE000");
  await page.see("Cỡ chữ 115%");
  await page.type(message, "\uE0090\uE000");
  await page.see("Cỡ chữ 100%");
  await page.gone("Cỡ chữ 100%");
  assert.equal(await drafts(), left);

  step("fill in prompts");
  await page.clickOn('//main//*[@role="tab"][normalize-space(.)="Prompt"]');
  await page.find('//main//*[@class="prompts"]//button[contains(., "Viết kịch bản UAT")]');
  await picture("prompts");
  await page.clickOn('//main//*[@class="prompts"]//button[contains(., "Tóm tắt một tài liệu")]');
  const form = '//*[@role="dialog"]';
  await page.find(`${form}//select/optgroup[@label="File của dự án"]`);
  // The document on the right is the likely one.
  const likely = await page.script('return [document.querySelector("[role=dialog] select").value, document.querySelector("aside header strong").textContent]');
  assert.equal(likely[0], likely[1]);
  await page.clickOn(`${form}//*[@role="radio"][text()="khách hàng"]`);
  await picture("fill-in");
  await page.clickOn(`${form}//button[contains(., "Đưa vào khung chat")]`);
  assert.equal(await typed(), `Tóm tắt ${likely[0]} cho khách hàng, dài 5 gạch đầu dòng, chỉ giữ điều họ cần để ra quyết định.`);
  await page.type(message, "\uE009a\uE000\uE003");
  // One of the user's own.
  await page.click("Xem và tạo prompt");
  await page.click("Tạo prompt");
  await page.type(`${form}//input`, "Hỏi chỗ ghi quy định");
  await page.clickOn(`${form}//*[@role="textbox"]`);
  await page.press("Quy định về");
  await page.clickOn(`${form}//button[text()="Ô để điền"]`);
  await page.find(`${form}//*[@role="textbox"]//span[contains(@class, "blank")][text()="tên ô"]`);
  // Its name is marked, so that typing replaces it.
  await page.press("chủ đề");
  await page.see("Mỗi lần dùng, Fuku hỏi: chủ đề.");
  await picture("new-prompt");
  await page.press("\uE007 nằm ở file nào?");
  await page.find(`${form}//*[@role="textbox"]//p[contains(., "Quy định về chủ đề nằm ở file nào?")]`);
  await page.clickOn(`${form}//button[text()="Lưu"]`);
  const card = '//main//article[@aria-label="Hỏi chỗ ghi quy định"]';
  await page.find(`${card}[contains(., "Của bạn")]`);
  await fits();
  await picture("prompt-page");
  await page.clickOn(`${card}//button[text()="Dùng"]`);
  await page.type(`${form}//textarea`, "thanh toán\uE007");
  await page.find(message);
  const question = "Quy định về thanh toán nằm ở file nào?";
  assert.equal(await typed(), question);
  await page.clickOn(send);
  await page.see("Không có file nào nói về thanh toán.");
  await page.find(send);
  // The arrow keys call back what was sent.
  await page.type(message, "\uE013");
  assert.equal(await typed(), question);
  await page.type(message, "\uE013");
  assert.notEqual(await typed(), question);
  await page.type(message, "\uE015");
  assert.equal(await typed(), question);
  await page.type(message, "\uE015");
  assert.equal(await typed(), "");
  // A long text becomes a file, unless the user wants it in the message.
  const long = `Ghi chú họp lần 2\n${"Mỗi ca khám dài 20 phút. ".repeat(120)}`;
  await page.script(`
    const clipboardData = new DataTransfer();
    clipboardData.setData("text/plain", ${JSON.stringify(long)});
    document.querySelector('textarea[aria-label="Tin nhắn"]').dispatchEvent(new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true }));
  `);
  await page.find('//div[@class="attached"]//*[contains(., "Ghi chú họp lần 2 (đoạn dán).txt")]');
  assert.equal(readFileSync(join(project, ".fuku/attached/Ghi chú họp lần 2 (đoạn dán).txt"), "utf8"), long);
  await picture("long-paste");
  await page.click("Dán vào tin nhắn");
  await page.gone("(đoạn dán).txt");
  assert.equal(await typed(), long);
  await page.type(message, "\uE009a\uE000\uE003");
  // What was typed stays when a skill is chosen.
  await page.type(message, "Cho màn hình đặt lịch");
  await page.clickOn('//button[@aria-label="Chọn skill hoặc prompt"]');
  await page.type('//*[@role="menu"]//input', "srs");
  await picture("skill-menu");
  await item("Viết SRS");
  await page.see("Skill: Viết SRS");
  assert.equal(await typed(), "Cho màn hình đặt lịch");
  await page.clickOn('//div[@class="attached"]//button');
  await page.type(message, "\uE009a\uE000\uE003");

  step("find words");
  const sought = '//input[@aria-label="Tìm trong phần đang xem"]';
  // The key is let go after this, not before the next letter.
  const seek = async (words) => {
    await page.type(sought, "\uE009a\uE000");
    await page.type(sought, words);
  };
  // Before Safari 17.2, a frame around the paragraph is all there is.
  const inWords = await page.script('return "highlights" in CSS');
  const found = async (count) => {
    for (let tries = 0; tries < 50; tries++) {
      await page.find(`//form[@role="search"]/small[starts-with(., "${count}")]`);
      // The bar follows a moment after another document has come.
      const place = await page.script(`
        const around = document.querySelector(".around-found");
        const at = "highlights" in CSS ? [...(CSS.highlights.get("found") ?? [])][0] : around && document.createRange();
        if (around) at.selectNodeContents(around);
        const frame = at?.startContainer.parentElement?.closest(".body, .messages")?.getBoundingClientRect();
        if (!frame || at.collapsed) return null;
        const { top, bottom } = at.getBoundingClientRect();
        return { words: at.toString(), all: CSS.highlights?.get("find").size, inSight: top >= frame.top && bottom <= frame.bottom };`);
      if (place) return place;
      await new Promise((done) => setTimeout(done, 100));
    }
    throw new Error(`nothing is marked for ${count}`);
  };
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await show("SRS.docx");
  // The buttons move aside when the number of versions is known.
  await page.find('//aside//*[contains(@class, "versions")]');
  await page.clickOn(document);
  await item("Tìm trong tài liệu");
  await page.type(sought, "benh nhan");
  const first = await found("1/");
  assert(first.words.toLowerCase().includes("bệnh nhân") && (!inWords || (first.words.length === 9 && first.all > 3)) && first.inSight, JSON.stringify(first));
  await picture("find");
  await page.type(sought, "\uE007\uE007");
  assert((await found("3/")).inSight, "the third place is in sight");
  await page.type(sought, "\uE008\uE007\uE000");
  await found("2/");
  await seek("không có từ này");
  await page.see("Không thấy");
  await page.type(sought, "\uE00C");
  await page.gone("Không thấy");
  // In a sheet, and on a page, that is not in sight yet.
  await show("Test case.xlsx");
  await page.clickOn(document);
  await item("Tìm trong tài liệu");
  await page.type(sought, "TC_HL_001");
  await page.find('//*[@role="tab"][@aria-selected="true"][contains(., "Hủy lịch")]');
  assert((await found("1/")).inSight, "the other sheet is shown");
  await picture("find-sheet");
  await show("Quy trình.pdf");
  await seek("use case diagram");
  await page.find('//div[@class="pager"][contains(., "Trang 3/4")]');
  assert((await found("")).inSight, "the page is shown");
  await picture("find-page");
  // Everywhere in the project. What is chosen is opened at the words.
  const everywhere = '//input[@aria-label="Tìm mọi thứ"]';
  await page.clickOn('//nav//button[contains(., "Tìm kiếm")]');
  await page.type(everywhere, "20 phut");
  await page.find('//*[@role="option"][contains(., "Biên bản họp.txt")][contains(., "Mỗi ca khám dài 20 phút")]');
  await picture("find-everywhere");
  await page.clickOn('//*[@role="option"][contains(., "SRS.docx")][contains(., "chỗ")]');
  await page.find('//aside[contains(., "Đặc tả yêu cầu")]//header[contains(., "SRS.docx")]');
  assert.match((await found("1/")).words, inWords ? /^20 phút$/ : /20 phút/);
  await page.clickOn('//nav//button[contains(., "Viết hướng dẫn sử dụng")][not(contains(., "nhánh"))]');
  await page.clickOn('//button[@aria-label="Tìm trong cuộc trò chuyện"]');
  await seek("ba bước");
  assert.match((await found("1/")).words, inWords ? /^Ba bước$/ : /Ba bước/);
  await picture("find-talk");
  await page.clickOn('//button[@aria-label="Đóng phần tìm"]');
  assert.equal(await page.script('return CSS.highlights?.has("find") ?? Boolean(document.querySelector(".around-found"))'), false);

  step("follow a changed source");
  put("Biên bản họp.txt", "Thành phần: 5 người.\n\nPhòng khám An Tâm cần trang web đặt lịch.\n\nMỗi ca khám dài 20 phút.\n\nChỉ bác sĩ phụ trách xem được hồ sơ.\n");
  put("src/booking.ts", "// Rules for appointments\nexport const CANCEL_BEFORE_HOURS = 12;\n");
  // The user comes back from another program.
  await page.script('dispatchEvent(new Event("focus"))');
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.find('//li[contains(., "SRS.docx")][contains(., "Nguồn đã đổi")]');
  await show("SRS.docx");
  await page.see("1 nguồn đã đổi");
  await note("outdated");
  await page.find('//ins[contains(., "= 12")]');
  await picture("changed-source");
  await page.click("Cập nhật vị trí");
  await page.see("Bản 4/4");
  await page.gone("đã chuyển sang");
  await page.click("Vẫn đúng");
  await page.gone("nguồn đã đổi");

  step("delete, and bring back");
  const options = (name) => clickInList(`//button[@aria-label="Tùy chọn cho ${name}"]`);
  // Its list has followed what was done next to it.
  await page.find('//main//li[contains(., "SRS.docx")][contains(., "Bản 4")][not(contains(., "Nguồn đã đổi"))]');
  await options("Tóm tắt hướng dẫn.docx");
  await item("Xóa");
  await page.see("Đã xóa “Tóm tắt hướng dẫn.docx”");
  await fits();
  const trash = '//*[@role="radio"][contains(., "Thùng rác")]';
  await page.clickOn(trash);
  await page.find('//section[@aria-label="Thùng rác"][contains(., "Tóm tắt hướng dẫn.docx")]');
  await picture("trash");
  await page.click("Hoàn tác");
  await page.find('//aside//header[contains(., "Tóm tắt hướng dẫn.docx")]');
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await options("Tóm tắt hướng dẫn.docx");
  await item("Xóa");
  await page.clickOn(trash);
  await page.clickOn('//button[@aria-label="Dọn sạch thùng rác"]');
  await page.click("Xóa hẳn?");
  await page.gone("Thùng rác");
  await page.gone("Hoàn tác");

  step("answer the open points of a document");
  await page.click("Cuộc trò chuyện mới");
  await page.type(message, "Viết yêu cầu đổi lịch");
  await page.clickOn(send);
  await page.see("3 điểm cần xác nhận");
  await page.find('//main//button[@aria-label="Gửi"]');
  await picture("open-points");
  await note("points");
  const point = (words) => `//aside//li[contains(., "${words}")]`;
  await page.click("Theo mọi đề xuất");
  await page.find(`${point("mất phí")}//button[@aria-checked="true"][contains(., "Không, nếu đổi trước 24 giờ")]`);
  await page.see("Đã trả lời 2/5");
  await page.clickOn(`${point("mất phí")}//button[text()="Có"]`);
  await picture("points");
  await page.clickOn('//aside//summary[contains(., "2 chỗ AI tự giả định")]');
  await page.clickOn(`${point("đổi được 2 lần")}//button[text()="Đồng ý"]`);
  await page.see("Đã trả lời 3/5");
  // To the place in the document, and back to the answers.
  await page.clickOn(`${point("đổi được 2 lần")}//button[@title="Xem trong tài liệu"]`);
  await page.find(`${STRIP}//*[contains(., "Đã trả lời 3/5")]`);
  await until('return document.getAnimations().some((one) => one.effect.target?.textContent.startsWith("BR02"));');
  await note("points");
  await page.type(`${point("bằng cách nào")}//textarea`, "Qua Zalo");
  await page.see("Đã trả lời 4/5");
  await page.click("Gửi AI cập nhật");
  await page.see("Đã cập nhật theo câu trả lời.");
  const decided = JSON.stringify(model.requests.at(-1).messages);
  for (const words of ["“Đổi lịch có mất phí không?” → Có", "→ Lễ tân duyệt", "Quy tắc · BR02: “Mỗi lịch đổi được 2 lần” → Đồng ý", "→ Qua Zalo"])
    assert(decided.includes(words), words);
  await page.see("1 điểm cần xác nhận");
  await page.find('//main//button[@aria-label="Gửi"]');
  await page.gone("Có phần mới");
  await picture("answered-points");
  await page.clickOn('//aside//button[@aria-label="Để sau"]');
  await page.gone("1 điểm cần xác nhận");

  step("approve a document");
  await page.clickOn(document);
  await page.find('//*[@role="menuitem"][contains(., "Chờ duyệt")]');
  await picture("document-menu");
  await item("Đã duyệt");
  const standing = (text) => `//aside//header//button[@aria-label="Trạng thái"][contains(., "${text}")]`;
  await page.find(standing("Đã duyệt"));
  // The editor opens where the user is.
  await page.script(
    'const row = [...document.querySelectorAll("aside td")].find((one) => one.textContent.startsWith("Mỗi lịch")); getSelection().selectAllChildren(row);',
  );
  await page.clickOn(document);
  await item("Tự sửa");
  await page.find(editor);
  const place = await page.script("const { anchorNode: text, anchorOffset: at } = getSelection(); return text.data?.slice(at, at + 9);");
  assert.equal(place, "Mỗi lịch ");
  await page.press("Hai bên đồng ý. ");
  await page.press("s", "\uE009");
  await page.see("Bản 3/3");
  await page.clickOn(standing("Đã sửa sau khi duyệt"));
  await item("Xem phần đã sửa từ khi duyệt");
  // Drivers do not agree where the words are typed.
  await page.find('//*[contains(@class, "compared")]//*[self::ins or contains(@class, "added")][contains(., "Hai bên đồng ý.")]');
  await picture("since-approval");
  await page.click("Xong");
  await page.clickOn('//button[@aria-label="Chọn bản"]');
  await page.find('//*[@role="menuitem"][contains(., "Bản 2")][contains(., "đã duyệt")]');
  await picture("versions");
  await item("Bản 1");
  await page.see("Bản cũ");
  await page.clickOn('//button[@aria-label="Chọn bản"]');
  await item("Bản 3");
  await page.clickOn(document);
  await item("Thông tin");
  await page.find('//*[@role="dialog"][contains(., "booking.ts")][contains(., "2 bảng")]');
  await picture("facts");
  await page.click("Đóng");
  // Tables arrive in Word with their lines, and diagrams as pictures.
  await page.script("navigator.clipboard.write = async ([item]) => { window.copied = await (await item.getType('text/html')).text(); };");
  await page.clickOn(document);
  await item("Chép cả tài liệu");
  const copied = await until("return window.copied;");
  assert(/<table[^]*<td[^>]*border[^]*Mỗi lịch/.test(copied) && !copied.includes("<button"), copied);
  const talking = 'const main = getComputedStyle(document.querySelector("main")); return main.display !== "none" && main.visibility === "visible";';
  await page.clickOn('//button[@aria-label="Mở rộng khung xem"]');
  await until(talking.replace(/return (.*);/, "return !($1);"));
  await picture("expanded");
  await page.clickOn('//button[@aria-label="Thu khung xem lại"]');
  await until(talking);
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.find('//main//li[contains(., "Đổi lịch.docx")][contains(., "đã sửa sau khi duyệt")]');

  step("tell the AI about yourself");
  await page.clickOn('//nav//button[@aria-label="Cài đặt"]');
  await tab("Về bạn");
  await page.type("Vai trò", "BA của An Tâm");
  await page.click("Lưu thông tin");
  await page.see("Đã lưu. AI áp dụng");
  await picture("about-you");
  await tab("Mức sử dụng");
  await page.find('//section[@aria-label="Mức sử dụng AI"]//td[not(text()="0")]');
  await page.find('//section[@aria-label="Mức sử dụng AI"]//th[@title="fake"]');
  await page.type('//input[@aria-label="fake: input"]', "5\uE004");
  await page.find('//*[contains(@class, "tiles")][contains(., "$")]');
  await picture("settings-usage");

  step("choose which models are offered");
  await tab("Model");
  await page.clickOn('//li[contains(., "Fake cũ")]//input');
  await page.see("1/2 đang bật");
  await picture("settings-models");
  await page.type('//input[@aria-label="Tìm trong cài đặt"]', "giãn dòng");
  await page.find('//*[@role="radiogroup"][@aria-label="Giãn dòng"]');
  await picture("settings-search");
  await tab("Cách AI làm việc");
  await page.clickOn('//*[@role="radiogroup"][@aria-label="Độ dài câu trả lời"]//button[text()="Ngắn"]');
  await page.find('//*[@role="radiogroup"][@aria-label="Độ dài câu trả lời"]//button[text()="Ngắn"][@aria-checked="true"]');
  await tab("Riêng tư");
  await page.type('//input[@aria-label="Tên file hoặc thư mục"]', "Bảng lương\uE007");
  await page.see("Mọi tên có “Bảng lương”");
  await page.see("Đã lưu. AI áp dụng");
  await picture("settings-private");
  await page.click("Quay lại");
  await page.click("Cuộc trò chuyện mới");
  await page.clickOn('//button[@aria-label="Đổi AI"]');
  await page.find('//*[@role="menuitem"][contains(., "Fake mới")]');
  await page.gone("Fake cũ");
  await picture("engine");
  await closeMenu();
  await page.clickOn('//button[@aria-label="Effort"]');
  await picture("effort");
  await item("Việc khó");
  await page.type(message, "Việc kế tiếp");
  await page.clickOn(send);
  await page.see("Đã làm việc kế tiếp.");
  await page.find(send);
  const told = JSON.stringify(model.requests.at(-1));
  assert(told.includes("BA của An Tâm"), "the agent knows the user");
  assert(told.includes('"high"'), "the model is told how hard to think");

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

  step("keep conversations in order");
  const past = (name) => `//nav//div[@class="past"][.//button[@title="${name}"]]`;
  const more = (name) => page.clickOn(`${past(name)}//button[@aria-haspopup]`);
  const [srs, payment, branch] = ["Viết SRS cho dự án này", question, "Viết hướng dẫn sử dụng (nhánh)"];
  const none = async (selector) => {
    const there = `return Boolean(document.querySelector(${JSON.stringify(selector)}))`;
    for (let tries = 0; await page.script(there); tries++) {
      assert(tries < 50, `${selector} is gone`);
      await new Promise((done) => setTimeout(done, 100));
    }
  };
  // What usually comes next waits in the field, with its skill.
  await page.clickOn('//*[@role="group"][@aria-label="Bước tiếp theo"]//button[text()="Viết test case"]');
  assert.equal(await typed(), "Viết test case cho SRS.docx");
  await page.see("Skill: Viết test case");
  await picture("next-steps");
  await page.clickOn('//div[@class="attached"]//button');
  await page.type(message, "\uE009a\uE000\uE003");
  // An answer that the user has not seen.
  const seen = '//*[@role="img"][@aria-label="Chưa đọc"]';
  await page.type(message, "Kể chuyện ngắn");
  await page.clickOn(send);
  await page.find('//button[@aria-label="Dừng"]');
  await page.clickOn(`${past(payment)}//button[@title]`);
  await page.find(`${past(srs)}${seen}`);
  await picture("unread");
  await page.clickOn(`${past(srs)}//button[@title]`);
  await none("nav .new");
  await more(srs);
  await item("Đánh dấu chưa đọc");
  await page.find(`${past(srs)}${seen}`);
  await more(srs);
  await item("Đánh dấu đã đọc");
  await none("nav .new");
  // Whatever is typed goes to the AI. Esc twice stops it.
  await page.type('//nav//button[contains(., "Tìm kiếm")]', "k");
  assert.equal(await typed(), "k");
  await page.type(message, "\uE009a\uE000\uE003");
  await page.type(message, "Kể chuyện dài");
  await page.clickOn(send);
  await page.see("Ngày xưa có một dự án phần mềm. Ngày xưa");
  await page.script('document.querySelector(".messages").scrollTo({ top: 0 })');
  await page.find('//button[@aria-label="Xuống cuối"][contains(., "Có phần mới")]');
  await picture("new-below");
  assert(await page.script('return document.querySelector(".messages").scrollTop < 40'), "new words do not pull the reader away");
  // The one that closes something does not count.
  await page.clickOn('//button[@aria-label="Tìm trong cuộc trò chuyện"]');
  await page.type('//input[@aria-label="Tìm trong phần đang xem"]', "\uE00C");
  await none(".find");
  assert(!(await page.script('return Boolean(document.querySelector(".brief"))')), "Esc in the search has nothing to do with the AI");
  await page.type(message, "\uE00C");
  await page.see("Bấm Esc lần nữa để dừng AI");
  await page.type(message, "\uE00C");
  await page.find(send);
  await page.clickOn('//button[@aria-label="Xuống cuối"]');
  await page.see("Bạn đã dừng câu trả lời này.");
  await none(".below");
  // Goes to a message far up, and back to the end.
  await page.clickOn('//button[@aria-label="Tới một tin nhắn của bạn"]');
  await page.find('(//*[@role="menuitem"])[3]');
  await picture("asked");
  await item(srs);
  await page.find('//button[@aria-label="Xuống cuối"]');
  assert(await page.script('return document.querySelector(".messages").scrollTop < 40'), "the first message is in sight");
  await picture("below");
  await page.clickOn('//button[@aria-label="Xuống cuối"]');
  await none(".below");
  // A long message is folded.
  await page.script(`
    const field = document.querySelector('textarea[aria-label="Tin nhắn"]');
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set.call(field, "Việc kế tiếp" + "\\nviệc".repeat(15));
    field.dispatchEvent(new Event("input", { bubbles: true }));
  `);
  await page.clickOn(send);
  await page.see("Đã làm việc kế tiếp.");
  await page.find(send);
  await page.find('//button[@aria-expanded="false"][text()="Xem hết"]');
  await picture("folded");
  await page.click("Xem hết");
  await page.click("Thu gọn");
  // Put away, and back again.
  const archive = '//nav//details[contains(., "Đã lưu trữ")]';
  await more(branch);
  await item("Lưu trữ");
  await page.see(`Đã lưu trữ “${branch}”`);
  await page.find(`${archive}${past(branch).replace("//nav", "")}`);
  await page.click("Hoàn tác");
  await page.find(`//nav//section${past(branch).replace("//nav", "")}`);
  await none("nav details");
  await more(branch);
  await item("Chọn nhiều");
  await clickInMiddle(`//nav//label[@title="${payment}"]`);
  await page.find('//*[@role="toolbar"][contains(., "Đã chọn 2")]');
  await picture("many");
  const many = (name) => page.clickOn(`//*[@role="toolbar"]//button[@aria-label="${name}"]`);
  await many("Lưu trữ");
  await page.see("Đã lưu trữ 2 cuộc trò chuyện");
  await page.clickOn(`${archive}/summary`);
  await picture("archived");
  // Something new takes it out again. Who works somewhere else is told by the system, and led back to it.
  await page.script(`
    const { fetch } = window;
    window.fetch = (address, options) => {
      if (String(address).endsWith("/notify")) window.notified = JSON.parse(options.body);
      return fetch(address, options);
    };
    document.hasFocus = () => false;
  `);
  await page.clickOn(`${past(payment)}//button[@title]`);
  await page.type(message, "Việc kế tiếp");
  await page.clickOn(send);
  await page.find(`//nav//section${past(payment).replace("//nav", "")}`);
  const notified = await until("return window.notified;");
  assert.deepEqual([notified.title, notified.text], [payment, "Đã làm việc kế tiếp."]);
  await page.script("delete document.hasFocus;");
  await page.clickOn('//nav//button[contains(., "Skill")]');
  await page.command("plugin:event|emit", { event: "go", payload: notified.place });
  await page.see("Đã làm việc kế tiếp.");
  await page.find(send);
  await more(branch);
  await item("Chọn nhiều");
  await clickInMiddle(`//nav//label[@title="${payment}"]`);
  await many("Xóa các cuộc đã chọn");
  await page.see("Đã xóa 2 cuộc trò chuyện");
  await page.see("Bạn cần tài liệu gì cho Đặt lịch khám?");
  await page.click("Hoàn tác");
  await page.find(past(payment));
  await page.find(past(branch));

  step("other pages");
  await page.clickOn('//nav//button[@aria-label="Cài đặt"]');
  await picture("settings");
  await tab("Giao diện");
  await page.click("Tối");
  await picture("settings-dark");
  await tab("Mức sử dụng");
  await picture("settings-usage-dark");
  await tab("Giao diện");
  await page.click("Theo máy tính");
  const others = { "Trò chuyện": "chat", "Phím tắt": "keys", "Kết nối AI": "connection", "Cách AI làm việc": "work", "Tài liệu": "documents", "Dữ liệu": "data" };
  for (const [name, file] of Object.entries(others)) {
    await tab(name);
    await picture(`settings-${file}`);
  }
  await tab("Về Fuku");
  await page.see(`Đã có bản ${NEWER}.`);
  await picture("settings-app");
  await page.script("navigator.clipboard.writeText = async (text) => { window.support = text; };");
  await page.click("Chép");
  await page.see("Đã chép thông tin hỗ trợ.");
  const support = await page.script("return window.support;");
  assert(/^Fuku \d+\.\d+\.\d+\n.*web view \d[^]*AI: custom provider$/.test(support), support);
  await page.click("Có gì mới");
  await news("Có gì mới trong Fuku", LATEST);
  await picture("news");
  await page.clickOn('//*[@role="dialog"]//button[text()="Đóng"]');

  step("look into the log as a developer");
  assert(!(await page.script(`return [...document.querySelectorAll('[role="tab"]')].some((one) => one.textContent === "Developer");`)), "users do not see it");
  const turn = (name) => clickInMiddle(`//li[contains(., "${name}")]//*[@role="switch" or @type="checkbox"]`);
  await turn("Chế độ Developer");
  await tab("Developer");
  await page.find('//*[@role="log"]//*[contains(., "PDF of")]');
  await page.click("Tạo lỗi thử");
  const logged = '//*[@role="log"]/div';
  await page.find(`${logged}[contains(@class, "error")][contains(., "A test from the page for developers")]`);
  await picture("developer");
  await page.type('//input[@aria-label="Tìm trong log"]', "for developers");
  await until("return document.querySelectorAll('[role=\"log\"] > div').length === 1;");
  await picture("developer-log");
  await turn("Hiện khung bố cục");
  await picture("developer-outlines");
  await turn("Hiện khung bố cục");
  await page.click("Chuẩn bị lại");
  await page.see("Đã chuẩn bị lại LaTeX.");

  await tab("Phím tắt");
  await page.clickOn('//button[@aria-label="Đổi phím: Cài đặt"]');
  await page.see("Nhấn phím mới…");
  await page.type('//button[@aria-label="Đổi phím: Cài đặt"]', "\uE009m\uE000");
  const pressed = process.platform === "darwin" ? "⌘ + M" : "Ctrl + M";
  await page.find(`//button[@aria-label="Đổi phím: Cài đặt"][text()="${pressed}"]`);
  await page.click("Quay lại");

  step("make it look different");
  const styled = (selector, name) => page.script(`return getComputedStyle(document.querySelector('${selector}'))['${name}'];`);
  const slide = (label, value) =>
    page.script(`
      const field = document.querySelector('input[aria-label="${label}"]');
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(field, "${value}");
      field.dispatchEvent(new Event("input", { bubbles: true }));
      field.dispatchEvent(new PointerEvent("pointerup", { bubbles: true }));
    `);
  const pick = (group, name) => page.clickOn(`//*[@role="radiogroup"][@aria-label="${group}"]//button[normalize-space(.)="${name}"]`);
  const part = (name) => page.clickOn(`//*[@aria-label="Phần của giao diện"]//button[text()="${name}"]`);
  const option = (select, name) => page.clickOn(`//select[@aria-label="${select}"]/option[text()="${name}"]`);
  await page.clickOn('//nav//button[@aria-label="Cài đặt"]');
  await tab("Giao diện");
  await pick("Màu nền", "Sáng");
  await pick("Bộ màu khi nền sáng", "Giấy ấm");
  await page.clickOn('//*[@aria-label="Màu nhấn"]//button[@aria-label="Xanh ngọc"]');
  await page.clickOn('//label[contains(., "Nút chính theo màu nhấn")]');
  assert.equal(await styled(".sample", "backgroundColor"), "rgb(251, 247, 238)");
  await picture("look-colours");
  await pick("Màu nền", "Tối");
  await pick("Bộ màu khi nền tối", "Xanh đêm");
  await page.clickOn('//label[contains(., "Tài liệu cũng nền tối")]');
  await picture("look-dark");
  await part("Chữ");
  await option("Font giao diện", "Be Vietnam Pro");
  await option("Font tin nhắn", "Source Serif 4");
  await slide("Cỡ chữ tin nhắn", 17);
  assert.equal(await styled(".sample .rich", "fontSize"), "17px");
  assert(/^"?Source Serif 4/.test(await styled(".sample .rich", "fontFamily")));
  await page
    .later("return document.fonts.load('400 14px \"Be Vietnam Pro\"', 'Đổi lịch').then((all) => all.length);")
    .then((count) => assert(count > 0, "the font comes with the app"));
  await picture("look-letters");
  await part("Trò chuyện");
  await pick("Kiểu tin nhắn của bạn", "Theo màu nhấn");
  await picture("look-talk");
  await part("Bố cục");
  await pick("Góc bo", "Tròn");
  await pick("Thanh bên nằm ở", "Phải");
  await page.clickOn('//*[@class="pick"]//label[contains(., "Marketplace")]');
  await picture("look-layout");
  await page.click("Quay lại");
  await page.clickOn('(//nav//div[@class="past"]/button)[1]');
  await page.find('//*[@class="thread"]');
  assert((await page.script("return document.querySelector('nav').getBoundingClientRect().left;")) > 500, "the sidebar is on the right");
  await picture("look-chat");
  await page.clickOn('//nav//button[@aria-label="Mục khác"]');
  await page.clickOn('//*[@role="menu"]//*[contains(., "Marketplace")]');
  await page.find('//main//h1[contains(., "Marketplace")]');
  await page.clickOn('//nav//button[@aria-label="Cài đặt"]');
  await tab("Giao diện");
  await page.click("Đặt lại giao diện");
  assert.equal(await styled(".sample .rich", "fontSize"), "14.5px");
  assert((await page.script("return document.querySelector('nav').getBoundingClientRect().left;")) < 10, "the sidebar is back");
  await page.click("Quay lại");

  step("choose the sound");
  await page.clickOn('//nav//button[@aria-label="Cài đặt"]');
  await tab("Chung");
  await page.script(`
    window.loud = [];
    const own = AudioContext.prototype.createGain;
    AudioContext.prototype.createGain = function () { const gain = own.call(this); window.loud.push(gain); return gain; };
  `);
  const loudest = async () => Number((await page.script("return window.loud.splice(0)[0]?.gain.value ?? -1;")).toFixed(2));
  await page.clickOn('//label[contains(., "Phát tiếng khi AI làm xong")]');
  assert.equal(await loudest(), 0.49);
  await slide("Âm lượng", 100);
  assert.equal(await loudest(), 1);
  await option("Kiểu tiếng", "Chuông");
  await page.find('//output[text()="100%"]');
  await picture("sound");
  await page.clickOn('//label[contains(., "Phát tiếng khi AI làm xong")]');
  await page.gone("Âm lượng");
  await page.click("Quay lại");

  step("pages without a conversation");
  await page.clickOn('//nav//button[contains(., "Skill")]');
  await page.see("SRS mẫu An Tâm");
  await fits();
  await picture("skills");
  await page.clickOn('//article[@aria-label="SRS mẫu An Tâm"]//button[contains(@class, "open")]');
  await picture("skill");
  await page.clickOn('//*[@role="dialog"]//button[text()="Đóng"]');
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.see("Bản 4");
  await fits();
  await picture("library");
  await page.clickOn('//*[@role="radio"][contains(., "File của dự án")]');
  await page.find('//button[@title="src/booking.ts"]');
  await fits();
  await picture("library-files");
  await page.clickOn('//nav//button[@aria-label="Dự án"]');
  await page.see("Đang mở");
  await picture("projects");
  await page.clickOn('//nav//button[@title="Viết SRS cho dự án này"]');
  await page.see("Bệnh nhân có được đổi lịch");

  step("add something from the shop, for this project only");
  const offer = (name) => `//article[@aria-label="${name}"]`;
  await page.clickOn('//nav//button[contains(., "Marketplace")]');
  await page.find(offer("Bộ Jira"));
  await fits();
  await picture("market");
  await page.clickOn('//button[@aria-label="Trang sau"]');
  await page.gone("Bộ Jira");
  await picture("market-page-2");
  await page.clickOn('//*[@role="radio"][starts-with(., "MCP")]');
  await page.find(offer("Jira và Confluence"));
  await fits();
  await picture("market-services");
  await page.clickOn('//*[@aria-label="Loại"]//*[@role="radio"][starts-with(., "Tất cả")]');
  await page.type('//input[@aria-label="Tìm trong Marketplace"]', "viet brd");
  await page.gone("Jira và Confluence");
  await page.clickOn(`${offer("Viết BRD")}//button[text()="Thêm"]`);
  await picture("market-where");
  await page.clickOn('//*[@role="menuitem"][contains(., "Chỉ dự án này")]');
  await page.find(`${offer("Viết BRD")}//input[@role="switch"]`);
  const has = async (where, id) => (await page.command("skills", { folder: where })).some((skill) => skill.id === id);
  assert((await has(project, "brd")) && !(await has(null, "brd")), "the skill is only there for this project");
  await page.clickOn(`${offer("Viết BRD")}//button[contains(@class, "open")]`);
  await page.find('//*[@role="dialog"][@aria-label="Viết BRD"]//input[@role="switch"]');
  await picture("market-skill");
  await page.clickOn('//*[@role="dialog"]//button[text()="Đóng"]');
  await page.clickOn('//button[@role="radio"][starts-with(., "Đã cài")]');
  await page.find(offer("Viết BRD"));

  step("connect a service");
  await page.clickOn('//button[@aria-label="Thêm từ nguồn khác"]');
  await picture("market-other");
  await page.clickOn('//*[@role="menuitem"][contains(., "MCP server")]');
  await page.type('//*[@role="dialog"]//input[starts-with(@placeholder, "Ví dụ")]', "Việc của đội");
  await page.type('//*[@role="dialog"]//input[starts-with(@placeholder, "https")]', service.url);
  await picture("market-address");
  await page.clickOn('//*[@role="dialog"]//button[text()="Thêm"]');
  await page.type('//input[@aria-label="Access token"]', TOKEN);
  await picture("service-locked");
  await page.click("Dùng token");
  const ability = (name) => `//section[@aria-label="AI được làm gì"]//li[contains(., "${name}")]//input`;
  await page.find(ability("Tìm việc"));
  await picture("service");
  const checked = (xpath) =>
    page.script(`return document.evaluate(${JSON.stringify(xpath)}, document, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null).singleNodeValue.checked`);
  assert((await checked(ability("Tìm việc"))) && !(await checked(ability("Tạo việc"))), "what changes something waits for the user");
  await page.clickOn('//*[@role="dialog"]//button[text()="Đóng"]');
  await page.click("Cuộc trò chuyện mới");
  await page.type(message, "Tra việc của đội");
  await page.clickOn(send);
  await page.see("AT-12 đang mở.");
  await page.see("Tra cứu Việc của đội");
  await picture("service-used");
  assert.deepEqual(service.calls, [{ name: "search_issues", arguments: { text: "đặt lịch" } }]);
  const offered = JSON.stringify(model.requests.at(-1).tools);
  assert(offered.includes("search_issues") && !offered.includes("create_issue"), "the AI only sees what the user allows");

  step("ask before something changes in a service");
  await page.clickOn('//nav//button[contains(., "Marketplace")]');
  await page.clickOn('//button[@role="radio"][starts-with(., "Đã cài")]');
  await page.clickOn(`${offer("Việc của đội")}//button[contains(@class, "open")]`);
  await page.clickOn(ability("Tạo việc"));
  await page.clickOn('//*[@role="dialog"]//button[text()="Đóng"]');
  await page.click("Cuộc trò chuyện mới");
  await page.type(message, "Tạo việc cho đội");
  await page.clickOn(send);
  const wish = '//section[@aria-label="AI xin phép"]';
  await page.find(`${wish}//dd[text()="Gửi email nhắc lịch"]`);
  await page.see("Bạn bấm Đồng ý để tôi tạo việc nhé.");
  assert.equal(service.calls.length, 1, "nothing happens before the user agrees");
  assert(JSON.stringify(model.requests.at(-1)).includes("NOT done yet"), "the AI knows that it has to wait");
  await picture("service-asks");
  await clickInMiddle(`${wish}//button[text()="Đồng ý"][not(@disabled)]`);
  await page.see("Đã tạo AT-12.");
  assert.deepEqual(service.calls.slice(1), [{ name: "create_issue", arguments: { text: "Gửi email nhắc lịch" } }]);
  assert(JSON.stringify(model.requests.at(-1)).includes("done: create_issue: AT-12"), "the AI knows what has come out of it");
  await page.see("Ghi ra Việc của đội");
  await page.find(`${wish}//*[contains(., "Đã đồng ý")]`);
  await picture("service-allowed");
  await page.type(message, "Tạo việc cho đội");
  await page.clickOn(send);
  await clickInMiddle(`${wish}//button[text()="Từ chối"][not(@disabled)]`);
  await page.see("Tôi không tạo nữa.");
  assert.equal(service.calls.length, 2, "nothing happens when the user refuses");
  await page.command("switch_extension", { key: "service/viec-cua-doi", folder: project, on: false });
  await page.click("Cuộc trò chuyện mới");
  await page.type(message, "Việc kế tiếp");
  await page.clickOn(send);
  await page.see("Đã làm việc kế tiếp.");
  assert(!JSON.stringify(model.requests.at(-1).tools).includes("search_issues"), "a service that is off is gone");

  step("connect what the AI suggests");
  await page.type(message, "Kết nối Notion giúp tôi");
  await page.clickOn(send);
  await page.see("Bạn bấm Kết nối ở trên nhé.");
  assert(JSON.stringify(model.requests.at(-1)).includes("Google Docs: https://docsmcp"), "the AI knows what the shop has");
  await picture("suggested");
  await page.clickOn('//section[@aria-label="Kết nối Notion"]//button');
  await page.find('//*[@role="dialog"][@aria-label="Notion"]//button[contains(., "Thêm")]');
  await page.clickOn('//*[@role="dialog"]//button[text()="Đóng"]');

  step("choose how far the AI may go");
  const allow = async (level) => {
    await page.clickOn('//button[@aria-label="Quyền của AI"]');
    await picture(`access-${level === "Toàn quyền" ? "full" : "menu"}`);
    await page.clickOn(`//*[@role="menuitem" or @role="menuitemradio"][contains(., "${level}")]`);
  };
  const isWritten = async () => (await page.command("overview", { folder: project })).documents.includes("Ghi chú.docx");
  const noted = async () => page.command("document", { folder: project, name: "Ghi chú.docx", version: null });
  const proposal = '//section[@aria-label="Đề xuất cho Ghi chú.docx"]';
  await page.click("Cuộc trò chuyện mới");
  await allow("Chỉ đề xuất");
  await page.type(message, "Soạn ghi chú");
  await page.clickOn(send);
  await page.see("Bạn xem ghi chú tôi đề xuất nhé.");
  assert(JSON.stringify(model.requests.at(-1)).includes("only wants proposals now"), "the AI may not write");
  assert(!(await isWritten()), "nothing is written");
  await allow("Hỏi trước khi sửa");
  await page.type(message, "Soạn ghi chú");
  await page.clickOn(send);
  await page.find(`${proposal}//button[text()="Đồng ý"][not(@disabled)]`);
  await page.see("AI đề xuất viết tài liệu này");
  assert(!(await isWritten()), "a proposal is no document yet");
  await picture("proposed-new");
  await page.clickOn('//aside//*[contains(@class, "proposed")]//button[text()="Đồng ý"]');
  await page.see("Đã đồng ý đề xuất cho Ghi chú.docx");
  assert((await isWritten()) && (await noted()).version === 1, "it is one now");
  await page.find(`${proposal}//*[contains(., "Đã đồng ý")]`);
  await page.type(message, "Dời buổi họp");
  await page.clickOn(send);
  await page.see("AI đề xuất sửa 2 chỗ");
  await page.find(`${proposal}//button[text()="Đồng ý"][not(@disabled)]`);
  assert((await noted()).text.includes("thứ Hai"), "the document stays as it was");
  await picture("proposed-change");
  await page.click("Chọn từng chỗ");
  await page.clickOn('(//aside//button[starts-with(@aria-label, "Bỏ") or text()="Bỏ"])[last()]');
  await picture("proposed-parts");
  await page.click("Đồng ý phần còn lại");
  await page.see("Đã đồng ý đề xuất cho Ghi chú.docx");
  const kept = await noted();
  assert(kept.version === 2 && kept.text.includes("thứ Tư") && kept.text.includes("Phòng 201"), kept.text);
  await page.type(message, "Thêm người dự");
  await page.clickOn(send);
  await clickInMiddle(`${proposal}//button[text()="Từ chối"][not(@disabled)]`);
  await page.see("Đã từ chối đề xuất cho Ghi chú.docx");
  await page.see("Bản 2/2");
  await page.gone("Không có tài liệu");
  assert(JSON.stringify(model.requests.at(-1)).includes("has accepted your proposal"), "the AI knows what the user has said");
  await picture("proposed-rejected");
  await page.click("Hoàn tác");
  await page.see("AI đề xuất sửa 1 chỗ");
  await clickInMiddle(`${proposal}//button[text()="Từ chối"][not(@disabled)]`);
  await page.see("Đã từ chối đề xuất cho Ghi chú.docx");
  assert(!(await noted()).text.includes("Lan"), "nothing is left of what the user did not want");
  await allow("Toàn quyền");
  await allow("Tự động");
  await page.type(message, "Thêm người dự");
  await page.clickOn(send);
  await page.see("Sửa Ghi chú.docx");
  assert((await noted()).version === 3 && (await noted()).text.includes("Lan"), "now it writes by itself");

  step("bring a client for Google");
  await page.clickOn('//nav//button[contains(., "Marketplace")]');
  await page.type('//input[@aria-label="Tìm trong Marketplace"]', "google docs");
  await page.clickOn(`${offer("Google Docs")}//button[text()="Thêm"]`);
  await page.clickOn('//*[@role="menuitem"][contains(., "Chỉ dự án này")]');
  await page.see("Google cần một Client ID (OAuth client) của riêng bạn");
  await picture("client");
  await page.type("Client ID", "some-id.apps.googleusercontent.com");
  await page.type("Client secret", "client-secret");
  await page.click("Lưu và tiếp tục");
  await page.see("Cho phép cả sửa và tạo");
  await page.find('//*[@role="dialog"]//button[contains(., "Đổi Client ID")]');
  await picture("client-kept");
  assert(!readFileSync(join(data, "extensions.json"), "utf8").includes("client-secret"), "the secret must not be in a file");
  await page.clickOn('//*[@role="dialog"]//button[text()="Đóng"]');

  step("let the AI read a folder outside of the project");
  const rules = join(folder, "Quy định chung");
  mkdirSync(join(rules, "Nội bộ"), { recursive: true });
  writeFileSync(join(rules, "luu-tru.txt"), "Quy định lưu trữ\n\nHồ sơ bệnh án giữ 10 năm.\n");
  writeFileSync(join(rules, "Nội bộ", "van-phong.txt"), "Viết ngắn gọn.\n");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.clickOn('//*[@role="radio"][starts-with(., "Tham khảo")]');
  await page.see("AI chỉ đọc được thư mục dự án");
  await picture("references-none");
  const added = await page.command("add_library", { from: rules, folder: project });
  assert(added === "service/quy-dinh-chung", added);
  await page.clickOn('//*[@role="radio"][contains(., "File của dự án")]');
  await page.clickOn('//nav//button[contains(., "Skill")]');
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.clickOn('//*[@role="radio"][starts-with(., "Tham khảo")]');
  await page.find('//button[@title="@Quy định chung/luu-tru.txt"]');
  await fits();
  await picture("references");
  await page.clickOn('//nav//button[contains(., "Cuộc trò chuyện mới")]');
  await page.type(message, "Tra quy định chung cho @luu-tru");
  await page.clickOn('//*[@role="option"][contains(., "@Quy định chung/luu-tru.txt")]');
  await page.clickOn(send);
  await page.clickOn('//main//button[contains(@class, "cite")][contains(., "luu-tru.txt")]');
  await page.find('//aside//li[@class="chosen"][contains(., "giữ 10 năm")]');
  await page.find(send);
  assert(JSON.stringify(model.requests.at(-1)).includes("@Quy định chung/luu-tru.txt:3| Hồ sơ bệnh án"), "the agent finds text in the folder");
  await picture("references-cited");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.clickOn('//*[@role="radio"][starts-with(., "Tham khảo")]');
  await page.clickOn('//button[@aria-label="Tùy chọn cho Quy định chung"]');
  await picture("references-menu");
  await page.clickOn('//*[@role="menuitem"][contains(., "Bỏ khỏi dự án này")]');
  await page.see("AI chỉ đọc được thư mục dự án");
  assert(existsSync(join(rules, "luu-tru.txt")), "the folder itself stays");
  const single = join(folder, "bieu-phi.txt");
  writeFileSync(single, "Biểu phí\n\nKhám lần đầu 200.000 đồng.\n");
  await page.find('//main//button[contains(., "Thêm file")]');
  const refused = await page.command("refer", { folder: project, from: [single, join(rules, "không có.txt")] });
  assert.equal(refused.length, 1, "one file is not there, the other one is taken");
  await page.clickOn('//nav//button[contains(., "Skill")]');
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.clickOn('//*[@role="radio"][starts-with(., "Tham khảo")]');
  await page.clickOn('//button[@title="@File đã thêm/bieu-phi.txt"]');
  await page.find('//aside//*[contains(., "200.000 đồng")]');
  await fits();
  await picture("references-single");
  await page.clickOn('//button[@aria-label="Xóa bieu-phi.txt"]');
  await page.clickOn('//main//button[text()="Xóa hẳn?"]');
  await page.see("AI chỉ đọc được thư mục dự án");
  assert(existsSync(single), "the file of the user stays");

  step("let the AI change a part with one click, and take back some of it");
  await page.clickOn('//nav//button[contains(., "Cuộc trò chuyện mới")]');
  await page.type(message, "Viết quy tắc hủy lịch");
  await page.clickOn(send);
  await inPages(`${LINE}[contains(., "Khách hàng nên hủy")]`);
  await page.see("Đã viết quy tắc.");
  await page.find(send);
  const select = (selector, words) =>
    page.script(`
      const one = [...document.querySelectorAll("aside .paged ${selector}")].find((one) => one.textContent.includes("${words}"));
      getSelection().selectAllChildren(one);`);
  const paragraph = `${LINE}[contains(., "Khách hàng nên hủy")]`;
  await select(".line", "Khách hàng nên hủy");
  await page.find('//*[@class="ask"]');
  await rightClick(paragraph);
  await page.find('//*[@role="menu"][@aria-label="Việc với đoạn đã chọn"]//*[@role="menuitem"][contains(., "Thành bảng")]');
  assert(!(await page.script('return Boolean(document.querySelector(".menu input"));')), "a field would take away what is marked");
  await picture("marked-menu");
  await closeMenu();
  await page.clickOn('//*[@class="ask"]//button[@aria-label="Sửa nhanh"]');
  await page.find('//*[@role="menuitem"][contains(., "Viết cho test được")]');
  await picture("quick-edits");
  await item("Ngắn gọn hơn");
  await page.see("2 chỗ sửa");
  assert(JSON.stringify(model.requests.at(-1)).includes("Khách hàng nên hủy lịch sớm nhất có thể"), "the agent knows which part");
  await inPages(`${LINE}[contains(@class, "edited")][contains(., "Hủy càng sớm càng tốt.")]`);
  await page.find('//aside//tr[contains(@class, "edited")][contains(., "BR02")]');
  await page.find(send);
  await picture("edited");
  // Pages stay white in a dark window, and so do the colours on them.
  const behind = (scheme) =>
    page.script(`
      const root = document.documentElement;
      const before = root.dataset.theme;
      root.dataset.theme = "${scheme}";
      const colour = getComputedStyle(document.querySelector("aside .line.edited")).backgroundColor;
      root.dataset.theme = before;
      return colour;`);
  assert.equal(await behind("dark"), await behind("light"), "what has changed can be read in a dark window");
  await page.clickOn('//aside//button[@aria-label="Chỗ sửa sau"]');
  await page.clickOn('//aside//button[@aria-label="Chỗ sửa sau"]');
  await page.see("Chỗ sửa 2/2");
  await until('return document.getAnimations().some((one) => one.effect.target?.textContent.startsWith("BR02"));');
  await note("edits");
  await page.clickOn('//aside//button[@aria-label="Bỏ chỗ sửa 2"]');
  await page.see("Đang bỏ 1/2 chỗ");
  await picture("take-back");
  await page.click("Lưu bản mới");
  await page.see("Bản 3/3");
  await inPages(`${LINE}[contains(., "Hủy càng sớm càng tốt.")]`);
  await page.find('//aside//tr[contains(., "BR02")][contains(., "Hủy muộn mất cọc")]');
  await page.gone("2 chỗ sửa");

  step("let the AI review a document");
  await page.clickOn(document);
  await item("Nhờ AI review");
  await page.clickOn('//*[@role="dialog"]//label[contains(., "Khách hàng")]');
  await page.type('//textarea[@aria-label="Cần soi kỹ gì thêm"]', "Soi kỹ phần hoàn cọc");
  await picture("ask-review");
  await page.click("Bắt đầu review");
  await note("comments");
  await page.see("3 nhận xét của AI");
  await page.see("Có 3 chỗ cần xem lại.");
  const review = JSON.stringify(model.requests.at(-1));
  assert(
    review.includes("Review Quy tắc.docx theo góc nhìn: Khách hàng, Developer, Tester.") && review.includes("Soi kỹ phần hoàn cọc"),
    "the agent knows who will read it",
  );
  await page.find('//aside//*[contains(@class, "comment")][contains(., "Cả tài liệu")][contains(., "Thiếu quy tắc hoàn cọc")]');
  await page.find(send);
  await picture("reviewed");
  await page.clickOn('//aside//button[@title="Tới chỗ này"][contains(., "BR01")]');
  await until('return document.getAnimations().some((one) => one.effect.target?.textContent.startsWith("BR01"));');
  await page.clickOn('//aside//input[@aria-label="Gửi nhận xét 3"]');
  await page.clickOn('//aside//button[@aria-label="Viết lại nhận xét 1"]');
  await page.type('//aside//textarea[@aria-label="Sửa nhận xét 1"]', " Tính theo giờ Việt Nam.\uE007");
  await page.see("2 nhận xét của AI, 1 của bạn");
  await page.click("Gửi AI sửa 2 nhận xét");
  await page.see("Đã sửa theo 2 nhận xét.");
  await page.see("1 nhận xét của AI");
  assert(JSON.stringify(model.requests.at(-1)).includes("Tính theo giờ Việt Nam."), "the agent gets what the user has added");
  assert(!JSON.stringify(model.requests.at(-1).messages.at(-3)).includes("Thiếu quy tắc hoàn cọc"), "the agent does not get what the user has left out");
  await page.clickOn('//aside//button[@aria-label="Bỏ nhận xét 1"]');
  await page.gone("1 nhận xét của AI");
  await page.clickOn('//aside//button[@aria-label="Cách xuất khác"]');
  await page.find('//*[@role="menuitem"][contains(., "Xuất kèm nguồn")]');
  await picture("exports");
  await closeMenu();

  step("follow a changed requirement into its tests");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await openListed("SRS.docx");
  await inPages('//aside//h3[contains(., "UC02")]');
  await page.clickOn(document);
  await item("Tự sửa");
  await page.find(editor);
  await page.script(`
    const source = [...document.querySelectorAll('aside [role="textbox"] .cite')].find((one) => one.textContent.includes("booking.ts") && one.previousSibling.data?.endsWith("24 giờ "));
    const text = source.previousSibling;
    getSelection().setBaseAndExtent(text, text.length - 7, text, text.length - 5);`);
  await page.press("12");
  await page.click("Lưu bản mới");
  await page.find(`${STRIP}//button[@title="Yêu cầu đã đổi, 1 chỗ ở Test case.xlsx cần xem lại"]`);
  await picture("requirement-changed");
  await note("stale");
  await page.find('//main//h1[text()="Traceability"]');
  await page.clickOn('//main//button[contains(., "Cần xem lại 1 chỗ")]');
  await page.find('//*[@role="dialog"]//ins[text()="12"]');
  await picture("requirement-difference");
  await page.clickOn('//*[@role="dialog"]//button[contains(., "TC_HL_001")]');
  await page.find('//aside//*[@role="tab"][@aria-selected="true"][contains(., "Hủy lịch")]');
  await until('return document.getAnimations().some((one) => one.effect.target?.textContent.startsWith("TC_HL_001"));');
  await fits();
  await picture("trace-stale");
  await page.clickOn('//main//button[contains(., "Nhờ AI cập nhật")]');
  await page.clickOn(send);
  await page.see("Đã sửa TC_HL_001 theo hạn 12 giờ.");
  await page.find(send);
  const traced = JSON.stringify(model.requests.at(-1));
  assert(traced.includes("UC02 trong SRS.docx đã đổi. Cần xem lại: TC_HL_001 trong Test case.xlsx"), "the agent is told what to look at");
  assert(traced.includes("Nay:") && traced.includes("12 giờ"), "the agent sees how the requirement has changed");
  await page.clickOn('//nav//button[contains(., "Traceability")]');
  await page.see("yêu cầu đã có test");
  await page.gone("Cần xem lại 1 chỗ");
  await page.clickOn('//button[@aria-label="Đóng xem trước"]');
  await page.gone("Bản 2/2");
  await fits();
  await picture("trace");
  await page.clickOn('//*[@role="radio"][starts-with(., "Chưa gắn đúng")]');
  await fits();
  await picture("trace-loose");
  const matrix = join(folder, "matrix.xlsx");
  await page.command("export_tracing", { folder: project, file: matrix });
  assert.equal(readFileSync(matrix).subarray(0, 2).toString(), "PK");
  if (pictures) writeFileSync(join(pictures, "matrix.xlsx"), readFileSync(matrix));

  step("find places that contradict each other, and decide");
  put("Email bổ sung.txt", "Bệnh nhân được hủy lịch trước giờ khám 6 giờ.\n\nMỗi ca khám dài 30 phút.\n");
  await page.clickOn('//nav//button[contains(., "Mâu thuẫn")]');
  await page.see("Chưa tìm lần nào");
  await picture("conflicts-none");
  await page.click("Nhờ AI tìm");
  await page.clickOn(send);
  await page.see("Có 2 chỗ nói khác nhau.");
  await page.find(send);
  const recorded = JSON.stringify(model.requests.at(-1).messages);
  assert(recorded.includes("2 contradictions are on the page") && recorded.includes("Chỗ không có thật"), "made up quotes are refused");
  await picture("conflicts-found");
  await page.clickOn('//main//button[contains(@class, "made")][contains(., "2 chỗ mâu thuẫn")]');
  await page.find('//main//h1[text()="Mâu thuẫn"]');
  await page.see("Hạn hủy lịch khám");
  await page.gone("Chỗ không có thật");
  await fits();
  await picture("conflicts");
  await page.clickOn('//main//section[contains(., "Biên bản họp.txt")]/button[contains(@class, "quiet")]');
  await page.find('//li[@class="chosen"][contains(., "Mỗi ca khám dài 20 phút")]');
  await page.clickOn('//main//section[contains(., "SRS.docx")]/button[contains(@class, "quiet")]');
  await until("return [...CSS.highlights.values()].some((one) => one.size > 0) || document.getAnimations().length > 0;");
  await fits();
  await picture("conflicts-beside");
  await page.clickOn('//button[@aria-label="Đóng xem trước"]');
  // There is only room for this button once the preview is gone.
  await until(`return [...document.querySelectorAll("main .conflict button")].some((one) => one.textContent === "Xem cả 3 nguồn" && one.offsetParent);`);
  await page.clickOn('//main//button[contains(@class, "quiet")][contains(., "Xem cả 3 nguồn")]');
  await page.find('//*[@role="dialog"]//section[contains(., "booking.ts")]');
  await picture("conflicts-whole");
  await page.clickOn('//*[@role="dialog"]//button[@aria-label="Hạn hủy lịch khám: theo Email bổ sung.txt"]');
  await page.press("\uE00C");
  await page.clickOn('//button[@aria-label="Tùy chọn cho Thời lượng một ca khám"]');
  await item("Không phải mâu thuẫn");
  await page.see("Đã bỏ qua “Thời lượng một ca khám”");
  await page.click("Hoàn tác");
  await page.find('//main//button[@aria-label="Thời lượng một ca khám: theo Email bổ sung.txt"]');
  await picture("conflicts-decided");
  await page.clickOn('//main//button[contains(., "Gửi AI cập nhật (1)")]');
  await page.see("Đã sửa SRS.docx theo hạn 6 giờ.");
  await page.find(send);
  const decidedAbout = JSON.stringify(model.requests.at(-1).messages);
  for (const words of ["1. Hạn hủy lịch khám → 6 giờ, theo Email bổ sung.txt", "src/booking.ts: “CANCEL_BEFORE_HOURS = 12”"]) assert(decidedAbout.includes(words), words);
  await page.clickOn('//nav//button[contains(., "Mâu thuẫn")]');
  await page.gone("Hạn hủy lịch khám");
  await page.clickOn('//*[@role="radio"][starts-with(., "Đã chốt")]');
  await page.see("Đã chốt: 6 giờ, theo Email bổ sung.txt");
  await fits();
  await picture("conflicts-settled");

  step("check a document before it is handed over");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await openListed("SRS.docx");
  await page.clickOn('//aside//button[@aria-label="Cách xuất khác"]');
  const requestsSoFar = model.requests.length;
  await item("Kiểm tra trước khi bàn giao");
  const READY = '//aside//*[contains(@class, "body ready")]';
  const kindOf = (title) => `${READY}//*[@class="kind"][contains(., "${title}")]`;
  await page.find(`${READY}//h2[text()="Chưa nên bàn giao"]`);
  await picture("ready");
  await page.find(`${kindOf("Mâu thuẫn chưa chốt")}//li[contains(., "Thời lượng một ca khám (20 phút / 30 phút)")]`);
  await page.clickOn(`${kindOf("Phần SRS còn thiếu")}/button`);
  await picture("ready-open");
  await clickInMiddle(`${kindOf("Phần SRS còn thiếu")}//button[text()="Chấp nhận hết"]`);
  await page.find(`${READY}//section[@aria-label="Đã ổn"]//li[contains(., "Các phần của SRS")]`);
  await clickInMiddle(`${READY}//summary[contains(., "chỗ bạn đã chấp nhận")]`);
  await clickInMiddle(`(${READY}//details//button[text()="Xem xét lại"])[1]`);
  await page.find(`${kindOf("Phần SRS còn thiếu")}//*[contains(@class, "tag")][text()="1"]`);
  await picture("ready-accepted");
  assert.equal(model.requests.length, requestsSoFar, "the check needs no AI");
  await page.clickOn('//aside//*[@class="band"]//button[contains(., "Nhờ AI sửa")]');
  await until(`return document.querySelector("main textarea").value.startsWith("Sửa các chỗ sau trong SRS.docx trước khi bàn giao.");`);
  await page.script('const box = document.querySelector("main textarea"); box.select();');
  await page.press("\uE003");

  step("ask the customer, and take over what they send back");
  /** Drops a file of the computer on the window. */
  const drop = (file) => page.command("plugin:event|emit", { event: "tauri://drag-drop", payload: { paths: [file], position: { x: 300, y: 300 } } });
  await page.click("Cuộc trò chuyện mới");
  await page.type(message, "Viết yêu cầu nhắc lịch");
  await page.clickOn(send);
  await page.see("Đã viết yêu cầu nhắc lịch.");
  await page.find(send);
  await page.type(message, "Viết bản khách đã sửa");
  await page.clickOn(send);
  await page.see("Đã viết bản khách sửa.");
  await page.find(send);
  const changed = join(folder, "Nhắc lịch (khách sửa).docx");
  await page.command("export_document", { folder: project, name: "Khách sửa.docx", version: null, sources: false, file: changed });
  await page.command("delete_document", { folder: project, name: "Khách sửa.docx" });
  await page.clickOn('//button[@aria-label="Đóng xem trước"]');
  await page.clickOn('//nav//button[contains(., "Q&A")]');
  await page.find('//main//h1[text()="Q&A"]');
  await page.type('//input[@aria-label="Tìm câu hỏi"]', "nhắc lịch.docx");
  await page.see("Nhắc qua kênh nào?");
  await fits();
  await picture("questions");
  await page.clickOn('//button[@aria-label="Xuất cho khách"]');
  await page.find('//*[@role="menuitem"][contains(., "Cả chỗ AI tự giả định")]');
  await picture("questions-export");
  await closeMenu();
  await page.clickOn('//button[@aria-label="Câu trả lời có sẵn: Nhắc qua kênh nào?"]');
  await item("SMS");
  await page.find('//main//button[contains(., "Gửi AI cập nhật (1)")]');
  // The file as the customer has filled it in.
  const reply = (question, answer) => ({ question, options: [], choices: [], proposal: null, answer, by: "Lan Nguyễn", documents: [], place: "", date: null });
  const replies = join(folder, "Trả lời.xlsx");
  await page.command("export_questions", {
    folder: project,
    posed: [
      reply("Bệnh nhân có tắt được nhắc lịch không?", "Có, gọi lễ tân"),
      reply("Nhờ xác nhận: Lễ tân xem được danh sách tin đã gửi", "Đúng"),
      reply("Có nhắc người nhà không?", "Chưa cần"),
    ],
    file: replies,
  });
  await drop(replies);
  await page.see("1 câu không khớp câu nào đang mở");
  await page.see("Đã điền 2 câu trả lời của Lan Nguyễn");
  await picture("questions-unasked");
  await page.click("Bỏ qua");
  await page.see("Lan Nguyễn trả lời");
  await fits();
  await picture("questions-answered");
  await page.clickOn('//main//button[contains(., "Gửi AI cập nhật (3)")]');
  await page.see("Đã cập nhật yêu cầu nhắc lịch.");
  await page.find(send);
  const heard = JSON.stringify(model.requests.at(-1).messages);
  for (const words of ["“Nhắc qua kênh nào?” → SMS", "→ Có, gọi lễ tân (Lan Nguyễn trả lời)"]) assert(heard.includes(words), words);
  assert(heard.includes("Có nhắc người nhà") === false, "what nobody has asked stays out");
  await page.clickOn('//nav//button[contains(., "Q&A")]');
  await page.clickOn('//*[@role="radio"][starts-with(., "Đã trả lời")]');
  await page.see("Có, gọi lễ tân");
  await fits();
  await picture("questions-record");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await clickInList('//main//button[@aria-label="Tùy chọn cho Nhắc lịch.docx"]');
  await item("Nhập góp ý từ file");
  await page.see("hoặc kéo file Word, Excel, PDF vào đây");
  await picture("bring-feedback");
  await drop(changed);
  await page.see("Ô trống đã được điền");
  await picture("feedback");
  await page.click("Nhận 3 góp ý");
  await page.see("Đã nhận 3 góp ý cho Nhắc lịch.docx");
  await page.see("Trừ ca cấp cứu");
  await note("comments");
  await page.see("2 nhận xét của người góp ý");
  await picture("feedback-taken");
  await page.clickOn('//aside//button[contains(., "Nhận 2 chỗ sửa")]');
  await page.see("Hệ thống nhắc bệnh nhân trước giờ khám 3 giờ.");
  await page.see("Không nhắc sau 20 giờ");
  await page.gone("nhận xét của người góp ý");
  await page.click("Hoàn tác");
  await page.see("Hệ thống nhắc bệnh nhân trước giờ khám 2 giờ.");
  await note("comments");
  await page.see("2 nhận xét của người góp ý");

  // The same as a Word file with comments and tracked changes, which says nothing new when it comes back.
  await page.clickOn('//aside//button[@aria-label="Cách xuất khác"]');
  await item("Word để review");
  await page.see("2 nhận xét đang nằm cạnh tài liệu");
  await page.find('//*[@role="dialog"]//select[@aria-label="Bản người nhận đã xem"]/option[2]');
  await fits();
  await picture("for-review");
  await page.click("Hủy");
  const reviewed = join(folder, "Nhắc lịch (review).docx");
  const sent = { folder: project, name: "Nhắc lịch.docx", version: null, sources: false, file: reviewed };
  await page.command("export_review", { ...sent, since: 1, comments: true });
  if (pictures) writeFileSync(join(pictures, "Nhắc lịch (review).docx"), readFileSync(reviewed));
  await page.clickOn('//aside//button[@aria-label="Thêm việc với tài liệu"]');
  await item("Nhập góp ý từ file");
  await page.see("hoặc kéo file Word, Excel, PDF vào đây");
  // It listens a moment later than it shows.
  await new Promise((done) => setTimeout(done, 500));
  await drop(reviewed);
  await page.see("nội dung không khác bản đã gửi");
  await page.click("Đóng");

  step("bring documents to other programs");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await openListed("Test case.xlsx");
  await page.clickOn('//aside//button[@aria-label="Cách xuất khác"]');
  await item("Đưa sang công cụ khác");
  await page.see("Chưa điền Area Path");
  await page.type('//label[contains(., "Area Path")]//input', "Phòng khám");
  await page.gone("Chưa điền Area Path");
  await page.see("3 test case, 6 bước");
  await picture("hand-over-tests");
  await page.clickOn('//*[@role="radio"][contains(., "Gherkin")]');
  await page.see("Scenario: Đặt ca còn trống");
  await page.clickOn('//label[contains(., "Dùng từ khóa tiếng Việt")]');
  await page.see("Kịch bản: Đặt ca còn trống");
  await page.clickOn('//summary[contains(., "Cách dùng file này")]');
  await picture("hand-over-gherkin");
  await page.clickOn('//*[@role="radio"][contains(., "Trang web")]');
  await page.see("Mở được bằng mọi trình duyệt");
  await page.see(".html · ");
  await picture("hand-over-web");
  await page.clickOn('//button[text()="Hủy"]');
  await clickInList('//main//button[@aria-label="Tùy chọn cho SRS.docx"]');
  await item("Đưa sang công cụ khác");
  await page.clickOn('//*[@role="radio"][starts-with(., "Jira")]');
  await page.see("Issue Type");
  await page.see("chưa có acceptance criteria: UC01, UC02");
  await picture("hand-over-work");
  await page.clickOn('//button[text()="Hủy"]');
  const wishes = { area: "Phòng khám", process: "agile", kinds: [], ids: true, vietnamese: false, sources: false };
  const hand = async (name, program, ending) => {
    const file = join(folder, `handed.${ending}`);
    const handed = await page.command("hand_over", { folder: project, name, version: null, program, wishes, file });
    assert.equal(handed.ending, ending);
    return readFileSync(file);
  };
  assert.equal((await hand("Test case.xlsx", "azure_tests", "xlsx")).subarray(0, 2).toString(), "PK");
  assert((await hand("Test case.xlsx", "testrail", "csv")).toString().includes("Hủy lịch,TC_HL_001 – "), "TestRail gets a section for every sheet");
  assert((await hand("SRS.docx", "jira", "csv")).toString().startsWith("Issue Id,Issue Type,Parent,Summary,Priority,Description"));
  const web = (await hand("SRS.docx", "web", "html")).toString();
  assert(web.startsWith("<!doctype html>") && !web.includes("<script") && !web.includes("bien-ban"), "a page for customers has no scripts and no sources");

  step("make slides from a document");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await openListed("SRS.docx");
  await page.clickOn('//aside//button[@aria-label="Cách xuất khác"]');
  await item("Slide PowerPoint");
  await page.clickOn(send);
  await page.find('//main//button[contains(@class, "made")][contains(., "SRS.pptx")][contains(., "Slide PowerPoint")]');
  await page.see("Đã làm 4 slide");
  await page.see("4 slide");
  await picture("slides");
  const onSlides = (request) => {
    const { content } = request.messages.findLast(({ role }) => role === "tool");
    return typeof content === "string" ? content : JSON.stringify(content);
  };
  assert(!/quá nhiều|quá nhỏ|chưa có/.test(onSlides(model.requests.at(-1))), "nothing on these slides is hard to follow");
  // Everything stays inside of its slide, and nothing lies above something else.
  const beyond = await page.script(`
    const spots = [...document.querySelectorAll(".screen")].map((one) => [one, ...one.querySelectorAll(".spot")].map((part) => part.getBoundingClientRect()));
    const over = [...document.querySelectorAll(".spot")].filter((one) => one.scrollHeight > one.clientHeight + 2 || one.scrollWidth > one.clientWidth + 2);
    const out = spots.flatMap(([whole, ...parts]) => parts.filter((part) => part.right > whole.right + 1 || part.bottom > whole.bottom + 1));
    return [...over.map((one) => one.textContent), ...out.map(({ top }) => "outside at " + top)];
  `);
  assert.deepEqual(beyond, []);
  await page.clickOn('//aside//button[@aria-label="Mở rộng khung xem"]');
  await page.clickOn('//aside//button[@aria-label="Mục lục"]');
  await item("Hệ thống chỉ giữ ca khi ca còn trống");
  await picture("slides-wide");
  const height = await page.script("return innerHeight");
  await page.click("Trình chiếu");
  const showing = (words) => page.find(`//dialog[contains(@class, "showing")]//*[contains(@class, "screen")][contains(., "${words}")]`);
  const press = (key) => page.script(`document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key: "${key}", bubbles: true, cancelable: true }));`);
  await showing("Hệ thống chỉ giữ ca khi ca còn trống");
  await press("ArrowRight");
  await showing("Cần Ban giám đốc quyết định");
  await press("n");
  await page.see("Dừng ở đây để hỏi từng ý.");
  await picture("showing");
  await press("Home");
  await showing("Trình duyệt SRS cho Ban giám đốc");
  await picture("showing-cover");
  await page.click("Kết thúc");
  // On macOS, the window takes a moment to leave the whole screen.
  await until(`return innerHeight === ${height}`);
  if (process.platform === "darwin") await new Promise((done) => setTimeout(done, 1500));
  await until('return !document.querySelector("dialog[open]") && document.querySelector("aside .body").scrollTop < 20;');
  await page.clickOn('//aside//button[@aria-label="Thu khung xem lại"]');
  // Without the AI, people change the text, and the slide with the caret is drawn above it.
  await page.clickOn(document);
  await item("Tự sửa");
  await caret("Email xác nhận gửi ngay");
  await page.press("\uE007Gọi lại khi cần đổi ca");
  await page.find('//aside//*[@class="live"]//li[contains(., "Gọi lại khi cần đổi ca")]');
  await page.clickOn('//aside//button[@aria-label="Slide"]');
  await item("Slide mới");
  await page.press("Kế hoạch triển khai");
  await page.find('//aside//*[@class="live"]//h2[contains(., "Kế hoạch triển khai")]');
  await picture("editor-slides");
  await page.click("Bỏ thay đổi");
  await page.click("Bỏ hẳn?");
  await page.gone("Kế hoạch triển khai");
  // What is marked on a slide stands in the document, too.
  const heading = `[...document.querySelectorAll("aside .spot h2")].find((one) => one.textContent.includes("chỉ giữ ca"))`;
  await page.script(`const at = ${heading}; at.scrollIntoView({ block: "center" }); getSelection().selectAllChildren(at);`);
  await page.clickOn('//*[@class="ask"]//button[contains(., "Yêu cầu sửa")]');
  await page.type(message, "Rút gọn tiêu đề slide này");
  await page.clickOn(send);
  await page.find('//aside//section[3]//h2[text()="Chỉ giữ ca còn trống"]');
  await page.see("Đã rút gọn tiêu đề của slide 3.");
  await until('return Boolean(document.querySelector("aside .spot .edited, aside .spot.edited"));');
  await picture("slide-edited");
  await page.clickOn('//nav//button[@aria-label="Cài đặt"]');
  await tab("Tài liệu");
  await page.clickOn('//*[@role="radio"][@aria-label="Xanh ngọc"]');
  await page.find('//*[@role="radio"][@aria-label="Xanh ngọc"][@aria-checked="true"]');
  await picture("settings-slides");
  await page.click("Quay lại");
  await page.find('//aside//*[contains(@class, "screen")]');
  await until('return getComputedStyle(document.querySelector("aside .screen")).backgroundColor === "rgb(15, 118, 110)";');

  step("look at files as Word, Excel and PowerPoint show them");
  for (const [name, fixture] of [
    ["Yêu cầu.docx", "srs-use-case.docx"],
    ["Kết quả test.xlsx", "testcase-modules.xlsx"],
    ["Kho.pdf", "srs-plain.pdf"],
  ])
    put(`Khách gửi/${name}`, readFileSync(new URL(`../../../fixtures/${fixture}`, import.meta.url)));
  await page.command("export_document", { folder: project, name: "SRS.pptx", version: null, sources: false, file: join(project, "Khách gửi", "Trình duyệt.pptx") });
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.clickOn('//*[@role="radio"][contains(., "File của dự án")]');
  await page.clickOn('//main//button[@title="Khách gửi/Yêu cầu.docx"]');
  const leaf = (text) => page.find(`//aside//*[contains(@class, "leaf")]//*[contains(text(), "${text}")]`);
  await leaf("TÀI LIỆU ĐẶC TẢ YÊU CẦU PHẦN MỀM");
  await page.find('//aside//*[@class="pager"][contains(., "Trang 1/")]');
  await picture("file-word");
  // The text of each page stays on it.
  const spilled = await page.script(`
    const pages = [...document.querySelectorAll("aside .page-sheet")];
    const bottom = (page) => Math.max(...[...page.querySelectorAll("p, td")].map((one) => one.getBoundingClientRect().bottom));
    return { count: pages.length, spilled: pages.filter((page) => bottom(page) > page.getBoundingClientRect().bottom + 1).length };
  `);
  assert(spilled.count >= 5 && spilled.spilled === 0, JSON.stringify(spilled));
  await page.clickOn('//main//button[@title="Khách gửi/Kết quả test.xlsx"]');
  await page.find('//aside//*[@role="tab"][text()="Báo cáo"]');
  // The names of the sheets do not fit below them.
  const isBeyond = `
    const row = document.querySelector('aside [role="tablist"]');
    const tab = [...row.children].find((one) => one.textContent.includes("Đặt lịch khám"));
    return tab.getBoundingClientRect().right > row.getBoundingClientRect().right;`;
  for (let tries = 0; tries < 5 && (await page.script(isBeyond)); tries++) {
    await page.clickOn('//aside//button[@aria-label="Các sheet sau"]');
    await new Promise((done) => setTimeout(done, 500));
  }
  await page.clickOn('//aside//*[@role="tab"][contains(., "Đặt lịch khám")]');
  await page.find('//aside//*[contains(@class, "cell")][contains(., "Giờ đã có người đặt")]');
  await picture("file-excel");
  await page.clickOn('//main//button[@title="Khách gửi/Trình duyệt.pptx"]');
  await leaf("Trình duyệt SRS cho Ban giám đốc");
  await page.find('//aside//*[@class="pager"][contains(., "Slide 1/4")]');
  await picture("file-powerpoint");
  await page.clickOn('//main//button[@title="Khách gửi/Kho.pdf"]');
  await page.find(words("PHẦN MỀM QUẢN LÝ KHO"));
  await picture("file-pdf");
  // What the AI quotes is marked where it stands.
  await page.clickOn('//nav//button[contains(., "Cuộc trò chuyện mới")]');
  await page.type(message, "Đối chiếu file khách gửi");
  await page.clickOn(send);
  await page.find('(//main//button[contains(@class, "cite")])[4]');
  for (const [name, place] of [
    ["Yêu cầu.docx", '*[contains(@class, "chosen")][contains(., "Khóa tài khoản sau 5 lần")]'],
    ["Kết quả test.xlsx", 'b[@aria-current][text()="10"]'],
    ["Kho.pdf", '*[contains(@class, "page-sheet")]/*[contains(@class, "chosen")]'],
    ["Trình duyệt.pptx", 'section[contains(@class, "chosen")][contains(., "Chỉ giữ ca còn trống")]'],
  ]) {
    await page.clickOn(`//main//button[contains(@class, "cite")][contains(., "${name}")]`);
    await page.find(`//aside//${place}`);
    await until(`
      const frame = document.querySelector("aside .body").getBoundingClientRect();
      const { top, bottom } = document.querySelector("aside .body .chosen").getBoundingClientRect();
      return bottom > frame.top && top < frame.bottom;`);
    await picture(`cited-${name.split(".").at(-1)}`);
  }

  step("make a chart from a table without the AI");
  await page.click("Cuộc trò chuyện mới");
  await page.type(message, "Viết báo cáo test");
  await page.clickOn(send);
  await page.see("Đã viết báo cáo.");
  await inPages('//aside//img[starts-with(@alt, "Gantt chart")]');
  const soFar = model.requests.length;
  const chart = (kind, where = "aside") =>
    (where === "aside" ? inPages : page.find)(`//${where}//img[starts-with(@alt, "Biểu đồ ${kind}. Đặt lịch: Pass 54, Fail 4, Blocked 2; Hủy lịch: Pass 39")]`);
  const dialog = '*[@role="dialog"]';
  // These buttons only show below the mouse.
  const above = (box, name) => page.script(`[...document.querySelectorAll("aside ${box} > .over button")].find((one) => one.textContent.includes("${name}")).click();`);
  await above(".tabled", "Vẽ biểu đồ");
  await chart("cột chồng", dialog);
  await picture("chart-from-table");
  await page.clickOn(`//${dialog}//*[@role="radio"][normalize-space(.)="Thanh chồng"]`);
  await chart("thanh chồng", dialog);
  await page.click("Thêm vào tài liệu");
  await chart("thanh chồng");
  await page.see("Đã thêm biểu đồ vào Báo cáo test.docx");
  // The picture that was there is the second one now.
  await inPages(`${LINE}[contains(., "Hình 2. Kế hoạch vòng 4")]`);
  await picture("chart-added");
  await above(".diagram", "Chỉnh");
  await page.clickOn(`//${dialog}//*[@role="radio"][normalize-space(.)="Cột"]`);
  await chart("cột", dialog);
  await picture("chart-look");
  await page.clickOn(`//${dialog}//button[normalize-space(.)="Lưu"]`);
  await chart("cột");
  assert.equal(model.requests.length, soFar, "nobody asks the AI for it");
  const written = readFileSync(join(project, ".fuku/documents/Báo cáo test.docx/0003.md"), "utf8");
  const wanted = "```chart\nKiểu: cột\nNhóm: Pass | Fail | Blocked\nĐặt lịch: 54 | 4 | 2\nHủy lịch: 39 | 1 | 0\n```\n\n*Hình 1. Kết quả theo module*\n\n## 2.";
  assert(written.includes(wanted), written);

  step("order a document, and change its outline before it is written");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  // The offer to undo the change lies above the button for a while.
  await page.gone("Hoàn tác");
  await page.clickOn('//main//header//button[contains(., "Tạo tài liệu")]');
  const suggested = () => page.script(`return document.querySelector('[role="dialog"] [aria-label="Tên tài liệu"]').value;`);
  await page.find(`//${dialog}//*[@role="radio"][@aria-checked="true"][contains(., "Viết SRS")]`);
  assert.equal(await suggested(), "SRS 2", "SRS.docx is there already");
  await page.type(`//${dialog}//input[@aria-label="Tìm loại tài liệu"]`, "test plan");
  await page.clickOn(`//${dialog}//*[@role="radio"][contains(., "Lập test plan")]`);
  assert.equal(await suggested(), "Test plan");
  await page.type(`//${dialog}//input[@placeholder="Cả dự án"]`, "đặt lịch khám");
  const choose = (name) => clickInMiddle(`//${dialog}//li//label[contains(., "${name}")]`);
  await choose("SRS.docx");
  await choose("Biên bản họp.txt");
  await page.clickOn(`//${dialog}//*[@role="radio"][text()="Gọn"]`);
  await picture("order");
  await page.clickOn(`//${dialog}//button[text()="Bắt đầu"]`);
  await page.see("Bạn xem dàn ý ở trên nhé.");
  await page.find(`//*[@class="bubble"][contains(., 'Dựa trên "SRS.docx", file đính kèm')][contains(., "Viết gọn")]`);
  await page.find('//*[@class="number"][text()="1.2"]/following-sibling::*[@data-text="Ngoài phạm vi"]');
  await picture("outline");
  await page.clickOn('//input[@aria-label="Viết Ngoài phạm vi"]');
  // Both ends of the way are at the end of the list.
  await page.script('const list = document.querySelector(".sketch > ol"); list.scrollTop = list.scrollHeight;');
  const grip = (name) =>
    page.script(`
      const { left, top, width, height } = document.querySelector('[aria-label="Chuyển chỗ ${name}"]').getBoundingClientRect();
      return { x: left + width / 2, y: top + height / 2, top };
    `);
  const beside = await grip("Môi trường");
  await page.drag(await grip("Rủi ro"), { x: beside.x, y: beside.top + 3 }, async () => {
    await page.find('//li[contains(@class, "here")]//*[@data-text="Môi trường"]');
    await picture("outline-dragged");
  });
  await page.find('//*[@class="number"][text()="2"]/following-sibling::*[@data-text="Rủi ro"]');
  assert(Math.abs((await grip("Rủi ro")).top - beside.top) < 40, "the section lies where it was dropped");
  await page.click("Thêm mục");
  await page.type('//textarea[@aria-label="Tên mục 5"]', "Lịch");
  await picture("outline-changed");
  // What the user has changed stays while they look at something else.
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.clickOn('//nav//button[contains(., "Lập test plan: đặt lịch khám")]');
  await page.find('//*[@class="number"][text()="5"]/following-sibling::*[@data-text="Lịch"]');
  await page.click("Viết theo dàn ý này");
  await page.see("Đã viết đủ 5 mục.");
  const plan = [
    "Viết Test plan.docx theo dàn ý tôi đã sửa:",
    "1. Phạm vi: Đặt lịch và hủy lịch",
    "  1.1 Trong phạm vi",
    "2. Rủi ro",
    "3. Môi trường",
    "4. Chiến lược test: Phân vùng tương đương, boundary value",
    "5. Lịch",
  ];
  assert(JSON.stringify(model.requests.at(-1)).includes(JSON.stringify(plan.join("\n")).slice(1, -1)), "the AI gets the changed outline");
  await page.find('//summary[contains(., "Dàn ý của Test plan.docx")]');
  await inPages('//aside//h2[contains(., "Chiến lược test")]');
  await picture("outline-written");

  step("give a document a cover, then the file of a company");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.gone("Hoàn tác");
  await page.type('//input[@aria-label="Tìm file"]', "SRS.docx");
  await openListed("SRS.docx");
  const dress = async () => {
    await page.clickOn('//aside//button[@aria-label="Cách xuất khác"]');
    await item("Bìa và mẫu Word");
  };
  const choice = (name) => page.clickOn(`//${dialog}//*[@role="radio"][starts-with(normalize-space(.), "${name}")]`);
  const onPaper = (text) => `//${dialog}//*[@class="sight"]//*[contains(text(), "${text}")]`;
  const exported = async (name) => {
    const file = join(folder, name);
    await page.command("export_document", { folder: project, name: "SRS.docx", version: null, sources: false, file });
    return readFileSync(file);
  };
  const latest = async () => (await page.command("documents", { folder: project })).find(({ name }) => name === "SRS.docx").version;
  const without = await exported("without cover.docx");
  const unchanged = await latest();
  await dress();
  await choice("Hiện đại");
  await page.find(onPaper("Đặt lịch khám An Tâm"));
  await page.type(`//${dialog}//label[contains(., "Mã tài liệu")]//input`, "PK-SRS-01");
  await page.find(onPaper("PK-SRS-01"));
  await choice("Lịch sử");
  await page.click("Thêm dòng đầu tiên");
  await page.find(onPaper("Tạo mới"));
  await choice("Trình bày");
  await choice("BẢN NHÁP");
  await until('return document.querySelector("[role=dialog] .leaf .behind text")?.textContent === "BẢN NHÁP";');
  await picture("cover");
  await page.clickOn(`//${dialog}//button[text()="Lưu"]`);
  await until('return !document.querySelector(".veil")');
  assert.equal(await latest(), unchanged, "nothing of this stands in the text");
  assert((await exported("with cover.docx")).length > without.length, "the file has a cover");

  const companyFile = fileURLToPath(new URL("../../../fixtures/srs-use-case.docx", import.meta.url));
  await page.command("add_template", { folder: project, file: companyFile });
  await dress();
  await choice("srs-use-case.docx");
  await page.find(onPaper("ĐẶT LỊCH KHÁM AN TÂM"));
  await choice("Thông tin");
  await page.see("Người duyệt");
  await picture("company-file");
  // The user says what a text of the file is.
  await page.clickOn(`${onPaper("BỆNH VIỆN AN TÂM")}/self::button`);
  await page.clickOn('//*[@aria-label="Chữ này là gì"]//select/option[@value="text"]');
  const shownHere = '//*[@aria-label="Chữ này là gì"]//input';
  await page.type(shownHere, "\uE009a\uE000\uE003");
  await page.type(shownHere, "PHÒNG KHÁM SAO MAI");
  await page.find(onPaper("PHÒNG KHÁM SAO MAI"));
  await picture("company-text");
  await page.drag({ x: 4, y: 4 }, { x: 4, y: 4 });
  await until('return document.querySelectorAll(".veil").length === 1');
  await page.clickOn(`//${dialog}//button[text()="Lưu"]`);
  await until('return !document.querySelector(".veil")');
  assert((await exported("company.docx")).includes("word/header1.xml"), "the header of the company is there");
  await dress();
  await choice("Không có bìa");
  // The document behind the dialog still has it.
  await until('const one = document.querySelector("[role=dialog] .sight"); return one?.querySelector(".leaf") && !one.textContent.includes("PHÒNG KHÁM SAO MAI");');
  await page.clickOn(`//${dialog}//*[@role="radio"][normalize-space(.)="Không"]`);
  await until('return !document.querySelector("[role=dialog] .leaf .behind")');
  await page.clickOn(`//${dialog}//button[text()="Lưu"]`);
  await until('return !document.querySelector(".veil")');
  await page.command("delete_template", { folder: project, name: "srs-use-case.docx" });
  assert.equal((await exported("without cover again.docx")).length, without.length, "the document has kept its own look");

  step("make a professional document look like a Word file");
  put("Mẫu SRS.docx", readFileSync(companyFile));
  await page.click("Cuộc trò chuyện mới");
  await page.type(message, "Trình bày Quy trình.pdf theo mẫu của Mẫu SRS.docx");
  await page.clickOn(send);
  await page.see("Quy trình.pdf giờ trông giống");
  const followed = JSON.stringify(model.requests.at(-1).messages.at(-1));
  assert(followed.includes("now follows") && followed.includes("Yêu cầu chức năng"), "the agent hears how the sample is built");
  await page.find(words("BỆNH VIỆN AN TÂM"));
  await picture("pdf-like-word");
  await page.clickOn('//aside//button[@aria-label="Cách xuất khác"]');
  await item("Bìa và mẫu trình bày");
  await page.find(`//${dialog}//*[@role="radio"][@aria-checked="true"][starts-with(normalize-space(.), "Mẫu SRS.docx")]`);
  await page.type(`//${dialog}//label[contains(., "Người duyệt")]//input`, "Lê Văn Minh");
  await page.find(onPaper("Lê Văn Minh"));
  await picture("pdf-company-file");
  await choice("Kiểu của Fuku");
  await page.find(`//${dialog}//*[@class="textLayer"]//*[contains(., "Lê Văn Minh")]`);
  // The words can be there without anything to see.
  await until(`const canvas = document.querySelector('[role="dialog"] canvas');
    const { data } = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height);
    return data.some((value, at) => at % 4 === 0 && value < 128);`);
  await picture("pdf-own-look");
  await page.clickOn(`//${dialog}//button[text()="Lưu"]`);
  await until('return !document.querySelector(".veil")');
  await page.find(words("Lê Văn Minh"));

  step("test each part of a screen, and describe an interface step by step");
  await page.click("Cuộc trò chuyện mới");
  await page.type(message, "Lập kịch bản cho màn hình Tra cứu lịch");
  await page.clickOn(send);
  await page.see("Đã lập kịch bản cho màn hình Tra cứu lịch.");
  await inPages(`${LINE}[contains(., "Sai độ dài")]`);
  await inPages(`${LINE}[contains(., "SELECT id")]`);
  await inPages('//aside//tr[contains(., "Dữ liệu vào")]');
  await picture("solution");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.type('//input[@aria-label="Tìm file"]', "Kịch bản tra cứu");
  await openListed("Kịch bản tra cứu.xlsx");
  await page.see("Textbox Số điện thoại");
  await page.see("Ngay dưới mức nhỏ nhất: 9 chữ số");
  await picture("screen-tests");
  await page.clickOn('//tr[@data-level][contains(., "Giao diện")]//button[@class="fold"]');
  await page.gone("Textbox Số điện thoại");
  await picture("screen-tests-folded");
  await page.clickOn('//tr[@data-level][contains(., "Giao diện")]//button[@class="fold"]');
  await page.see("Textbox Số điện thoại");

  step("write tests into the workbook of a company");
  const companyBook = fileURLToPath(new URL("../../../fixtures/testcase-modules.xlsx", import.meta.url));
  await page.command("add_template", { folder: project, file: companyBook });
  await page.clickOn('//aside//button[@aria-label="Cách xuất khác"]');
  await item("Mẫu Excel của công ty");
  await choice("testcase-modules.xlsx");
  const sheetTab = (name) => `//${dialog}//*[@role="tab"][text()="${name}"]`;
  await page.find(sheetTab("Báo cáo"));
  await page.type(`//${dialog}//label[contains(., "Mã tài liệu")]//input`, "PK-TC-01");
  await page.find(onPaper("PK-TC-01"));
  await picture("company-workbook");
  const screenTab = `//${dialog}//*[@role="tab"][starts-with(text(), "Tra cứu lịch")]`;
  await page.clickOn(screenTab);
  await page.find(onPaper("Textbox Số điện thoại"));
  await picture("company-workbook-tests");
  await page.clickOn(`//${dialog}//button[text()="Lưu"]`);
  await until('return !document.querySelector(".veil")');
  const filledBook = join(folder, "company.xlsx");
  await page.command("export_document", { folder: project, name: "Kịch bản tra cứu.xlsx", version: null, sources: false, file: filledBook });
  assert.equal(readFileSync(filledBook).subarray(0, 2).toString(), "PK");
  if (pictures) writeFileSync(join(pictures, "company.xlsx"), readFileSync(filledBook));
  await page.command("delete_template", { folder: project, name: "testcase-modules.xlsx" });
  await page.clickOn('//aside//button[@aria-label="Cách xuất khác"]');
  await item("Mẫu Excel của công ty");
  // This message moves what is above it.
  await page.see("không còn trong Fuku");
  await choice("Kiểu của Fuku");
  // The preview without the file has only the sheets of the text, and the buttons no longer move.
  await until(`return document.querySelectorAll(".sight .sheets [role=tab]").length === 1`);
  await page.clickOn(`//${dialog}//button[text()="Lưu"]`);
  await until('return !document.querySelector(".veil")');

  step("put slides into the PowerPoint file of a company");
  const companySlides = fileURLToPath(new URL("../../../fixtures/slides-company.pptx", import.meta.url));
  await page.command("add_template", { folder: project, file: companySlides });
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.type('//input[@aria-label="Tìm file"]', "\uE009a\uE000SRS.pptx");
  await openListed("SRS.pptx");
  // The buttons move until it is loaded.
  await page.see("4 slide");
  await page.clickOn('//aside//button[@aria-label="Cách xuất khác"]');
  await item("Mẫu PowerPoint của công ty");
  const inSight = `//${dialog}//*[@class="sight"]`;
  await page.find(`${inSight}//*[contains(@class, "screen")][not(@data-staged)]`);
  await choice("slides-company.pptx");
  await page.find(`${inSight}//*[contains(@class, "backdrop")]//img`);
  await page.find(`${inSight}//small[contains(., "Phòng khám Sao Mai")]`);
  assert.equal(
    await page.script('return getComputedStyle(document.querySelector("[role=dialog] .spot[data-look=title] h1")).color'),
    "rgb(255, 255, 255)",
    "a title has the colour of its layout",
  );
  const ofChapters = `//${dialog}//label[contains(., "Slide mở chương")]//select`;
  await page.clickOn(`${ofChapters}/option[text()="Title Slide"]`);
  await until('return document.querySelectorAll("[role=dialog] .told select")[1].selectedOptions[0].text === "Title Slide"');
  await picture("company-slides");
  await page.clickOn(`//${dialog}//button[text()="Lưu"]`);
  await until('return !document.querySelector(".veil")');
  // The document behind the dialog has the same look, and its words stay in their places.
  await page.find('//main//*[contains(@class, "backdrop")]//img | //aside//*[contains(@class, "backdrop")]//img');
  const cramped = await page.script(`
    const spots = [...document.querySelectorAll("aside .spot")];
    return spots.filter((one) => one.scrollHeight > one.clientHeight + 3 || one.scrollWidth > one.clientWidth + 3).map((one) => one.textContent);
  `);
  assert.deepEqual(cramped, []);
  await picture("company-slides-read");
  const filledSlides = join(folder, "company.pptx");
  await page.command("export_document", { folder: project, name: "SRS.pptx", version: null, sources: false, file: filledSlides });
  assert(readFileSync(filledSlides).includes("ppt/slides/slide4.xml"), "every slide is in the file of the company");
  if (pictures) writeFileSync(join(pictures, "company.pptx"), readFileSync(filledSlides));
  await page.command("delete_template", { folder: project, name: "slides-company.pptx" });
  await page.clickOn('//aside//button[@aria-label="Cách xuất khác"]');
  await item("Mẫu PowerPoint của công ty");
  await page.see("không còn trong Fuku");
  await choice("Kiểu của Fuku");
  await page.find(`${inSight}//*[contains(@class, "screen")][not(@data-staged)]`);
  await page.clickOn(`//${dialog}//button[text()="Lưu"]`);
  await until('return !document.querySelector(".veil")');

  step("keep a baseline and see what has changed since");
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.clickOn('//*[@role="radio"][starts-with(., "Baseline")]');
  await page.type('//input[@aria-label="Tìm file"]', "\uE009a\uE000\uE003");
  await page.see("Chưa có baseline nào.");
  await page.click("Chốt baseline");
  await page.type("Tên", "\uE009a\uE000\uE003");
  await page.type("Tên", "Khách chốt lần 1");
  await page.clickOn(`//${dialog}//button[text()="Chốt"]`);
  await page.see("chưa đổi gì");
  const agreed = await page.command("document", { folder: project, name: "Kịch bản tra cứu.xlsx", version: null });
  const reworded = agreed.text.replace("Bố cục, phông chữ và chính tả", "Bố cục, font và chính tả");
  assert.notEqual(reworded, agreed.text);
  await page.command("save_document", { folder: project, name: agreed.name, version: agreed.version, text: reworded });
  await page.clickOn('//nav//button[contains(., "Cuộc trò chuyện mới")]');
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.clickOn('//*[@role="radio"][starts-with(., "Baseline")]');
  await page.see("1 đã đổi");
  await picture("baselines");
  await page.clickOn('//main//button[contains(@class, "open")][contains(., "Khách chốt lần 1")]');
  await page.find(`//${dialog}//article//ins[contains(., "font")]`);
  await page.find(`//${dialog}//ul//button[contains(., "Giải pháp.docx")][contains(., "Không đổi")]`);
  await picture("baseline");
  const [{ id: baseline }] = await page.command("baselines", { folder: project });
  const changesFile = join(folder, "changes.xlsx");
  await page.command("export_changes", { folder: project, id: baseline, to: null, file: changesFile });
  assert.equal(readFileSync(changesFile).subarray(0, 2).toString(), "PK");
  if (pictures) writeFileSync(join(pictures, "changes.xlsx"), readFileSync(changesFile));
  await page.click("Nhờ AI viết tóm tắt");
  await until('return [...document.querySelectorAll("textarea")].some((one) => one.value.includes("Khách chốt lần 1"))');
  await page.type(message, "\uE009a\uE000\uE003");
  await page.command("restore_document", { folder: project, name: agreed.name, version: agreed.version });

  step("use the same words everywhere, and write requirements that can be tested");
  await page.clickOn('//nav//button[contains(., "Quy ước dự án")]');
  // The tabs move when the rules arrive.
  await page.see("Thêm nhóm");
  await page.clickOn('//*[@role="radio"][starts-with(., "Thuật ngữ")]');
  await page.see("Chưa có thuật ngữ nào.");
  await page.click("Thêm thuật ngữ");
  await page.type("Từ phải dùng", "Kiểu chữ");
  await page.type("Nghĩa trong dự án này", "Phông và cỡ của chữ trên màn hình");
  await page.type("Không viết", "phông chữ");
  await picture("term");
  await page.clickOn(`//${dialog}//button[text()="Lưu"]`);
  const misused = '//main//button[contains(@class, "late")][contains(., "phông chữ")]';
  await page.find(misused);
  await picture("terms");
  await page.clickOn(misused);
  await page.find(`//${dialog}//section[contains(., "Kịch bản tra cứu.xlsx")]//mark[text()="phông chữ"]`);
  await picture("replace");
  await page.clickOn(`//${dialog}//button[starts-with(., "Thay ")]`);
  await page.gone("Thay chữ trong mọi tài liệu");
  const wording = async () => (await page.command("document", { folder: project, name: agreed.name, version: null })).text;
  assert((await wording()).includes("Bố cục, kiểu chữ và chính tả"), "the new word stands in the document");
  await page.click("Hoàn tác");
  await until(`return !document.querySelector(".toast")`);
  assert((await wording()).includes("Bố cục, phông chữ và chính tả"), "the old word is back");
  await page.command("save_terms", { folder: project, terms: [] });
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.clickOn('//main//button[@aria-label="Thay chữ trong mọi tài liệu"]');
  await page.see("Nhập từ cần tìm");
  await page.clickOn(`//${dialog}//button[text()="Hủy"]`);
  const { version: undone } = await page.command("document", { folder: project, name: agreed.name, version: null });
  const vagueText =
    "# Yêu cầu\n\n| Mã | Nội dung |\n|---|---|\n| NFR91 | Hệ thống phải phản hồi nhanh chóng cho người dùng |\n| NFR92 | Hệ thống phải phản hồi trong 2 giây với 200 người dùng |\n";
  await page.command("save_document", { folder: project, name: agreed.name, version: undone, text: vagueText });
  await page.clickOn('//nav//button[contains(., "Traceability")]');
  await page.clickOn('//*[@role="radio"][starts-with(., "Chưa rõ")]');
  await page.find('//main//button[contains(., "NFR91")][contains(., "chưa có con số để đo")]');
  await until('return !document.querySelector("main .shelf").innerText.includes("NFR92")');
  await picture("quality");
  await page.click("Nhờ AI viết lại");
  await until('return [...document.querySelectorAll("textarea")].some((one) => one.value.includes("EARS"))');
  await page.type(message, "\uE009a\uE000\uE003");
  await page.command("restore_document", { folder: project, name: agreed.name, version: agreed.version });

  step("export");
  for (const name of ["SRS.docx", "Test case.xlsx", "Quy trình.pdf", "SRS.pptx", "Báo cáo test.docx", "Giải pháp.docx", "Kịch bản tra cứu.xlsx"]) {
    const file = join(folder, name);
    await page.command("export_document", { folder: project, name, version: null, sources: true, file });
    assert.equal(readFileSync(file).subarray(0, 2).toString(), name.endsWith(".pdf") ? "%P" : "PK");
    if (pictures) writeFileSync(join(pictures, name), readFileSync(file));
  }
  for (const name of ["SRS.docx", "Báo cáo test.docx"]) {
    assert(readFileSync(join(folder, name)).includes("word/media/image2.png"), `both pictures are in ${name}`);
  }
  assert(readFileSync(join(folder, "SRS.pptx")).includes("ppt/slides/slide4.xml"), "every slide is in the PowerPoint file");
  assert(readFileSync(join(data, "preferences.json"), "utf8").includes('"high"'), "how long the AI may think is kept");
  const plain = join(folder, "plain.docx");
  await page.command("export_document", { folder: project, name: "SRS.docx", version: null, sources: false, file: plain });
  assert(readFileSync(plain).length < readFileSync(join(folder, "SRS.docx")).length, "a document for customers has no sources");
  const all = join(folder, "all.zip");
  assert.deepEqual(await page.command("export_all", { folder: project, sources: false, file: all }), []);
  const { conversations } = await page.command("overview", { folder: project });
  const talkFile = join(folder, "talk.docx");
  await page.command("export_conversation", { folder: project, id: conversations.at(-1).id, file: talkFile });
  const own = (await page.command("skills", { folder: project })).find((skill) => skill.own);
  const skill = join(folder, "skill.zip");
  await page.command("export_skill", { id: own.id, file: skill });
  for (const file of [all, talkFile, skill]) assert.equal(readFileSync(file).subarray(0, 2).toString(), "PK");
  assert.deepEqual((await page.command("add_files", { from: skill, folder: null })).titles, [own.title]);

  step("run the tests, and write the reports");
  {
    await page.clickOn('//nav//button[contains(., "Test run")]');
    await page.see("Chưa có test run nào");
    await picture("runs-none");
    await page.clickOn('//main//button[contains(., "Tạo test run")]');
    const runForm = '//*[@role="dialog"]';
    await page.type(`${runForm}//label[contains(., "Tên")]//input`, "\uE009a\uE000\uE003");
    await page.type(`${runForm}//label[contains(., "Tên")]//input`, "Đợt 1");
    await page.type(`${runForm}//label[contains(., "Bản được test")]//input`, "1.2.0");
    await page.type(`${runForm}//label[contains(., "Người test")]//input`, "Lan");
    const book = `${runForm}//label[contains(., "Test case.xlsx")]//input`;
    // With one document, all of it is chosen already.
    if (!(await page.script(`return document.evaluate(${JSON.stringify(book)}, document, null, 9).singleNodeValue.checked`))) await page.clickOn(book);
    await picture("run-form");
    await page.clickOn(`${runForm}//button[contains(., "Bắt đầu với")]`);
    const counted = (text) => page.find(`//main//*[@class="progress"]//*[@role="status"][contains(., "${text}")]`);
    await page.find('//main//h1[text()="Đợt 1"]');
    await fits();
    await picture("run");
    const keys = (key) => page.script(`document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "${key}", bubbles: true, cancelable: true }))`);
    const marking = (name) => page.clickOn(`//main//*[@class="marking"]//button[contains(., "${name}")]`);
    const place = (text) => page.find(`//main//*[@class="marking"]/span[normalize-space(.)="${text}"]`);
    const total = Number(await page.script('return document.querySelector("main .marking > span").innerText.split("/")[1]'));
    await place(`1/${total}`);
    await marking("Pass");
    await counted("1 Pass");
    await place(`2/${total}`);
    await keys("f");
    await page.type("//main//textarea", "Vẫn đặt được ca đã có người");
    await page.script(`
    const canvas = document.createElement("canvas");
    canvas.width = 640; canvas.height = 360;
    const pen = canvas.getContext("2d");
    pen.fillStyle = "#fde3e1"; pen.fillRect(0, 0, 640, 360);
    pen.fillStyle = "#8c1d18"; pen.font = "40px sans-serif"; pen.fillText("Đặt lịch thành công", 130, 190);
    const bytes = Uint8Array.from(atob(canvas.toDataURL("image/png").split(",")[1]), (one) => one.charCodeAt(0));
    const clipboardData = new DataTransfer();
    clipboardData.items.add(new File([bytes], "image.png", { type: "image/png" }));
    document.querySelector("main textarea").dispatchEvent(new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true }));
  `);
    await page.shown("main .evidence img");
    await page.script(`
    const severity = document.querySelector('main select[aria-label="Mức nghiêm trọng"]');
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(severity, "high");
    severity.dispatchEvent(new Event("change", { bubbles: true }));
  `);
    // What was typed waits while the user looks at another test.
    await page.clickOn('//main//button[@aria-label="Test trước"]');
    await place(`1/${total}`);
    await page.clickOn('//main//button[@aria-label="Test sau"]');
    await page.shown("main .evidence img");
    assert.equal(await page.script('return document.querySelector("main textarea").value'), "Vẫn đặt được ca đã có người");
    await picture("run-failed");
    await page.click("Lưu, sang test sau");
    await counted("1 Fail");
    await place(`3/${total}`);
    await keys("b");
    await page.type("//main//textarea", "Chưa có dữ liệu lịch cũ");
    await page.clickOn('//main//form//button[contains(@class, "primary")]');
    await counted("1 Blocked");
    await page.clickOn('//main//button[@aria-label="Test trước"]');
    if (total > 3) await page.clickOn('//main//button[@aria-label="Test trước"]');
    await keys("ArrowLeft");
    await until(
      'return document.querySelector("main .marking > span").innerText.startsWith("1/") || document.querySelector("main .marking > span").innerText.startsWith("2/")',
    );
    await picture("run-marked");
    const listed = '//main//button[contains(., "Danh sách")]';
    // Without room for both, the list takes the place of the test.
    if (await page.script('return Boolean(document.querySelector("main .to-list").offsetParent)')) {
      await page.clickOn(listed);
      await picture("run-list");
    }
    await page.clickOn('//main//section[@aria-label="Test case"]//button[contains(., "TC_DL_002")]');
    await page.find('//main//*[@class="said"]//*[text()="BUG-01"]');
    await picture("run-bug");
    await page.clickOn('//main//button[contains(., "Viết report")]');
    await page.find('//aside//strong[contains(., "Test report Đợt 1.docx")]');
    await inPages(`${LINE}[contains(., "1 lỗi mức cao")]`);
    await picture("run-report");
    await page.clickOn('//main//button[@aria-label="Tùy chọn cho Đợt 1"]');
    await item("Viết bug report");
    await page.find('//aside//strong[contains(., "Bug report Đợt 1.docx")]');
    await inPages(`${LINE}[contains(., "BUG-01 –")]`);
    await picture("run-bugs");
    for (const name of ["Test report Đợt 1.docx", "Bug report Đợt 1.docx"]) {
      const file = join(folder, name);
      await page.command("export_document", { folder: project, name, version: null, sources: false, file });
      assert.equal(readFileSync(file).subarray(0, 2).toString(), "PK");
      if (pictures) writeFileSync(join(pictures, name), readFileSync(file));
    }
    const [{ id: firstRun }] = await page.command("runs", { folder: project });
    const results = join(folder, "Đợt 1.xlsx");
    await page.command("export_run", { folder: project, id: firstRun, file: results });
    if (pictures) writeFileSync(join(pictures, "Đợt 1.xlsx"), readFileSync(results));
    await page.clickOn('//aside//button[@aria-label="Đóng xem trước"]');
    await page.clickOn('//main//button[contains(., "Kết thúc")]');
    await page.find('//main//button[contains(., "Mở lại")]');
    await page.clickOn('//main//button[@aria-label="Tùy chọn cho Đợt 1"]');
    await item("Chạy lại một phần");
    await picture("run-again");
    await page.clickOn(`${runForm}//button[contains(., "Bắt đầu với")]`);
    await page.find('//main//h1[text()="Đợt 1 – chạy lại"]');
    await page.find('//main//*[@class="earlier"][contains(., "BUG-01")]');
    await picture("run-before");
    await page.clickOn('//main//button[@aria-label="Các test run"]');
    await page.find('//main//button[contains(@class, "open")][contains(., "Đợt 1 – chạy lại")]');
    await fits();
    await picture("runs");
    await page.clickOn('//main//button[@aria-label="Tùy chọn cho Đợt 1 – chạy lại"]');
    await item("Xóa");
    await page.find('//*[@class="toast"][contains(., "Đã xóa test run")]');
    await page.clickOn('//*[@class="toast"]//button[contains(., "Hoàn tác")]');
    await page.find('//main//button[contains(@class, "open")][contains(., "Đợt 1 – chạy lại")]');
    await page.click("Cuộc trò chuyện mới");
    await page.click("Xem tài liệu");
  }

  step("show everything in English");
  // Those are the keys of the translations.
  const lines = readFileSync(new URL("../src/en.ts", import.meta.url), "utf8").matchAll(/^  ("(?:[^"\\]|\\.)*"):/gm);
  const vietnamese = new Set([...lines].map(([, key]) => JSON.parse(key).split("§")[0].trim()));
  /** Vietnamese words on the screen, but for what is in documents and conversations. */
  const remaining = () =>
    page.script(`
      const vietnamese = /[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]/i;
      const found = new Set();
      const add = (at, text) => vietnamese.test(text) && !at.closest(".rich, .bubble, textarea, svg, .paper, .sight, .page-sheet, .paged > section, .cells-area, .book [role=tab], .past > .link") && at.getClientRects().length > 0 && found.add(text.trim());
      const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      while (texts.nextNode()) add(texts.currentNode.parentElement, texts.currentNode.data);
      for (const at of document.querySelectorAll("[title], [aria-label], [placeholder]"))
        for (const name of ["title", "aria-label", "placeholder"]) add(at, at.getAttribute(name) ?? "");
      return [...found];
    `);
  const missed = [];
  const translated = async (name) => {
    await picture(`en-${name.replace(/\W+/g, "-").toLowerCase()}`);
    const shown = await remaining();
    // All of them at the end, because it takes minutes to get here.
    for (const text of shown) if (vietnamese.has(text)) missed.push(`${name}: ${text}`);
    if (process.env.WORDS) console.log(name, JSON.stringify(shown));
  };
  const pause = () => new Promise((done) => setTimeout(done, 500));
  await page.clickOn('//nav//button[@aria-label="Cài đặt"]');
  await tab("Chung");
  await page.clickOn('//*[@role="radio"][text()="English"]');
  await until('return document.documentElement.lang === "en" && Boolean(document.querySelector("nav button"))');
  await translated("start");
  assert.equal((await page.command("preferences", {})).language, "en", "the AI knows the language");
  await page.clickOn('//nav//button[@aria-label="Settings"]');
  for (const name of await page.script('return [...document.querySelectorAll("[role=tab]")].map((one) => one.innerText.trim())')) {
    await tab(name);
    await translated(`settings ${name}`);
  }
  await page.click("Back");
  for (const name of ["Documents", "Skills", "Marketplace", "Q&A", "Contradictions", "Test run", "Traceability", "Project conventions"]) {
    await page.clickOn(`//nav//button[contains(., "${name}")]`);
    await pause();
    await translated(name);
    for (let at = 0; at < 12; at++) {
      const part = await page.script(`const one = document.querySelectorAll('main > .page [role="radio"]')[${at}]; one?.click(); return one?.innerText;`);
      if (!part) break;
      await pause();
      await translated(`${name} ${part}`);
    }
  }
  /** What the menus of a document lead to. */
  for (const menu of ["More actions for the document", "Other ways to export"]) {
    for (let at = 0; ; at++) {
      await reload();
      // The menu closes when the document comes in.
      await page.find('//button[@aria-label="More actions for the document"]');
      await pause();
      await page.clickOn(`//button[@aria-label="${menu}"]`);
      await page.find('//*[@role="menuitem"]');
      if (at === 0) await translated(menu);
      const item = await page.script(`return document.querySelectorAll('[role="menuitem"]')[${at}]?.innerText;`);
      if (!item) break;
      // These need the dialogs of the system, or change something.
      if (/^(Delete|Rename|Duplicate|Copy|Export|Find|Import|Word|Professional|Get feedback)/.test(item)) continue;
      await page.script(`document.querySelectorAll('[role="menuitem"]')[${at}].click();`);
      await pause();
      await translated(`${menu} ${item}`);
    }
  }
  await reload();
  await page.clickOn('//nav//button[@aria-label="Project"]');
  await translated("projects");
  assert.deepEqual(missed, [], "everything is in English");
  await page.clickOn('//main//button[text()="Tiếng Việt"]');
  await until('return document.documentElement.lang === "vi" && Boolean(document.querySelector("nav button"))');

  step("click through the screens of a document");
  const fence = "```";
  const screenFlow = `${fence}screens\nBắt đầu -> MH01\nMH01: Đăng nhập\nMH02: Lịch của tôi\nMH03: Hồ sơ\nMH01 -> MH02: Đăng nhập đúng\nMH02 -> MH03: Bấm Hồ sơ\n${fence}`;
  const signIn = `${fence}wireframe\nMàn hình: Đăng nhập\n1 Ô nhập: Số điện thoại *\n2 Nút: Đăng nhập\n${fence}\n\n| Số | Quy tắc |\n|---|---|\n| 1 | Đúng 10 chữ số |`;
  const calendar = `${fence}wireframe\nMàn hình: Lịch của tôi\nMenu: Lịch của tôi | Hồ sơ\n1 Bảng: Ngày | Bác sĩ\n${fence}`;
  put(".fuku/documents/Màn hình.docx/0001.md", `# Màn hình đặt lịch\n\n${screenFlow}\n\n## MH01 Đăng nhập\n\n${signIn}\n\n## MH02 Lịch của tôi\n\n${calendar}\n`);
  await reload();
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.type('//input[@aria-label="Tìm file"]', "Màn hình");
  await openListed("Màn hình.docx");
  await page.clickOn('//aside//button[@aria-label="Cách xuất khác"]');
  await item("Đưa sang công cụ khác");
  await page.clickOn('//*[@role="radio"][starts-with(., "Prototype")]');
  await page.see("3 màn hình, 2 chỗ bấm được");
  await page.see("Chưa có wireframe cho MH03 Hồ sơ");
  const prototype = '//iframe[@title="Prototype"]';
  await page.find(prototype);
  // What a frame shows is painted on its own.
  await new Promise((done) => setTimeout(done, 500));
  await picture("prototype");
  if (page.framed) {
    const section = (name) => `//section[@aria-label="${name}"][header]`;
    await page.within(prototype, async () => {
      await page.clickOn(`${section("Đăng nhập")}//summary[text()="1"]`);
      await page.see("Đúng 10 chữ số");
      await page.clickOn(`${section("Đăng nhập")}//a[text()="Đăng nhập"]`);
      await page.clickOn(`${section("Lịch của tôi")}//a[text()="Hồ sơ"]`);
      await page.see("Màn hình này chưa có wireframe.");
    });
    await new Promise((done) => setTimeout(done, 500));
    await picture("prototype-clicked");
  }
  await page.clickOn('//*[@role="dialog"]//button[text()="Hủy"]');

  step("read the description of an API, and write tests from it");
  for (const name of ["library-openapi.yaml", "library.postman_collection.json"]) put(`API/${name}`, readFileSync(new URL(`../../../fixtures/${name}`, import.meta.url)));
  await reload();
  await page.clickOn('//nav//button[contains(., "Tài liệu")]');
  await page.clickOn('//*[@role="radio"][contains(., "File của dự án")]');
  await page.clickOn('//main//button[@title="API/library-openapi.yaml"]');
  const endpoint = (path, method) => `//aside//summary[contains(., "${method}")][span[text()="${path}"]]`;
  await page.find('//aside//h1[text()="API Thư viện"]');
  await picture("api");
  await page.clickOn(endpoint("/books", "POST"));
  await page.find('//aside//tr[contains(., "isbn")][contains(., "bắt buộc")]');
  await page.see("ISBN đã có trong danh mục");
  await picture("api-endpoint");
  await page.clickOn('//main//button[@title="API/library.postman_collection.json"]');
  await page.clickOn(endpoint("/login", "POST"));
  await page.clickOn('//aside//summary[contains(., "Ví dụ")]');
  const example = await page.script('return document.querySelector("aside pre").textContent');
  assert(example.includes("thuthu@example.com") && example.includes("•••") && !example.includes("not-a-real"), example);
  await picture("api-postman");
  await page.clickOn('//nav//button[contains(., "Cuộc trò chuyện mới")]');
  await page.type(message, "Lập API test cho thư viện");
  await page.clickOn(send);
  await page.see("Mỗi ISBN chỉ có một đầu sách");
  await page.find('//aside//*[contains(., "Ngay trên mức lớn nhất: 201 ký tự")]');
  await picture("api-tests");
  const apiTests = join(folder, "api-tests.xlsx");
  await page.command("export_document", { folder: project, name: "API test.xlsx", version: null, sources: false, file: apiTests });
  if (pictures) writeFileSync(join(pictures, "api-tests.xlsx"), readFileSync(apiTests));
  // What the AI cites is open and in sight.
  await page.clickOn('//main//button[contains(@class, "cite")][contains(., "library-openapi.yaml")]');
  await page.find('//aside//tr[contains(., "isbn")]');
  await until(`
    const frame = document.querySelector("aside .body").getBoundingClientRect();
    const { top, bottom } = document.querySelector("aside section > details[open] > summary").getBoundingClientRect();
    return bottom > frame.top && top < frame.bottom;`);
  await picture("api-cited");

  step("choose the tests to run again after a change");
  {
    const library = join(folder, "Thư viện phường");
    const write = (path, text) => {
      mkdirSync(dirname(join(library, path)), { recursive: true });
      writeFileSync(join(library, path), text);
    };
    const useCases = (fee, more = "") => `# SRS thư viện

## Chức năng

### UC01 – Mượn sách

Bạn đọc mượn tối đa số sách theo BR01.

### UC02 – Trả sách

Trả muộn thì phạt ${fee} đồng mỗi ngày.

### UC03 – Gia hạn

Gia hạn một lần, vẫn tính vào số sách theo BR01.
${more}
## Quy tắc

| Mã | Quy tắc |
|---|---|
| BR01 | Mỗi người mượn tối đa 5 quyển |
| BR02 | Giữ lịch sử mượn 2 năm |
`;
    write(".fuku/documents/SRS thư viện.docx/0001.md", useCases("1.000"));
    const row = (id, about, title, action, expected, priority) => `| ${id} | ${about} | ${title} | ${action} | ${expected} | ${priority} |`;
    const head = "| Mã | Yêu cầu | Tiêu đề | Các bước | Kết quả mong đợi | Ưu tiên |\n|---|---|---|---|---|---|";
    write(
      ".fuku/documents/Test thư viện.xlsx/0001.md",
      [
        `# Mượn sách\n\n${head}`,
        row("TC_MS_01", "UC01", "Mượn một quyển", "1. Quét thẻ<br>2. Quét sách", "Phiếu mượn được ghi", "Cao"),
        row("TC_MS_02", "UC01", "Mượn quyển thứ sáu", "1. Quét quyển thứ sáu", "Báo quá số sách được mượn", "Cao"),
        row("TC_MS_03", "UC01", "Thẻ hết hạn", "1. Quét thẻ hết hạn", "Báo thẻ hết hạn", "Trung bình"),
        `\n# Trả sách\n\n${head}`,
        row("TC_TS_01", "UC02", "Trả đúng hạn", "1. Quét sách", "Không có tiền phạt", "Cao"),
        row("TC_TS_02", "UC02", "Trả muộn 3 ngày", "1. Quét sách trả muộn 3 ngày", "Phạt 3.000 đồng", "Cao"),
        `\n# Gia hạn\n\n${head}`,
        row("TC_GH_01", "UC03", "Gia hạn lần đầu", "1. Bấm Gia hạn", "Hạn trả lùi 14 ngày", "Cao"),
        row("TC_GH_02", "UC03", "Gia hạn lần hai", "1. Bấm Gia hạn lần nữa", "Báo chỉ gia hạn một lần", "Thấp"),
        "",
      ].join("\n"),
    );
    await page.command("open_project", { folder: library });
    const about = { name: "Vòng 1", build: "1.0", place: "Chrome", tester: "Lan" };
    const tests = { document: "Test thư viện.xlsx", version: 1, at: [0, 1, 2, 3, 4, 5, 6] };
    const first = await page.command("start_run", { folder: library, about, choice: { documents: [tests] } });
    const outcome = (mark, actual = "") => ({ mark, actual, step: null, severity: null, pictures: [], bug: "", time: 0 });
    await page.command("mark_tests", { folder: library, id: first, places: [0, 1, 3, 4, 5, 6], outcome: outcome("passed") });
    await page.command("mark_tests", { folder: library, id: first, places: [2], outcome: outcome("failed", "Vẫn mượn được") });
    // Versions are told apart by seconds.
    await new Promise((done) => setTimeout(done, 1500));
    write(".fuku/documents/SRS thư viện.docx/0002.md", useCases("2.000", "\n### UC04 – Đặt trước\n\nBạn đọc đặt trước sách đang được mượn.\n"));
    await reload();
    await page.clickOn('//nav//button[contains(., "Test run")]');
    await page.clickOn('//main//button[contains(., "Chọn test chạy lại")]');
    const told = (text) => page.find(`//main//*[@role="status"][contains(., "${text}")]`);
    const test = (id, reason) => page.find(`//main//li[contains(., "${id}")][contains(., "${reason}")]`);
    await told("3 trên 7 test · 2 yêu cầu đã đổi · 1 chưa có test");
    await test("TC_MS_03", "Fail ở Vòng 1 (BUG-01)");
    await test("TC_TS_02", "UC02 đã đổi");
    await page.see("2 test viết theo yêu cầu cũ");
    await fits();
    await picture("retest");
    await page.clickOn('//main//button[contains(., "Yêu cầu bị ảnh hưởng")]');
    await page.type(`//${dialog}//input[@aria-label="Tìm mã"]`, "BR01");
    await page.clickOn(`//${dialog}//label[contains(., "BR01")]//input`);
    await picture("retest-naming");
    await page.clickOn(`//${dialog}//button[contains(., "Chọn 1 yêu cầu")]`);
    // No test names the rule, so that all tests around it are needed.
    await told("7 trên 7 test");
    const search = '//main//input[@aria-label="Tìm test case"]';
    await page.type(search, "gia han");
    await test("TC_GH_01", "UC03 dựa vào BR01");
    await page.type(search, "\uE009a\uE000\uE003");
    await page.clickOn('//main//button[@aria-label="Bỏ BR01"]');
    await told("3 trên 7 test");
    await page.clickOn('//main//*[@role="radio"][contains(., "Vì sao")]');
    await test("UC04", "Chưa có test");
    await picture("retest-why");
    await page.clickOn('//main//li[contains(., "UC02")]//button[contains(@class, "open")]');
    await page.find(`//${dialog}//*[contains(., "2.000")]`);
    await picture("retest-change");
    await page.clickOn(`//${dialog}//button[text()="Đóng"]`);
    await page.clickOn('//main//*[@role="radio"][contains(., "Cần chạy")]');
    await page.clickOn('//main//input[@aria-label="Chạy TC_TS_01"]');
    await told("2 trên 7 test");
    await page.clickOn('//main//button[contains(., "Tạo test run")]');
    await page.see("chọn theo thay đổi từ “Vòng 1”");
    await picture("retest-form");
    await page.clickOn(`//${dialog}//button[contains(., "Bắt đầu với 2 test case")]`);
    await page.find('//main//*[@class="earlier"][contains(., "Chạy lại vì:")][contains(., "Fail ở Vòng 1")]');
    await picture("retest-run");

    await page.clickOn('//nav//button[contains(., "Cuộc trò chuyện mới")]');
    await page.type(message, "Chọn test chạy lại sau khi sửa phần gia hạn");
    await page.clickOn(send);
    await page.see("Đã lập test run có 2 test");
    await picture("retest-chat");
    await page.clickOn('//main//button[@class="made"][contains(., "Kiểm tra gia hạn")]');
    await page.find('//main//h1[text()="Kiểm tra gia hạn"]');
    await page.find('//main//*[@class="earlier"][contains(., "Dùng chung giới hạn số sách")]');
  }

  step("see what a change touches before it is written");
  {
    const clinic = join(folder, "Phòng khám Hòa Bình");
    const write = (path, text) => {
      mkdirSync(dirname(join(clinic, path)), { recursive: true });
      writeFileSync(join(clinic, path), text);
    };
    write("Biên bản họp.txt", "Họp lần 1\n\nKhách chốt hủy trước 24 giờ.\n");
    write(
      ".fuku/documents/SRS.docx/0001.md",
      `# SRS

## Chức năng

### UC01 – Đặt lịch

Chọn ca còn trống.

### UC02 – Hủy lịch

Bệnh nhân hủy lịch trước 24 giờ.

### UC03 – Nhắc lịch

Gửi email trước 24 giờ. Không gửi khi đã hủy theo UC02.

## Phân quyền

Lễ tân và bệnh nhân làm được UC02.

## Màn hình

${"```"}wireframe
Màn hình: Lịch của tôi
1 Bảng: Giờ | Bác sĩ
2 Nút: Hủy trước 24 giờ
${"```"}

*Hình 1. Lịch của tôi*
`,
    );
    write(
      ".fuku/documents/Test case.xlsx/0001.md",
      `# Lịch khám

| Mã | Yêu cầu | Tiêu đề | Các bước | Kết quả mong đợi | Ưu tiên |
|---|---|---|---|---|---|
| TC_01 | UC01 | Đặt ca trống | 1. Chọn ca | Có mã lịch | Cao |
| TC_02 | UC02 | Hủy đúng hạn | 1. Bấm Hủy trước 24 giờ | Lịch đã hủy | Cao |
| TC_03 | UC03 | Có email nhắc | 1. Chờ | Có email | Cao |
`,
    );
    write(".fuku/documents/Giới thiệu.pptx/0001.md", "# Phòng khám Hòa Bình\n\n## Hủy lịch dễ dàng\n\n- Hủy trước 24 giờ\n");
    await page.command("open_project", { folder: clinic });
    await reload();
    await page.clickOn('//nav//button[contains(., "Traceability")]');
    await page.find('//main//button[@aria-label="Nếu đổi UC02"]');
    await picture("impact-trace");
    await page.clickOn('//main//button[contains(., "Xem ảnh hưởng")]');
    await page.type('//main//input[@aria-label="Bạn định đổi gì?"]', "Cho hủy lịch trước 12 giờ thay vì 24 giờ");
    await page.find('//main//button[contains(., "Mọi chỗ có “24 giờ”")]');
    await picture("impact-suggested");
    await page.clickOn('//main//button[contains(., "UC02")][contains(., "Hủy lịch")]');
    await page.clickOn('//main//button[contains(@class, "chip")][contains(., "24 giờ")]');
    const row = (...texts) => page.find(`//main//li${texts.map((text) => `[contains(., "${text}")]`).join("")}`);
    await page.find('//main//*[@role="status"][contains(., "8 chỗ trong 3 tài liệu")]');
    await row("UC02", "Chính yêu cầu này");
    await fits();
    await picture("impact");
    await page.clickOn('//main//*[@role="radio"][contains(., "Test")]');
    await row("TC_03", "Gián tiếp");
    await page.clickOn('//main//*[@role="radio"][contains(., "Hình vẽ")]');
    await row("Hình 1. Lịch của tôi", "Có “24 giờ”");
    await page.clickOn('//main//li//button[contains(@class, "open")]');
    await page.find('//aside//*[contains(., "Màn hình")]');
    await picture("impact-shown");
    await page.clickOn('//main//*[@role="radio"][contains(., "Slide")]');
    await page.clickOn('//main//input[@aria-label="Sửa Hủy lịch dễ dàng"]');
    await page.clickOn('//main//button[contains(., "Nhờ AI sửa 5 chỗ")]');
    const asked = await page.script("return document.querySelector('textarea').value");
    assert(asked.includes("- SRS.docx: UC02, UC03, “Phân quyền”, hình “Hình 1. Lịch của tôi” ở mục “Màn hình”") && asked.includes("- Test case.xlsx: TC_02"), asked);
    assert(!asked.includes("TC_03") && !asked.includes("pptx"), asked);

    // What the user has planned is still there, also for the AI.
    await page.type(message, "\uE009a\uE000\uE003");
    await page.clickOn('//nav//button[contains(., "Traceability")]');
    await page.clickOn('//main//button[contains(., "Xem ảnh hưởng")]');
    await page.clickOn('//main//button[contains(., "Nhờ AI phân tích")]');
    await page.clickOn(send);
    await page.see("Có 7 chỗ bị đụng tới.");
  }

  // On Windows the installed app is tested, which trusts nobody but the makers of Fuku. There, CI runs the installer as an update does.
  if (process.platform !== "win32") {
    step("update from within the app");
    const mac = process.platform === "darwin";
    const replaced = mac ? resolve(app) : program;
    if (!mac) writeFileSync(program, "the version before");
    service.newer.content = makePackage(folder);
    const wanted = readFileSync(mac ? join(folder, "Fuku.app", "Contents", "MacOS", "Fuku") : "/bin/true");
    const isNew = () => readFileSync(replaced).equals(wanted);
    // An older version that somebody offers as a new one.
    service.newer.signedFor = "0.0.1";
    await page.clickOn('//nav//button[@aria-label="Cài đặt"]');
    await tab("Về Fuku");
    await page.click(`Xem bản ${NEWER}`);
    await page.clickOn('//*[@role="dialog"]//button[normalize-space(.)="Cập nhật"]');
    await page.see("Chưa cập nhật được.");
    await picture("update-refused");
    service.newer.signedFor = NEWER;
    await page.clickOn('//*[@role="dialog"]//button[normalize-space(.)="Thử lại"]');
    await page.see("Đã tải xong. Fuku sẽ đóng lại");
    await picture("update-ready");
    await page.clickOn('//*[@role="dialog"]//button[normalize-space(.)="Để sau"]');
    await page.click("Quay lại");
    await page.find('//nav//button[contains(., "Mở lại để cập nhật")]');
    await picture("update-waits");
    assert(!isNew(), "nothing is installed yet");
    await page.clickOn('//nav//button[contains(., "Mở lại để cập nhật")]');
    // The app is gone before it can answer.
    await page.clickOn('//*[@role="dialog"]//button[contains(., "Mở lại để cập nhật")]').catch(() => undefined);
    for (let tries = 0; !isNew(); tries++) {
      assert(tries < 100, "the newer version takes the place of the old one");
      await new Promise((done) => setTimeout(done, 100));
    }
    // On a Mac, what starts is the newer version, which does nothing here.
    const starts = () => readFileSync(join(data, "log", "fuku.jsonl"), "utf8").split(" starts on ").length - 1;
    for (let tries = 0; !mac && starts() < 2; tries++) {
      assert(tries < 100, "Fuku starts again");
      await new Promise((done) => setTimeout(done, 100));
    }
  }
  console.log("Documents were written in a conversation.");
} catch (error) {
  await page.screenshot(join(pictures ?? ".", "failure.png")).catch(() => undefined);
  const text = await page.script("return document.body.innerText").catch(String);
  console.log(`After ${Math.round((Date.now() - start) / 1000)} s and ${model.requests.length} requests to the model, the app showed:\n${text}`);
  throw error;
} finally {
  await page.close();
  model.stop();
  service.stop();
  try {
    rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
  } catch (error) {
    // The app may still be writing while it closes. That says nothing about the documents.
    console.log(`The temporary folder is left behind: ${error.message}`);
  }
}
