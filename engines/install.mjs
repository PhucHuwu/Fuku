// Downloads and verifies the engines: node engines/install.mjs [opencode|claude|codex|tectonic|latex]...
// Versions are pinned in the .json files and in the package-lock.json files.
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { installLatex } from "./latex.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { stdio: "inherit", ...options });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${command} ${args.join(" ")} failed (exit code ${result.status})`);
}

function npmInstall(name) {
  // npm is a .cmd file on Windows and needs a shell. Every argument here is a constant.
  run("npm", ["ci", "--no-audit", "--no-fund"], { cwd: path.join(here, name), shell: process.platform === "win32" });
}

const readManifest = (name) => JSON.parse(fs.readFileSync(path.join(here, `${name}.json`), "utf8"));

/** Installs a program that is published as one archive for each platform. */
async function installProgram(name) {
  const manifest = readManifest(name);
  const target = `${process.platform}-${process.arch}`;
  const file = manifest.files[target];
  if (!file) throw new Error(`No ${name} build for ${target}`);

  const outDir = path.join(here, name);
  const stamp = path.join(outDir, "installed.txt");
  if (fs.existsSync(stamp) && fs.readFileSync(stamp, "utf8") === file.sha256) {
    console.log(`${name} ${manifest.version} is already installed`);
    return;
  }

  console.log(`Downloading ${name} ${manifest.version} (${file.name})`);
  const response = await fetch(manifest.url + file.name);
  if (!response.ok) throw new Error(`${name} download failed: HTTP ${response.status}`);
  const data = Buffer.from(await response.arrayBuffer());
  const actual = createHash("sha256").update(data).digest("hex");
  if (actual !== file.sha256) throw new Error(`${name} checksum mismatch.\n  expected: ${file.sha256}\n  actual:   ${actual}`);

  fs.rmSync(outDir, { recursive: true, force: true });
  fs.mkdirSync(outDir, { recursive: true });
  const archive = path.join(outDir, file.name);
  fs.writeFileSync(archive, data);
  // Windows ships bsdtar, which also reads .zip. Call it by its full path: the tar that comes with
  // Git Bash cannot read .zip and takes "C:" for a host name.
  const tar = process.platform === "win32" ? path.join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe") : "tar";
  if (process.platform === "darwin" && file.name.endsWith(".zip")) run("unzip", ["-q", file.name], { cwd: outDir });
  else run(tar, ["-xf", file.name], { cwd: outDir });
  fs.rmSync(archive);
  fs.writeFileSync(stamp, file.sha256);
}

const steps = {
  opencode: () => installProgram("opencode"),
  claude: () => npmInstall("claude"),
  codex: () => npmInstall("codex"),
  tectonic: () => installProgram("tectonic"),
  latex: () => installLatex(readManifest("latex"), path.join(here, "latex")),
};

const wanted = process.argv.slice(2);
for (const name of wanted.length ? wanted : Object.keys(steps)) {
  if (!steps[name]) throw new Error(`Unknown engine "${name}". Choose from: ${Object.keys(steps).join(", ")}`);
  console.log(`== ${name}`);
  await steps[name]();
}
