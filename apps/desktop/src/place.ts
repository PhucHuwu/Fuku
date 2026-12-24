// Where the user was in each project, and what they had not finished.
import type { Message, Overview } from "./api";
import { load, save } from "./kept";
import type { Draft, Waiting } from "./screens/Chat";
import { loadSettings } from "./settings";

/** Stands for a conversation that has no id yet. */
export const NEW = "new";

export type Place = {
  /** Nothing for a new conversation. */
  chat: string | null;
  /** The document on the right. */
  document: string | null;
  /** What was typed and not sent, by conversation. */
  drafts: Record<string, Draft>;
  /** Conversations with an answer that the user has not seen. */
  unread: string[];
};

const NOWHERE: Place = { chat: null, document: null, drafts: {}, unread: [] };
const nameOf = (folder: string) => `project ${folder}`;

/** A skill alone is quickly chosen again. */
export const isDraft = (draft: Draft | undefined) => Boolean(draft && (draft.text.trim() || draft.quote || draft.files.length > 0));

/** The place in a project, as far as what belongs to it is still there. */
export function loadPlace(folder: string, { conversations, documents }: Overview): Place {
  const { chat, document, drafts, unread } = { ...NOWHERE, ...load<Partial<Place>>(nameOf(folder), {}) };
  const known = new Set(conversations.map(({ id }) => id));
  const settings = loadSettings();
  return {
    chat: settings.resume && chat && known.has(chat) ? chat : null,
    document: settings.resume && document && documents.includes(document) ? document : null,
    drafts: settings.drafts ? Object.fromEntries(Object.entries(drafts).filter(([id]) => id === NEW || known.has(id))) : {},
    unread: unread.filter((id) => known.has(id)),
  };
}

/** Remembers an answer in a project that is not open. */
export function keepUnread(folder: string, id: string) {
  const place = { ...NOWHERE, ...load<Partial<Place>>(nameOf(folder), {}) };
  save(nameOf(folder), { ...place, unread: [...new Set([...place.unread, id])] });
}

/** A message that is to be sent later becomes a draft again. After a new start, nothing is sent that the user does not see. */
const withMessage = (draft: Draft | undefined, { text, files, quote, skill }: Message): Draft => ({
  text: [text, draft?.text ?? ""].filter((one) => one.trim()).join("\n\n"),
  files: [...new Set([...files, ...(draft?.files ?? [])])],
  quote: draft?.quote ?? quote,
  skill: draft?.skill ?? skill,
});

export function savePlace(folder: string, place: Place, waiting: Waiting[]) {
  const drafts = { ...place.drafts };
  for (const { id, message } of waiting.toReversed()) drafts[id] = withMessage(drafts[id], message);
  const kept = loadSettings().drafts ? Object.entries(drafts).filter(([, draft]) => isDraft(draft)) : [];
  save(nameOf(folder), { ...place, drafts: Object.fromEntries(kept) });
}

const typedName = (folder: string) => `typed ${folder}`;
const MOST_TYPED = 50;
/** Longer texts would soon fill what the web view has room for. */
const LONGEST_TYPED = 10_000;

/** What the user has written in a project, newest first. */
export const loadTyped = (folder: string) => load<string[]>(typedName(folder), []);

/** Keeps a text so that it can be called back. A slash only begins to choose a skill or a prompt. */
export function keepTyped(folder: string, text: string) {
  const words = text.trim();
  if (!words || words.startsWith("/") || words.length > LONGEST_TYPED) return;
  save(typedName(folder), [words, ...loadTyped(folder).filter((one) => one !== words)].slice(0, MOST_TYPED));
}

export function forgetPlace(folder: string) {
  localStorage.removeItem(nameOf(folder));
  localStorage.removeItem(typedName(folder));
}

/** How the window is divided. */
export type Layout = {
  /** What the preview gets, in percent. */
  width: number;
  /** Without the sidebar. */
  wide: boolean;
};

const LAYOUT = "layout";
export const HALF = 50;

export function loadLayout(): Layout {
  const { width, wide } = load<Partial<Layout>>(LAYOUT, {});
  return { width: withinStage(typeof width === "number" ? width : HALF), wide: wide === true };
}

export const saveLayout = (layout: Layout) => save(LAYOUT, layout);

/** Both sides need room. */
export const withinStage = (width: number) => Math.min(75, Math.max(25, width));
