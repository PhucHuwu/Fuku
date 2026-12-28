// How the app looks and behaves on this computer.
import { t } from "./i18n";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow, UserAttentionType } from "@tauri-apps/api/window";
import { save as askFile } from "@tauri-apps/plugin-dialog";
import { api, type Access, type Place } from "./api";
import { load, save } from "./kept";
import { lastWords, type Price } from "./logic";
import { readLook, stylesOf, USUAL_LOOK, within, type Look } from "./look";

/** What a shortcut does. */
export type Act = "search" | "find" | "new" | "create" | "sidebar" | "settings" | "preview" | "expand";

/** What is played when the agent is done. */
export const TUNES = { notes: t("Hai nốt"), bell: t("Chuông"), steps: t("Ba nốt"), knock: t("Gõ nhẹ") };
export type Tune = keyof typeof TUNES;
export const VOLUME: [number, number, number] = [10, 100, 10];

export type Settings = Look & {
  theme: "system" | "light" | "dark";
  zoom: number;
  /** Goes on with the last project when Fuku starts. */
  reopen: boolean;
  /** Goes on with the last conversation and document of a project. */
  resume: boolean;
  /** Keeps what was typed and not sent or saved. */
  drafts: boolean;
  /** Shows a notification of the system when the agent is done. */
  toast: boolean;
  /** Lets the icon in the taskbar blink when the agent is done. */
  notify: boolean;
  /** Plays a sound when the agent is done. */
  sound: boolean;
  /** How loud, in percent. */
  volume: number;
  tune: Tune;
  /** Asks GitHub at the start and every few hours whether there is a newer version of Fuku. */
  updates: boolean;
  /** Whether Enter sends a message. Otherwise it takes Ctrl as well. */
  enter: boolean;
  /** Opens a document as soon as the agent writes in it. */
  follow: boolean;
  /** Marks what the agent has just changed in a document. */
  showEdits: boolean;
  /** Shows each step of the agent without a click. */
  steps: boolean;
  /** Writes the documents of new projects in LaTeX. */
  professional: boolean;
  /** How far the AI may go in new projects. */
  access: Access;
  /** Shows in the preview where each point comes from. */
  showSources: boolean;
  /** Exports documents with their sources. Until 0.1.2 this was called `sources` and on without being asked for. */
  withSources: boolean;
  /** Opens a document after it was exported. */
  openAfter: boolean;
  /** Where exported files go at first. Empty for the last folder. */
  exports: string;
  /** What exported files are called, see `exportName`. */
  exportName: string;
  /** Underlines words that the system does not know. */
  spelling: boolean;
  /** Says under each answer what it has taken. */
  spent: boolean;
  /** Offers what usually comes after a document. */
  next: boolean;
  /** Lets a new message stop the answer that is being written, instead of waiting. */
  interrupt: boolean;
  /** Attaches a long text as a file when it is pasted. */
  longAsFile: boolean;
  /** Tokens a day after which Fuku warns. 0 for never. */
  budget: number;
  /** In dollars for a million tokens, by model. The user knows what they pay. */
  prices: Record<string, Price>;
  /** Models that the user does not want to see, by the place of their connection. */
  hidden: Record<string, string[]>;
  /** Shows the page for developers. What follows only counts together with it. */
  developer: boolean;
  /** Also writes each small step into the log. */
  logDetail: boolean;
  /** Keeps the files of documents that do not compile. */
  keepLatex: boolean;
  /** Offers the Markdown or LaTeX of a document. */
  showCode: boolean;
  /** Draws a line around every part of the page. */
  outlines: boolean;
  keys: Record<Act, string>;
};

const NAME = "settings";
export const USUAL: Settings = {
  ...USUAL_LOOK,
  theme: "system",
  zoom: 1,
  reopen: true,
  resume: true,
  drafts: true,
  toast: true,
  notify: true,
  sound: false,
  volume: 70,
  tune: "notes",
  updates: true,
  enter: true,
  follow: true,
  showEdits: true,
  steps: false,
  professional: false,
  access: "auto",
  showSources: true,
  withSources: false,
  openAfter: false,
  exports: "",
  exportName: "{name}",
  spelling: false,
  spent: true,
  next: true,
  interrupt: false,
  longAsFile: true,
  budget: 0,
  prices: {},
  hidden: {},
  developer: false,
  logDetail: true,
  keepLatex: false,
  showCode: true,
  outlines: false,
  keys: { search: "ctrl+k", find: "ctrl+f", new: "ctrl+n", create: "ctrl+shift+n", sidebar: "ctrl+b", settings: "ctrl+,", preview: "ctrl+j", expand: "ctrl+shift+j" },
};

export function loadSettings(): Settings {
  return readSettings(load<unknown>(NAME, {}));
}

const PROFESSIONAL = "professional";

/** For each project where the user has chosen, whether its documents are written in LaTeX. */
function choices(): Record<string, boolean> {
  const kept = load<Record<string, boolean> | string[]>(PROFESSIONAL, {});
  // It used to be a list of those that are.
  return Array.isArray(kept) ? Object.fromEntries(kept.map((folder) => [folder, true])) : kept;
}

export const isProfessional = (folder: string) => choices()[folder] ?? loadSettings().professional;

export function setProfessional(folder: string, on: boolean) {
  save(PROFESSIONAL, { ...choices(), [folder]: on });
}

/** Tells that something else than the page with the settings has changed them. */
export const CHANGED = "settings-changed";

export function changeSettings(next: Partial<Settings>) {
  applySettings({ ...loadSettings(), ...next });
  dispatchEvent(new Event(CHANGED));
}

export function applySettings(settings: Settings) {
  save(NAME, settings);
  const theme = settings.theme === "system" ? null : settings.theme;
  const page = document.documentElement;
  page.style.colorScheme = theme ?? "";
  for (const [name, value] of Object.entries(stylesOf(settings))) page.style.setProperty(name, value);
  const { bubble, side, night, still } = settings;
  Object.assign(page.dataset, { bubble, side });
  page.classList.toggle("night", night);
  page.classList.toggle("still", still);
  page.classList.toggle("outlines", settings.developer && settings.outlines);
  api.setDeveloper(settings.developer && settings.logDetail, settings.developer && settings.keepLatex).catch(() => undefined);
  // The title bar belongs to the system. The app works without these two.
  getCurrentWindow().setTheme(theme).catch(console.warn);
  getCurrentWebview().setZoom(settings.zoom).catch(console.warn);
}

const ACCESS: Access[] = ["propose", "ask", "auto", "full"];

/** The settings that were kept, without anything that Fuku does not know or that has another type. */
export function readSettings(kept: unknown): Settings {
  const given = (kept && typeof kept === "object" ? kept : {}) as Record<string, unknown>;
  const known = Object.entries(given).filter(([name, value]) => typeof value === typeof USUAL[name as keyof Settings]);
  // Until 0.1.2, the conversation was either broad or not.
  const room = given.broad === true ? { room: "broad" as const } : {};
  const { prices, hidden, keys, ...rest } = { ...USUAL, ...room, ...(Object.fromEntries(known) as Partial<Settings>) };
  const only = <T>(all: Record<string, T>, fits: (one: T) => boolean) => Object.fromEntries(Object.entries(all ?? {}).filter(([, one]) => fits(one)));
  return {
    ...rest,
    ...readLook({ ...rest }),
    volume: within(rest.volume, VOLUME),
    access: ACCESS.includes(rest.access) ? rest.access : USUAL.access,
    tune: rest.tune in TUNES ? rest.tune : USUAL.tune,
    prices: only(prices, (one) => [one?.input, one?.cached, one?.output].every((part) => typeof part === "number" && part >= 0)),
    hidden: only(hidden, (one) => Array.isArray(one) && one.every((id) => typeof id === "string")),
    keys: { ...USUAL.keys, ...only(keys, (one) => typeof one === "string" && one.length > 0) },
  };
}

/** The notes of each tune: how high, when, and how long they sound. */
const NOTES: Record<Tune, [pitch: number, at: number, long: number][]> = {
  notes: [
    [660, 0, 0.35],
    [880, 0.16, 0.45],
  ],
  // A bell has tones that do not fit into a scale.
  bell: [
    [740, 0, 1.6],
    [1480, 0, 1],
    [2220, 0, 0.5],
  ],
  steps: [
    [523, 0, 0.3],
    [659, 0.13, 0.3],
    [784, 0.26, 0.6],
  ],
  knock: [
    [330, 0, 0.12],
    [330, 0.17, 0.12],
  ],
};

/** Plays the tune of the user, as loud as they want it. */
export function ring({ volume, tune }: Pick<Settings, "volume" | "tune"> = loadSettings()) {
  const context = new AudioContext();
  const loudness = context.createGain();
  // Ears hear steps of the same share as even. The notes together never go beyond what can be played.
  loudness.gain.value = (volume / 100) ** 2;
  loudness.connect(context.destination);
  const notes = NOTES[tune];
  const together = tune === "bell" ? notes.length : 1.1;
  for (const [pitch, wait, long] of notes) {
    const at = context.currentTime + 0.02 + wait;
    const [note, shape] = [context.createOscillator(), context.createGain()];
    // Its overtones make it carry further than a plain tone.
    note.type = "triangle";
    note.frequency.value = pitch;
    shape.gain.setValueAtTime(0, at);
    shape.gain.linearRampToValueAtTime(1 / together, at + 0.008);
    shape.gain.exponentialRampToValueAtTime(0.001, at + long);
    note.connect(shape).connect(loudness);
    note.start(at);
    note.stop(at + long);
  }
  const end = Math.max(...notes.map(([, wait, long]) => wait + long));
  setTimeout(() => void context.close(), (end + 0.3) * 1000);
}

/** The agent is done with a conversation. The user may be somewhere else. */
export async function callUser(place: Place) {
  const { toast, notify, sound } = loadSettings();
  if (sound) ring();
  if (document.hasFocus()) return;
  if (notify) getCurrentWindow().requestUserAttention(UserAttentionType.Informational).catch(console.warn);
  if (!toast) return;
  const { conversation } = await api.conversation(place.folder, place.conversation);
  const words = lastWords(conversation.entries);
  if (words) await api.notify(conversation.title, words, place);
}

/** Asks where to save a file, beginning in the folder that the user has chosen for that. */
export function askWhere(name: string, kind: string): Promise<string | null> {
  const { exports } = loadSettings();
  const line = exports.includes("\\") ? "\\" : "/";
  return askFile({ defaultPath: exports ? exports.replace(/[\\/]$/, "") + line + name : name, filters: [{ name: kind, extensions: [name.split(".").at(-1)!] }] });
}
