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
