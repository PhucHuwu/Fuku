// A package that stands for a newer version of Fuku, signed the way `tauri signer sign` does it (minisign).
import { execFileSync } from "node:child_process";
import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const { publicKey, privateKey } = generateKeyPairSync("ed25519");
const id = randomBytes(8);
const base64 = (...parts) => Buffer.concat(parts.map((part) => Buffer.from(part))).toString("base64");

/** What the app has to trust. The raw key is the end of its DER form. */
export const PUBLIC_KEY = base64(`untrusted comment: test\n${base64("Ed", id, publicKey.export({ type: "spki", format: "der" }).subarray(-32))}\n`);

export function signatureOf(content, version) {
  const signature = sign(null, createHash("blake2b512").update(content).digest(), privateKey);
  const comment = `timestamp:1\tfile:package\tversion:${version}`;
  const whole = sign(null, Buffer.concat([signature, Buffer.from(comment)]), privateKey);
  return base64(`untrusted comment: test\n${base64("ED", id, signature)}\ntrusted comment: ${comment}\n${base64(whole)}\n`);
}

/** On macOS an archive with an app that does nothing, elsewhere a program that does nothing. */
export function makePackage(folder) {
  if (process.platform !== "darwin") return readFileSync("/bin/true");
  const contents = join(folder, "Fuku.app", "Contents");
  mkdirSync(join(contents, "MacOS"), { recursive: true });
  writeFileSync(join(contents, "MacOS", "Fuku"), "#!/bin/sh\n# the newer version\n");
  chmodSync(join(contents, "MacOS", "Fuku"), 0o755);
  const plist = `<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleExecutable</key><string>Fuku</string><key>CFBundleIdentifier</key><string>test.fuku.newer</string></dict></plist>`;
  writeFileSync(join(contents, "Info.plist"), plist);
  execFileSync("tar", ["-czf", "package.tar.gz", "Fuku.app"], { cwd: folder, env: { ...process.env, COPYFILE_DISABLE: "1" } });
  return readFileSync(join(folder, "package.tar.gz"));
}
