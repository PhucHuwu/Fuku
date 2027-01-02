// The commands of the Rust side, see src-tauri/src/commands.rs.
import { invoke as call } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Language } from "./i18n";
import type { Citation } from "./logic";
import { core, named, noted, titled } from "./core";
import { write, type Line } from "./log";

export type Api = "openai-chat" | "openai-responses" | "anthropic";

export type Effort = "low" | "medium" | "high" | "xhigh" | "max";

/** What is known about a model. `efforts` is empty when it cannot be told how hard to think. */
export type Limits = { context: number | null; output: number | null; efforts: Effort[] | null };

export type Connection =
  | { kind: "claude"; model: string | null }
  | { kind: "chatgpt"; model: string | null; limits: Limits }
  /** Models that OpenCode gives away. */
  | { kind: "server"; api: Api; url: string; model: string; limits: Limits };

export type Model = Limits & { id: string; name: string; suggested: boolean };

/** `key` is a regular expression for its keys, and empty when they look like any other. */
export type Service = { name: string; api: Api; url: string; key: string };

export type ClaudeState = "missing" | "signed-out" | "ready";

export type Detected = { claude: ClaudeState; servers: { name: string; url: string; models: Model[] }[] };

/** How much the model has in mind, in tokens. */
export type Context = { used: number; size: number | null };

export type Part = "guide" | "tools" | "skills" | "rules" | "project" | "files" | "documents" | "messages" | "answers" | "other";

/** What the model has in mind and where that comes from, as far as Fuku can estimate it. */
export type Memory = Context & { parts: { part: Part; tokens: number; names: [string, number][] }[] };

/** What an answer has taken, in tokens. `cached` is the part of `input` that the server still knew. `calls` is 0 when nobody tells. */
export type Spent = { model: string; input: number; cached: number; output: number; calls: number; seconds: number };

export type ToolEntry = { kind: "tool"; action: string; target: string; ok: boolean };

export type Question = { question: string; options: string[]; multiple: boolean };

/** A part of a document that is not written yet. Chapters have the level 1. */
export type Section = { title: string; level: number; note: string };

export type Step = { text: string; state: "todo" | "doing" | "done" };

export type Entry =
  | { kind: "user"; text: string; files: string[]; quote: string | null; skill: string | null }
  | { kind: "agent"; text: string }
  | { kind: "summary"; text: string }
  | ToolEntry
  | { kind: "question"; questions: Question[] }
  /** What the agent would write. The user approves it with the next message, perhaps with changes. */
  | { kind: "outline"; document: string; sections: Section[] }
  /** A service that the agent thinks would help. */
  | { kind: "offer"; title: string; address: string; reason: string }
  | { kind: "plan"; steps: Step[] }
  /** A version of a document that only counts when the user agrees. */
  | { kind: "proposal"; document: string; version: number; state: Verdict; told: boolean }
  /** Something that the agent may only do when the user agrees. `target` is what it is about. */
  | { kind: "approval"; tool: string; action: string; target: string; input: unknown; state: Verdict }
  | { kind: "error"; text: string }
  | { kind: "stopped" }
  | ({ kind: "usage" } & Spent);

/** What the user has said about something that the agent wants to do. */
export type Verdict = "waiting" | "accepted" | "rejected" | "gone";

/** How far the agent may go without asking, from the least to the most. */
export type Access = "propose" | "ask" | "auto" | "full";

/** What the user has taken back, and the documents that went back with it. */
export type Reverted = { entries: Entry[]; documents: { name: string }[] };

export type Conversation = { id: string; title: string; changed: number; entries: Entry[]; context: Memory | null; reverted?: Reverted };

/** `compacting` while the agent sums up what was said. */
export type ConversationView = { conversation: Conversation; number: number; running: boolean; compacting?: boolean };

/** What going back does to a document. Without a version it goes to the trash. */
export type Change = { name: string; version: number | null };

export type Heading = { id: string; title: string; changed: number; pinned: boolean; archived: boolean };

export type Hit = { id: string; title: string; excerpt: string | null };
/** A document or file with some words in it. */
export type Mention = {
  name: string;
  /** The first passage of a file with them, from 1 on. */
  first: number;
  count: number;
  excerpt: string;
};

/** What is running here. `news` tells in Markdown what this version has brought. */
export type AboutApp = { version: string; news: string; system: string; web_view: string; data: string };
/** A version of Fuku, and what it has brought. */
/** `direct`: Fuku can fetch and install it by itself. */
export type Release = { version: string; news: string; direct?: boolean };
/** Where a notification leads. */
export type Place = { folder: string; conversation: string };

export type Overview = { conversations: Heading[]; documents: string[]; answering: string | null };

export type Event =
  | { kind: "text"; text: string }
  | { kind: "entry"; entry: Entry }
  | { kind: "document"; name: string }
  | { kind: "comments"; name: string }
  | { kind: "context"; context: Memory }
  | { kind: "compacting" };

/** No event means that the agent is done. */
export type Progress = { folder: string; conversation: string; number: number; event: Event | null };

export type Message = { text: string; files: string[]; document: string | null; quote: string | null; skill: string | null; professional: boolean };
/** `approved` are the places of entries that wait for the user and may be done now. */
export type Request = Message & { access: Access; approved?: number[] };

/** `changed` is in seconds since 1970, or 0. */
export type Found = { path: string; size: number; changed: number };
export type Listed = { name: string; version: number; changed: number; chapters: string[]; standing: Standing | null };

export type Stage = "review" | "approved";
/** How far a document has come, and the version that this was said about. Nothing for a draft. */
export type Standing = { stage: Stage; version: number; since: number };

/** Something that the user has to decide. A `remark` only stands somewhere in the text, and not in a list that was made for them. */
export type Point = { place: string; text: string; options: string[]; proposal: string | null; remark: boolean };

/** Where a version comes from: the AI wrote it because of a message, the user did, or they brought an old one back. */
export type Origin = { by: "agent"; conversation: string; message: string } | { by: "user" } | { by: "restored"; from: number };
export type Version = { version: number; changed: number; origin: Origin | null };

/** What a document consists of. `sources` are the files that it cites, and how often. */
export type Facts = {
  words: number;
  chapters: number;
  tables: number;
  rows: number;
  diagrams: number;
  sources: [string, number][];
  versions: Version[];
};

/** A place on a slide, in points. A slide is 960 points wide and 540 points high. */
export type Area = { left: number; top: number; width: number; height: number };
/** Something on a slide. `size` is that of its letters, `loose` tells how much of the usual room is between paragraphs, and
 * `lift` is extra room above the text of a card. `text` is Markdown, and `start` the line of the document below which it
 * begins, or null for text that Fuku has written itself. */
export type SlidePart = Area & {
  size: number;
  loose: number;
  lift: number;
  look: "text" | "card" | "number" | "table" | "drawing";
  text: string;
  start: number | null;
  /** Where a drawing is, without its caption. */
  drawing: Area;
  /** Of the columns of a table, and of its rows. */
  widths: number[];
  heights: number[];
};
export type Slide = {
  scene: Scene;
  kind: "cover" | "chapter" | "content";
  title: SlidePart | null;
  parts: SlidePart[];
  /** What the speaker says. */
  notes: { text: string; start: number }[];
  /** What makes it hard to follow, to be read after "Slide". */
  remarks: string[];
};
/** What a cover says about a document. */
export type FactRole = "title" | "project" | "customer" | "company" | "code" | "projectCode" | "version" | "date" | "status" | "author" | "reviewer" | "approver";
/** What the user says about a text in the file of a company: it stays, it is something about the document, or their own words. */
export type WordChoice = "keep" | { role: FactRole } | { text: string };
export type WordChoices = { texts: Record<string, WordChoice>; start: string | null; contents: boolean | null; layouts?: Partial<Record<Scene, string>> };
/** A Word, Excel or PowerPoint file of a company that documents are written into. */
export type WordTemplate = { name: string; choices: WordChoices };
/** Words behind the text of every page. */
export type Behind = "none" | "draft" | { text: string };
/** `design` is empty for no cover, one of Fuku's own, or the name of a template. An empty `color` is the usual one. */
export type Dress = { design: string; logo: string; color: string; behind: Behind };
/** A line in the history of a document. */
export type ChangeLine = {
  version: string;
  date: string;
  author: string;
  content: string;
  part: string;
  kind: "added" | "modified" | "deleted" | null;
  source: string;
};
/** What a Word file has besides the text of the document. */
export type Front = {
  chosen: Dress;
  /** The same for all documents of the project. */
  everywhere: boolean;
  values: Partial<Record<FactRole, string>>;
  /** Nothing until somebody looks after it. */
  changes: ChangeLine[] | null;
  /** These stand in the text of the document, too. */
  written: FactRole[];
  history: boolean;
  /** An official paper, which has a form of its own. */
  paper: boolean;
  templates: WordTemplate[];
  color: string;
  first: ChangeLine;
  /** What has changed since the last line, in one or with a line for every kind of change. */
  next: { line: ChangeLine; lines: ChangeLine[] };
};
export type NewFront = Pick<Front, "chosen" | "everywhere" | "values" | "changes"> & { choices: WordChoices };
/** The first pages of the file. */
export type ShownFront = {
  pages: WordPage[];
  /** Lines that the content can begin with. The one without a text is the end of the file. */
  starts: { id: string; text: string }[];
  start: string;
  warnings: string[];
  /** The facts and the parts of a history that it has places for. */
  roles: FactRole[];
  history: ChangeLine[] | null;
  fields: (keyof ChangeLine)[];
  contents: boolean;
  /** Width and height of the words on every page that has them. */
  behind: { text: string; sizes: ([number, number] | null)[] } | null;
  pictures: Record<string, string>;
  /** The whole file in Base64, when it is a PDF in the look of Fuku. */
  pdf: string | null;
  /** Those of an Excel file, which has no pages. */
  sheets: ShownSheet[];
  /** The first slides of a PowerPoint file, the layouts that the file has, and those that are used. */
  deck: { deck: Deck; pages: Backdrops["pages"]; layouts: { id: string; name: string }[]; chosen: Partial<Record<Scene, string>> } | null;
};
export type ShownSheet = {
  name: string;
  /** In letters. */
  widths: number[];
  rows: { text: string; across: number; down: number; fill: string | null; bold: boolean; counted: boolean }[][];
  /** Rows that are not shown. */
  more: number;
};
/** A text on the first pages that is different in every document. */
export type WordSpot = { id: string; role: FactRole | null; missing: boolean };
/** Lengths on pages of Word are in points. */
export type WordText = {
  text: string;
  size: number;
  font: string | null;
  color: string | null;
  back: string | null;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  caps: boolean;
  /** Small letters are written as capitals of their height. */
  smallCaps: boolean;
  raise: "super" | "sub" | null;
  /** More space between the letters. */
  spread: number;
  /** The number of a note at the end of the page, from 0. */
  note: number | null;
  spot: WordSpot | null;
  varies: WordVaries | null;
  /** Where a citation leads to. */
  cite?: Citation;
};
/** What only finished pages know: their number, how many there are, or the heading of a level. */
export type WordVaries = "page" | "pages" | { heading: number } | { pageOf: string };
/** Top, right, bottom and left. */
type Sides<Side> = [Side, Side, Side, Side];
/** A picture, a shape, a box with text, or several of them. */
export type WordThing = {
  width: number;
  height: number;
  x: number;
  y: number;
  flow: "inline" | "over" | "block" | "left" | "right";
  /** Of the blocks on the page, the one that it goes along with. Nothing for what is on every page. */
  beside: number | null;
  /** Whether the text stands on top of it. */
  behind: boolean;
  /** Clockwise, in degrees. */
  turn: number;
  /** From left to right, and from top to bottom. */
  flip: [boolean, boolean];
  picture: string | null;
  /** What it shows, in words. */
  words: string | null;
  /** How much of the picture is cut off, as parts of its size. */
  crop: Sides<number>;
  unseen: { kind: "chart" | "object" | "picture"; name: string } | null;
  /** Words that fill all of the room. */
  art: { text: string; color: string; opacity: number } | null;
  fill: string | null;
  line: string | null;
  thick: number;
  dashes: number[];
  /** The outline. Rectangles have none. */
  path: string | null;
  /** More lines inside of the shape. */
  inner: string | null;
  /** Arrow heads. */
  tips: string | null;
  /** Between the edge and the text. */
  inset: Sides<number>;
  stands: "" | "top" | "center" | "bottom";
  /** For text that stands on its side. */
  turned: "up" | "down" | null;
  /** Whether the lines of its text go on past its sides. */
  wide: boolean;
  blocks: WordBlock[];
  inside: WordThing[];
};
export type WordPiece =
  | ({ kind: "text" } & WordText)
  | { kind: "tab"; stop: number | null; align: "left" | "center" | "right"; leader: boolean }
  | ({ kind: "thing" } & WordThing);
export type WordLine = {
  /** The lines of the document that it was made from, as `3-5`. Only where Fuku shows one of its own. */
  lines: string | null;
  /** Names by which other places of the text find it. */
  marks?: string[];
  /** What the paragraph is called where the text of the file is read. In samples, only those that the content can begin with have one. */
  id: string | null;
  align: "left" | "center" | "right" | "justify";
  before: number;
  after: number;
  /** Times the height of the letters, or in points if it is fixed. */
  leading: number;
  fixed: boolean;
  /** Whether higher letters still get more than that. */
  least: boolean;
  left: number;
  right: number;
  first: number;
  label: WordText | null;
  fill: string | null;
  rules: Sides<string | null>;
  /** Whether the paragraph above and the one below stand in the same box. */
  joined: [boolean, boolean];
  size: number;
  font: string | null;
  pieces: WordPiece[];
  /** The depth of a heading, from 1. */
  heading: number | null;
  /** Whether it stands on the same page as what follows, and whether all of it stands on one page. */
  keep: [boolean, boolean];
  /** Whether it was the first on its page when the file was written. */
  turned: boolean;
  /** Whether the paragraph goes on on the next page. */
  goesOn?: boolean;
};
export type WordCell = {
  columns: number;
  rows: number;
  fill: string | null;
  /** Top, right, bottom and left. */
  lines: (string | null)[];
  align: "top" | "middle" | "bottom";
  /** To the left and to the right. */
  padding: [number, number];
  /** Above and below. */
  room: [number, number];
  turned: "up" | "down" | null;
  blocks: WordBlock[];
};
export type WordRow = {
  /** See `WordLine`. */
  lines: string | null;
  id: string | null;
  height: number;
  /** Whether it stands on every page that the table goes on on. */
  head: boolean;
  whole: boolean;
  turned: boolean;
  cells: WordCell[];
};
export type WordTable = { widths: number[]; align: "left" | "center" | "right"; indent: number; rows: WordRow[]; lines?: [number, number] };
export type WordBlock = ({ kind: "line" } & WordLine) | ({ kind: "table" } & WordTable);
/** Lines around a page: how far from its edges they are, and the four of them. Both begin at the top and go on to the right. */
export type WordFrame = { sides: Sides<number>; lines: Sides<string | null> };
/** What stands around the text. */
export type WordAround = { header: WordBlock[]; footer: WordBlock[]; loose: WordThing[] };
export type WordPage = WordAround & {
  width: number;
  height: number;
  margins: Sides<number>;
  edges: [number, number];
  /** Behind everything. */
  fill: string | null;
  body: WordBlock[];
  frame: WordFrame | null;
  /** The same for the pages that the text goes on on, if it is something else there. */
  next: WordAround | null;
  /** Where the text stands on a page that it does not fill. */
  stands: "" | "top" | "center" | "bottom";
  /** The number of the page, if the pages are counted anew from here. */
  starts: number | null;
  /** How Word names the way in which they are counted. */
  count: string;
};

/** How cells look. Lengths are in points. */
export type CellLook = {
  number: boolean;
  font: string | null;
  size: number;
  color: string | null;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  fill: string | null;
  lines: Sides<string | null>;
  align: "left" | "center" | "right" | "justify" | "fill";
  stands: "top" | "middle" | "bottom";
  wraps: boolean;
  indent: number;
  /** Against the clock, in degrees. 255 is for letters that stand on top of each other. */
  turn: number;
};
/** The column, the number of the look, and the text. Nothing stands for a formula whose result is not known. Text with
 * several looks is there once more in its parts. */
export type BookCell = [column: number, look: number, text: string | null, parts?: WordText[]];
/** Rows about whose height nothing is said are as high as their text. */
export type BookRow = { row: number; height: number | null; cells: BookCell[] };
export type BookSheet = {
  name: string;
  hidden: boolean;
  /** Of its tab. */
  color: string | null;
  /** Whether thin lines stand between the cells. */
  ruled: boolean;
  /** How many columns and rows stay in their places. */
  frozen: [number, number];
  /** Hidden ones have none. */
  widths: number[];
  usual: number;
  rows: BookRow[];
  /** Cells that are one: the column and the row of the first, and how many there are across and down. */
  joined: [column: number, row: number, across: number, down: number][];
  things: { column: number; row: number; thing: WordThing }[];
  notes: [column: number, row: number, text: string][];
  /** Rows that are not shown. */
  more: number;
};
export type Book = { sheets: BookSheet[]; looks: CellLook[] };
export type WordPaper = { pages: WordPage[]; notes: WordBlock[][] };
export type Slideshow = { slides: { page: WordPage; hidden: boolean; notes: string }[] };
type WithPictures = { pictures: Record<string, string> };
/** A document as its Word file shows it. `labels` are what stands in the text for each citation. */
export type DocumentPaper = WordPaper & WithPictures & { labels: Record<string, Citation> };
/** Numbers are kept as they are written in the file. */
export type ApiRules = {
  min?: string;
  max?: string;
  above?: string;
  below?: string;
  shortest?: string;
  longest?: string;
  fewest?: string;
  most?: string;
  step?: string;
  pattern?: string;
  default?: string;
  values?: string[];
  nullable?: boolean;
  unique?: boolean;
};
export type ApiField = {
  place: "path" | "query" | "header" | "cookie" | "body";
  /** With the way to it, for example `items[].price`. */
  name: string;
  kind: string;
  about: string;
  /** Null when the file does not say it. */
  required: boolean | null;
  rules: ApiRules;
  example: string;
  /** The variant that it belongs to, when there are several. */
  only: string;
  readOnly: boolean;
  writeOnly: boolean;
  deprecated: boolean;
  file: string;
  line: number;
};
export type ApiContent = {
  form: string;
  about: string;
  required: boolean | null;
  kind: string;
  fields: ApiField[];
  /** Whether fields that lie deeper were left out. */
  cut: boolean;
  example: string;
};
export type ApiAnswer = { status: string; about: string; headers: ApiField[]; content: ApiContent[]; file: string; line: number };
export type ApiCall = {
  method: string;
  path: string;
  name: string;
  id: string;
  about: string;
  group: string;
  deprecated: boolean;
  auth: string[];
  inputs: ApiField[];
  body: ApiContent[];
  answers: ApiAnswer[];
  checks: string[];
  /** Whether only what is above `inputs` is known, because the file is so large. */
  partial: boolean;
  /** The file that the lines are in, when it is another one. */
  file: string;
  first: number;
  last: number;
};
type ApiNamed = { name: string; about: string };
/** What an OpenAPI, Swagger or Postman file describes. */
export type ApiFile = {
  form: string;
  title: string;
  version: string;
  about: string;
  servers: ApiNamed[];
  auth: ApiNamed[];
  groups: ApiNamed[];
  calls: ApiCall[];
  variables: ApiNamed[];
  elsewhere: string[];
  missing: string[];
};
/** A file as it looks in the program that it was made with. */
export type Sight =
  | ({ kind: "word" } & WordPaper & WithPictures)
  | ({ kind: "book" } & Book & WithPictures)
  | ({ kind: "slides" } & Slideshow & WithPictures)
  /** In Base64. */
  | { kind: "pdf"; data: string }
  | { kind: "markdown"; text: string }
  | ({ kind: "api" } & ApiFile)
  /** Nothing but its text can be shown. */
  | { kind: "text" };

/** `color` is that of the cover and of titles, `tint` that of cards. */
export type Deck = {
  slides: Slide[];
  font: string;
  color: string;
  tint: string;
  footer: string;
  numbers: boolean;
  /** Of a slide, in points. */
  width: number;
  height: number;
  /** What the PowerPoint file of a company says. Nothing for slides in the look of Fuku. */
  stage: Staged | null;
};
/** The layouts that slides are for. An open one has a title above anything else than one text. */
export type Scene = "cover" | "chapter" | "content" | "open";
/** A place for words on a layout, in points. */
export type SlideSpot = Area & {
  size: number;
  font: string | null;
  color: string;
  bold: boolean;
  caps: boolean;
  align: "left" | "center" | "right" | "justify";
  stands: "top" | "center" | "bottom";
};
type Ink = { css: string };
export type Staged = {
  key: string;
  boards: Record<Scene, { title: SlideSpot; body: SlideSpot | null; footer: SlideSpot | null; number: SlideSpot | null }>;
  paint: { text: Ink; head: Ink; card: Ink; band: Ink; above: Ink; line: Ink };
};
/** What stands behind the words of slides. */
export type Backdrops = { pages: Partial<Record<Scene, WordPage>>; pictures: Record<string, string> };

/** `level` is the depth of a heading or of a group of rows, `mark` a number or bullet in front of the text. */
export type Passage = { text: string; level: number; mark: string; place: string | null; row: number | null; at: string | null };
/** `place` is a page, a sheet or a slide, `row` that of a sheet, and `at` what the paragraph is called on the pages of a Word file. */
export type Reading = { lines: boolean; passages: Passage[] };

/** `origin` is about this version, and missing when nobody knows. `bare` is the text without its sources, line by line, if it has any. */
export type Document = {
  name: string;
  text: string;
  version: number;
  latest: number;
  standing: Standing | null;
  origin: Origin | null;
  bare: string | null;
  proposal: number | null;
};

/** `pdf` is in Base64, and missing when there are problems. `notices` are about its look. */
export type Preview = { pdf: string | null; sources: string[]; problems: string[]; notices: string[] };

export type Role = "ba" | "tester" | "common";

export type Reference = {
  key: string;
  place: string;
  /** Whether all projects use it. */
  everywhere: boolean;
  /** Whether Fuku keeps it for the single files that were added in this project. */
  own: boolean;
  /** Nothing when the folder cannot be opened now. */
  files: Found[] | null;
};
/** `output` has the names of the files that it can make, the usual one first. `summary` is for the user, `description` for the AI. */
export type Skill = {
  id: string;
  title: string;
  summary: string;
  description: string;
  role: Role;
  example: string;
  output: string[];
  instructions: string;
  own: boolean;
  source: string | null;
};

/** Something that is or can be installed. */
export type Extension = {
  key: string;
  kind: "skill" | "service" | "plugin";
  origin: "built-in" | "fuku" | "community" | "own";
  title: string;
  description: string;
  category: string;
  author: string;
  licence: string;
  page: string | null;
  installed: boolean;
  /** Whether projects use it that have no choice of their own. */
  everywhere: boolean;
  /** Whether the open project uses it. */
  on: boolean;
  members: string[];
  service: Reachable | null;
};
/** A service that is to be connected. */
export type Offered = { title: string; address: string };
export type Reachable = {
  place: string;
  way: "open" | "key" | "account" | "library";
  ready: boolean;
  abilities: Ability[];
  allowed: string[];
  /** The client the user has to bring. With `shared`, Fuku knows what to ask for with it. */
  client: { kept: boolean; shared: boolean } | null;
  /** Whether to ask for the right to change something too. */
  writes: boolean;
};
export type Ability = { name: string; title: string; description: string; reads: boolean };
export type Added = { keys: string[]; titles: string[]; left_out: string[] };

/** `description` says in words what `svg` shows. */
/** The remarks tell what is hard to read in it. */
export type Drawing = { svg: string; description: string; remarks: string[] };

/** Something noted about a part of a document. `by` is missing for what the user has noted. No quote when it is about
 * the whole document. The `correction` is what somebody wrote instead of some words. */
export type Comment = { quote: string; text: string; by?: string; correction?: { before: string; after: string } };
/** A comment and what takes its place. New ones take nobody's, and nothing takes that of a deleted one. */
export type NewComment = [Comment | null, Comment | null];

/** An answer to something that is open in a document. */
export type Reply = { question: string; answer: string; by: string | null };
/** Something in a cell that was empty, with the row that it stands in and the name of the column. */
export type Filled = { row: string; column: string; text: string };
/** What is in a file that was made from a document and has come back. No version when it cannot be compared. */
export type Returned = { version: number | null; comments: Comment[]; replies: Reply[]; filled: Filled[] };

/** An answer that has been given, and the documents with the question. */
export type Answered = { question: string; answer: string; by: string | null; documents: string[]; place: string; time: number };
/** Something open, with all documents that have it. The first one is that of the place. */
export type Asked = Point & { documents: string[]; before: Answered | null };
export type Questions = { open: Asked[]; answered: Answered[] };
/** A question as it stands in the file for the customer. One with a date has been answered. */
export type Posed = {
  question: string;
  options: string[];
  /** What can be picked as the answer. */
  choices: string[];
  proposal: string | null;
  answer: string;
  by: string | null;
  documents: string[];
  place: string;
  date: string | null;
};
/** The answers in a file: to what is open, in its words, and to something else. */
export type Replies = { known: Reply[]; unknown: Reply[] };

/** What one source says about something. `says` is short enough to compare. */
export type Side = { source: string; quote: string; says: string };
export type Stand = "open" | "settled" | "dismissed";
/** Something that sources say differently. There is a spot for each side, or none when its words are gone. */
export type Conflict = {
  id: number;
  about: string;
  sides: Side[];
  effect: string;
  proposal: string;
  serious: boolean;
  stand: Stand;
  decision: string;
  time: number;
  spots: ({ document: boolean; range: [number, number] | null; place: string } | null)[];
};

export type Mark = "passed" | "failed" | "blocked" | "skipped";
export type Severity = "critical" | "high" | "medium" | "low";
/** What came out when a test was run. Fuku gives the id of the bug and the time. */
export type Outcome = { mark: Mark; actual: string; step: number | null; severity: Severity | null; pictures: string[]; bug: string; time: number };
/** What a test case says. */
export type Wording = {
  id: string;
  group: string[];
  title: string;
  about: string;
  before: string;
  steps: { action: string; data: string; expected: string }[];
  priority: string;
};
/** Why a test is chosen, or why not. `id` is the requirement, or the run for a result. */
export type Reason = {
  cause: "failed" | "blocked" | "open" | "new" | "reworded" | "named" | "changed" | "added" | "related" | "covered" | "gone" | "judged";
  id: string;
  other: string;
};
export type Test = Wording & { document: string; outcome: Outcome | null; earlier: Outcome | null; why: Reason[] };
export type AboutRun = { name: string; build: string; place: string; tester: string };
type RunFacts = AboutRun & { id: string; started: number; finished: number | null; repeats: string | null };
export type RunCounts = { all: number } & Record<Mark, number>;
export type RunListing = RunFacts & { counts: RunCounts; changed: number };
/** `stale` has the places of tests without a result that read differently in their document now. */
export type Run = RunFacts & { since: string | null; tests: Test[]; stale: number[] };
export type Testable = { document: string; version: number; tests: Wording[] };
/** Where the tests of a new run come from: documents, or another run. */
export type RunChoice =
  | { documents: RunPick[] }
  /** The same because of what has changed since a run or a baseline, by its name. */
  | { changes: [string, RunPick[]] }
  | { again: [string, number[]] };
export type RunPick = { document: string; version: number; at: number[]; why?: Reason[][] };
/** Why a place is touched. `id` is the requirement, or the words for `says`. */
export type Ground = { tie: "itself" | "detail" | "names" | "says" | "through"; id: string; other: string };
/** A place that a change touches. `near` ones are not only touched through something else. */
export type Affected = Subject & {
  sort: "requirement" | "chapter" | "diagram" | "screen" | "slide" | "test" | "file";
  /** The chapter around a picture. */
  within: string;
  near: boolean;
  why: Ground[];
  /** The line that names it. */
  quote: string;
};
export type Impact = {
  places: Affected[];
  /** Requirements that the change may be about. */
  suggested: Subject[];
  /** Words of the change that the project has as well. */
  phrases: string[];
  requirements: Subject[];
};
/** What tests are chosen for: what has changed since a run or a baseline, by its id. */
export type Since = { run: string } | { baseline: string };
/** A test, and whether it should be run again. `late` has the requirements that have changed since it was written. */
export type Candidate = Pick<Wording, "id" | "title" | "group" | "priority"> & {
  document: string;
  version: number;
  at: number;
  chosen: boolean;
  why: Reason[];
  late: string[];
  last: { run: string; mark: Mark; time: number } | null;
};
/** A requirement that has changed, that the user has named, or that builds on those in `through`. */
export type Touched = Subject &
  Pick<Altered, "before" | "now"> & { fate: Shift["fate"]; named: boolean; through: string[]; /** How many name it. */ tests: number; testable: boolean };
export type Proposal = {
  /** The name of what it is compared with. */
  since: string;
  tests: Candidate[];
  touched: Touched[];
  /** Changed, but without an id. */
  chapters: Subject[];
  /** Files with requirements, which cannot be compared. */
  files: string[];
  requirements: Subject[];
};

export type Matter =
  | "question"
  | "comment"
  | "conflict"
  | "outdated"
  | "stale"
  | "leftover"
  | "lost"
  | "repeated"
  | "empty"
  | "diagram"
  | "assumed"
  | "untested"
  | "loose"
  | "unclear"
  | "term"
  | "absent"
  | "slide";
/** One thing to look at before a document leaves the team. */
export type Finding = {
  text: string;
  said: string;
  /** The chapter. */
  place: string;
  /** What it is about, if that has an id. */
  id: string;
  /** Words that stand there. */
  quote: string;
  /** The user has said that it can stay. */
  accepted: boolean;
};
export type Checked = {
  matter: Matter;
  /** Whether a reader outside of the team would stumble over it. */
  serious: boolean;
  /** Whether there was anything to compare with. */
  possible: boolean;
  findings: Finding[];
};

/** A source that is no longer what it was when the document was written. */
export type Outdated = {
  path: string;
  first: number;
  last: number;
  text: string;
  now: { kind: "moved"; first: number; last: number } | { kind: "changed"; text: string } | { kind: "missing" };
};

/** What a part of a document is about. */
export type Subject = {
  /** Empty for a chapter, which only has a name. */
  id: string;
  name: string;
  /** The document, or a file of the project. */
  document: string;
  /** The number of the passage in a file. */
  place: number | null;
};

/** What names a requirement. `since` is the version of the requirement that it was written for, when it says something else now. */
export type Link = Subject & { test: boolean; since: number | null };

/** Something with an id that is not a test, such as a requirement. */
export type Traced = Subject & {
  version: number | null;
  /** Whether tests name things of its kind. */
  testable: boolean;
  links: Link[];
};

/** Something that names no requirement, although it should, or ids that no document has. */
export type Loose = Subject & { test: boolean; missing: string[] };

export type Baseline = { id: string; name: string; note: string; made: number; documents: { name: string; version: number; now: string }[] };
/** What a document says about something: a line for each heading, for each paragraph, and for each row, with bars between
 * its cells. A row alone comes with the names of the columns. */
export type Told = { text: string; names: string[] };
/** What became of a part of a document. Nothing stands where it was not there. */
export type Altered = { id: string; name: string; before: Told | null; now: Told | null };
export type Shift = { name: string; was: string | null; fate: "same" | "changed" | "new" | "gone"; before: number | null; now: number | null; altered: Altered[] };
export type Term = { name: string; meaning: string; avoid: string[] };
/** A word that documents use instead of a term. */
export type Misused = { name: string; word: string; count: number };
export type Wanted = { text: string; exact: boolean; within: boolean };
export type Places = { document: string; version: number; places: { before: string; words: string; after: string }[] };
export type Fault = "vague" | "escape" | "several" | "unmeasured" | "short" | "long" | "twice" | "unaccepted";
export type Quality = Subject & { remarks: { fault: Fault; words: string }[] };
export type Tracing = { items: Traced[]; loose: Loose[]; tests: number };

/** What a document can be written for. */
export type Program = "azure_tests" | "testrail" | "xray" | "zephyr" | "steps" | "jira" | "azure_boards" | "gherkin" | "web" | "prototype" | "markdown";
export type Process = "agile" | "scrum" | "basic" | "cmmi";
/** What the user has chosen for the file. `ids`: titles begin with the id. `area`: where new tests belong in Azure DevOps. */
export type Wishes = { area: string; process: Process; kinds: string[]; ids: boolean; vietnamese: boolean; sources: boolean };
/** What a document has for other programs. `kinds` are those of its ids, `usual` the ones that Fuku would take. */
export type Holds = { screens: number; tests: number; criteria: number; kinds: { name: string; count: number; usual: boolean }[] };
/** A file for another program: its first rows, or how its text starts. */
export type Handed = { size: number; ending: string; counts: string; rows: string[][]; text: string; remarks: string[] };

export type Deleted = { id: string; kind: "document" | "conversation" | "run"; name: string; deleted: number };

export type About = { name: string; role: string; organisation: string; wishes: string };

/** How exported Word and PowerPoint files look. Without a font of their own, slides have that of the other documents. */
export type Look = {
  font: string;
  size: number;
  spacing: number;
  margins: "usual" | "official" | "narrow";
  header: string;
  numbers: boolean;
  slide_font: string;
  slide_color: string;
};

export type Preferences = {
  /** Of the interface. The AI answers in it. */
  language: Language;
  effort: Effort | null;
  about: About;
  compact: boolean;
  /** How full the model's memory is then, in percent. */
  compact_at: number;
  length: "short" | "usual" | "long";
  /** What the AI does when something is not clear. */
  doubt: "ask" | "usual" | "assume";
  check: boolean;
  /** Shows the outline of a long document before it is written. */
  outline: boolean;
  awake: boolean;
  /** Names or patterns of files that no AI may see. */
  private: string[];
  word: Look;
};

/** An answer of some time ago. Earlier versions did not keep everything. */
export type Taken = Spent & { time: number; project: string };

export type Usage = {
  /** Of the last year. */
  answers: Taken[];
  /** `used` is 1 when nothing is left. */
  limits: { period: "session" | "week"; used: number; resets: number }[];
};

/** What goes wrong is told in the language of the user. */
const invoke = <T>(name: string, given?: Record<string, unknown>): Promise<T> =>
  call<T>(name, given).catch((error: unknown) => {
    write("WARN", name, typeof error === "string" ? error : String(error));
    throw typeof error === "string" ? core(error) : error;
  });

const said = (entry: Entry): Entry => {
  if (entry.kind === "error") return { ...entry, text: core(entry.text) };
  if (entry.kind === "tool") return { ...entry, target: named(entry.target) };
  if (entry.kind === "approval") return { ...entry, target: named(entry.target) };
  if (entry.kind === "user") return { ...entry, skill: entry.skill && named(entry.skill) };
  return entry;
};
const added = (one: Added): Added => ({ ...one, titles: one.titles.map(named), left_out: one.left_out.map(core) });
const remarked = (deck: Deck): Deck => ({ ...deck, slides: deck.slides.map((slide) => ({ ...slide, remarks: slide.remarks.map(core) })) });
const headed = <T extends { title: string }>(one: T): T => ({ ...one, title: titled(one.title) });

export const api = {
  setDeveloper: (detailed: boolean, keepLatex: boolean) => invoke<void>("set_developer", { detailed, keepLatex }),
  logLines: () => invoke<Line[]>("log_lines"),
  clearLog: () => invoke<void>("clear_log"),
  exportLog: (path: string, lines: string) => invoke<void>("export_log", { path, lines }),
  openLog: () => invoke<void>("open_log"),
  renewLatex: () => invoke<void>("renew_latex"),
  /** The first one is in use. */
  connections: () => invoke<Connection[]>("connections"),
  services: () => invoke<Service[]>("services"),
  /** Tries a connection and uses it from then on. Returns false when the user cancelled. */
  connect: (connection: Connection, key: string | null) => invoke<boolean>("connect", { connection, key }),
  switchConnection: (connection: Connection) => invoke<void>("switch_connection", { connection }),
  deleteConnection: (connection: Connection) => invoke<void>("delete_connection", { connection }),
  models: (connection: Connection, key: string | null) => invoke<Model[]>("models", { connection, key }),
  detect: () => invoke<Detected>("detect"),
  claudeState: () => invoke<ClaudeState>("claude_state"),
  installClaude: () => invoke<boolean>("install_claude"),
  openClaude: () => invoke<void>("open_claude"),
  signIn: () => invoke<boolean>("sign_in"),
  /** Opens the page where a service gives out keys. */
  openPage: (service: string) => invoke<void>("open_page", { service }),
  /** Opens a page about Fuku itself. A report of a problem can begin with a text. */
  openOwnPage: (page: "home" | "releases" | "privacy" | "issues", text?: string) => invoke<void>("open_own_page", { page, text }),
  cancel: () => invoke<void>("cancel"),
  recentProjects: () => invoke<string[]>("recent_projects"),
  openProject: (folder: string) => invoke<void>("open_project", { folder }),
  forgetProject: (folder: string) => invoke<void>("forget_project", { folder }),
  overview: (folder: string) => invoke<Overview>("overview", { folder }).then((found) => ({ ...found, conversations: found.conversations.map(headed) })),
  conversation: (folder: string, id: string) =>
    invoke<ConversationView>("conversation", { folder, id }).then((view) => ({
      ...view,
      conversation: { ...headed(view.conversation), entries: view.conversation.entries.map(said) },
    })),
  deleteConversation: (folder: string, id: string) => invoke<string>("delete_conversation", { folder, id }),
  /** Returns the id of a new conversation that goes on after the entry at `index`. */
  forkConversation: (folder: string, id: string, index: number) => invoke<string>("fork_conversation", { folder, id, index }),
  exportConversation: (folder: string, id: string, file: string) => invoke<void>("export_conversation", { folder, id, file }),
  changesSince: (folder: string, id: string, index: number) => invoke<Change[]>("changes_since", { folder, id, index }),
  /** Goes back to the moment before the message at `index`, with the messages, with some documents, or with both. */
  revert: (folder: string, id: string, index: number, messages: boolean, documents: string[]) => invoke<void>("revert", { folder, id, index, messages, documents }),
  unrevert: (folder: string, id: string) => invoke<void>("unrevert", { folder, id }),
  compact: (folder: string, id: string) => invoke<void>("compact", { folder, id }),
  keepAnswer: (folder: string, title: string, text: string) => invoke<string>("keep_answer", { folder, title, text }),
  renameConversation: (folder: string, id: string, name: string) => invoke<void>("rename_conversation", { folder, id, name }),
  pinConversation: (folder: string, id: string, pinned: boolean) => invoke<void>("pin_conversation", { folder, id, pinned }),
  archiveConversation: (folder: string, id: string, archived: boolean) => invoke<void>("archive_conversation", { folder, id, archived }),
  searchConversations: (folder: string, text: string) => invoke<Hit[]>("search_conversations", { folder, text }).then((hits) => hits.map(headed)),
  searchDocuments: (folder: string, text: string) => invoke<Mention[]>("search_documents", { folder, text }),
  searchFiles: (folder: string, text: string) => invoke<Mention[]>("search_files", { folder, text }),
  instructions: (folder: string) => invoke<string>("instructions", { folder }),
  saveInstructions: (folder: string, text: string) => invoke<void>("save_instructions", { folder, text }),
  /** `rewind` is the entry of an earlier message that this one replaces. */
  send: (folder: string, conversation: string | null, message: Request, rewind: number | null = null) =>
    invoke<string>("send", { folder, conversation, rewind, message }),
  /** Decides about what the agent proposes for a document. `text` is what the user has left of it. Waiting takes the decision back. */
  decide: (folder: string, name: string, version: number, verdict: Verdict, text: string | null, conversation: string | null) =>
    invoke<void>("decide", { folder, name, version, verdict, text, conversation }),
  files: (folder: string) => invoke<Found[]>("files", { folder }),
  readFile: (folder: string, path: string) => invoke<Reading>("read_file", { folder, path }),
  /** Everything about one call in the description of an API. */
  apiCall: (folder: string, path: string, { file, first, method }: ApiCall) => invoke<ApiCall>("api_call", { folder, path, place: [file, first, method] }),
  viewFile: (folder: string, path: string) => invoke<Sight>("view_file", { folder, path }),
  /** Opens a file of the project in the program that the computer has for it. */
  openSource: (folder: string, path: string) => invoke<void>("open_source", { folder, path }),
  attach: (folder: string, file: string) => invoke<string>("attach", { folder, file }),
  /** The address of a picture of the project. */
  picture: (folder: string, path: string) => invoke<string>("picture", { folder, path }),
  /** What the window shows, as PNG in Base64. */
  capture: () => invoke<string>("capture"),
  pastePicture: (folder: string, name: string, data: string) => invoke<string>("paste_picture", { folder, name, data }),
  pasteText: (folder: string, text: string) => invoke<string>("paste_text", { folder, text }),
  document: (folder: string, name: string, version: number | null) => invoke<Document>("document", { folder, name, version }),
  slides: (folder: string, name: string, version: number | null, sources: boolean) => invoke<Deck>("slides", { folder, name, version, sources }).then(remarked),
  /** The slides of a text that is not saved yet. */
  drawSlides: (folder: string, name: string, text: string) => invoke<Deck>("draw_slides", { folder, name, text }).then(remarked),
  backdrops: (folder: string, name: string) => invoke<Backdrops | null>("backdrops", { folder, name }),
  previewDocument: (folder: string, name: string, version: number | null, sources: boolean) =>
    invoke<Preview>("preview_document", { folder, name, version, sources }).then((found) => ({
      ...found,
      problems: found.problems.map(core),
      notices: found.notices.map(core),
    })),
  /** The pages of the Word file that the user would get. */
  viewDocument: (folder: string, name: string, version: number | null, sources: boolean) => invoke<DocumentPaper>("view_document", { folder, name, version, sources }),
  restoreDocument: (folder: string, name: string, version: number) => invoke<void>("restore_document", { folder, name, version }),
  deleteDocument: (folder: string, name: string) => invoke<string>("delete_document", { folder, name }),
  saveDocument: (folder: string, name: string, version: number, text: string) => invoke<void>("save_document", { folder, name, version, text }),
  renameDocument: (folder: string, name: string, next: string) => invoke<void>("rename_document", { folder, name, new: next }),
  duplicateDocument: (folder: string, name: string) => invoke<string>("duplicate_document", { folder, name }),
  /** `said` is how the core says it, by which it is accepted. */
  readiness: (folder: string, name: string) =>
    invoke<Checked[]>("readiness", { folder, name }).then((all) =>
      all.map((one) => ({ ...one, findings: one.findings.map((finding) => ({ ...finding, said: finding.text, text: core(finding.text) })) })),
    ),
  acceptFindings: (folder: string, name: string, matter: Matter, texts: string[], accepted: boolean) =>
    invoke<void>("accept_findings", { folder, name, matter, texts, accepted }),
  /** Which documents of the whole project name which requirements. */
  baselines: (folder: string) => invoke<Baseline[]>("baselines", { folder }),
  makeBaseline: (folder: string, name: string, note: string) => invoke<Baseline>("make_baseline", { folder, name, note }),
  changeBaseline: (folder: string, id: string, name: string, note: string) => invoke<void>("change_baseline", { folder, id, name, note }),
  deleteBaseline: (folder: string, id: string) => invoke<void>("delete_baseline", { folder, id }),
  /** Without `to`, with the documents as they are now. */
  compareBaseline: (folder: string, id: string, to: string | null) => invoke<Shift[]>("compare_baseline", { folder, id, to }),
  exportChanges: (folder: string, id: string, to: string | null, file: string) => invoke<void>("export_changes", { folder, id, to, file }),
  /** Returns what is wrong with those that are left out. */
  exportBaseline: (folder: string, id: string, sources: boolean, file: string) =>
    invoke<string[]>("export_baseline", { folder, id, sources, file }).then((problems) => problems.map(core)),
  terms: (folder: string) => invoke<Term[]>("terms", { folder }),
  saveTerms: (folder: string, terms: Term[]) => invoke<void>("save_terms", { folder, terms }),
  misusedWords: (folder: string) => invoke<Misused[]>("misused_words", { folder }),
  places: (folder: string, wanted: Wanted) => invoke<Places[]>("places", { folder, wanted }),
  /** Returns the documents that were changed, with the versions they had before. */
  replaceText: (folder: string, wanted: Wanted, text: string, picked: { document: string; version: number; places: number[] }[]) =>
    invoke<[string, number][]>("replace_text", { folder, wanted, text, picked }),
  qualities: (folder: string) => invoke<Quality[]>("qualities", { folder }),
  tracing: (folder: string) => invoke<Tracing>("tracing", { folder }),
  /** What a document says about an id, in its newest version or in another one. */
  tracedText: (folder: string, name: string, id: string, version: number | null) => invoke<Told>("traced_text", { folder, name, id, version }),
  /** These still fit, although the requirements that they name have changed. */
  confirmLinks: (folder: string, links: { document: string; id: string; requirement: string }[]) => invoke<void>("confirm_links", { folder, links }),
  exportTracing: (folder: string, file: string) => invoke<void>("export_tracing", { folder, file }),
  comments: (folder: string, name: string) => invoke<Comment[]>("comments", { folder, name }),
  saveComments: (folder: string, name: string, comments: Comment[]) => invoke<void>("save_comments", { folder, name, comments }),
  /** Changes single comments. Returns all that the document has then. */
  changeComments: (folder: string, name: string, changes: NewComment[]) => invoke<Comment[]>("change_comments", { folder, name, changes }),
  /** Writes the corrections in these comments into the document. Returns how many could be written. */
  takeCorrections: (folder: string, name: string, comments: Comment[]) => invoke<number>("take_corrections", { folder, name, comments }),
  /** What somebody has noted and changed in a file that was made from a document. */
  returned: (folder: string, name: string, file: string) =>
    invoke<Returned>("returned", { folder, name, file }).then((found) => ({
      ...found,
      comments: found.comments.map((one) => ({ ...one, text: noted(one.text), by: one.by && named(one.by) })),
    })),
  takeReturned: (folder: string, name: string, comments: Comment[], filled: Filled[]) => invoke<void>("take_returned", { folder, name, comments, filled }),
  /** What is open in all documents, and what has been answered. */
  questions: (folder: string) => invoke<Questions>("questions", { folder }),
  keepAnswers: (folder: string, answers: Answered[]) => invoke<void>("keep_answers", { folder, answers }),
  forgetAnswer: (folder: string, answer: Answered) => invoke<void>("forget_answer", { folder, answer }),
  conflicts: (folder: string) =>
    invoke<Conflict[]>("conflicts", { folder }).then((all) =>
      all.map((one) => ({ ...one, spots: one.spots.map((spot) => spot && { ...spot, place: core(spot.place) }) })),
    ),
  settleConflicts: (folder: string, settled: Pick<Conflict, "id" | "stand" | "decision">[]) => invoke<void>("settle_conflicts", { folder, settled }),
  /** Documents with test cases. */
  testable: (folder: string) => invoke<Testable[]>("testable", { folder }),
  runs: (folder: string) => invoke<RunListing[]>("runs", { folder }),
  run: (folder: string, id: string) => invoke<Run>("run", { folder, id }),
  /** Returns the id. */
  startRun: (folder: string, about: AboutRun, choice: RunChoice) => invoke<string>("start_run", { folder, about, choice }),
  impact: (folder: string, change: string, named: string[], words: string[]) => invoke<Impact>("impact", { folder, change, named, words }),
  retest: (folder: string, since: Since | null, named: string[]) => invoke<Proposal>("retest", { folder, since, named }),
  refreshRun: (folder: string, id: string) => invoke<Run>("refresh_run", { folder, id }),
  markTests: (folder: string, id: string, places: number[], outcome: Outcome | null) => invoke<Run>("mark_tests", { folder, id, places, outcome }),
  changeRun: (folder: string, id: string, { name, build, place, tester }: AboutRun, finished: boolean) =>
    invoke<void>("change_run", { folder, id, about: { name, build, place, tester }, finished }),
  /** Returns the id to bring it back with. */
  deleteRun: (folder: string, id: string) => invoke<string>("delete_run", { folder, id }),
  /** Returns the path of the copy. */
  takeEvidence: (folder: string, file: string) => invoke<string>("take_evidence", { folder, file }),
  /** Writes the report or the bugs of a run. Returns the name of the document. */
  reportRun: (folder: string, id: string, bugs: boolean) => invoke<string>("report_run", { folder, id, bugs }),
  exportRun: (folder: string, id: string, file: string) => invoke<void>("export_run", { folder, id, file }),
  exportQuestions: (folder: string, posed: Posed[], file: string) => invoke<void>("export_questions", { folder, posed, file }),
  readReplies: (folder: string, file: string) => invoke<Replies>("read_replies", { folder, file }),
  documents: (folder: string) => invoke<Listed[]>("documents", { folder }),
  openPoints: (folder: string, name: string) => invoke<Point[]>("open_points", { folder, name }),
  facts: (folder: string, name: string) => invoke<Facts>("facts", { folder, name }),
  /** Says how far the newest version has come. */
  setStage: (folder: string, name: string, stage: Stage | null) => invoke<void>("set_stage", { folder, name, stage }),
  /** Names of documents with the number of their sources that have changed. */
  outdated: (folder: string) => invoke<[string, number][]>("outdated", { folder }),
  outdatedSources: (folder: string, name: string) => invoke<Outdated[]>("outdated_sources", { folder, name }),
  confirmSources: (folder: string, name: string) => invoke<void>("confirm_sources", { folder, name }),
  followSources: (folder: string, name: string) => invoke<number>("follow_sources", { folder, name }),
  trash: (folder: string) =>
    invoke<Deleted[]>("trash", { folder }).then((all) => all.map((one) => (one.kind === "conversation" ? { ...one, name: titled(one.name) } : one))),
  /** Returns the name of the document or the id of anything else. */
  bringBack: (folder: string, id: string) => invoke<[Deleted["kind"], string]>("bring_back", { folder, id }),
  deleteForGood: (folder: string, id: string) => invoke<void>("delete_for_good", { folder, id }),
  emptyTrash: (folder: string) => invoke<void>("empty_trash", { folder }),
  /** Returns what is wrong with the documents that are left out. */
  exportAll: (folder: string, sources: boolean, file: string) => invoke<string[]>("export_all", { folder, sources, file }).then((problems) => problems.map(core)),
  drawDiagram: (kind: string, text: string) => invoke<Drawing>("draw_diagram", { kind, text }).then((drawing) => ({ ...drawing, remarks: drawing.remarks.map(core) })),
  saveDiagram: (kind: string, text: string, file: string) => invoke<void>("save_diagram", { kind, text, file }),
  exportDocument: (folder: string, name: string, version: number | null, sources: boolean, file: string) =>
    invoke<void>("export_document", { folder, name, version, sources, file }),
  /** A Word file with the comments, and with what is different from an older version. */
  exportReview: (folder: string, name: string, version: number | null, sources: boolean, since: number | null, comments: boolean, file: string) =>
    invoke<void>("export_review", { folder, name, version, sources, since, comments, file }),
  front: (folder: string, name: string) => invoke<Front>("front", { folder, name }),
  showFront: (folder: string, name: string, front: NewFront) =>
    invoke<ShownFront>("show_front", { folder, name, front }).then((shown) => ({ ...shown, warnings: shown.warnings.map(core) })),
  /** Returns whether this made a new version of the document. */
  saveFront: (folder: string, name: string, front: NewFront) => invoke<boolean>("save_front", { folder, name, front }),
  addTemplate: (folder: string, file: string) => invoke<WordTemplate>("add_template", { folder, file }),
  deleteTemplate: (folder: string, name: string) => invoke<void>("delete_template", { folder, name }),
  holds: (folder: string, name: string, version: number | null) => invoke<Holds>("holds", { folder, name, version }),
  /** Writes a document for another program. Without a file, this only shows what would be in it. */
  handOver: (folder: string, name: string, version: number | null, program: Program, wishes: Wishes, file: string | null = null) =>
    invoke<Handed>("hand_over", { folder, name, version, program, wishes, file }).then((handed) => ({
      ...handed,
      counts: core(handed.counts),
      remarks: handed.remarks.map(core),
    })),
  exportLatex: (folder: string, name: string, version: number | null, file: string) => invoke<void>("export_latex", { folder, name, version, file }),
  /** The skills that a project uses. */
  skills: (folder: string | null) =>
    invoke<Skill[]>("skills", { folder }).then((skills) =>
      skills.map((one) => ({ ...one, title: named(one.title), summary: named(one.summary), example: named(one.example) })),
    ),
  deleteSkill: (id: string) => invoke<void>("delete_skill", { id }),
  exportSkill: (id: string, file: string) => invoke<void>("export_skill", { id, file }),
  /** What is installed and what can be, as it is for a project. */
  extensions: (folder: string | null) =>
    invoke<Extension[]>("extensions", { folder }).then((all) =>
      all.map((one) => ({
        ...one,
        title: named(one.title),
        description: named(one.description),
        category: named(one.category),
        author: named(one.author),
      })),
    ),
  /** These are for one project, or for all of them without a folder. */
  addExtension: (key: string, folder: string | null) => invoke<void>("add_extension", { key, folder }),
  addFiles: (from: string, folder: string | null) => invoke<Added>("add_files", { from, folder }).then(added),
  addFromGithub: (address: string, folder: string | null) => invoke<Added>("add_from_github", { address, folder }).then(added),
  /** Both return the key of what is new. */
  addService: (title: string, url: string, folder: string | null) => invoke<string>("add_service", { title, url, folder }),
  /** Folders outside of the project that the AI may read. */
  references: (folder: string) => invoke<Reference[]>("references", { folder }),
  /** Lets the AI read files and folders outside of the project. Returns what went wrong with single ones. */
  refer: (folder: string, from: string[]) => invoke<string[]>("refer", { folder, from }).then((problems) => problems.map(core)),
  deleteReferences: (folder: string, name: string | null) => invoke<void>("delete_references", { folder, name }),
  dropReference: (key: string, folder: string) => invoke<void>("drop_reference", { key, folder }),
  addLibrary: (from: string, folder: string | null) => invoke<string>("add_library", { from, folder }),
  switchExtension: (key: string, folder: string | null, on: boolean) => invoke<void>("switch_extension", { key, folder, on }),
  removeExtension: (key: string) => invoke<void>("remove_extension", { key }),
  connectService: (id: string, key: string | null) => invoke<"ready" | "locked">("connect_service", { id, key }),
  /** Waits for the user in the browser. Some services only take a client that the user has made there. */
  signInService: (id: string) => invoke<"done" | "cancelled" | "needs-client">("sign_in_service", { id }),
  bringClient: (id: string, client: string, secret: string) => invoke<void>("bring_client", { id, client, secret }),
  letServiceWrite: (id: string, writes: boolean) => invoke<void>("let_service_write", { id, writes }),
  allowAbility: (id: string, ability: string, allowed: boolean) => invoke<void>("allow_ability", { id, ability, allowed }),
  openExtension: (key: string) => invoke<void>("open_extension", { key }),
  preferences: () => invoke<Preferences>("preferences"),
  savePreferences: (preferences: Preferences) => invoke<void>("save_preferences", { preferences }),
  usage: () => invoke<Usage>("usage"),
  /** Saves text for Excel. */
  saveTable: (file: string, text: string) => invoke<void>("save_table", { file, text }),
  forgetUsage: () => invoke<void>("forget_usage"),
  aboutApp: () => invoke<AboutApp>("about_app"),
  /** Asks GitHub whether there is a version that is newer than this one. */
  newerVersion: () => invoke<Release | null>("newer_version"),
  /** Fetches the newer version. Nothing is installed yet. */
  fetchUpdate: () => invoke<void>("fetch_update"),
  /** Installs it and starts Fuku again. */
  installUpdate: () => invoke<void>("install_update"),
  /** How many bytes of the newer version are there. */
  onUpdate: (handle: (loaded: { done: number; total: number | null }) => void) =>
    listen<{ done: number; total: number | null }>("renewal", ({ payload }) => handle(payload)),
  /** Makes a small made-up project, and returns its folder. */
  sampleProject: () => invoke<string>("sample_project"),
  /** Shows a notification of the system. */
  notify: (title: string, text: string, place: Place) => invoke<void>("notify", { title, text, place }),
  /** The user has clicked on a notification. */
  onGo: (handle: (place: Place) => void) => listen<Place>("go", ({ payload }) => handle(payload)),
  /** Shows a project, or Fuku's own files, in the file manager. */
  openFolder: (project: string | null) => invoke<void>("open_folder", { project }),
  exportSettings: (file: string, settings: unknown) => invoke<void>("export_settings", { file, settings }),
  importSettings: (file: string) => invoke<unknown>("import_settings", { file }),
  openFile: (file: string) => invoke<void>("open_file", { file }),
  /** Shows a file in the file manager. */
  showFile: (file: string) => invoke<void>("show_file", { file }),
  onProgress: (handle: (progress: Progress) => void) =>
    listen<Progress>("chat", ({ payload }) =>
      handle(payload.event?.kind === "entry" ? { ...payload, event: { ...payload.event, entry: said(payload.event.entry) } } : payload),
    ),
};

/** The files of a project and those in its folders for reference. */
export async function sourceFiles(folder: string): Promise<Found[]> {
  const [own, references] = await Promise.all([api.files(folder), api.references(folder).catch(() => [])]);
  return [...own, ...references.flatMap(({ files }) => files ?? [])];
}
