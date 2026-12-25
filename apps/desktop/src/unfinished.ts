// What the user has not finished with a document: changes that are not saved, and answers that are not sent.
import { load, save } from "./kept";
import { loadSettings } from "./settings";

export const placeOf = (folder: string, name: string) => `${folder}\n${name}`;

/** Things by the place of their document. They survive closing the preview, and Fuku too when they are worth it. */
function unfinished<T>(name: string, worth: (one: T) => boolean) {
  const all = new Map(Object.entries(load<Record<string, T>>(name, {})));
  let writing: ReturnType<typeof setTimeout> | undefined;
  return {
    of: (place: string) => all.get(place),
    /** Nothing when it is finished. */
    keep: (place: string, one: T | null) => {
      if (one) all.set(place, one);
      else all.delete(place);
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
  if (unseen.delete(from) && to !== null) unseen.add(to);
}
