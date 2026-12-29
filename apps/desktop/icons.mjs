// Draws the logo at every size that Windows and macOS show, and the picture in the installer: npm run icons
// Every size has its own numbers instead of being scaled down, so that straight edges fall on whole pixels.
import { execFile } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { inflateSync } from "node:zlib";

const here = dirname(fileURLToPath(import.meta.url));
const icons = join(here, "src-tauri/icons");
const COLOURS = { top: "#2b2b2d", bottom: "#111112", band: "#ffffff", dot: "#ff5a36" };

/**
 * The logo is an F: a band bends around a dot, and both have the same centre. In pixels of each size:
 * `x`, `y` the centre, `dot` its radius, `gap` the space around it, `band` the width of the band,
 * `arm` and `stem` how far the band goes to the right and down from the centre, `inset` the space around the plate.
 *
 * A window has one icon, of 32, 40, 48 or 64 pixels. Windows halves it for the title bar and takes three quarters of it for the
 * taskbar. So their edges are at even places, and at multiples of 4 where that is possible.
 */
const SIZES = {
  16: { x: 9, y: 8, dot: 2, gap: 1, band: 2, arm: 3, stem: 5, inset: 0 },
  20: { x: 11, y: 10, dot: 2.125, gap: 0.875, band: 3, arm: 4, stem: 6, inset: 0 },
  24: { x: 13, y: 12, dot: 2.75, gap: 1.25, band: 3, arm: 5, stem: 7, inset: 0 },
  30: { x: 17, y: 15, dot: 3.5, gap: 1.5, band: 4, arm: 6, stem: 9, inset: 0 },
  32: { x: 18, y: 16, dot: 4, gap: 2, band: 4, arm: 6, stem: 10, inset: 0 },
  36: { x: 20, y: 18, dot: 4.25, gap: 1.75, band: 5, arm: 7, stem: 11, inset: 0 },
  40: { x: 22, y: 20, dot: 4.25, gap: 1.75, band: 6, arm: 8, stem: 12, inset: 0 },
  48: { x: 26, y: 24, dot: 5.5, gap: 2.5, band: 6, arm: 10, stem: 14, inset: 1 },
  60: { x: 34, y: 30, dot: 7, gap: 3, band: 8, arm: 12, stem: 18, inset: 1 },
  64: { x: 36, y: 32, dot: 8, gap: 4, band: 8, arm: 12, stem: 20, inset: 0 },
  72: { x: 41, y: 36, dot: 8.25, gap: 3.75, band: 9, arm: 14, stem: 21, inset: 2 },
  80: { x: 45, y: 40, dot: 9, gap: 4, band: 10, arm: 15, stem: 23, inset: 2 },
  96: { x: 54, y: 49, dot: 11, gap: 5, band: 12, arm: 18, stem: 28, inset: 2 },
  128: { x: 72, y: 65, dot: 14.5, gap: 6.5, band: 16, arm: 24, stem: 37, inset: 4 },
  256: { x: 144, y: 130, dot: 29, gap: 13, band: 32, arm: 48, stem: 74, inset: 8 },
};

const n = (value) => String(+value.toFixed(3));

/** A square whose sides begin to bend long before the corner, without a visible start of the curve. */
function plate(at, side, radius) {
  const near = radius * Math.tan(Math.PI / 8) * Math.SQRT1_2;
  const step = (2 * radius - 2 * near) / 3;
  const corner = (ux, uy, vx, vy) => {
    const to = (along, across) => `${n(along * ux + across * vx)} ${n(along * uy + across * vy)}`;
    const [first, second, middle] = [2 * step, 3 * step, 3 * step + near];
    return `c${to(first, 0)} ${to(second, 0)} ${to(middle, near)}c${to(near, near)} ${to(near, near + step)} ${to(near, middle)}`;
  };
  const straight = n(side - 4 * radius);
  return `M${n(at + 2 * radius)} ${n(at)}h${straight}${corner(1, 0, 0, 1)}v${straight}${corner(0, 1, -1, 0)}h-${straight}${corner(-1, 0, 0, -1)}v-${straight}${corner(0, -1, 1, 0)}z`;
}

/** The band and the dot. */
function mark({ x, y, dot, gap, band, arm, stem }, soft) {
  const inner = dot + gap;
  const outer = inner + band;
  const turn = (dx, dy) => (soft ? `a${n(soft)} ${n(soft)} 0 0 1 ${n(dx * soft)} ${n(dy * soft)}` : "");
  const line = [
    `M${n(x - outer)} ${n(y + stem - soft)}V${n(y)}A${n(outer)} ${n(outer)} 0 0 1 ${n(x)} ${n(y - outer)}`,
    `H${n(x + arm - soft)}${turn(1, 1)}V${n(y - inner - soft)}${turn(-1, 1)}`,
    `H${n(x)}A${n(inner)} ${n(inner)} 0 0 0 ${n(x - inner)} ${n(y)}`,
    `V${n(y + stem - soft)}${turn(-1, 1)}H${n(x - outer + soft)}${turn(-1, -1)}Z`,
  ];
  return `<path d="${line.join("")}" fill="${COLOURS.band}"/><circle cx="${n(x)}" cy="${n(y)}" r="${n(dot)}" fill="${COLOURS.dot}"/>`;
}

const fade = (id, from, to) => `<linearGradient id="${id}" x2="0" y2="1"><stop ${from}/><stop offset="1" ${to}/></linearGradient>`;
const DARK = fade("plate", `stop-color="${COLOURS.top}"`, `stop-color="${COLOURS.bottom}"`);
const svg = (width, height, body) => `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${body}</svg>\n`;

function logo(size) {
  const { inset, ...shape } = SIZES[size];
  const side = size - 2 * inset;
  const radius = side * 0.23;
  // The light line keeps the plate visible on a dark taskbar.
  const line = Math.max(1, size / 128);
  const edge = fade("edge", 'stop-color="#fff" stop-opacity=".2"', 'stop-color="#fff" stop-opacity=".04"');
  const whole = plate(inset, side, radius);
  const inside = plate(inset + line, side - 2 * line, radius - line);
  return svg(
    size,
    size,
    `${DARK}${edge}<path d="${whole}" fill="url(#plate)"/><path d="${whole}${inside}" fill="url(#edge)" fill-rule="evenodd"/>${mark(shape, size < 96 ? 0 : size / 56)}`,
  );
}

/** The picture at the left of the first and the last page of the installer. A square, of which only the middle is used. */
const BESIDE = { width: 164, height: 314 };
const beside = () => {
  const { width, height } = BESIDE;
  const left = (height - width) / 2;
  const shape = { ...SIZES[128], x: left + 91, y: 146 };
  return svg(height, height, `${DARK}<path d="M0 0h${height}v${height}h-${height}z" fill="url(#plate)"/>${mark(shape, 2)}`);
};

/** The names that macOS has for its sizes. Those for screens with twice the pixels have names of their own. */
const MAC = { icp4: 16, icp5: 32, ic07: 128, ic08: 256, ic09: 512, ic10: 1024, ic11: 32, ic12: 64, ic13: 256, ic14: 512 };

/** Icons on macOS keep a tenth of the size free on every side. */
const onMac = (size) => {
  const [side, free] = [size * 0.8047, size * 0.09765];
  const { inset, ...shape } = SIZES[256];
  const scale = side / (256 - 2 * inset);
  const large = Object.fromEntries(Object.entries(shape).map(([name, value]) => [name, value * scale]));
  const drawn = { ...large, x: free + (shape.x - inset) * scale, y: free + (shape.y - inset) * scale };
  return svg(size, size, `${DARK}<path d="${plate(free, side, side * 0.23)}" fill="url(#plate)"/>${mark(drawn, size < 64 ? 0 : (size / 56) * 0.86)}`);
};

const work = mkdtempSync(join(tmpdir(), "fuku-icons-"));
const run = promisify(execFile);

/** Tauri comes with something that turns drawings into pictures. */
async function render(name, drawing, size) {
  const source = join(work, `${name}.svg`);
  const folder = join(work, name);
  writeFileSync(source, drawing);
  await run(process.execPath, [join(here, "node_modules/@tauri-apps/cli/tauri.js"), "icon", source, "--png", String(size), "--output", folder], { cwd: here });
  return readFileSync(join(folder, `${size}x${size}.png`));
}

/** An icon with a picture for each size. */
function ico(pictures) {
  const head = Buffer.alloc(6 + 16 * pictures.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(pictures.length, 4);
  let offset = head.length;
  pictures.forEach(([size, png], index) => {
    const at = 6 + 16 * index;
    head.writeUInt8(size % 256, at);
    head.writeUInt8(size % 256, at + 1);
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(png.length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += png.length;
  });
  return Buffer.concat([head, ...pictures.map(([, png]) => png)]);
}

/** The same for macOS. */
function icns(entries) {
  const parts = entries.map(([name, png]) => {
    const head = Buffer.alloc(8);
    head.write(name, "latin1");
    head.writeUInt32BE(png.length + 8, 4);
    return Buffer.concat([head, png]);
  });
  const head = Buffer.alloc(8);
  head.write("icns", "latin1");
  head.writeUInt32BE(
    parts.reduce((sum, part) => sum + part.length, 8),
    4,
  );
  return Buffer.concat([head, ...parts]);
}

/** The pixels of a picture with 8 bits for each of red, green, blue and alpha. */
function pixels(png) {
  const width = png.readUInt32BE(16);
  const height = png.readUInt32BE(20);
  if (png.readUInt32BE(24) !== 0x08060000) throw new Error("This kind of PNG is not known.");
  const parts = [];
  for (let at = 8; at < png.length; at += 12 + png.readUInt32BE(at)) {
    if (png.toString("latin1", at + 4, at + 8) === "IDAT") parts.push(png.subarray(at + 8, at + 8 + png.readUInt32BE(at)));
  }
  const data = inflateSync(Buffer.concat(parts));
  const row = width * 4;
  const out = Buffer.alloc(row * height);
  for (let y = 0; y < height; y++) {
    const filter = data[y * (row + 1)];
    for (let x = 0; x < row; x++) {
      const left = x < 4 ? 0 : out[y * row + x - 4];
      const up = y === 0 ? 0 : out[(y - 1) * row + x];
      const corner = x < 4 || y === 0 ? 0 : out[(y - 1) * row + x - 4];
      const [a, b, c] = [Math.abs(up - corner), Math.abs(left - corner), Math.abs(left + up - 2 * corner)];
      const nearest = a <= b && a <= c ? left : b <= c ? up : corner;
      out[y * row + x] = data[y * (row + 1) + 1 + x] + [0, left, up, (left + up) >> 1, nearest][filter];
    }
  }
  return { width, height, data: out };
}

/** The installer only takes bitmaps, with 24 bits and the last row first. */
function bmp({ width: whole, data }, { width, height }) {
  const row = Math.ceil((width * 3) / 4) * 4;
  const out = Buffer.alloc(54 + row * height);
  out.write("BM", "latin1");
  [out.length, 0, 54, 40, width, height].forEach((value, index) => out.writeUInt32LE(value, 2 + 4 * index));
  out.writeUInt16LE(1, 26);
  out.writeUInt16LE(24, 28);
  out.writeUInt32LE(row * height, 34);
  const left = (whole - width) / 2;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const from = (y * whole + left + x) * 4;
      for (let colour = 0; colour < 3; colour++) out[54 + (height - 1 - y) * row + x * 3 + colour] = data[from + 2 - colour];
    }
  }
  return out;
}

const sizes = Object.keys(SIZES).map(Number);
const [picture, ...pictures] = await Promise.all([render("beside", beside(), BESIDE.height), ...sizes.map((size) => render(`logo-${size}`, logo(size), size))]);
const bySize = new Map(sizes.map((size, index) => [size, pictures[index]]));
const write = (name, data) => {
  writeFileSync(join(icons, name), data);
  console.log(`${name}: ${data.length} bytes`);
};
write("logo.svg", logo(256));
write("32x32.png", bySize.get(32));
write("128x128.png", bySize.get(128));
write("icon.ico", ico([...bySize]));
const macSizes = [...new Set(Object.values(MAC))];
const macPictures = new Map(await Promise.all(macSizes.map(async (size) => [size, await render(`mac-${size}`, onMac(size), size)])));
write("icon.icns", icns(Object.entries(MAC).map(([name, size]) => [name, macPictures.get(size)])));
write("installer.bmp", bmp(pixels(picture), BESIDE));
