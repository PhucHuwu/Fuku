// Whether there is a newer version of Fuku.
import { api, type Release } from "./api";
import { load, save } from "./kept";
import { isNewer } from "./logic";

/** How long an answer of GitHub holds while the app is open. */
const HOLDS = 3 * 60 * 60 * 1000;

/** How much of the newer version is there, or what has become of it. Nothing before the user asks for it. */
export type Renewal = number | "ready" | "failed" | null;

/** The last answer of GitHub, the version that the user does not want to hear of, and the one that they have been told about. */
type Asked = { time: number; found: Release | null; skipped: string | null; told: string | null };
const ASKED = "release";
const NEVER: Asked = { time: 0, found: null, skipped: null, told: null };

export const lastAsked = (): Asked => ({ ...NEVER, ...load<Partial<Asked>>(ASKED, {}) });

export const skip = ({ version }: Release) => save(ASKED, { ...lastAsked(), skipped: version });

/** The user has seen the message about this version. */
export const tell = ({ version }: Release) => save(ASKED, { ...lastAsked(), told: version });

export const wasTold = ({ version }: Release) => lastAsked().told === version;

export async function askGitHub(): Promise<Release | null> {
  const found = await api.newerVersion();
  save(ASKED, { ...lastAsked(), time: Date.now(), found });
  return found;
}

/** The version to tell the user about, who has version `own`. GitHub is asked at the start, and then every few hours. */
export async function findNewer(own: string, starting: boolean): Promise<Release | null> {
  // The clock may have been wrong the last time.
  const isOld = Math.abs(Date.now() - lastAsked().time) > HOLDS;
  // Without an answer, the last one still counts.
  if (starting || isOld) await askGitHub().catch(console.warn);
  const { found, skipped } = lastAsked();
  return found && found.version !== skipped && isNewer(found.version, own) ? found : null;
}

const VERSION = "version";

/** Whether Fuku has a newer version since the last start. */
export function wasUpdated(own: string): boolean {
  const before = load<string | null>(VERSION, null);
  save(VERSION, own);
  return before !== null && isNewer(own, before);
}
