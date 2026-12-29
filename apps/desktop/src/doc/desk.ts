// Somebody who works on a document, for the tests: they put the caret somewhere, press keys and choose commands.
import type { Node, Slice } from "prosemirror-model";
import { NodeSelection, TextSelection, type Command, type Transaction } from "prosemirror-state";
import { CellSelection } from "prosemirror-tables";
import { isMac } from "../system";
import type { Kind } from "./commands";
import { begin, written, type Work } from "./editing";
import { pasted } from "./paste";

/** A window that is not there. Keys ask it where a text ends. */
const view = (work: Work) => ({
  state: work.state,
  dispatch: (tr: Transaction) => void (work.state = work.state.apply(tr)),
  endOfTextblock: (way: string) => {
    const { $from, $to } = work.state.selection;
    return /backward|left/.test(way) ? $from.parentOffset === 0 : /forward|right/.test(way) ? $to.parentOffset === $to.parent.content.size : true;
  },
  composing: false,
});

const NAMES: Record<string, [string, string]> = { Enter: ["Enter", "Enter"], Backspace: ["Backspace", "Backspace"], Delete: ["Delete", "Delete"], Tab: ["Tab", "Tab"] };

/** A document in which somebody works. The caret stands at `‸` in what is shown. */
export class Desk {
  work: Work;
  constructor(
    text: string,
    readonly kind: Kind = "word",
  ) {
    this.work = begin(text, kind);
  }
  get doc(): Node {
    return this.work.state.doc;
  }
  /** Puts the caret behind some words, or before them. */
  at(words: string, isBefore = false): this {
    let found = -1;
    this.doc.descendants((node, at) => {
      if (found >= 0 || !node.isTextblock) return;
      const index = node.textBetween(0, node.content.size, "", "\uFFFC").indexOf(words);
      if (index >= 0) found = at + 1 + index + (isBefore ? 0 : words.length);
    });
    if (found < 0) throw new Error(`${words} is not there`);
    return this.go(found, found);
  }
  before = (words: string) => this.at(words, true);
  go(from: number, to: number): this {
    this.work.state = this.work.state.apply(this.work.state.tr.setSelection(TextSelection.create(this.doc, from, to)).setMeta("asked", true));
    return this;
  }
  /** Marks from the beginning of some words to the end of others. */
  mark(first: string, last = first): this {
    const from = this.before(first).work.state.selection.from;
    return this.go(from, this.at(last).work.state.selection.from);
  }
  cells(first: string, last: string): this {
    const cell = (words: string) => this.at(words).work.state.selection.$from.before();
    const [from, to] = [cell(first), cell(last)];
    this.work.state = this.work.state.apply(this.work.state.tr.setSelection(CellSelection.create(this.doc, from, to)));
    return this;
  }
  do(...commands: Command[]): this {
    for (const command of commands) if (!command(this.work.state, view(this.work).dispatch, view(this.work) as never)) throw new Error("This is not possible");
    return this;
  }
  can(command: Command): boolean {
    return command(this.work.state);
  }
  /** Pastes something as the window does. */
  paste(slice: Slice, isOwn = true): this {
    const { state } = this.work;
    const fitted = pasted(slice, state, this.kind, isOwn);
    for (const plugin of state.plugins) if (plugin.props.handlePaste?.call(plugin, view(this.work) as never, {} as never, fitted, false)) return this;
    const { content, openStart, openEnd } = fitted;
    const isPart = openStart === 0 && openEnd === 0 && content.childCount === 1;
    view(this.work).dispatch(isPart ? state.tr.replaceSelectionWith(content.firstChild!, false) : state.tr.replaceSelection(fitted));
    return this;
  }
  /** Types words, or presses keys such as `<Enter>`. */
  type(...all: string[]): this {
    for (const one of all.flatMap((text) => text.split(/(<[\w-]+>)/)).filter(Boolean)) {
      const name = /^<([\w-]+)>$/.exec(one)?.[1];
      if (name) this.press(name);
      else for (const letter of one) this.letter(letter);
    }
    return this;
  }
  letter(letter: string) {
    const { state } = this.work;
    const { from, to } = state.selection;
    for (const plugin of state.plugins) if (plugin.props.handleTextInput?.call(plugin, view(this.work) as never, from, to, letter, () => state.tr)) return;
    view(this.work).dispatch(state.tr.insertText(letter));
  }
  press(name: string) {
    const parts = name.split("-");
    const key = parts.at(-1)!;
    const [shown] = NAMES[key] ?? [key];
    const event = { key: shown, keyCode: 0, shiftKey: parts.includes("Shift"), altKey: parts.includes("Alt"), ctrlKey: parts.includes("Ctrl") && !isMac, metaKey: parts.includes("Ctrl") && isMac };
    for (const plugin of this.work.state.plugins) if (plugin.props.handleKeyDown?.call(plugin, view(this.work) as never, event as never)) return;
    // What the browser does by itself.
    const { state } = this.work;
    const { $from, empty } = state.selection;
    if (!empty || !["Backspace", "Delete"].includes(key)) return;
    const isBack = key === "Backspace";
    if (isBack ? $from.parentOffset === 0 : $from.parentOffset === $from.parent.content.size) return;
    view(this.work).dispatch(state.tr.delete($from.pos - (isBack ? 1 : 0), $from.pos + (isBack ? 0 : 1)));
  }
  get text(): string {
    return written(this.doc, this.work.paper, this.kind);
  }
  /** The text with the caret in it, or with a frame around what is selected. */
  get shown(): string {
    const { selection, tr } = this.work.state;
    if (selection instanceof NodeSelection) return `[${selection.node.type.name}] ${this.text}`;
    if (selection instanceof CellSelection) return `[cells] ${this.text}`;
    if (!(selection instanceof TextSelection)) return `[${selection.constructor.name}] ${this.text}`;
    return written(tr.insertText("‸", selection.from).doc, this.work.paper, this.kind).trimEnd();
  }
}

export const desk = (text: string, kind?: Kind) => new Desk(text, kind);
