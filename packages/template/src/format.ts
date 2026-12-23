import type { Compiled } from "./compile.ts";
import { buildDocx } from "./docx/build.ts";
import { DocxFile } from "./docx/read.ts";
import { renderDocx } from "./docx/render.ts";
import type { Data } from "./match.ts";
import { TemplateError, type Outline } from "./model.ts";
import { Package } from "./ooxml/package.ts";
import type { Template } from "./template.ts";

interface Format {
  read(data: Uint8Array): Outline;
  build(sample: Uint8Array, compiled: Compiled): Template;
  render(template: Template, data: Data): Uint8Array;
}

const FORMATS: Partial<Record<Outline["kind"], Format>> = {
  docx: { read: (data) => DocxFile.open(data).outline, build: buildDocx, render: renderDocx },
};

function formatOf(kind: Outline["kind"]): Format {
  const format = FORMATS[kind];
  if (!format) throw new TemplateError("Chưa hỗ trợ file Excel.");
  return format;
}

/** Reads a sample and splits it into items with ids. */
export function readOutline(data: Uint8Array): Outline {
  const main = Package.open(data).mainPart();
  return formatOf(main.startsWith("xl/") ? "xlsx" : "docx").read(data);
}

export function buildTemplate(sample: Uint8Array, kind: Outline["kind"], compiled: Compiled): Template {
  return formatOf(kind).build(sample, compiled);
}

/** Fills a template with content. */
export function render(template: Template, data: Data): Uint8Array {
  return formatOf(template.manifest.kind).render(template, data);
}
