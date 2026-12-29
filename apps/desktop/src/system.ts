// What differs between a Mac and other computers in the user interface.

export const isMac = /^Mac/.test(globalThis.navigator?.platform ?? "");

type Held = Pick<KeyboardEvent, "ctrlKey" | "metaKey">;

/** Whether the key for shortcuts is held. On a Mac that is Command, as Control moves the caret there. */
export const isHeld = ({ ctrlKey, metaKey }: Held, mac = isMac) => metaKey || (ctrlKey && !mac);

const SIGNS: Record<string, string> = { Ctrl: "⌘", Alt: "⌥", Shift: "⇧" };

/** Names keys the way they are printed on the keyboard. */
export const keyed = (text: string, mac = isMac) => (mac ? text.replace(/\b(?:Ctrl|Alt|Shift)\b/g, (key) => SIGNS[key]!) : text);

/** Puts the focus on a button that is clicked, as everywhere else. Safari takes the focus away instead, and then a button
 * that waits for a second click would be gone before that arrives. */
export function focusClicked(event: MouseEvent) {
  const clicked = event.target instanceof Element ? event.target.closest<HTMLElement>("button, summary, a[href], input:is([type=checkbox], [type=radio])") : null;
  // Some keep the focus where it is, such as the buttons above a document that is being changed.
  if (event.button !== 0 || event.defaultPrevented || !clicked) return;
  event.preventDefault();
  clicked.focus({ preventScroll: true, focusVisible: false } as FocusOptions);
}
