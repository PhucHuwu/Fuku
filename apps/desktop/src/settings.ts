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
