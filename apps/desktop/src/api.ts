// The commands of the Rust side, see src-tauri/src/commands.rs.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Api = "openai-chat" | "openai-responses" | "anthropic";

export type Connection = { kind: "claude"; model: string | null } | { kind: "chatgpt" } | { kind: "server"; api: Api; url: string; model: string };

export type ConnectionView = { connection: Connection | null; has_key: boolean; has_claude: boolean };

export type ToolEntry = { kind: "tool"; action: string; target: string; ok: boolean };

export type Entry =
  | { kind: "user"; text: string; files: string[]; quote: string | null; skill: string | null }
  | { kind: "agent"; text: string }
  | ToolEntry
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
  deleteConversation: (folder: string, id: string) => invoke<void>("delete_conversation", { folder, id }),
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
  document: (folder: string, name: string, version: number | null) => invoke<Document>("document", { folder, name, version }),
  previewDocument: (folder: string, name: string, version: number | null) => invoke<Preview>("preview_document", { folder, name, version }),
  restoreDocument: (folder: string, name: string, version: number) => invoke<void>("restore_document", { folder, name, version }),
  deleteDocument: (folder: string, name: string) => invoke<void>("delete_document", { folder, name }),
  saveDocument: (folder: string, name: string, version: number, text: string) => invoke<void>("save_document", { folder, name, version, text }),
  renameDocument: (folder: string, name: string, next: string) => invoke<void>("rename_document", { folder, name, new: next }),
  duplicateDocument: (folder: string, name: string) => invoke<string>("duplicate_document", { folder, name }),
  checkDocument: (folder: string, name: string) => invoke<string>("check_document", { folder, name }),
  traceCoverage: (folder: string, requirements: string, tests: string) => invoke<string>("trace_coverage", { folder, requirements, tests }),
  drawDiagram: (text: string) => invoke<Drawing>("draw_diagram", { text }),
  saveDiagram: (text: string, file: string) => invoke<void>("save_diagram", { text, file }),
  exportDocument: (folder: string, name: string, version: number | null, file: string) => invoke<void>("export_document", { folder, name, version, file }),
  exportLatex: (folder: string, name: string, version: number | null, file: string) => invoke<void>("export_latex", { folder, name, version, file }),
  skills: () => invoke<Skill[]>("skills"),
  installSkills: (from: string) => invoke<string[]>("install_skills", { from }),
  deleteSkill: (id: string) => invoke<void>("delete_skill", { id }),
  openFile: (file: string) => invoke<void>("open_file", { file }),
  onProgress: (handle: (progress: Progress) => void) => listen<Progress>("chat", ({ payload }) => handle(payload)),
};
