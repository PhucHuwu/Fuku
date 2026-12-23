// How the app looks and behaves on this computer.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow, UserAttentionType } from "@tauri-apps/api/window";

export type Settings = { theme: "system" | "light" | "dark"; zoom: number; notify: boolean };

const NAME = "settings";
const USUAL: Settings = { theme: "system", zoom: 1, notify: true };

export function loadSettings(): Settings {
  try {
    return { ...USUAL, ...(JSON.parse(localStorage.getItem(NAME) ?? "{}") as Partial<Settings>) };
  } catch {
    return USUAL;
  }
}

const PROFESSIONAL = "professional";

/** Folders of the projects whose documents are written in LaTeX. */
function professionals(): string[] {
  try {
    return JSON.parse(localStorage.getItem(PROFESSIONAL) ?? "[]") as string[];
  } catch {
    return [];
  }
}

export const isProfessional = (folder: string) => professionals().includes(folder);

export function setProfessional(folder: string, on: boolean) {
  const others = professionals().filter((one) => one !== folder);
  localStorage.setItem(PROFESSIONAL, JSON.stringify(on ? [...others, folder] : others));
}

const REQUESTS = "requests";

/** Messages that the user wants to send again, newest first. */
export function loadRequests(): string[] {
  try {
    return JSON.parse(localStorage.getItem(REQUESTS) ?? "[]") as string[];
  } catch {
    return [];
  }
}

export function keepRequest(text: string) {
  const others = loadRequests().filter((one) => one !== text.trim());
  localStorage.setItem(REQUESTS, JSON.stringify([text.trim(), ...others]));
}

export function forgetRequest(text: string) {
  localStorage.setItem(REQUESTS, JSON.stringify(loadRequests().filter((one) => one !== text)));
}

export function applySettings(settings: Settings) {
  localStorage.setItem(NAME, JSON.stringify(settings));
  const theme = settings.theme === "system" ? null : settings.theme;
  document.documentElement.style.colorScheme = theme ?? "";
  // The title bar belongs to the system. The app works without these two.
  getCurrentWindow().setTheme(theme).catch(console.warn);
  getCurrentWebview().setZoom(settings.zoom).catch(console.warn);
}

/** The agent is done while the user is somewhere else: lets the icon in the taskbar blink. */
export function callUser() {
  if (loadSettings().notify && !document.hasFocus()) getCurrentWindow().requestUserAttention(UserAttentionType.Informational).catch(console.warn);
}
