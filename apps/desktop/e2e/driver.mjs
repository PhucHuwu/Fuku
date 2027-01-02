// A small WebDriver client. The driver program belongs to the web view: WebKitWebDriver on Linux, msedgedriver on Windows.
// On macOS there is none. There, the app is built with the feature `webdriver` and answers by itself.
import { execFileSync, spawn } from "node:child_process";
import { writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { HANDS } from "./hands.mjs";

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const PORT = Number(process.env.DRIVER_PORT ?? 4977);
const DEBUG_PORT = 4978;
// Build machines with Windows can take long to start an engine.
// The first PDF takes about ten seconds, as the compiler prepares its files.
const WAIT = process.platform === "win32" ? 45_000 : 30_000;
const PROCESSES = "Get-CimInstance Win32_Process | Where-Object Name -match 'fuku|webview2' | ForEach-Object { $_.CommandLine }";
// What the app and its page are busy with, on a Mac.
const BUSY = 'for one in $1 $(pgrep -f WebKit.WebContent); do sample $one 1 2>&1 | sed -n "/Call graph/,/Total number/p" | cut -c1-200 | head -70; done';

export async function openApp(app, driver, env) {
  const windows = process.platform === "win32";
  const mac = process.platform === "darwin";
  // HANDS=page tries on Linux what is used on macOS.
  const inPage = mac || process.env.HANDS === "page";
  // The driver on a build machine can be one version ahead of the web view.
  const options = windows ? ["--disable-build-check"] : [];
  const programs = mac
    ? [spawn(app, [], { env: { ...env, TAURI_WEBDRIVER_PORT: String(PORT) }, stdio: "inherit" })]
    : [spawn(driver, [`--port=${PORT}`, ...options], { env, stdio: ["ignore", "inherit", "inherit"] })];
  const stop = () => programs.forEach((program) => program.kill());
  // Nobody waits for them when the test ends in the middle.
  process.once("exit", stop);
  // The driver does not find an app that chooses its own profile folder, so it connects to a port of the app.
  if (windows) programs.push(spawn(app, [], { env: { ...env, FUKU_DEBUG_PORT: String(DEBUG_PORT) }, stdio: "inherit" }));
  let stuck = false;
  const call = async (method, path, body) => {
    const response = await fetch(`http://127.0.0.1:${PORT}${path}`, { method, body: body && JSON.stringify(body), headers: { "content-type": "application/json" } });
    const { value } = await response.json();
    if (value?.error === "script timeout" && !stuck) {
      stuck = true;
      console.log(execFileSync("sh", ["-c", BUSY, "sh", String(programs[0].pid)], { encoding: "utf8" }));
    }
    if (!response.ok) throw new Error(`${path}: ${value.error} ${value.message}`);
    return value;
  };
  const hands = async (...input) => {
    const { error } = await call("POST", `${path}/execute/async`, { script: HANDS, args: input });
    if (error) throw new Error(error);
  };
  const webview = windows
    ? { browserName: "webview2", "ms:edgeOptions": { debuggerAddress: `127.0.0.1:${DEBUG_PORT}` } }
    : { "webkitgtk:browserOptions": { binary: app, args: [] } };
  let session;
  for (const end = Date.now() + WAIT; !session; ) {
    try {
      session = await call("POST", "/session", { capabilities: { alwaysMatch: webview } });
    } catch (error) {
      // The driver or, on Windows, the app may not be ready.
      if (Date.now() > end || !(windows || String(error).includes("fetch failed"))) {
        if (windows) console.log(execFileSync("powershell", ["-Command", PROCESSES], { encoding: "utf8" }));
        stop();
        throw error;
      }
      await sleep(200);
    }
  }
  const path = `/session/${session.sessionId}`;

  const find = async (xpath, wait = WAIT) => {
    for (const end = Date.now() + wait; ; ) {
      // The page may be loading again or changing at this moment.
      const [found] = await call("POST", `${path}/elements`, { using: "xpath", value: xpath }).catch((error) => {
        if (/unload|stale element/i.test(String(error))) return [];
        throw error;
      });
      if (found) return `${path}/element/${found[ELEMENT]}`;
      if (Date.now() > end) throw new Error(`not found: ${xpath}`);
      await sleep(100);
    }
  };
  const click = async (xpath) => {
    for (const end = Date.now() + WAIT; ; await sleep(100)) {
      const found = await find(xpath);
      try {
        return await (inPage ? hands("click", xpath) : call("POST", `${found}/click`, {}));
      } catch (error) {
        // The page may be moving at this moment.
        if (Date.now() > end || !/not interactable|stale element/i.test(String(error))) throw error;
        // Or a list hides it that the driver does not scroll, as its middle is still within the window.
        const script = "document.evaluate(arguments[0], document, null, 9, null).singleNodeValue?.scrollIntoView({ block: 'center' })";
        await call("POST", `${path}/execute/sync`, { script, args: [xpath] });
      }
    }
  };
  const label = (text) => `//label[contains(normalize-space(.), "${text}")]//*[self::input or self::textarea or self::select]`;
  return {
    find,
    see: (text, wait) => find(`//*[contains(normalize-space(.), "${text}")][not(*[contains(normalize-space(.), "${text}")])]`, wait),
    gone: async (text) => {
      const script = "return !document.body.innerText.includes(arguments[0])";
      for (const end = Date.now() + WAIT; !(await call("POST", `${path}/execute/sync`, { script, args: [text] })); await sleep(100)) {
        if (Date.now() > end) throw new Error(`still there: ${text}`);
      }
    },
    /** Waits until a picture is loaded and has a size. */
    shown: async (selector) => {
      const script = "const image = document.querySelector(arguments[0]); return Boolean(image?.complete && image.naturalWidth && image.clientWidth)";
      for (const end = Date.now() + WAIT; !(await call("POST", `${path}/execute/sync`, { script, args: [selector] })); await sleep(100)) {
        if (Date.now() > end) throw new Error(`not shown: ${selector}`);
      }
      await sleep(200);
    },
    click: (text) => click(`//button[not(@disabled)][contains(normalize-space(.), "${text}")]`),
    clickOn: click,
    /** Presses the mouse at one place of the window and lets go at another. In between, something else can be done. */
    drag: async (from, to, meanwhile = () => undefined) => {
      if (inPage) {
        await hands("down", from.x, from.y);
        await hands("move", to.x, to.y);
        await meanwhile();
        return hands("up");
      }
      const move = ({ x, y }, duration) => ({ type: "pointerMove", origin: "viewport", x: Math.round(x), y: Math.round(y), duration });
      const act = (...actions) => call("POST", `${path}/actions`, { actions: [{ type: "pointer", id: "mouse", parameters: { pointerType: "mouse" }, actions }] });
      await act(move(from, 0), { type: "pointerDown", button: 0 }, move(to, 200));
      await meanwhile();
      await act({ type: "pointerUp", button: 0 });
    },
    /** Fields can be disabled until their content is loaded. */
    type: async (field, text) => {
      const xpath = `${field.startsWith("//") ? field : label(field)}[not(@disabled)]`;
      const found = await find(xpath);
      await (inPage ? hands("type", xpath, text) : call("POST", `${found}/value`, { text }));
    },
    /** Types where the caret is, while some key is held. */
    press: async (text, held = "") => {
      if (inPage) return hands("keys", `${held}${text}\uE000`);
      const [down, up] = ["keyDown", "keyUp"].map((type) => (value) => ({ type, value }));
      const actions = [...[...held].map(down), ...[...text].flatMap((key) => [down(key), up(key)]), ...[...held].map(up)];
      await call("POST", `${path}/actions`, { actions: [{ type: "key", id: "keyboard", actions }] });
    },
    /** Whether clicks reach into frames that may run no scripts. */
    framed: !inPage,
    /** Does something within a frame of the page. */
    within: async (xpath, work) => {
      const [, id] = (await find(xpath)).split("/element/");
      await call("POST", `${path}/frame`, { id: { [ELEMENT]: id } });
      try {
        return await work();
      } finally {
        await call("POST", `${path}/frame`, { id: null });
      }
    },
    /** Runs a command of the app. For what lies behind the file dialogs of the system. */
    command: async (name, input) => {
      const script =
        "const done = arguments[2]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((value) => done({ value }), (error) => done({ error }));";
      const { value, error } = await call("POST", `${path}/execute/async`, { script, args: [name, input] });
      if (error) throw new Error(`${name}: ${error}`);
      return value;
    },
    resize: async (width, height) => call("POST", `${path}/window/rect`, { width, height }),
    /** Runs JavaScript in the page. */
    script: async (script) => {
      const value = await call("POST", `${path}/execute/sync`, { script, args: [] });
      // On macOS, nothing would arrive.
      if (value?.[ELEMENT]) throw new Error(`an element cannot be returned: ${script}`);
      return value;
    },
    /** Runs JavaScript that returns a promise. */
    later: async (script) => {
      if (!inPage) return call("POST", `${path}/execute/sync`, { script, args: [] });
      const async = `const done = arguments[0]; (() => { ${script} })().then((value) => done({ value }), (error) => done({ error: String(error) }));`;
      const { value, error } = await call("POST", `${path}/execute/async`, { script: async, args: [] });
      if (error) throw new Error(error);
      return value;
    },
    screenshot: async (file) => writeFileSync(file, Buffer.from(await call("GET", `${path}/screenshot`), "base64")),
    close: async () => {
      await call("DELETE", path).catch(() => undefined);
      stop();
    },
  };
}
