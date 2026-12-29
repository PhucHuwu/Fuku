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
- A landing page that shows what Fuku does and where to download it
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
