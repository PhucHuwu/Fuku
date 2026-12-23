// A small WebDriver client. The driver program belongs to the web view: WebKitWebDriver on Linux, msedgedriver on Windows.
import { spawn } from "node:child_process";
import { writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const PORT = 4977;
const WAIT = 20_000;

export async function openApp(app, driver, env) {
  const process = spawn(driver, [`--port=${PORT}`], { env, stdio: ["ignore", "inherit", "inherit"] });
  const call = async (method, path, body) => {
    const response = await fetch(`http://127.0.0.1:${PORT}${path}`, { method, body: body && JSON.stringify(body), headers: { "content-type": "application/json" } });
    const { value } = await response.json();
    if (!response.ok) throw new Error(`${path}: ${value.message}`);
    return value;
  };
  const webview = globalThis.process.platform === "win32" ? { browserName: "webview2", "ms:edgeOptions": { binary: app, args: [] } } : { "webkitgtk:browserOptions": { binary: app, args: [] } };
  let session;
  for (const end = Date.now() + WAIT; !session; ) {
    try {
      session = await call("POST", "/session", { capabilities: { alwaysMatch: webview } });
    } catch (error) {
      if (Date.now() > end || !String(error).includes("fetch failed")) {
        process.kill();
        throw error;
      }
      await sleep(200);
    }
  }
  const path = `/session/${session.sessionId}`;

  const find = async (xpath) => {
    for (const end = Date.now() + WAIT; ; ) {
      const [found] = await call("POST", `${path}/elements`, { using: "xpath", value: xpath });
      if (found) return `${path}/element/${found[ELEMENT]}`;
      if (Date.now() > end) throw new Error(`not found: ${xpath}`);
      await sleep(100);
    }
  };
  const label = (text) => `//label[contains(normalize-space(.), "${text}")]//*[self::input or self::textarea or self::select]`;
  return {
    find,
    see: (text) => find(`//*[contains(normalize-space(.), "${text}")][not(*[contains(normalize-space(.), "${text}")])]`),
    click: async (text) => call("POST", `${await find(`//button[not(@disabled)][contains(normalize-space(.), "${text}")]`)}/click`, {}),
    clickOn: async (xpath) => call("POST", `${await find(xpath)}/click`, {}),
    type: async (field, text) => call("POST", `${await find(field.startsWith("//") ? field : label(field))}/value`, { text }),
    /** Runs a command of the app. For what lies behind the file dialogs of the system. */
    command: async (name, input) => {
      const script = "const done = arguments[2]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((value) => done({ value }), (error) => done({ error }));";
      const { value, error } = await call("POST", `${path}/execute/async`, { script, args: [name, input] });
      if (error) throw new Error(`${name}: ${error}`);
      return value;
    },
    screenshot: async (file) => writeFileSync(file, Buffer.from(await call("GET", `${path}/screenshot`), "base64")),
    close: async () => {
      await call("DELETE", path).catch(() => undefined);
      process.kill();
    },
  };
}
