// Collects the LaTeX packages for the PDF compiler in one file, so that nothing is downloaded on the user's computer.
// They come from Debian packages of TeX Live, which keep their exact version for years.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import zlib from "node:zlib";

const TEX = "usr/share/texlive/texmf-dist/";
const FONTS = "usr/share/texmf/fonts/opentype/";
/** What the packages read besides other packages. */
const KINDS = /\.(sty|cls|clo|def|cfg|fd|tex|ltx|ini|dfu|mkii|txt|pro|bbx|cnf|dat|libs|dict|sto|kv)$/;
/** Metrics the format starts with, and what the PDF writer looks up. */
const OTHERS = [
  /^dvipdfmx\/dvipdfmx\.cfg$/,
  /^fonts\/map\/glyphlist\/(pdf)?glyphlist\.txt$/,
  /^fonts\/map\/dvipdfmx\/ckx\.map$/,
  /^fonts\/misc\/xetex\/fontmapping\/base\/tex-text\.tec$/,
  /^fonts\/tfm\/public\/cm\/[a-z0-9]+\.tfm$/,
  /^fonts\/tfm\/public\/latex-fonts\/[a-z0-9]+\.tfm$/,
  // Dingbats, for \ding and for the links of hyperref.
  /^fonts\/tfm\/adobe\/zapfding\/pzdr\.tfm$/,
  /^fonts\/type1\/urw\/zapfding\/uzdr\.pfb$/,
  /^tex\/latex\/psnfss\/(pifont\.sty|upzd\.fd|uuzd\.fd)$/,
];
/** Files that Debian writes while it installs, or that Tectonic wants to be different. */
const OWN = {
  "tectonic-format-latex.tex": "\\input xelatex.ini\n",
  "language.dat": "english hyphen.tex\n=usenglish\n=USenglish\n=american\n",
  "pdftex.map": "pzdr Dingbats <uzdr.pfb\n",
  "kanjix.map": "",
};

/** The content of a Debian package, which is an `ar` archive with a compressed tar in it. */
function content(archive) {
  for (let at = 8; at < archive.length; ) {
    const size = Number(archive.toString("latin1", at + 48, at + 58));
    const start = at + 60;
    const name = archive.toString("latin1", at, at + 16);
    if (name.startsWith("data.tar.zst")) return zlib.zstdDecompressSync(archive.subarray(start, start + size));
    if (name.startsWith("data.tar.xz")) return unpack(archive.subarray(start, start + size));
    at = start + size + (size % 2);
  }
  throw new Error("The package has no content that can be read");
}

function* files(tar) {
  let long = null;
  for (let at = 0; at + 512 <= tar.length && tar[at] !== 0; ) {
    const text = (from, to) => tar.toString("utf8", at + from, at + to).replace(/\0.*$/s, "");
    const size = parseInt(text(124, 136), 8);
    const data = tar.subarray(at + 512, at + 512 + size);
    const kind = text(156, 157);
    const name = long ?? [text(345, 500), text(0, 100)].filter(Boolean).join("/");
    long = kind === "L" ? data.toString("utf8").replace(/\0.*$/s, "") : null;
    if (kind === "0" || kind === "") yield [name.replace(/^\.\//, ""), data];
    at += 512 + Math.ceil(size / 512) * 512;
  }
}

function zip(entries) {
  const parts = [];
  const index = [];
  let at = 0;
  for (const [name, data] of entries) {
    const packed = zlib.deflateRawSync(data, { level: 9 });
    const common = Buffer.alloc(26);
    // Version 2.0, UTF-8 names, deflate, and 1 January 1980, so that the same input gives the same file.
    common.writeUInt16LE(20, 0);
    common.writeUInt16LE(0x0800, 2);
    common.writeUInt16LE(8, 4);
    common.writeUInt16LE(0x0021, 8);
    common.writeUInt32LE(zlib.crc32(data), 10);
    common.writeUInt32LE(packed.length, 14);
    common.writeUInt32LE(data.length, 18);
    common.writeUInt16LE(Buffer.byteLength(name), 22);
    const place = Buffer.alloc(14);
    place.writeUInt32LE(at, 10);
    index.push(Buffer.from("PK\x01\x02\x14\x00", "latin1"), common, place, Buffer.from(name));
    const head = [Buffer.from("PK\x03\x04", "latin1"), common, Buffer.from(name), packed];
    parts.push(...head);
    at += head.reduce((sum, part) => sum + part.length, 0);
  }
  const directory = Buffer.concat(index);
  const end = Buffer.alloc(22);
  end.write("PK\x05\x06", "latin1");
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(at, 16);
  return Buffer.concat([...parts, directory, end]);
}

/** Node cannot unpack xz itself. */
function unpack(data) {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "latex-"));
  try {
    const file = path.join(folder, "data.tar.xz");
    fs.writeFileSync(file, data);
    const windows = path.join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe");
    // The tar of Windows and macOS copies the content of another archive.
    const [command, args] = process.platform === "linux" ? ["xz", ["-dc", file]] : [process.platform === "win32" ? windows : "tar", ["-cf", "-", `@${file}`]];
    const result = spawnSync(command, args, { maxBuffer: 2 ** 30 });
    if (result.error) throw result.error;
    if (result.status !== 0) throw new Error(`${command} failed: ${result.stderr}`);
    return result.stdout;
  } finally {
    fs.rmSync(folder, { recursive: true, force: true });
  }
}

const sha256 = (data) => createHash("sha256").update(data).digest("hex");

/** Writes `packages.zip` to the folder. `cache` keeps the downloads. */
export async function installLatex(manifest, folder, cache) {
  const recipe = sha256(JSON.stringify(manifest) + fs.readFileSync(new URL(import.meta.url)));
  const stamp = path.join(folder, "installed.txt");
  if (fs.existsSync(stamp) && fs.readFileSync(stamp, "utf8") === recipe) return console.log("The LaTeX packages are already there");
  const download = async ([name, expected]) => {
    const kept = cache && path.join(cache, path.basename(name));
    if (kept && fs.existsSync(kept)) return fs.readFileSync(kept);
    const response = await fetch(manifest.mirror + name);
    if (!response.ok) throw new Error(`Download of ${name} failed: HTTP ${response.status}`);
    const data = Buffer.from(await response.arrayBuffer());
    const actual = sha256(data);
    if (actual !== expected) throw new Error(`Checksum mismatch of ${name}.\n  expected: ${expected}\n  actual:   ${actual}`);
    return data;
  };
  console.log("Downloading LaTeX packages");
  const archives = await Promise.all(Object.entries(manifest.archives).map(download));

  const wanted = { generic: new Set(manifest.generic), latex: new Set(manifest.latex) };
  const missing = new Set([...manifest.generic.map((name) => `generic/${name}`), ...manifest.latex.map((name) => `latex/${name}`), ...manifest.fonts]);
  const found = new Map(Object.entries(OWN).map(([name, text]) => [name, Buffer.from(text)]));
  const add = (name, data, from) => {
    missing.delete(from);
    if (!found.has(name)) found.set(name, Buffer.from(data));
    else if (!(name in OWN) && !found.get(name).equals(data)) console.log(`Two different files are called ${name}`);
  };
  for (const archive of archives) {
    for (const [name, data] of files(content(archive))) {
      const base = path.posix.basename(name);
      if (name.startsWith(TEX)) {
        const [top, format, folder] = name.slice(TEX.length).split("/");
        if (top === "tex" && wanted[format]?.has(folder) && KINDS.test(base)) add(base, data, `${format}/${folder}`);
        else if (OTHERS.some((other) => other.test(name.slice(TEX.length)))) add(base, data, "");
      } else if (name.startsWith(FONTS) && manifest.fonts.includes(base)) add(base, data, base);
    }
  }
  if (missing.size) throw new Error(`Not found: ${[...missing].join(", ")}`);

  const entries = [...found].sort(([a], [b]) => (a < b ? -1 : 1));
  const digest = createHash("sha256");
  for (const [name, data] of entries) digest.update(`${name}\0${sha256(data)}\n`);
  entries.push(["SHA256SUM", Buffer.from(digest.digest("hex"))]);
  fs.rmSync(folder, { recursive: true, force: true });
  fs.mkdirSync(folder, { recursive: true });
  const data = zip(entries);
  fs.writeFileSync(path.join(folder, "packages.zip"), data);
  fs.writeFileSync(stamp, recipe);
  console.log(`${entries.length} files, ${(data.length / 1e6).toFixed(1)} MB`);
}
