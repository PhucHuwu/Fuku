// The text of a prompt while somebody writes it. What changes each time is a label in it, and not `{{name: one|other}}`.
import { baseKeymap } from "prosemirror-commands";
import { history, redo, undo } from "prosemirror-history";
import { keymap } from "prosemirror-keymap";
import { Fragment, Schema, Slice, type Node } from "prosemirror-model";
import { EditorState, NodeSelection, Plugin, TextSelection, type Command, type Transaction } from "prosemirror-state";
import { t } from "./i18n";
import { isDocument, partsOf, written, type Blank } from "./prompts";

const schema = new Schema({
  nodes: {
    doc: { content: "line+" },
    line: { content: "inline*", toDOM: () => ["p", 0], parseDOM: [{ tag: "p" }] },
    text: { group: "inline" },
    blank: {
      group: "inline",
      inline: true,
      atom: true,
      attrs: { name: {}, choices: {} },
      toDOM: ({ attrs: { name, choices } }) => ["span", { class: "blank" }, name, ...(choices.length > 0 ? [["small", t("{0} lựa chọn", choices.length)]] : [])],
    },
  },
});
const { line, blank: label } = schema.nodes;
const blankIn = (node: Node | null | undefined) => (node?.type === label ? (node!.attrs as Blank) : null);

const inline = (text: string) => partsOf(text).map((part) => (typeof part === "string" ? schema.text(part) : label!.create(part)));
const linesOf = (text: string) => Fragment.from(text.split(/\r?\n/).map((one) => line!.create(null, inline(one))));

/** The text with its labels in the form in which it is kept. */
export const textOf = ({ content }: { content: Fragment }) => content.textBetween(0, content.size, "\n", (node: Node) => written(blankIn(node)!));

/** Takes away a label beside the caret. Web views do not agree on what happens there. */
const remove =
  (side: "nodeBefore" | "nodeAfter"): Command =>
  ({ selection, tr }, dispatch) => {
    if (!(selection instanceof TextSelection) || !blankIn(selection.$cursor?.[side])) return false;
    const at = side === "nodeBefore" ? selection.from - 1 : selection.from;
    dispatch?.(tr.delete(at, at + 1).scrollIntoView());
    return true;
  };

const plugins = [
  history(),
  keymap({ "Mod-z": undo, "Mod-y": redo, "Shift-Mod-z": redo, Backspace: remove("nodeBefore"), Delete: remove("nodeAfter") }),
  keymap(baseKeymap),
  new Plugin({
    // Whoever knows the signs can still type them.
    appendTransaction: (changes, _, { doc, tr }) => {
      if (!changes.some(({ docChanged }) => docChanged)) return null;
      doc.descendants((node, at) => {
        if (!node.isText) return;
        const parts = inline(node.text!);
        if (parts.some(blankIn)) tr.replaceWith(tr.mapping.map(at), tr.mapping.map(at + node.nodeSize), parts);
      });
      return tr.docChanged ? tr : null;
    },
    props: {
      attributes: ({ doc }) => ({
        role: "textbox",
        "aria-multiline": "true",
        "aria-label": t("Nội dung"),
        ...(doc.content.size === 2 && { "data-hint": t("Ví dụ: Tóm tắt biên bản họp cho khách hàng") }),
      }),
      clipboardTextSerializer: textOf,
      handlePaste: ({ state, dispatch }, event) => {
        const text = event.clipboardData?.getData("text/plain");
        if (text) dispatch(state.tr.replaceSelection(new Slice(linesOf(text), 1, 1)).scrollIntoView());
        return Boolean(text);
      },
    },
  }),
];

export const begin = (text: string) => EditorState.create({ doc: schema.nodes.doc!.create(null, linesOf(text)), plugins });

export type Chosen = { at: number; blank: Blank };

/** The label that the user has clicked or has just put in. */
export function chosenIn({ selection }: EditorState): Chosen | null {
  const blank = selection instanceof NodeSelection && blankIn(selection.node);
  return blank ? { at: selection.from, blank } : null;
}

/** Labels that are called the same get the same words, so each new one has a name of its own. */
function freeName(doc: Node, name: string): string {
  const taken = new Set<string>();
  doc.descendants((node) => void taken.add(blankIn(node)?.name ?? ""));
  let free = name;
  for (let number = 2; taken.has(free); number++) free = `${name} ${number}`;
  return free;
}

/** Puts a label where the caret is, and chooses it. Marked words become its name. */
export function put({ doc, selection, tr }: EditorState, blank: Blank): Transaction {
  const { to } = selection;
  // The label that is chosen stays.
  const from = selection instanceof NodeSelection ? to : selection.from;
  const words = nameOf(doc.textBetween(from, to, " ")).trim();
  const name = isDocument(blank.name) ? blank.name : words || freeName(doc, blank.name);
  const $from = doc.resolve(from);
  const before = $from.parent.textBetween(0, $from.parentOffset, "", "\ufffc");
  if (before && !/[\s("“'‘[]$/.test(before)) tr.insertText(" ", from);
  const at = tr.mapping.map(from);
  tr.replaceWith(at, tr.mapping.map(to), label!.create({ ...blank, name }));
  return tr.setSelection(NodeSelection.create(tr.doc, at)).scrollIntoView();
}

/** Changes a label, which stays chosen. */
export function change({ tr }: EditorState, at: number, blank: Blank): Transaction {
  tr.setNodeMarkup(at, null, blank);
  return tr.setSelection(NodeSelection.create(tr.doc, at));
}

/** Back to the text behind a label, or to where it was. */
export function leave({ tr }: EditorState, at: number, gone: boolean): Transaction {
  if (gone) tr.delete(at, at + 1);
  return tr.setSelection(TextSelection.create(tr.doc, gone ? at : at + 1)).scrollIntoView();
}

/** Some signs have a meaning in the text of a prompt. */
export const nameOf = (typed: string) => typed.replace(/[{}:|\n]/g, " ");
export const choiceOf = (typed: string) => typed.replace(/[{}|]/g, " ");
