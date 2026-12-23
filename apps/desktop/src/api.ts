// The commands of the Rust side, see src-tauri/src/commands.rs.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Api = "openai-chat" | "openai-responses" | "anthropic";

export type Connection = { kind: "claude"; model: string | null } | { kind: "chatgpt" } | { kind: "server"; api: Api; url: string; model: string };

export type ConnectionView = { connection: Connection | null; has_key: boolean; has_claude: boolean };

export type ToolEntry = { kind: "tool"; action: string; target: string; ok: boolean };

export type Question = { question: string; options: string[]; multiple: boolean };

export type Step = { text: string; state: "todo" | "doing" | "done" };

export type Entry =
  | { kind: "user"; text: string; files: string[]; quote: string | null; skill: string | null }
  | { kind: "agent"; text: string }
  | ToolEntry
  | { kind: "question"; questions: Question[] }
  | { kind: "plan"; steps: Step[] }
  | { kind: "error"; text: string }
  | { kind: "stopped" };

export type Conversation = { id: string; title: string; changed: number; entries: Entry[] };

export type ConversationView = { conversation: Conversation; number: number; running: boolean };

export type Heading = { id: string; title: string; changed: number; pinned: boolean };

export type Hit = { id: string; title: string; excerpt: string | null };

export type Overview = { conversations: Heading[]; documents: string[]; answering: string | null };

export type Event = { kind: "text"; text: string } | { kind: "entry"; entry: Entry } | { kind: "document"; name: string };

/** No event means that the agent is done. */
export type Progress = { folder: string; conversation: string; number: number; event: Event | null };

export type Message = { text: string; files: string[]; document: string | null; quote: string | null; skill: string | null; professional: boolean };

export type Found = { path: string; size: number };

export type Reading = { lines: boolean; passages: { text: string; heading: boolean; place: string | null }[] };

export type Document = { name: string; text: string; version: number; latest: number };

/** `pdf` is in Base64, and missing when there are problems. */
export type Preview = { pdf: string | null; sources: string[]; problems: string[] };

export type Role = "ba" | "tester" | "common";

export type Skill = { id: string; title: string; description: string; role: Role; example: string; instructions: string; own: boolean };

/** `description` says in words what `svg` shows. */
export type Drawing = { svg: string; description: string };

/** Something the user has noted about a part of a document. */
export type Comment = { quote: string; text: string };

/** A source that is no longer what it was when the document was written. */
export type Outdated = {
  path: string;
  first: number;
  last: number;
  text: string;
  now: { kind: "moved"; first: number; last: number } | { kind: "changed"; text: string } | { kind: "missing" };
};

export type Deleted = { id: string; kind: "document" | "conversation"; name: string; deleted: number };

export type Effort = "low" | "medium" | "high";

export type About = { name: string; role: string; organisation: string; wishes: string };

export type Preferences = { effort: Effort | null; about: About };

export type Usage = {
  /** In tokens, for the last month. */
  answers: { time: number; input: number; output: number }[];
  /** `used` is 1 when nothing is left. */
  limits: { period: "session" | "week"; used: number; resets: number }[];
};

export const api = {
  connection: () => invoke<ConnectionView>("connection"),
  saveConnection: (connection: Connection, key: string | null) => invoke<void>("save_connection", { connection, key }),
  checkConnection: () => invoke<boolean>("check_connection"),
  signIn: () => invoke<boolean>("sign_in"),
  signOut: () => invoke<void>("sign_out"),
  cancel: () => invoke<void>("cancel"),
  recentProjects: () => invoke<string[]>("recent_projects"),
  openProject: (folder: string) => invoke<void>("open_project", { folder }),
  forgetProject: (folder: string) => invoke<void>("forget_project", { folder }),
  overview: (folder: string) => invoke<Overview>("overview", { folder }),
  conversation: (folder: string, id: string) => invoke<ConversationView>("conversation", { folder, id }),
  deleteConversation: (folder: string, id: string) => invoke<string>("delete_conversation", { folder, id }),
  /** Returns the id of a new conversation that goes on after the entry at `index`. */
  forkConversation: (folder: string, id: string, index: number) => invoke<string>("fork_conversation", { folder, id, index }),
  exportConversation: (folder: string, id: string, file: string) => invoke<void>("export_conversation", { folder, id, file }),
  keepAnswer: (folder: string, title: string, text: string) => invoke<string>("keep_answer", { folder, title, text }),
  renameConversation: (folder: string, id: string, name: string) => invoke<void>("rename_conversation", { folder, id, name }),
  pinConversation: (folder: string, id: string, pinned: boolean) => invoke<void>("pin_conversation", { folder, id, pinned }),
  searchConversations: (folder: string, text: string) => invoke<Hit[]>("search_conversations", { folder, text }),
  instructions: (folder: string) => invoke<string>("instructions", { folder }),
  saveInstructions: (folder: string, text: string) => invoke<void>("save_instructions", { folder, text }),
  /** `rewind` is the entry of an earlier message that this one replaces. */
  send: (folder: string, conversation: string | null, message: Message, rewind: number | null = null) =>
    invoke<string>("send", { folder, conversation, rewind, message }),
  files: (folder: string) => invoke<Found[]>("files", { folder }),
  readFile: (folder: string, path: string) => invoke<Reading>("read_file", { folder, path }),
  attach: (folder: string, file: string) => invoke<string>("attach", { folder, file }),
  /** The address of a picture of the project. */
  picture: (folder: string, path: string) => invoke<string>("picture", { folder, path }),
  pastePicture: (folder: string, name: string, data: string) => invoke<string>("paste_picture", { folder, name, data }),
  document: (folder: string, name: string, version: number | null) => invoke<Document>("document", { folder, name, version }),
  previewDocument: (folder: string, name: string, version: number | null) => invoke<Preview>("preview_document", { folder, name, version }),
  restoreDocument: (folder: string, name: string, version: number) => invoke<void>("restore_document", { folder, name, version }),
  deleteDocument: (folder: string, name: string) => invoke<string>("delete_document", { folder, name }),
  saveDocument: (folder: string, name: string, version: number, text: string) => invoke<void>("save_document", { folder, name, version, text }),
  renameDocument: (folder: string, name: string, next: string) => invoke<void>("rename_document", { folder, name, new: next }),
  duplicateDocument: (folder: string, name: string) => invoke<string>("duplicate_document", { folder, name }),
  checkDocument: (folder: string, name: string) => invoke<string>("check_document", { folder, name }),
  traceCoverage: (folder: string, requirements: string, tests: string) => invoke<string>("trace_coverage", { folder, requirements, tests }),
  comments: (folder: string, name: string) => invoke<Comment[]>("comments", { folder, name }),
  saveComments: (folder: string, name: string, comments: Comment[]) => invoke<void>("save_comments", { folder, name, comments }),
  /** Names of documents with the number of their sources that have changed. */
  outdated: (folder: string) => invoke<[string, number][]>("outdated", { folder }),
  outdatedSources: (folder: string, name: string) => invoke<Outdated[]>("outdated_sources", { folder, name }),
  confirmSources: (folder: string, name: string) => invoke<void>("confirm_sources", { folder, name }),
  followSources: (folder: string, name: string) => invoke<number>("follow_sources", { folder, name }),
  trash: (folder: string) => invoke<Deleted[]>("trash", { folder }),
  /** Returns the name of the document or the id of the conversation. */
  bringBack: (folder: string, id: string) => invoke<[Deleted["kind"], string]>("bring_back", { folder, id }),
  deleteForGood: (folder: string, id: string) => invoke<void>("delete_for_good", { folder, id }),
  emptyTrash: (folder: string) => invoke<void>("empty_trash", { folder }),
  /** Returns what is wrong with the documents that are left out. */
  exportAll: (folder: string, file: string) => invoke<string[]>("export_all", { folder, file }),
  drawDiagram: (kind: string, text: string) => invoke<Drawing>("draw_diagram", { kind, text }),
  saveDiagram: (kind: string, text: string, file: string) => invoke<void>("save_diagram", { kind, text, file }),
  exportDocument: (folder: string, name: string, version: number | null, sources: boolean, file: string) =>
    invoke<void>("export_document", { folder, name, version, sources, file }),
  exportLatex: (folder: string, name: string, version: number | null, file: string) => invoke<void>("export_latex", { folder, name, version, file }),
  skills: () => invoke<Skill[]>("skills"),
  installSkills: (from: string) => invoke<string[]>("install_skills", { from }),
  deleteSkill: (id: string) => invoke<void>("delete_skill", { id }),
  exportSkill: (id: string, file: string) => invoke<void>("export_skill", { id, file }),
  preferences: () => invoke<Preferences>("preferences"),
  savePreferences: (preferences: Preferences) => invoke<void>("save_preferences", { preferences }),
  usage: () => invoke<Usage>("usage"),
  openFile: (file: string) => invoke<void>("open_file", { file }),
  onProgress: (handle: (progress: Progress) => void) => listen<Progress>("chat", ({ payload }) => handle(payload)),
};
