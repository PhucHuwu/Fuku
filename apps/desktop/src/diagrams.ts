import { t } from "./i18n";

/** What people call the diagrams that Fuku draws, by the language of their code block. */
export const DIAGRAMS: Record<string, string> = {
  usecase: "Use case diagram",
  flowchart: "Flowchart",
  states: "State diagram",
  context: "Context diagram",
  functions: "Functional decomposition diagram",
  dataflow: "Data flow diagram (DFD)",
  sequence: "Sequence diagram",
  entities: "ERD",
  classes: "Class diagram",
  screens: "Screen flow",
  deployment: "Deployment diagram",
  wireframe: "Wireframe",
  chart: t("Biểu đồ"),
  gantt: "Gantt chart",
  mindmap: "Mind map",
  grid: t("Ma trận"),
};

/** A drawing that the user wants to talk about, as the agent knows it. */
export const quoteOf = (kind: string, text: string) => `\`\`\`${kind}\n${text}\n\`\`\``;

/** The drawing that a message is about, which people should see as such and not as its text. */
export function quotedDrawing(quote: string): { kind: string; text: string } | null {
  const [, kind = "", text = ""] = /^```(\w+)\n([\s\S]*)\n```$/.exec(quote) ?? [];
  return Object.hasOwn(DIAGRAMS, kind) ? { kind, text } : null;
}
