// How the app looks: the colours, letters and sizes the user can choose from, and the style variables they become.
import { t } from "./i18n";

/** The colours of a window that is light, or of one that is dark. */
export type Scheme = { name: string; frame: string; paper: string; raised: string; fill: string; line: string; ink: string; soft: string };

const scheme = (name: string, frame: string, paper: string, raised: string, fill: string, line: string, ink: string, soft: string): Scheme => ({
  name,
  frame,
  paper,
  raised,
  fill,
  line,
  ink,
  soft,
});

export const LIGHTS: Record<string, Scheme> = {
  usual: scheme(t("Mặc định"), "#f7f7f7", "#ffffff", "#ffffff", "#f2f2f2", "#e6e6e6", "#171717", "#666666"),
  sand: scheme(t("Giấy ấm"), "#f1ebdf", "#fbf7ee", "#fffdf7", "#efe7d8", "#e0d6c3", "#2d261c", "#6a5f4e"),
  mist: scheme(t("Xanh sương"), "#e9eff6", "#f8fafd", "#ffffff", "#e8eef5", "#d5dfea", "#17222e", "#53616f"),
  mint: scheme(t("Bạc hà"), "#e6f0ea", "#f7fbf8", "#ffffff", "#e5efe9", "#d0dfd6", "#17251d", "#50625a"),
  rose: scheme(t("Hồng phấn"), "#f7ebee", "#fef9fa", "#ffffff", "#f7e9ed", "#eed8de", "#2c1b20", "#735860"),
  stone: scheme(t("Xám đá"), "#e2e4e7", "#f3f4f6", "#fcfcfd", "#e4e6ea", "#d0d4da", "#1c1f24", "#565c66"),
};

export const DARKS: Record<string, Scheme> = {
  usual: scheme(t("Mặc định"), "#111111", "#171717", "#1e1e1e", "#2a2a2a", "#2e2e2e", "#ededed", "#a0a0a0"),
  black: scheme(t("Đen tuyền"), "#000000", "#000000", "#0f0f0f", "#1c1c1c", "#2a2a2a", "#ededed", "#9d9d9d"),
  night: scheme(t("Xanh đêm"), "#0b111c", "#111a2a", "#182336", "#212e45", "#283750", "#e4ebf5", "#9aaac2"),
  forest: scheme(t("Rừng thông"), "#0d1512", "#131e19", "#1a2822", "#23342c", "#2b3f35", "#e2ede7", "#9bb0a5"),
  coffee: scheme(t("Cà phê"), "#17120f", "#1f1915", "#28201b", "#342a24", "#3e332b", "#f0e8e0", "#b6a698"),
  slate: scheme(t("Xám chì"), "#22252a", "#2a2d33", "#32363d", "#3b4048", "#444a53", "#eceef1", "#b0b6bf"),
};

/** The colour of links and of what is on, for a light and for a dark window. */
export const ACCENTS: Record<string, [name: string, light: string, dark: string]> = {
  blue: [t("Xanh dương"), "#1d55d6", "#86adff"],
  teal: [t("Xanh ngọc"), "#0b7285", "#5fd0de"],
  green: [t("Xanh lá"), "#1a7443", "#72cf98"],
  amber: [t("Vàng"), "#8a5a00", "#f0c04c"],
  orange: [t("Cam"), "#b04a08", "#ffb07a"],
  red: [t("Đỏ"), "#b8282c", "#ff9c98"],
  pink: [t("Hồng"), "#b52a72", "#ff9ecb"],
  violet: [t("Tím"), "#6b3fd4", "#b9a2ff"],
  gray: [t("Xám"), "#52565e", "#b9bec7"],
};
export const isColour = (text: string) => /^#[0-9a-f]{6}$/i.test(text);

/** Letters, by the name that is kept. All of them can write Vietnamese. Those without a file come with the system. */
export const FONTS: Record<string, [name: string, families: string]> = {
  inter: ["Inter", '"Inter Variable"'],
  vietnam: ["Be Vietnam Pro", '"Be Vietnam Pro"'],
  nunito: ["Nunito", '"Nunito Variable"'],
  lexend: ["Lexend", '"Lexend Variable"'],
  system: [t("Theo hệ điều hành"), '"Segoe UI Variable Text", "Segoe UI", system-ui'],
  arial: ["Arial", 'Arial, "Liberation Sans"'],
  source: ["Source Serif 4", '"Source Serif 4 Variable", serif'],
  times: ["Times New Roman", '"Times New Roman", "Liberation Serif", serif'],
};
const familiesOf = (font: string) => `${(FONTS[font] ?? FONTS.inter!)[1]}, "Segoe UI", system-ui, sans-serif`;

/** What can be chosen by name, the usual one among them. */
export const CHOICES = {
  leading: { tight: t("Sát"), usual: t("Vừa"), loose: t("Thoáng") },
  room: { narrow: t("Hẹp"), usual: t("Vừa"), broad: t("Rộng"), full: t("Hết khung") },
  bubble: { usual: t("Bong bóng"), tinted: t("Theo màu nhấn"), flat: t("Khung viền") },
  density: { tight: t("Gọn"), usual: t("Vừa"), loose: t("Thoáng") },
  corners: { sharp: t("Vuông"), usual: t("Vừa"), round: t("Tròn§corner") },
  side: { left: t("Trái"), right: t("Phải") },
  sidebar: { narrow: t("Hẹp"), usual: t("Vừa"), broad: t("Rộng") },
} as const;
type Choices = { [Name in keyof typeof CHOICES]: keyof (typeof CHOICES)[Name] };

/** Pages that can be moved from the sidebar into its menu. */
export const PAGES = {
  library: t("Tài liệu"),
  questions: "Q&A",
  conflicts: t("Mâu thuẫn"),
  runs: "Test run",
  trace: "Traceability",
  instructions: t("Quy ước dự án"),
  skills: t("Skill"),
  market: "Marketplace",
};
export type MovablePage = keyof typeof PAGES;

export type Look = Choices & {
  light: string;
  dark: string;
  /** The name of a colour, or one of the user's own such as #aa3355. */
  accent: string;
  /** Fills the main buttons with the accent instead of black. */
  coloured: boolean;
  /** Darker letters and lines. */
  contrast: boolean;
  /** Shows documents dark as well when the window is dark. */
  night: boolean;
  font: string;
  /** The letters of messages. Empty for those of the app. */
  reading: string;
  /** The size of the letters of messages. */
  letters: number;
  /** The size of the letters of shown documents, in percent. */
  paper: number;
  /** Offers skills and prompts in a new conversation. */
  starts: boolean;
  /** Pages that are in the menu of the sidebar. */
  tucked: MovablePage[];
  /** Without movement, whatever the system says. */
  still: boolean;
};

export const USUAL_LOOK: Look = {
  light: "usual",
  dark: "usual",
  accent: "blue",
  coloured: false,
  contrast: false,
  night: false,
  font: "inter",
  reading: "",
  letters: 14.5,
  leading: "usual",
  paper: 100,
  room: "usual",
  bubble: "usual",
  starts: true,
  density: "usual",
  corners: "usual",
  side: "left",
  sidebar: "usual",
  tucked: [],
  still: false,
};

/** From, to and by how much. */
export const LETTERS: [number, number, number] = [13, 20, 0.5];
export const PAPER: [number, number, number] = [80, 160, 10];

export const within = (value: number, [from, to]: readonly number[]) => Math.min(to!, Math.max(from!, value));

/** What was kept, without anything that cannot be chosen (any more). */
export function readLook(look: Look): Look {
  const named = Object.entries(CHOICES).map(([name, all]) => {
    const value = look[name as keyof Choices];
    return [name, value in all ? value : USUAL_LOOK[name as keyof Choices]];
  });
  return {
    ...look,
    ...(Object.fromEntries(named) as Choices),
    light: look.light in LIGHTS ? look.light : "usual",
    dark: look.dark in DARKS ? look.dark : "usual",
    accent: look.accent in ACCENTS || isColour(look.accent) ? look.accent : "blue",
    font: look.font in FONTS ? look.font : "inter",
    reading: look.reading in FONTS ? look.reading : "",
    letters: within(look.letters, LETTERS),
    paper: within(look.paper, PAPER),
    tucked: Array.isArray(look.tucked) ? look.tucked.filter((page) => page in PAGES) : [],
  };
}

const parts = (colour: string) => [1, 3, 5].map((at) => parseInt(colour.slice(at, at + 2), 16));
/** A colour with some of another in it, from 0 to 1. */
export const mixed = (colour: string, other: string, share: number) => {
  const second = parts(other);
  return `#${parts(colour)
    .map((one, index) =>
      Math.round(one + (second[index]! - one) * share)
        .toString(16)
        .padStart(2, "0"),
    )
    .join("")}`;
};

function brightness(colour: string) {
  const [red, green, blue] = parts(colour).map((part) => {
    const share = part / 255;
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red! + 0.7152 * green! + 0.0722 * blue!;
}

/** How well a colour can be told from another, from 1 to 21. */
export function contrastOf(one: string, other: string) {
  const [low, high] = [brightness(one), brightness(other)].toSorted((a, b) => a - b);
  return (high! + 0.05) / (low! + 0.05);
}

/** The least with which letters can be read well, and the one for those who need more. */
export const READABLE = 4.5;
export const CLEAR = 7;

/** A colour that can be read on all the others: itself, or as much nearer to black or white as it takes. */
function readable(colour: string, toward: string, on: (colour: string) => string[], least: number) {
  for (let share = 0; share < 1; share += 0.04) {
    const next = mixed(colour, toward, share);
    if (on(next).every((other) => contrastOf(next, other) >= least)) return next;
  }
  return toward;
}

/** The colours of one side, light or dark. */
export function coloursOf(given: Scheme, accent: string, contrast: boolean, dark: boolean): Omit<Scheme, "name"> & { accent: string; pale: string } {
  const end = dark ? "#ffffff" : "#000000";
  const least = contrast ? CLEAR : READABLE;
  const { frame, paper, raised, fill } = given;
  const ink = contrast ? end : given.ink;
  const paleOf = (colour: string) => mixed(paper, colour, dark ? 0.2 : 0.1);
  const own = ACCENTS[accent]?.[dark ? 2 : 1] ?? accent;
  const strong = readable(own, end, (one) => [paper, raised, frame, paleOf(one)], least);
  return {
    frame,
    paper,
    raised,
    fill,
    ink,
    soft: readable(given.soft, end, () => [paper, raised, frame, fill], least),
    line: contrast ? mixed(given.line, ink, 0.35) : given.line,
    accent: strong,
    pale: paleOf(strong),
  };
}

/** The style variables of the page. */
export function stylesOf(look: Look): Record<string, string> {
  const light = coloursOf(LIGHTS[look.light]!, look.accent, look.contrast, false);
  const dark = coloursOf(DARKS[look.dark]!, look.accent, look.contrast, true);
  const usual = { frame: "frame", paper: "paper", raised: "raised", fill: "fill", line: "line", ink: "ink", soft: "soft" } as const;
  const from = { ...usual, blue: "accent", "blue-pale": "pale", strong: look.coloured ? "accent" : "ink", "on-strong": "paper" } as const;
  const colours = Object.entries(from).flatMap(([name, one]) => [
    [`--${name}-light`, light[one]],
    [`--${name}-dark`, dark[one]],
  ]);
  return {
    ...(Object.fromEntries(colours) as Record<string, string>),
    "--font": familiesOf(look.font),
    "--reading": familiesOf(look.reading || look.font),
    "--letters": `${look.letters}px`,
    "--leading": { tight: "1.45", usual: "1.65", loose: "1.9" }[look.leading],
    "--page": String(look.paper / 100),
    "--talk": { narrow: "620px", usual: "740px", broad: "1040px", full: "4000px" }[look.room],
    "--between": { tight: "11px", usual: "18px", loose: "28px" }[look.density],
    "--row": { tight: "27px", usual: "31px", loose: "37px" }[look.density],
    "--press": { tight: "28px", usual: "32px", loose: "35px" }[look.density],
    "--inside": { tight: "3px", usual: "7px", loose: "11px" }[look.density],
    "--round": { sharp: "0.3", usual: "1", round: "1.5" }[look.corners],
    "--sidebar": { narrow: "214px", usual: "252px", broad: "304px" }[look.sidebar],
  };
}
