// Signs the packages of a release, and writes latest.json, which tells the app where they are.
// node updates.mjs <tag> <folder with the packages>
// The private key comes from TAURI_SIGNING_PRIVATE_KEY. Its public half is in src-tauri/tauri.conf.json.
import { execFileSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const PLATFORMS = {
  "windows-x86_64": "x64-setup.exe",
  "darwin-aarch64": "mac-apple-silicon.app.tar.gz",
  "darwin-x86_64": "mac-intel.app.tar.gz",
};
const here = dirname(fileURLToPath(import.meta.url));
const [tag, folder] = process.argv.slice(2);
const version = tag.replace(/^v/, "");
const { pubkey } = JSON.parse(readFileSync(join(here, "src-tauri/tauri.conf.json"), "utf8")).plugins.updater;
const text = (base64) => Buffer.from(base64, "base64").toString();
/** The line of a minisign file with the key or the signature: two letters, eight bytes that name the key, and the rest. */
const payload = (file, line) => Buffer.from(file.split("\n")[line], "base64");

/** Checks a signature with the key that the app has, so that nobody gets a release that cannot be installed. */
function check(content, signature) {
  const key = payload(text(pubkey), 1);
  const signed = payload(signature, 1);
  // What comes before a raw Ed25519 key in its DER form.
  const der = Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), key.subarray(10)]);
  const ours = createPublicKey({ key: der, format: "der", type: "spki" });
  const known = key.subarray(2, 10).equals(signed.subarray(2, 10));
  const valid = verify(null, createHash("blake2b512").update(content).digest(), ours, signed.subarray(10));
  if (!known || !valid) throw new Error("TAURI_SIGNING_PRIVATE_KEY does not belong to the public key in tauri.conf.json.");
  if (!signature.includes(`version:${version}`)) throw new Error("The signature does not name the version.");
}

if (!pubkey) {
  console.log("::warning::There is no key for updates yet, so the app will send its users to the download page. See docs/releasing.md.");
  process.exit();
}
if (!process.env.TAURI_SIGNING_PRIVATE_KEY) throw new Error("The secret TAURI_SIGNING_PRIVATE_KEY is missing.");

const platforms = {};
for (const [platform, ending] of Object.entries(PLATFORMS)) {
  const name = readdirSync(folder).find((name) => name.endsWith(ending));
  if (!name) throw new Error(`There is no package for ${platform}.`);
  const file = resolve(folder, name);
  // Not through a shell, and without what it prints.
  execFileSync(process.execPath, [join(here, "node_modules/@tauri-apps/cli/tauri.js"), "signer", "sign", "--app-version", version, file], {
    stdio: ["ignore", "ignore", "inherit"],
  });
  const signature = readFileSync(`${file}.sig`, "utf8");
  check(readFileSync(file), text(signature));
  platforms[platform] = { signature, url: `https://github.com/PhucHuwu/Fuku/releases/download/${tag}/${name}` };
  console.log(`${platform}: ${name}`);
}
writeFileSync(join(folder, "latest.json"), JSON.stringify({ version, platforms }, null, 2));
