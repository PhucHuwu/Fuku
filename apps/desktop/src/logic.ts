// Pure helpers, tested in logic.test.ts.
import type { Content, Event, Passage, Project, ProjectView, Row, SectionRow, Shape, Source } from "./api";

export type Step = "sources" | "questions" | "outline" | "content" | "export";

export const STEPS: { id: Step; title: string }[] = [
  { id: "sources", title: "Tài liệu nguồn" },
  { id: "questions", title: "Câu hỏi" },
  { id: "outline", title: "Danh sách chức năng" },
  { id: "content", title: "Nội dung" },
  { id: "export", title: "Xuất Word" },
];

/** Steps that can be opened. Later ones need the result of earlier ones. */
export function reachable(project: Project, step: Step): boolean {
  switch (step) {
    case "sources":
      return true;
    case "questions":
      return (project.questions?.length ?? 0) > 0;
    case "outline":
      return project.outline !== null;
    case "content":
    case "export":
      return Object.keys(project.sections).length > 0;
  }
}

/** Where to go on when a document is opened. */
export function currentStep(project: Project): Step {
  if (reachable(project, "content")) return "content";
  if (reachable(project, "outline")) return "outline";
  if (reachable(project, "questions")) return "questions";
  return "sources";
}

export type Status = "missing" | "written" | "approved";

export function status(project: Project, section: string): Status {
  const found = project.sections[section];
  if (!found) return "missing";
  return found.approved ? "approved" : "written";
}

export function counts(view: ProjectView): Record<Status, number> {
  const result = { missing: 0, written: 0, approved: 0 };
  for (const section of view.sections) result[status(view.project, section.id)] += 1;
  return result;
}

/** Ids in a cell, such as "TL1.3, TL1.4". */
export function ids(text: string): string[] {
  return [...new Set(text.split(/[\s,;]+/).filter(Boolean))];
}

/** Everything a section refers to: its own sources and those of its rows. */
export function citedBy(section: SectionRow, project: Project): string[] {
  const written = project.sections[section.id];
  if (!written) return [];
  const cited = [...written.sources];
  for (const table of section.shape.tables) {
    if (!table.citations) continue;
    for (const row of rows(written.content, table.name)) cited.push(...ids(row[table.citations] ?? ""));
  }
  return [...new Set(cited)];
}

/** Passages that no section uses, so that the user can see what may have been missed. */
export function unused(view: ProjectView): Set<string> {
  const used = new Set(view.sections.flatMap((section) => citedBy(section, view.project)));
  const passages = view.project.sources.flatMap((source) => source.passages);
  return new Set(passages.filter((passage) => !passage.heading && !used.has(passage.id)).map((passage) => passage.id));
}

export function findPassage(sources: Source[], id: string): { source: Source; passage: Passage } | null {
  for (const source of sources) {
    const passage = source.passages.find((one) => one.id === id);
    if (passage) return { source, passage };
  }
  return null;
}

/** "TL1.12" → "TL1 đoạn 12" */
export function readable(id: string): string {
  const [source, number] = id.split(".");
  return `${source} đoạn ${number}`;
}

export function rows(content: Content, name: string): Row[] {
  const value = content[name];
  return Array.isArray(value) ? value : [];
}

export function text(content: Content, name: string): string {
  const value = content[name];
  return typeof value === "string" ? value : "";
}

/** Points to confirm, the way they end up in the document. */
export function openPoints(view: ProjectView): { section: SectionRow; text: string }[] {
  const points: { section: SectionRow; text: string }[] = [];
  for (const section of view.sections) {
    const written = view.project.sections[section.id];
    if (!written) continue;
    for (const assumption of written.assumptions) points.push({ section, text: assumption });
    for (const table of section.shape.tables) {
      const { citations, code } = table;
      if (!citations) continue;
      for (const row of rows(written.content, table.name)) {
        if (ids(row[citations] ?? "").length === 0) points.push({ section, text: `${row[code ?? ""] ?? ""} chưa có nguồn`.trim() });
      }
    }
  }
  return points;
}

export function emptyRow(shape: Shape, table: string): Row {
  const columns = shape.tables.find((one) => one.name === table)?.columns ?? [];
  return Object.fromEntries(columns.map((column) => [column.name, ""]));
}

export function describe(event: Event): string {
  switch (event.kind) {
    case "reading":
      return `Đang đọc ${event.name}${event.pages > 1 ? `, trang ${event.page}/${event.pages}` : ""}`;
    case "asked":
      return event.count > 0 ? `Có ${event.count} điều cần hỏi bạn` : "Tài liệu đã đủ rõ, đang lập danh sách chức năng";
    case "outlined":
      return `Đã lập danh sách ${event.count} chức năng`;
    case "writing":
      return `Đang viết ${event.title} (${event.done + 1}/${event.total})`;
    case "saved":
      return "Đã viết xong một mục";
  }
}

export function today(date = new Date()): string {
  const two = (number: number) => String(number).padStart(2, "0");
  return `${two(date.getDate())}/${two(date.getMonth() + 1)}/${date.getFullYear()}`;
}

/** Windows does not allow some characters in file names. */
export function fileName(project: Project): string {
  const name = project.name.replace(/[\\/:*?"<>|\u0000-\u001f]+/g, " ").replace(/\s+/g, " ").trim();
  const version = project.info["phien_ban"]?.replace(/[^\w.-]+/g, "");
  return `SRS - ${name}${version ? ` - v${version}` : ""}.docx`;
}
