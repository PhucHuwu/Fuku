import { NodeSelection, TextSelection, type EditorState } from "prosemirror-state";
import { expect, test } from "vitest";
import { begin, change, chosenIn, leave, put, textOf } from "./prompting";
import { DOCUMENT, READY } from "./prompts";

const textIn = ({ doc }: EditorState) => textOf(doc);
/** Puts the caret behind some words, or marks them. */
function caret(state: EditorState, words: string, marked = false): EditorState {
  let at = -1;
  state.doc.descendants((node, start) => {
    if (node.isText && node.text!.includes(words)) at = start + node.text!.indexOf(words);
  });
  return state.apply(state.tr.setSelection(TextSelection.create(state.doc, marked ? at : at + words.length, at + words.length)));
}

test("a prompt has the same text again after it was open", () => {
  for (const text of ["", "Một dòng", "Hai\n\ndòng {{a}}{{b: 1|2}}\n", "{{}} {{: a|b}} {x}", ...READY.map(({ text }) => text)]) expect(textIn(begin(text))).toBe(text);
});

test("typed signs become a label", () => {
  const state = caret(begin("Về {{chủ đề}"), "{{chủ đề}");
  const typed = state.apply(state.tr.insertText("}"));
  expect(typed.doc.firstChild!.childCount).toBe(2);
  expect(typed.selection.from).toBe(typed.doc.content.size - 1);
  expect(textIn(typed)).toBe("Về {{chủ đề}}");
});

test("a new label takes marked words as its name, and is chosen", () => {
  let state = caret(begin("Quy định về thanh toán nằm ở đâu?"), "thanh toán", true);
  state = state.apply(put(state, { name: "tên ô", choices: [] }));
  expect(textIn(state)).toBe("Quy định về {{thanh toán}} nằm ở đâu?");
  const { at, blank } = chosenIn(state)!;
  state = state.apply(change(state, at, { ...blank, choices: ["a", "b"] }));
  expect(textIn(state)).toBe("Quy định về {{thanh toán: a|b}} nằm ở đâu?");
  expect(chosenIn(state)?.at).toBe(at);
  // The words go on behind it.
  state = state.apply(leave(state, at, false));
  expect(chosenIn(state)).toBeNull();
  expect(textIn(state.apply(state.tr.insertText("!")))).toBe("Quy định về {{thanh toán: a|b}}! nằm ở đâu?");
  state = state.apply(leave(state, at, true));
  expect(textIn(state)).toBe("Quy định về  nằm ở đâu?");
});

test("a new label does not replace the chosen one, and has a name of its own", () => {
  let state = caret(begin("So sánh"), "So sánh");
  for (const name of ["tên ô", "tên ô", DOCUMENT, DOCUMENT]) state = state.apply(put(state, { name, choices: [] }));
  expect(textIn(state)).toBe(`So sánh {{tên ô}} {{tên ô 2}} {{${DOCUMENT}}} {{${DOCUMENT}}}`);
  expect(state.selection).toBeInstanceOf(NodeSelection);
});
