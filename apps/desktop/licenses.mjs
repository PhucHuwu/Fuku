// Collects the licences of everything that comes with the app: node licenses.mjs
// Fails when a library has a licence that Fuku does not accept.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "../..");
const ACCEPTED =
  /^(MIT|MIT-0|Apache-2\.0|BSD-[23]-Clause|0BSD|ISC|Zlib|Unlicense|CC0-1\.0|Unicode-3\.0|MPL-2\.0|OFL-1\.1|BSL-1\.0|CDLA-Permissive-2\.0|NCSA|bzip2-1\.0\.6)$/;

/** Whether one of the choices that a licence expression offers is accepted. */
function isAccepted(expression) {
  const choices = expression.replaceAll("/", " OR ").replaceAll(/ WITH [\w.-]+/g, "");
  const words = choices.match(/[()]|[\w.-]+/g) ?? [];
  let at = 0;
  const one = () => {
    if (words[at] !== "(") return ACCEPTED.test(words[at++] ?? "");
    at++;
    const result = any();
    at++;
    return result;
  };
  const all = () => {
    let result = one();
    while (words[at] === "AND") (at++, (result = one() && result));
    return result;
  };
  const any = () => {
    let result = all();
    while (words[at] === "OR") (at++, (result = all() || result));
    return result;
  };
  return any() && at === words.length;
}

const texts = (folder) =>
  readdirSync(folder, { withFileTypes: true })
    .filter((file) => file.isFile() && /^(licen[cs]e|copying|notice|unlicense)/i.test(file.name))
    .map((file) => readFileSync(join(folder, file.name), "utf8").replaceAll("\r\n", "\n").trim());

/** The Rust libraries in the app for this system, without those that are only used by tests. */
function crates() {
  const processor = process.arch === "arm64" ? "aarch64" : "x86_64";
  // Elsewhere, there is no app for others. So it is that for Windows which counts.
  const platform = process.platform === "darwin" ? `${processor}-apple-darwin` : "x86_64-pc-windows-msvc";
  const options = ["metadata", "--format-version", "1", "--locked", "--filter-platform", platform];
  const { stdout, stderr, status } = spawnSync("cargo", options, { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 });
  if (status !== 0) throw new Error(stderr);
  const { packages, resolve } = JSON.parse(stdout);
  const nodes = new Map(resolve.nodes.map((node) => [node.id, node]));
  const used = new Set();
  const visit = (id) => {
    if (used.has(id)) return;
    used.add(id);
    for (const { pkg, dep_kinds: kinds } of nodes.get(id).deps) if (kinds.some(({ kind }) => kind !== "dev")) visit(pkg);
  };
  visit(packages.find(({ name }) => name === "fuku-desktop").id);
  return packages
    .filter(({ id, source }) => source && used.has(id))
    .map((one) => ({ name: `${one.name} ${one.version}`, license: one.license, page: one.repository, texts: texts(dirname(one.manifest_path)) }));
}

/** The libraries of the user interface. */
function modules() {
  const { packages } = JSON.parse(readFileSync(join(here, "package-lock.json"), "utf8"));
  return Object.entries(packages)
    .filter(([path, one]) => path && !one.dev && existsSync(join(here, path)))
    .map(([path]) => {
      const { name, version, license, homepage } = JSON.parse(readFileSync(join(here, path, "package.json"), "utf8"));
      return { name: `${name} ${version}`, license, page: homepage, texts: texts(join(here, path)) };
    });
}

const read = (path) => readFileSync(join(root, path), "utf8").trim();
const libraries = [...crates(), ...modules()].sort((a, b) => a.name.localeCompare(b.name, "en"));
const refused = libraries.filter(({ license }) => !license || !isAccepted(license));
if (refused.length > 0) throw new Error(`Licences to look at:\n${refused.map(({ name, license }) => `${name}: ${license}`).join("\n")}`);

const parts = [
  "Fuku comes with the work of many others. These are their licences.",
  `OpenCode\nhttps://github.com/anomalyco/opencode\n\n${read("engines/licenses/opencode.txt")}`,
  `Tectonic\nhttps://github.com/tectonic-typesetting/tectonic\n\n${read("engines/licenses/tectonic.txt")}`,
  `LaTeX\n\n${read("engines/licenses/latex.txt")}`,
  `Tinos\n\n${read("crates/diagram/fonts/OFL.txt")}`,
  `Libraries\n\n${libraries.map(({ name, license, page }) => [name, license, page].filter(Boolean).join(" | ")).join("\n")}`,
];
// Many share the same text.
const owners = new Map();
for (const { name, texts } of libraries) for (const text of texts) owners.set(text, [...(owners.get(text) ?? []), name]);
for (const [text, names] of owners) parts.push(`${names.join(", ")}\n\n${text}`);

mkdirSync(join(root, "target"), { recursive: true });
writeFileSync(join(root, "target/third-party-licenses.txt"), `${parts.join(`\n\n${"=".repeat(80)}\n\n`)}\n`);
console.log(`${libraries.length} libraries, all with an accepted licence.`);
