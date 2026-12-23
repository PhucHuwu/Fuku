// The commands of the Rust side, see src-tauri/src/commands.rs.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Api = "openai-chat" | "openai-responses" | "anthropic";

export type Connection = { kind: "claude" } | { kind: "chatgpt" } | { kind: "server"; api: Api; url: string; model: string };

export type ConnectionView = { connection: Connection | null; has_key: boolean; has_claude: boolean };

export type Field = { name: string; label: string; guide: string; long: boolean };

export type Table = { name: string; label: string; columns: Field[]; code: string | null; citations: string | null };

export type Shape = { fields: Field[]; tables: Table[] };

export type Row = Record<string, string>;

export type Content = Record<string, string | Row[]>;

export type Passage = { id: string; text: string; heading?: boolean; place?: string };

export type Source = { id: string; name: string; passages: Passage[] };

export type Question = { id: string; text: string; why: string; options: string[]; answer: string };

export type Planned = { id: string; title: string; summary: string; sources: string[] };

export type Outline = { groups: { title: string; items: Planned[] }[] };

export type Section = { content: Content; sources: string[]; assumptions: string[]; version: number; approved: boolean };

export type Project = {
  id: string;
  name: string;
  info: Record<string, string>;
  sources: Source[];
  questions: Question[] | null;
  outline: Outline | null;
  sections: Record<string, Section>;
};

export type SectionRow = { id: string; title: string; group: string | null; shape: Shape };

export type ProjectView = { project: Project; sources: Source[]; sections: SectionRow[] };

export type Summary = { id: string; name: string; changed: number; written: number; total: number };

export type Job = { step: "questions" } | { step: "outline" } | { step: "write" } | { step: "rewrite"; section: string; wish: string };

export type Event =
  | { kind: "reading"; name: string; page: number; pages: number }
  | { kind: "asked"; count: number }
  | { kind: "outlined"; count: number }
  | { kind: "writing"; section: string; title: string; done: number; total: number }
  | { kind: "saved"; section: string };

export const api = {
  connection: () => invoke<ConnectionView>("connection"),
  saveConnection: (connection: Connection, key: string | null) => invoke<void>("save_connection", { connection, key }),
  checkConnection: () => invoke<boolean>("check_connection"),
  signIn: () => invoke<boolean>("sign_in"),
  signOut: () => invoke<void>("sign_out"),
  cancel: () => invoke<void>("cancel"),
  documentInfo: () => invoke<Field[]>("document_info"),
  projects: () => invoke<Summary[]>("projects"),
  createProject: (name: string, info: Record<string, string>) => invoke<string>("create_project", { name, info }),
  deleteProject: (id: string) => invoke<void>("delete_project", { id }),
  project: (id: string) => invoke<ProjectView>("project", { id }),
  saveInfo: (id: string, name: string, info: Record<string, string>) => invoke<void>("save_info", { id, name, info }),
  addSources: (id: string, files: string[]) => invoke<string[]>("add_sources", { id, files }),
  removeSource: (id: string, source: string) => invoke<void>("remove_source", { id, source }),
  saveAnswers: (id: string, answers: Record<string, string>) => invoke<void>("save_answers", { id, answers }),
  saveOutline: (id: string, outline: Outline) => invoke<void>("save_outline", { id, outline }),
  saveSection: (id: string, section: string, content: Content, assumptions: string[]) =>
    invoke<void>("save_section", { id, section, content, assumptions }),
  approveSection: (id: string, section: string, approved: boolean) => invoke<void>("approve_section", { id, section, approved }),
  startJob: (id: string, job: Job) => invoke<boolean>("start_job", { id, job }),
  runningJob: () => invoke<string | null>("running_job"),
  exportProject: (id: string, file: string) => invoke<void>("export_project", { id, file }),
  openFile: (file: string) => invoke<void>("open_file", { file }),
  onProgress: (handle: (project: string, event: Event) => void) =>
    listen<{ project: string; event: Event }>("progress", ({ payload }) => handle(payload.project, payload.event)),
};
