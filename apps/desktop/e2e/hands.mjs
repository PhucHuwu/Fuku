// Clicks and types from within the page, for web views whose driver cannot do that, such as the one of macOS.
// It does what a browser does for real keys and clicks, as far as the end-to-end test needs that.
// `hands` runs in the page, so it can use nothing from outside.

/** Runs one action in the page. The last argument is told what came of it. */
export const HANDS = `const done = arguments[arguments.length - 1]; (${hands})(...[...arguments].slice(0, -1)).then((value) => done({ value }), (error) => done({ error: String(error) }));`;

async function hands(action, ...input) {
  const isMac = /^Mac/.test(navigator.platform);
  const own = (window.fukuHands ??= { held: new Set(), x: 0, y: 0, down: null, captured: null });
  if (!own.ready) {
    own.ready = true;
    // The browser knows nothing of this pointer, so it cannot capture it.
    Element.prototype.setPointerCapture = function () {
      own.captured = this;
    };
    Element.prototype.releasePointerCapture = Element.prototype.hasPointerCapture = () => false;
  }
  const rest = (time = 0) => new Promise((done) => setTimeout(done, time));
  const at = (xpath) => {
    const found = document.evaluate(xpath, document, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null).singleNodeValue;
    if (!found) throw new Error(`stale element: ${xpath}`);
    return found;
  };
  const isField = (one) => one?.matches?.("input:not([type=checkbox], [type=radio], [type=file]), textarea");

  const NAMES = {
    "\uE003": ["Backspace", 8],
    "\uE004": ["Tab", 9],
    "\uE007": ["Enter", 13],
    "\uE008": ["Shift", 16],
    "\uE009": isMac ? ["Meta", 91] : ["Control", 17],
    "\uE00A": ["Alt", 18],
    "\uE00C": ["Escape", 27],
    "\uE010": ["End", 35],
    "\uE011": ["Home", 36],
    "\uE012": ["ArrowLeft", 37],
    "\uE013": ["ArrowUp", 38],
    "\uE014": ["ArrowRight", 39],
    "\uE015": ["ArrowDown", 40],
    "\uE017": ["Delete", 46],
  };
  const MODIFIERS = ["Shift", "Control", "Alt", "Meta"];
  const modifiers = () => ({ shiftKey: own.held.has("Shift"), ctrlKey: own.held.has("Control"), altKey: own.held.has("Alt"), metaKey: own.held.has("Meta") });
  const focused = () => document.activeElement ?? document.body;
  /** Tells whether the page leaves the key to the browser. */
  const send = (type, key, keyCode, more) => {
    let goesOn = null;
    // For some keys, such as the space bar, the browser would scroll by itself.
    const last = (event) => {
      goesOn = !event.defaultPrevented;
      event.preventDefault();
    };
    window.addEventListener(type, last);
    const init = { key, keyCode, which: keyCode, bubbles: true, cancelable: true, composed: true, ...modifiers(), ...more };
    const left = focused().dispatchEvent(new KeyboardEvent(type, init));
    window.removeEventListener(type, last);
    return goesOn ?? left;
  };

  /** What a browser does with a key that the page leaves to it. */
  const usual = (key) => {
    const one = focused();
    const { ctrlKey, metaKey, altKey, shiftKey } = modifiers();
    if (ctrlKey || metaKey) {
      if (key === "a") isField(one) ? one.select() : document.execCommand("selectAll");
      return;
    }
    if (altKey) return;
    const go = {
      ArrowLeft: ["backward", "character"],
      ArrowRight: ["forward", "character"],
      ArrowUp: ["backward", "line"],
      ArrowDown: ["forward", "line"],
      Home: ["backward", "lineboundary"],
      End: ["forward", "lineboundary"],
    }[key];
    if (go) return getSelection().modify(shiftKey ? "extend" : "move", ...go);
    if (key === "Backspace") return document.execCommand("delete");
    if (key === "Delete") return document.execCommand("forwardDelete");
    if (key === "Tab") {
      const within = [...document.querySelectorAll("dialog[open]")].at(-1) ?? document;
      const all = [...within.querySelectorAll("a[href], button, input, select, textarea, summary, [tabindex], [contenteditable=true]")];
      const stops = all.filter((other) => other === one || (!other.disabled && other.tabIndex >= 0 && other.getClientRects().length > 0));
      return stops[stops.indexOf(one) + (shiftKey ? -1 : 1)]?.focus();
    }
    if (key === "Escape") {
      const dialog = [...document.querySelectorAll("dialog:modal")].at(-1);
      if (dialog?.dispatchEvent(new Event("cancel", { cancelable: true }))) dialog.close();
      return;
    }
    if (one.matches("button, summary, a[href]") && ["Enter", " "].includes(key)) return one.click();
    if (key === "Enter") {
      if (one.matches("input")) return one.form?.requestSubmit();
      return document.execCommand("insertText", false, "\n");
    }
    if (key.length === 1) document.execCommand("insertText", false, key);
  };
  const press = async (key, keyCode) => {
    let goesOn = send("keydown", key, keyCode);
    const { ctrlKey, metaKey } = modifiers();
    if (goesOn && !ctrlKey && !metaKey && (key.length === 1 || key === "Enter")) {
      const charCode = key === "Enter" ? 13 : key.codePointAt(0);
      goesOn = send("keypress", key, charCode, { charCode });
    }
    if (goesOn) usual(key);
    send("keyup", key, keyCode);
    // Editors look at what has changed only after that.
    await rest();
  };
  const keys = async (text) => {
    let written = "";
    for (const sign of text) {
      if (sign === "\uE000") {
        for (const key of own.held) (own.held.delete(key), send("keyup", key, 0));
        continue;
      }
      // The number of a full stop would be that of Delete.
      const [key, code] = NAMES[sign] ?? [sign, /[a-z0-9]/i.test(sign) ? sign.toUpperCase().charCodeAt(0) : 0];
      if (MODIFIERS.includes(key)) (own.held.add(key), send("keydown", key, code));
      else await press(key, code);
      // What else is typed would be lost.
      if (key.length > 1 || own.held.size > 0) written = "";
      else if (focused() !== document.body || !written) written += key;
      else throw new Error(`the focus was lost after "${written}", ${document.hasFocus() ? "in" : "outside of"} the window`);
    }
  };

  const mouse = (type, target, more = {}) => {
    const Kind = type.startsWith("pointer") ? PointerEvent : MouseEvent;
    const place = { clientX: own.x, clientY: own.y, screenX: own.x, screenY: own.y };
    const pointer = Kind === PointerEvent ? { pointerId: 1, pointerType: "mouse", isPrimary: true } : {};
    const buttons = own.down ? 1 : 0;
    const init = { bubbles: true, cancelable: true, composed: true, view: window, detail: 1, button: 0, buttons, ...place, ...pointer, ...modifiers(), ...more };
    return target.dispatchEvent(new Kind(type, init));
  };
  const under = () => own.captured ?? document.elementFromPoint(own.x, own.y) ?? document.documentElement;
  const move = (x, y) => {
    const before = under();
    Object.assign(own, { x, y });
    const now = under();
    if (now !== before) {
      mouse("pointerout", before, { relatedTarget: now });
      mouse("mouseout", before, { relatedTarget: now });
      mouse("pointerover", now, { relatedTarget: before });
      mouse("mouseover", now, { relatedTarget: before });
    }
    mouse("pointermove", now);
    mouse("mousemove", now);
  };
  const down = () => {
    const target = under();
    own.down = target;
    mouse("pointerdown", target);
    if (!mouse("mousedown", target)) return;
    // By itself, a Mac does not put the focus on a button that is clicked.
    const next = target.closest(`input, select, textarea, [tabindex], [contenteditable=true], summary${isMac ? "" : ", button, a[href]"}`);
    if (next) next.focus({ preventScroll: true });
    else if (focused() !== document.body) focused().blur();
    if (!target.closest("[contenteditable=true]")) return;
    const caret = document.caretRangeFromPoint(own.x, own.y);
    if (caret) getSelection().setBaseAndExtent(caret.startContainer, caret.startOffset, caret.startContainer, caret.startOffset);
  };
  /** The click goes to what is under the pointer, which should be the one that is meant, if there is one. */
  const up = (meant) => {
    const target = under();
    const began = own.down;
    own.down = null;
    mouse("pointerup", target);
    mouse("mouseup", target);
    own.captured = null;
    let both = target;
    while (both && !both.contains(began)) both = both.parentElement;
    // Some things already happen when the button goes down, and what was meant is gone then.
    if (meant?.isConnected && !meant.contains(both) && !both?.closest("label")?.contains(meant)) throw new Error(`the click went to ${both?.outerHTML.slice(0, 200)}`);
    if (both) mouse("click", both);
  };

  if (action === "keys") return keys(input[0]);
  if (action === "type") {
    const one = at(input[0]);
    if (focused() !== one) {
      one.scrollIntoView({ block: "nearest" });
      one.focus();
      if (isField(one) && one.type !== "number") one.setSelectionRange(one.value.length, one.value.length);
    }
    for (const sign of input[1]) {
      // The page may have drawn the field anew.
      if (!one.isConnected && focused() === document.body) document.evaluate(input[0], document, null, 9, null).singleNodeValue?.focus();
      await keys(sign);
    }
    if (isField(one) && !/[\uE000-\uF8FF]/.test(input[1]) && !focused().value?.includes(input[1]))
      throw new Error(`"${focused().outerHTML.slice(0, 200)}" has got "${focused().value}": ${input[0]}`);
    return;
  }
  if (action === "click") {
    const one = at(input[0]);
    if (one.matches("option")) {
      const list = one.closest("select");
      list.focus();
      list.value = one.value;
      for (const type of ["input", "change"]) list.dispatchEvent(new Event(type, { bubbles: true }));
      return;
    }
    const { innerWidth: width, innerHeight: height } = window;
    const middle = () => {
      const { left, right, top, bottom } = one.getClientRects()[0] ?? one.getBoundingClientRect();
      return [(Math.max(left, 0) + Math.min(right, width)) / 2, (Math.max(top, 0) + Math.min(bottom, height)) / 2];
    };
    const isHit = () => {
      const top = document.elementFromPoint(...middle());
      return one.contains(top) || Boolean(top?.closest("label")?.contains(one));
    };
    if (!isHit()) one.scrollIntoView({ block: "nearest", inline: "nearest" });
    // Something may be moving away at this moment.
    for (let tries = 0; !isHit(); tries++) {
      if (tries > 40) throw new Error(`something else lies above: ${input[0]}`);
      await rest(50);
    }
    move(...middle());
    if (one.disabled) throw new Error(`disabled: ${input[0]}`);
    down();
    up(one);
    return rest();
  }
  if (action === "down") return (move(...input), down(), rest());
  if (action === "move") {
    const [from, to, steps] = [[own.x, own.y], input, 8];
    for (let step = 1; step <= steps; step++) {
      move(...to.map((end, axis) => from[axis] + ((end - from[axis]) * step) / steps));
      await rest(25);
    }
    return;
  }
  if (action === "up") return (up(), rest());
  throw new Error(`unknown: ${action}`);
}
