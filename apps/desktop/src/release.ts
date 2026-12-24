// Whether there is a newer version of Fuku.
import { api, type Release } from "./api";
import { load, save } from "./kept";
import { isNewer } from "./logic";

const DAY = 24 * 60 * 60 * 1000;

/** The last answer of GitHub, and the version that the user does not want to hear of. */
type Asked = { time: number; found: Release | null; skipped: string | null };
const ASKED = "release";
const NEVER: Asked = { time: 0, found: null, skipped: null };

export const lastAsked = (): Asked => ({ ...NEVER, ...load<Partial<Asked>>(ASKED, {}) });

export const skip = ({ version }: Release) => save(ASKED, { ...lastAsked(), skipped: version });

export async function askGitHub(): Promise<Release | null> {
  const found = await api.newerVersion();
  save(ASKED, { ...lastAsked(), time: Date.now(), found });
  return found;
}

/** The version to tell the user about, who has version `own`. GitHub is asked once a day at most. */
export async function findNewer(own: string): Promise<Release | null> {
  // The clock may have been wrong the last time.
  if (Math.abs(Date.now() - lastAsked().time) > DAY) await askGitHub();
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
