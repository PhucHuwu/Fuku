import { expect, test } from "vitest";
import type { Project, ProjectView, SectionRow } from "./api";
import { citedBy, counts, currentStep, fileName, ids, openPoints, today, unused } from "./logic";

const project: Project = {
  id: "1",
  name: 'Đặt lịch: "An Tâm" / 2026',
  info: { phien_ban: "1.0" },
  sources: [
    {
      id: "TL1",
      name: "a.txt",
      passages: [
        { id: "TL1.1", text: "Tiêu đề", heading: true },
        { id: "TL1.2", text: "Hai" },
        { id: "TL1.3", text: "Ba" },
        { id: "TL1.4", text: "Bốn" },
      ],
    },
  ],
  questions: [],
  outline: { groups: [{ title: "N", items: [{ id: "UC01", title: "A", summary: "", sources: [] }] }] },
  sections: {
    UC01: { content: {}, sources: ["TL1.2"], assumptions: ["Có thể hủy"], version: 1, approved: true },
    nfr: { content: { ds: [{ ma: "NFR01", nguon: "TL1.4, TL1.2" }, { ma: "NFR02", nguon: "" }] }, sources: [], assumptions: [], version: 1, approved: false },
  },
};
const column = (name: string) => ({ name, label: name, guide: "", long: false });
const table = { name: "ds", label: "", columns: [column("ma"), column("nguon")], code: "ma", citations: "nguon" };
const sections: SectionRow[] = [
  { id: "gioi-thieu", title: "Giới thiệu", group: null, shape: { fields: [], tables: [] } },
  { id: "UC01", title: "UC01 – A", group: "N", shape: { fields: [], tables: [] } },
  { id: "nfr", title: "Phi chức năng", group: null, shape: { fields: [], tables: [table] } },
];
const view: ProjectView = { project, sources: project.sources, sections };

test("citations of rows count as citations of the section", () => {
  expect(ids("TL1.4; TL1.2,\nTL1.4")).toEqual(["TL1.4", "TL1.2"]);
  expect(citedBy(sections[2]!, project)).toEqual(["TL1.4", "TL1.2"]);
  expect([...unused(view)]).toEqual(["TL1.3"]);
});

test("the state of a document is summed up", () => {
  expect(counts(view)).toEqual({ missing: 1, written: 1, approved: 1 });
  expect(openPoints(view).map((point) => point.text)).toEqual(["Có thể hủy", "NFR02 chưa có nguồn"]);
  expect(currentStep(project)).toBe("content");
  expect(currentStep({ ...project, sections: {} })).toBe("outline");
  expect(currentStep({ ...project, sections: {}, outline: null })).toBe("sources");
});

test("file names are allowed on Windows", () => {
  expect(fileName(project)).toBe("SRS - Đặt lịch An Tâm 2026 - v1.0.docx");
  expect(today(new Date(2026, 0, 5))).toBe("05/01/2026");
});
