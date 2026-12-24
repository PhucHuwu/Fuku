// How the app looks and behaves on this computer.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow, UserAttentionType } from "@tauri-apps/api/window";
import { save } from "@tauri-apps/plugin-dialog";
import type { Price } from "./logic";

/** What a shortcut does. */
export type Act = "search" | "new" | "sidebar" | "settings" | "preview";

export type Settings = {
  theme: "system" | "light" | "dark";
  zoom: number;
  /** Goes on with the last project when Fuku starts. */
  reopen: boolean;
  /** Lets the icon in the taskbar blink when the agent is done. */
  notify: boolean;
  /** Plays a sound when the agent is done. */
  sound: boolean;
  /** Whether Enter sends a message. Otherwise it takes Ctrl as well. */
  enter: boolean;
  /** Opens a document as soon as the agent writes in it. */
  follow: boolean;
  /** Shows each step of the agent without a click. */
  steps: boolean;
  /** Writes the documents of new projects in LaTeX. */
  professional: boolean;
  /** Exports documents with their sources. */
  sources: boolean;
  /** Opens a document after it was exported. */
  openAfter: boolean;
  /** Where exported files go at first. Empty for the last folder. */
  exports: string;
  /** What exported files are called, see `exportName`. */
  exportName: string;
  accent: "blue" | "violet" | "green" | "orange" | "pink";
  /** Without movement, whatever the system says. */
  still: boolean;
  /** Gives the conversation more room. */
  broad: boolean;
  /** Underlines words that the system does not know. */
  spelling: boolean;
  /** Says under each answer what it has taken. */
  spent: boolean;
  /** Lets a new message stop the answer that is being written, instead of waiting. */
  interrupt: boolean;
  /** Tokens a day after which Fuku warns. 0 for never. */
  budget: number;
  /** In dollars for a million tokens, by model. The user knows what they pay. */
  prices: Record<string, Price>;
  /** Models that the user does not want to see, by the place of their connection. */
  hidden: Record<string, string[]>;
  keys: Record<Act, string>;
};

const NAME = "settings";
export const USUAL: Settings = {
  theme: "system",
  zoom: 1,
  reopen: true,
  notify: true,
  sound: false,
  enter: true,
  follow: true,
  steps: false,
  professional: false,
  sources: true,
  openAfter: false,
  exports: "",
  exportName: "{name}",
  accent: "blue",
  still: false,
  broad: false,
  spelling: false,
  spent: true,
  interrupt: false,
  budget: 0,
  prices: {},
  hidden: {},
  keys: { search: "ctrl+k", new: "ctrl+n", sidebar: "ctrl+b", settings: "ctrl+,", preview: "ctrl+j" },
};

function load<T>(name: string, usual: T): T {
  try {
    return (JSON.parse(localStorage.getItem(name) ?? "null") as T | null) ?? usual;
  } catch {
    return usual;
  }
}

export function loadSettings(): Settings {
  const kept = load<Partial<Settings>>(NAME, {});
  return { ...USUAL, ...kept, keys: { ...USUAL.keys, ...kept.keys } };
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
  localStorage.setItem(PROFESSIONAL, JSON.stringify({ ...choices(), [folder]: on }));
}

const REQUESTS = "requests";

/** Messages that the user wants to send again, newest first. */
export const loadRequests = () => load<string[]>(REQUESTS, []);

export function saveRequests(requests: string[]) {
  localStorage.setItem(REQUESTS, JSON.stringify(requests));
}

export const keepRequest = (text: string) => saveRequests([text.trim(), ...loadRequests().filter((one) => one !== text.trim())]);
export const forgetRequest = (text: string) => saveRequests(loadRequests().filter((one) => one !== text));

export function applySettings(settings: Settings) {
  localStorage.setItem(NAME, JSON.stringify(settings));
  const theme = settings.theme === "system" ? null : settings.theme;
  const page = document.documentElement;
  page.style.colorScheme = theme ?? "";
  page.dataset.accent = settings.accent;
  page.classList.toggle("still", settings.still);
  page.classList.toggle("broad", settings.broad);
  // The title bar belongs to the system. The app works without these two.
  getCurrentWindow().setTheme(theme).catch(console.warn);
  getCurrentWebview().setZoom(settings.zoom).catch(console.warn);
}

/** The settings of a file, without anything that Fuku does not know or that has another type. */
export function readSettings(kept: unknown): Settings {
  const given = Object.entries(kept && typeof kept === "object" ? kept : {});
  const known = given.filter(([name, value]) => typeof value === typeof USUAL[name as keyof Settings]);
  const { prices, hidden, keys, ...rest } = { ...USUAL, ...(Object.fromEntries(known) as Partial<Settings>) };
  const only = <T>(all: Record<string, T>, fits: (one: T) => boolean) => Object.fromEntries(Object.entries(all ?? {}).filter(([, one]) => fits(one)));
  return {
    ...rest,
    prices: only(prices, (one) => [one?.input, one?.cached, one?.output].every((part) => typeof part === "number" && part >= 0)),
    hidden: only(hidden, (one) => Array.isArray(one) && one.every((id) => typeof id === "string")),
    keys: { ...USUAL.keys, ...only(keys, (one) => typeof one === "string" && one.length > 0) },
  };
}

/** Two short notes. */
export function ring() {
  const context = new AudioContext();
  [660, 880].forEach((pitch, index) => {
    const at = context.currentTime + index * 0.16;
    const [note, volume] = [context.createOscillator(), context.createGain()];
    note.frequency.value = pitch;
    volume.gain.setValueAtTime(0.12, at);
    volume.gain.exponentialRampToValueAtTime(0.001, at + 0.3);
    note.connect(volume).connect(context.destination);
    note.start(at);
    note.stop(at + 0.3);
    if (index === 1) note.onended = () => void context.close();
  });
}

/** The agent is done. The user may be somewhere else. */
export function callUser() {
  const { notify, sound } = loadSettings();
  if (sound) ring();
  if (notify && !document.hasFocus()) getCurrentWindow().requestUserAttention(UserAttentionType.Informational).catch(console.warn);
}

/** Asks where to save a file, beginning in the folder that the user has chosen for that. */
export function askWhere(name: string, kind: string): Promise<string | null> {
  const { exports } = loadSettings();
  const line = exports.includes("\\") ? "\\" : "/";
  return save({ defaultPath: exports ? exports.replace(/[\\/]$/, "") + line + name : name, filters: [{ name: kind, extensions: [name.split(".").at(-1)!] }] });
}
