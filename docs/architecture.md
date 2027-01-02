# Architecture

Fuku is a harness for writing documents. The user opens a project folder and talks to an AI about it. The AI itself runs in a command line program (an *engine*) such as Claude Code. Fuku gives that engine a fixed set of tools, keeps the documents, checks them and turns them into files.

```mermaid
flowchart TB
  ui["User interface<br/>apps/desktop/src (React, TypeScript)"]
  app["App<br/>apps/desktop/src-tauri (Tauri 2)"]
  workspace["workspace<br/>projects, documents, agent tools, skills"]
  extensions["extensions<br/>marketplace, MCP client"]
  engine["engine<br/>runs the engines, serves the tools"]
  programs["Claude Code, OpenCode, Codex"]
  provider["AI provider of the user"]
  ui -->|Tauri commands and events| app
  app --> workspace
  app --> extensions
  workspace --> engine
  extensions --> workspace
  engine -->|starts| programs
  programs -->|calls tools over local MCP| engine
  programs --> provider
  workspace --> diagram & latex & template
  app --> capture
```

## Principles

1. **The agent can only do what Fuku's tools allow.** It has no terminal, cannot change source files, and cannot read outside of the project, except for what the user has added as a reference or connected. See the [security model](security-model.md).
2. **Citations can be checked.** What comes from the project names the file and the line, and Fuku verifies that they exist. What has no source is marked as an assumption to confirm.
3. **Nothing gets lost.** Every conversation and every version of a document is saved in the project folder. The user can change to another engine in the middle of a conversation.
4. **Code does what has to be exact.** The AI writes. Counting, tracing, checking ids, laying out diagrams and building files is done by code, with the same result every time.
5. **Nobody has to read code.** People see, compare and change documents, drawings and prompts as they look, and settings as lists and words. Markdown, LaTeX, JSON and patterns stay inside. What only a developer understands is folded away under "Technical details", or needs developer mode.

## Where things are

| Path | What it holds |
|---|---|
| `apps/desktop/src` | The user interface. `App.tsx` holds the state of the window, `screens/` one file for each page or dialog, `api.ts` every call to the core |
| `apps/desktop/src-tauri` | The app around the crates: commands for the user interface, connections to AI providers, preferences, notifications |
| `apps/desktop/e2e` | A test that writes documents in the real app, with a scripted model |
| `apps/cli` | The `fuku` command line program, to try engines, skills and exports without the app |
| `crates/workspace` | The heart of Fuku: files of a project, documents and their versions, conversations, agent tools, skills, checks, export to Word, Excel and PowerPoint |
| `crates/engine` | Starts the engines, locks them down and serves Fuku's tools to them |
| `crates/extensions` | The marketplace: what is installed and switched on for which project, and the MCP client for services |
| `crates/diagram` | Lays out and draws diagrams from a few lines of text |
| `crates/latex` | Checks the LaTeX that the agent writes and makes PDF files from it |
| `crates/template` | Shows Word, Excel and PowerPoint files, exports into those of a company, puts comments and tracked changes into Word files, and turns sample files into templates |
| `crates/labelling` | Lets an agent label a sample file until its template works. Only used by the command line program so far |
| `crates/capture` | Takes a picture of Fuku's own window, for questions about a region of the screen |
| `skills` | Skills that come with Fuku, one folder each |
| `marketplace` | What users can add with one click |
| `engines` | Pinned versions and checksums of the engines and the LaTeX compiler, and the script that downloads them |
| `evals`, `fixtures` | Invented projects and sample files for trials and tests |

## What happens when the user sends a message

1. `App.tsx` calls the `send` command with the message, attached files and the chosen skill.
2. `Desk` (`src-tauri/src/desk.rs`) finds the project, the connection and the preferences, and starts or continues an agent.
3. `crates/workspace/src/agent.rs` builds the prompt: the role, the project's conventions and terms, the list of files and the available skills. It also defines the tools.
4. `crates/engine` starts the engine with everything of its own switched off, and an MCP server on `127.0.0.1` that only this session can call.
5. The engine asks the model. When the model calls a tool, Fuku checks what the user allows (`crates/workspace/src/access.rs`), runs it and reports an event.
6. The user interface shows the text, the steps and the changed documents as the events arrive.
7. The conversation, the usage and the new versions are saved.

## What differs between systems

Nearly all code is the same for Windows, macOS and Linux. The rest is kept in few places:

| Place | What differs |
|---|---|
| `crates/capture` | How a web view takes a picture of itself: WebView2, WKWebView or WebKitGTK |
| `crates/engine/src/locate.rs` | Where programs are found. An app that is opened from the Dock does not know the folders of Homebrew |
| `crates/engine/src/claude_program.rs` | How Claude Code is installed, and opened in a terminal to sign in |
| `crates/engine/src/process.rs` | How an engine is stopped together with all that it has started |
| `crates/workspace/src/dress/fonts.rs` | Where the fonts are |
| `apps/desktop/src/older.ts`, `pdf-worker.ts`, `vite.config.ts` | What the web view of macOS 13 does not have |
| `apps/desktop/src/system.ts` | ⌘ instead of Ctrl, and the focus of buttons that are clicked in Safari's web view |
| `tauri.bundle.json`, `tauri.macos.conf.json` in `apps/desktop/src-tauri` | What comes with the app, and the kind of installer |

Names of keys in the user interface are written as on Windows. `keyed` turns them into the signs of a Mac.

## How files of the project are shown

Word, Excel and PowerPoint files look like in these programs, although nothing of them is needed. `crates/template/src/view` reads a file and describes its pages, sheets or slides: texts with their letters, lines and fills, pictures, shapes as paths, and charts as SVG. The user interface draws that description:

- `WordView.tsx` with `cut.ts`, which finds out where pages end. That depends on the fonts of the computer, so it measures the text first.
- `BookView.tsx` with `sheet.ts`, which decides how wide and high cells are. Only cells in sight are drawn.
- `SlidesView.tsx`, `Pdf.tsx`, and the view of documents for Markdown. All other text files are shown line by line.

Paragraphs and rows have the same names there as in the text that the agent reads (`crates/workspace/src/reading.rs`), so a citation leads to its place on the page. What cannot be shown, such as pictures in old formats, is named in its place, and every file can be opened in the program that belongs to it.

## How the text of a document is shown and changed

Documents are text ([documents](documents.md)), but the people who use Fuku should never have to read Markdown or LaTeX. `apps/desktop/src/doc` turns the text into a tree that both languages share, and back:

- `schema.ts` says what a document can consist of, with [ProseMirror](https://prosemirror.net). Something that Fuku cannot show, such as a formula, stays in the tree with the text that it was written in.
- `markdown.ts` and `latex.ts` read and write. Each part remembers where it came from, so whoever changes a cell gets back all other parts letter by letter. Reading what was written must give the same tree.
- `changes.ts` finds out what is different between two versions, down to the words. A place of a change can be taken back without touching the others.
- `View.tsx` draws the tree, with green for what is new and red for what is gone.
- `Editor.tsx` is where people change a document by hand. `editing.ts` puts together what the keys do: `commands.ts` for text, lists and styles, `tables.ts` for tables, `parts.ts` for sheets and slides, `paste.ts` for what comes from other programs. `looks.ts` shows what is not in the text, such as the numbers of chapters in a PDF.

A command only offers what the text can hold and the exported file can show. None of this needs a window, so the tests work on documents as people do: `desk("# Title").at("Title").type("<Enter>")` in `editing.test.ts`. New commands belong there too.

## What is stored where

In the project, in a folder named `.fuku`. It has its own `.gitignore`, so it does not end up in the repository of the project by accident.

| Path in `.fuku` | Content |
|---|---|
| `conversations/` | The conversations |
| `documents/` | A folder for each document, with every version. See [documents](documents.md) |
| `baselines/` | Copies of the documents at a moment that the user has fixed |
| `attached/` | Files and pictures that were attached to messages |
| `trash/` | What was deleted and can still be brought back |
| `instructions.md` | The conventions of the project |
| `terms.json`, `answers.json`, `conflicts.json`, `accepted.json`, `front.json`, `templates/` | Terms, answers to open questions, contradictions, findings that the user has accepted, details for covers, and the Word and Excel files that documents follow |
| `runs/` | Test runs, one file each, with the texts of their tests as they were and what came out |

With the app, in its data folder: connections without their keys, preferences, skills of the user, what is installed from the marketplace, and copies of single reference files. API keys and sign-ins to services are in the credential store of the operating system.

What the user has switched on is deliberately kept with the app and not in the project. A folder from somebody else cannot switch on anything.
