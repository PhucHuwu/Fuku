# Documents

## Text first

The agent writes text and never a Word or Excel file. Code builds the file, so the format cannot break, and versions can be compared word by word. Users never see this text. They compare and change documents as they look, see [architecture](architecture.md#how-the-text-of-a-document-is-shown-and-changed).

| Name ends with | Written as | Notes |
|---|---|---|
| `.docx` | Markdown | One `#` title, chapters from `##`. Fuku numbers the chapters. `[TOC]` marks the place of the table of contents |
| `.xlsx` | Markdown | Each `#` heading is a sheet with a table below it |
| `.pptx` | Markdown | Each `##` heading is a slide. Lines that begin with `>` are notes for the speaker |
| `.pdf` | LaTeX | Called professional mode in the app. Compiled with Tectonic |

## Versions

Every document has a folder in `.fuku/documents`. Each change writes a new file, `0001.md`, `0002.md` and so on. Next to a version lies a JSON file with the cited passages as they were at that time, which is how Fuku knows later that a source has changed. Comments, the state of approval, the origin of each version and confirmed links are in JSON files of the same folder.

Old versions are never changed. To bring one back means to write it again as the newest.

## Citations

A citation is written as `[[path:number]]`. The number is the line or passage that `read_file` shows. When a document is saved, Fuku checks that the file and the passage exist, and tells the agent if they do not. Exports leave citations out unless the user wants them.

The way a file is split into numbered passages (`reading.rs`, `cases.rs`) must stay the same. If it changes, citations in existing documents point to the wrong place.

## Diagrams

A diagram is a block of text in the document. The AI says what is in it. Code finds the places, untangles the lines and draws, so the picture always agrees with its text and looks the same in the app, in Word and in a PDF file.

| Block | Diagram |
|---|---|
| `usecase` | Use case diagram |
| `flowchart` | Flowchart with lanes |
| `states` | State diagram |
| `context` | Context diagram |
| `functions` | Functional decomposition diagram |
| `dataflow` | Data flow diagram |
| `sequence` | Sequence diagram |
| `entities` | ERD |
| `classes` | Class diagram |
| `screens` | Screen flow |
| `deployment` | Deployment diagram |
| `wireframe` | Wireframe |
| `chart` | Chart |
| `gantt` | Gantt chart |
| `mindmap` | Mind map |
| `grid` | Matrix |

For example:

````markdown
```flowchart
[Reader]
B1: Hand in card and books
[Librarian]
B2: Is the card valid?
B3: Write a loan slip
Bắt đầu -> B1 -> B2
B2 -> B3: Yes
B2 -> Kết thúc: No
B3 -> Kết thúc
```
````

![The flowchart that Fuku draws from this text](images/flowchart.png)

The words of the syntax itself, here `Bắt đầu` (start) and `Kết thúc` (end), are Vietnamese.

To add a kind: implement `Drawn` in a new module of `crates/diagram`, add it to `Diagram`, `KINDS`, `title` and `parse` in `lib.rs`, and describe the syntax in the skill `skills/diagrams`. `problems` should find what can be drawn but is most likely a mistake. Look at the results with the `draw` example, also with long names and many elements.

## Export

- **Word:** `word.rs`, with covers in `cover.rs` and `front.rs`. With a file of the company, `fuku-template` keeps its cover, header, footer and styles, and replaces the content.
- **Excel:** `excel.rs`. `casebook.rs` fills the test workbook of a company and keeps its formulas.
- **PowerPoint:** `slides.rs` and `powerpoint.rs`. Text is measured to choose the layout and the size. With a file of the company, `stage.rs` in `fuku-template` finds its layouts for the cover, chapters, text and everything else, and where their titles and texts are. Fuku fills these placeholders, draws tables, pictures and cards in the colours of the theme, and drops the slides that were in the file.
- **PDF:** `latex.rs` and `crates/latex`. A PDF can also look like a Word file: `fuku-template` lays out sample content in that file, `dress/` measures the result and describes it to `crates/latex/style/sample.sty`, and the cover, headers and footers are drawn from the file itself. When that fails, the document falls back to Fuku's own look and says so.
- **Other tools:** `handover.rs` writes files to import into Azure DevOps, TestRail, Xray, Zephyr and Jira, and also Gherkin, HTML and Markdown. `prototype.rs` turns wireframes into one HTML file that people click through. The arrows of the screen flow decide where a button, a menu item or a row leads. The file has no scripts.

Please open changed exports in Microsoft Office when you can. LibreOffice forgives more.
