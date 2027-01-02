# Changelog

What changed for users in each version. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

### Added

- See the impact of a change before anything is written. Describe the change on the page Traceability, and Fuku proposes the requirements and the words that it is about, such as "24 hours". Then it lists every place that names or says them: requirements, sections, diagrams, wireframes, slides, test cases and files of the project, each with the reason and the sentence. Places that are only related through another requirement are marked. This needs no AI. Choose the places that should change and ask the AI to correct only those, or to write an analysis first.

## [0.1.12] - 2027-01-02

### Added

- PowerPoint slides in the template of your company. Choose a .pptx or .potx file, and Fuku puts the slides into its layouts, with its logo, fonts, colours, footers and slide numbers. The preview and the slide show look the same. Fuku chooses a layout for the cover, sections, text, and slides with tables or pictures, and you can choose others. You can also ask the AI to make slides look like a presentation of the project.
- Clickable prototypes. Fuku turns the wireframes and the screen flow of a document into one HTML file. Customers open it in a browser, click from screen to screen, and read what the document says about a field. Choose "Hand over to another tool" in the export menu.
- OpenAPI, Swagger and Postman files. Fuku shows them as a readable list of endpoints with their fields, rules and answers instead of code. Two skills write an interface document and API tests from them. Fuku works out the tests itself, from what the file says about required fields, lengths, limits, formats, sign-in and errors. Passwords, keys and tokens that Fuku recognises in Postman files are replaced by "•••", also for the AI.
- Choose tests to rerun. After requirements, code or bugs have changed, Fuku proposes a small set of tests, with the reason for each: what failed, what belongs to a changed requirement, and a few tests for what builds on it. It compares with an earlier test run or a baseline, without AI. You can name requirements that only the code has changed for, and add or leave out tests. Fuku also says which changed requirements have no test, and which tests were written for an old requirement. The reasons stay with the test run and its report. With a new skill, the AI reviews the choice and prepares the test run.

### Fixed

- The menu of a document lacked "Edit yourself" and other entries when it was opened while the document was still loading.

## [0.1.11] - 2027-01-02

### Added

- Contradictions: a page that shows where files and documents of the project disagree, such as two different time limits, with the quotes next to each other. The AI finds them with a new skill, and Fuku keeps only quotes that are really in the source. Choose which side is right, and the AI corrects the documents.
- Check before handing over: one page for each document with everything that is still open, such as questions, comments, contradictions, changed sources, placeholders, wrong IDs, empty cells, requirements without tests and unclear wording. Each entry leads to its place. Ask the AI to fix it, or accept it. The check itself needs no AI.
- Test runs: choose test cases, go through them one by one, and mark each as Pass, Fail, Blocked or Skip, with a click or a key. A failure gets its actual result, severity, step and screenshots, and a bug ID. Fuku writes the test report and the bug report from the results without AI, and exports them to Excel. Run only what failed once more, and see which bugs are gone.
- Word files for a review: with the comments beside a document as real Word comments, and with what has changed since an older version as tracked changes. The readers answer, accept and reject in Word itself. When the file comes back, Fuku takes over only what is new, with the answers to your comments. This also works with the template of a company.
- Updates from within the app. When there is a new version, Fuku downloads it while you go on working, checks that it comes from its makers, and installs it when you choose "Restart to update". This version has to be installed by hand once more; later ones come from within the app.

### Changed

- "Check before handing over" takes the place of "Check the document". The comparison of requirements with tests is part of it, and the whole matrix is on the page Traceability.

### Fixed

- Answers in Q&A that belong to no document were hidden when nothing else was there.

## [0.1.10] - 2026-12-29

### Added

- Fuku for macOS 13.3 and later, on Apple silicon and Intel. The app is not signed by Apple, so it has to be allowed once in the system settings.
- On macOS, shortcuts use ⌘ instead of Ctrl.

### Changed

- Newer versions of four fonts of the interface: Lexend, Nunito, Source Serif 4 and Be Vietnam Pro.

### Fixed

- A newer version of the library that reads Excel files. By its release notes, it opens some files that it refused before although Excel reads them, and reports damaged files instead of breaking down.

## [0.1.9] - 2026-12-28

### Added

- Diagrams and pictures in documents and files can be zoomed: with the mouse wheel, buttons or the keys +, − and 0. Drag to move around. Pictures that are not diagrams can be opened too.

### Changed

- A diagram that is opened is shown as a whole at first, so a long one no longer has to be scrolled.
- The row below the message is tidier. Skills, professional mode, what the AI may do, effort and context only show their icon while they are as usual, and say their name when you have changed them or when the context is nearly full.

## [0.1.8] - 2026-12-28

### Added

- Developer mode, under Settings → About Fuku. It brings a page with the log of Fuku, which can be searched, copied and saved, and switches to write down each small step, to keep the LaTeX files of a PDF that failed, to see the Markdown or LaTeX of a document, and to show the layout.

### Changed

- Notes about a document take one short row above the preview instead of a bar each. Their details open on top of the document and no longer push it down.

### Fixed

- In a dark window, what the AI has changed in a document was dark green or red behind black letters. It is easy to read now, as are the open page in the sidebar and marked text.
- "LaTeX stopped" for every document after the prepared copy of LaTeX was damaged, for example when the computer went off. Fuku now notices, prepares LaTeX again and goes on.
- When the program that makes PDFs breaks down, the message says so instead of blaming the document.

## [0.1.7] - 2026-12-27

### Added

- Four levels of permission for the AI, chosen next to the message box and kept for each project: suggest only, ask before editing, automatic, full access. When it has to ask, changes of a document wait as a proposal that can be accepted or rejected, as a whole or change by change
- Sources can be hidden while reading a document, which then looks as it will be exported. The preview says that exported files have no sources unless they are asked for
- A guide to getting a free API key from Google Gemini or OpenRouter, for people without a plan

### Fixed

- New API keys of Google Gemini, which begin with `AQ.`, are recognised, and a wrong one is called wrong
- The outline of a document no longer names wrong lines for a moment after a new version was written

### Changed

- Each change in an outside service waits for permission, with everything that would be sent. Before, the AI itself was told to ask. Full access turns this off
- Word documents that the AI writes are shown as they look in Word, like the other Word files of the project: pages with margins, headers and footers, cover, the template of the company, table of contents and numbered headings. Sources, comments, marks of changes, diagrams and charts work on these pages as before
- The table of contents of exported Word files shows its lines with leaders before Word fills in the page numbers
- Fuku looks for a newer version each time it starts and every few hours, not once a day, and shows a message about it at the top of the window

### Removed

- The free models of OpenCode. They now work in OpenCode itself and nowhere else

## [0.1.6] - 2026-12-27

### Added

- Professional documents (PDF) can look like a Word file: cover, headers and footers, fonts, numbering, lists, tables, captions and table of contents
- Asked to write a document like a Word or Excel file of the project, the AI takes over its look and structure by itself
- Word, Excel, PowerPoint and PDF files of the project are shown as they look in their own programs, with pages, colours, pictures and charts. Citations lead to the marked place on the page, and one click opens a file in its program

### Changed

- Two versions of a document are compared in the document itself, with its headings, tables, lists and drawings, instead of in lines of Markdown or LaTeX. Every change can be taken back with a click next to it
- Baselines and requirements that have changed show what is different below the names of the columns
- People change documents themselves as in Word, Excel and PowerPoint: in the document as it looks, with styles, lists, tables, sheets and slides, and with the keys they know. Nobody sees Markdown or LaTeX any more. The slide with the caret is drawn while they type
- Text, tables and pictures from Word, Excel, web pages and chatbots can be pasted into a document. They get its look
- What changes in a prompt each time stands in its text as a label with a name and choices, instead of signs such as `{{name: one|other}}`
- Conventions of the project are a list, with groups of one's own and several rules pasted at once. There is no page of text to keep in form
- Files and folders that the AI must not see are chosen or named one by one, and shown in words
- A question about a drawing shows the drawing, not the text that it is made of. The AI repairs one that cannot be drawn after a click
- Text files of the project are shown on paper. Only source code has numbered lines
- Details for developers, such as what LaTeX says about a mistake and the instructions of a skill, are folded away

### Fixed

- Tables in Word files with the cover "modern" had the colours of the cover
- A comment could get lost when another one was added right after it, or while the AI was noting its own
- A document that was opened again from the list of documents could show the version before the newest
- Icons of services in the marketplace stood in a corner, and their cards lay over each other

## [0.1.5] - 2026-12-26

### Added

- English user interface. The AI answers in the language of the interface, and documents stay in Vietnamese unless the user asks for another language
- Create a document in a few clicks, and approve its outline before the AI writes
- Word export into a template of the company, or with one of three covers, a table of changes and a watermark
- Test cases in the Excel workbook of the company
- PowerPoint slides, with preview, presentation and speaker notes
- Charts, Gantt charts, mind maps and matrices
- Test cases for every field and button of a screen
- Skills for solution designs and for answering feedback
- Traceability of the whole project: requirements without tests, places written before a requirement changed, and unclear requirements
- Q&A: all open questions and assumptions in one place, with an Excel file for customers to answer
- Read comments and changes from Word, Excel and PDF files that come back from others
- Export for Azure DevOps, TestRail, Xray, Zephyr and Jira, and as Gherkin, HTML and Markdown
- Baselines of all documents, with a list of what has changed since
- Terms of the project, and replacing words in all documents
- Quick edits of selected text, review by the AI as comments, and accepting or refusing single changes
- Single files for reference, not only folders, also by drag and drop
- History of versions, and going back with only messages, only documents, or both
- Themes, accent colours, fonts, and more ways to arrange the window
- Volume and four sounds for the end of an answer

### Changed

- New logo. The installer, the first page and the page about Fuku show it too
- Instructions for the AI (skills, tools, MCP) are in English, so that models follow them more exactly. Names and summaries of skills are still shown in the language of the interface
- Skills that the AI saves have one text for the AI and one for the user
- Exported files leave out citations unless they are wanted
- Word and Excel files are read more precisely: empty and merged cells, automatic numbers, hidden sheets

## [0.1.2] - 2026-12-25

### Added

- Unsent messages and unsaved changes survive a restart
- Search in the conversation and the document with Ctrl+F, and in the whole project with Ctrl+K
- A list of points to confirm, with suggestions to choose from
- State of a document: draft, waiting for review, approved
- Prompt library with fields to fill in
- Ask about a region of the screen
- Reference folders outside of the project
- Google Docs and Google Drive in the marketplace
- Windows notifications
- Sample project

## [0.1.0] - 2026-12-24

First public release: conversations about a project folder, skills for BAs and testers, diagrams, Word, Excel and PDF documents with checked citations, and the marketplace.

[Unreleased]: https://github.com/PhucHuwu/Fuku/compare/v0.1.12...main
[0.1.12]: https://github.com/PhucHuwu/Fuku/compare/v0.1.11...v0.1.12
[0.1.11]: https://github.com/PhucHuwu/Fuku/compare/v0.1.10...v0.1.11
[0.1.10]: https://github.com/PhucHuwu/Fuku/compare/v0.1.9...v0.1.10
[0.1.9]: https://github.com/PhucHuwu/Fuku/compare/v0.1.8...v0.1.9
[0.1.8]: https://github.com/PhucHuwu/Fuku/compare/v0.1.7...v0.1.8
[0.1.7]: https://github.com/PhucHuwu/Fuku/compare/v0.1.6...v0.1.7
[0.1.6]: https://github.com/PhucHuwu/Fuku/compare/v0.1.5...v0.1.6
[0.1.5]: https://github.com/PhucHuwu/Fuku/compare/v0.1.2...v0.1.5
[0.1.2]: https://github.com/PhucHuwu/Fuku/compare/v0.1.0...v0.1.2
[0.1.0]: https://github.com/PhucHuwu/Fuku/releases/tag/v0.1.0
