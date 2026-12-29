# Roadmap

Fuku is in early development, and there are no dates. This page says where it is going. Whether something fits is best discussed in an [issue](https://github.com/PhucHuwu/Fuku/issues) before the work begins.

## Goal

A business analyst or tester who has never used an AI tool installs Fuku without help, opens a project, and gets a document that their team accepts.

## Works today

- Conversations about a project folder, with Claude, ChatGPT plans, API keys, custom providers and local models
- Documents in Word, Excel, PowerPoint and PDF, with 16 kinds of diagrams
- Skills for BAs and testers, and a marketplace with more skills, MCP services and plugins
- An app for Windows and macOS, in Vietnamese and English
- Checked citations, versions, review comments, traceability, baselines, terms, and questions to customers
- Export into the Word and Excel files of a company, and for import into test and issue trackers

## Next

- **Trials with real users and real Office programs.** Most checks so far were automatic, with LibreOffice and invented projects
- Fuku in the Microsoft Store
- Signed releases for Windows, and updates from within the app
- PowerPoint slides in the template of a company
- Word files with real comments and tracked changes
- Quality checks for each skill, repeated for every new model

## Later

- An app for macOS that is signed by Apple
- Codex as an engine in the app
- Skills for project managers and product owners
- Basic usage data that helps to improve Fuku, such as its version, the operating system, which features are used, and which kinds of errors occur. Users are told what is sent and can switch it off, and [PRIVACY.md](../PRIVACY.md) lists all of it. Until then, Fuku sends nothing to its authors

### Fuku online

These parts build on each other, and need a server, which Fuku does not have today. The desktop app is to stay usable without an account, with projects that never leave the computer.

1. **Sign-in** with Google, an email address and other ways
2. **Projects in the cloud**, where several people work on the same documents
3. **Fuku in the browser**, with nothing to install

To be settled first: who runs the server and pays for it, how documents are protected there, who may see and change what, and how people use their own AI accounts in a browser. [PRIVACY.md](../PRIVACY.md) and the [security model](security-model.md) have to cover all of it before the first release.

## Ideas

Nobody has promised these, and their order says nothing. An issue in which you tell us how you would use one of them helps us to choose.

### Bring in more of the project

- **Meetings.** Take a recording or a transcript, and get minutes, requirements and open questions, each with the minute in which it was said
- **Scanned PDFs.** Read forms, contracts and signed documents that are only pictures. Fuku refuses them today
- **Screens to test cases.** Take screenshots or a design, list the fields and buttons, and write the test cases for each
- **API descriptions.** Read OpenAPI and Postman files, and write interface documents and API tests from them
- **Inbox of the project.** Drop emails, chats and notes in one place, and see which documents each of them affects

### Better documents

- **Contradictions.** Compare all documents and sources, and list places that disagree, such as two different time limits, with both quotes next to each other
- **Watch the source code.** When the code changes, say which chapters and test cases no longer match it
- **Impact before a change.** Describe a change, and see all requirements, screens, test cases and slides that it would touch, before anything is written
- **Two languages.** Keep a Vietnamese and an English or Japanese version of a document together, and translate only what has changed, with the terms of the project
- **Clickable prototypes.** Turn wireframes and screen flows into a file that customers can click through in a browser

### More for testers

- **Test runs.** Go through the test cases one by one, mark them as passed or failed, attach screenshots, and get the test report and bug reports from it
- **Which tests to repeat.** After a change, propose the smallest set of test cases that covers it, with the reason for each
- **Test scripts.** Turn test cases into Playwright files for the team of automation testers. Fuku writes them and does not run them

### Working with others

- **Ready to hand over.** A check before a document leaves the team: open questions, missing tests, unclear requirements, wrong terms and remaining comments, on one page
- **Packages for a kind of project.** Skills, conventions, terms and templates for banking, health care, e-commerce or public administration, installed in one click
- **Skills of a team.** Share the skills, conventions and templates of a company from a folder or a repository, and get their updates

### Easier for everyone

- **Your request, improved.** Before a long document is written, show what is missing in the request and offer to fill it in
- **Speak instead of typing**, in Vietnamese and English
- **Repeated work.** Save steps such as "read new notes, update the SRS, list what has changed" and run them with one click
- **Estimates.** Say about how many tokens and how much time a long document will take before it starts

## Not planned

- A terminal, or any other way for the AI to run commands
- Usage data that contains documents, conversations, names of files or projects, or API keys
- MCP servers that run as programs on the computer of the user

## Where help is welcome

| You are | You could |
|---|---|
| A business analyst or tester | Write or improve a [skill](skills.md), or tell us where a document fell short of what your team needs |
| Working with Jira, TestRail, Xray, Zephyr or Azure DevOps | Import an exported file and report what went wrong |
| At home in Microsoft Office | Open exported files in Word, Excel and PowerPoint, and report what looks off |
| A Mac user | Work with Fuku on macOS and report what goes wrong. So far, only automatic tests have run there |
| A programmer | Pick an issue with the label [good first issue](https://github.com/PhucHuwu/Fuku/labels/good%20first%20issue) or [help wanted](https://github.com/PhucHuwu/Fuku/labels/help%20wanted) |
