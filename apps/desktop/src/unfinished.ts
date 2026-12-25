// What the user has not finished with a document: changes that are not saved, and answers that are not sent.
import { useSyncExternalStore } from "react";
import type { Section } from "./api";
import { load, save } from "./kept";
import { isChanged, type Row } from "./outline";
import { loadSettings } from "./settings";

export const placeOf = (folder: string, name: string) => `${folder}\n${name}`;

/** Things by the place of their document. They survive closing the preview, and Fuku too when they are worth it. */
function unfinished<T>(name: string, worth: (one: T) => boolean) {
  const all = new Map(Object.entries(load<Record<string, T>>(name, {})));
  let writing: ReturnType<typeof setTimeout> | undefined;
  const listeners = new Set<() => void>();
  let count = 0;
  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  };
  return {
    of: (place: string) => all.get(place),
    /** Draws a component again with each change. */
    useChanges: () => useSyncExternalStore(subscribe, () => count),
    /** Nothing when it is finished. */
    keep: (place: string, one: T | null) => {
      if (one) all.set(place, one);
      else all.delete(place);
      count++;
      for (const listener of listeners) listener();
      // Documents are long, and the user types fast.
      clearTimeout(writing);
      writing = setTimeout(() => {
        const kept = loadSettings().drafts ? [...all].filter(([, one]) => worth(one)) : [];
        save(name, Object.fromEntries(kept));
      }, 300);
    },
  };
}

export type Edit = { version: number; before: string; text: string };
const changed = ({ before, text }: Edit) => text !== before;
export const edits = unfinished<Edit>("edits", changed);
export const isEdited = (place: string) => Boolean(edits.of(place) && changed(edits.of(place)!));

/** By the words of what they answer. */
export type Answers = Record<string, string>;
export const answers = unfinished<Answers>("answers", (given) => Object.values(given).some((answer) => answer.trim()));

/** Who has given an answer, when that was not the user. By the same words. */
export const answerers = unfinished<Answers>("answerers", (given) => Object.keys(given).length > 0);

/** Keeps an answer to something open in a document. An empty one is none. */
export function giveAnswer(place: string, text: string, answer: string, by: string | null = null) {
  const change = (store: typeof answers, value: string | null) => {
    const { [text]: _, ...others } = store.of(place) ?? {};
    store.keep(place, value ? { ...others, [text]: value } : others);
  };
  change(answers, answer);
  change(answerers, answer.trim() ? by : null);
}

/** An outline that the user is changing, and what it was when the agent sent it. */
export type Plan = { sections: Section[]; rows: Row[] };
/** By conversation and entry, see `outlinePlace`. */
export const outlines = unfinished<Plan>("outlines", ({ sections, rows }) => isChanged(sections, rows));
export const outlinePlace = (folder: string, conversation: string, at: number) => placeOf(folder, `${conversation}\n${at}`);

/** Documents whose last changes come from the agent and have not been seen, by their place. Only since Fuku was started. */
export const unseen = new Set<string>();

/** A document has another name now, or none when it is gone. */
export function moveUnfinished(folder: string, name: string, next: string | null) {
  const [from, to] = [placeOf(folder, name), next === null ? null : placeOf(folder, next)];
  const move = <T>({ of, keep }: ReturnType<typeof unfinished<T>>) => {
    const one = of(from);
    if (!one) return;
    keep(from, null);
    if (to !== null) keep(to, one);
  };
  move(edits);
  move(answers);
  move(answerers);
  if (unseen.delete(from) && to !== null) unseen.add(to);
}
