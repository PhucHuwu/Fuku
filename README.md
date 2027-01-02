<div align="center">
  <img src="apps/desktop/src-tauri/icons/logo.svg" width="96" alt="">
  <h1>Fuku</h1>
  <p><strong>Write software documents by talking to an AI about your project.</strong></p>
  <p>
    <a href="https://github.com/PhucHuwu/Fuku/actions/workflows/ci.yml"><img src="https://github.com/PhucHuwu/Fuku/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
    <a href="https://github.com/PhucHuwu/Fuku/releases/latest"><img src="https://img.shields.io/github/v/release/PhucHuwu/Fuku" alt="Latest release"></a>
    <a href="LICENSE"><img src="https://img.shields.io/github/license/PhucHuwu/Fuku" alt="License"></a>
    <a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/contributions-welcome-brightgreen" alt="Contributions welcome"></a>
  </p>
  <p>
    <a href="https://fuku-site.vercel.app/en">Website</a> ·
    <a href="https://github.com/PhucHuwu/Fuku/releases/latest">Download</a> ·
    <a href="docs/README.md">Documentation</a> ·
    <a href="docs/roadmap.md">Roadmap</a> ·
    <a href="CONTRIBUTING.md">Contributing</a>
  </p>
</div>

![Fuku writes a requirements specification next to the conversation](docs/images/app.png)

Fuku is a desktop app for business analysts and testers. They open the folder of a project, with its notes and its source code, say what they need, and see the document grow next to the conversation: requirement specifications, user stories, test plans, test cases and more.

The AI is the one they already have. Fuku drives command line programs such as Claude Code and OpenCode, and works with ChatGPT and Claude plans, API keys, custom providers and local models. No terminal, no programming.

> [!NOTE]
> Fuku is in early development. Its user interface is in Vietnamese and English, it writes documents in Vietnamese unless you ask for another language, and releases are for Windows and macOS. The one for macOS is new and has only been tested automatically.

## See it work

https://github.com/user-attachments/assets/3363e256-b8fe-431c-b881-ed796b5cf3ce

## Why not just a chatbot?

- **Skills made for the job.** 26 skills for BA and test documents say what to read, what to ask and how to check the result. Add your own, or let Fuku learn one from a sample document.
- **Sources you can check.** What comes from your project names the file and the line, and Fuku verifies it. It also notices when a cited source has changed.
- **Exact work is done by code.** Tracing requirements to tests, boundary values, decision tables, ids and 16 kinds of diagrams are calculated and drawn, not guessed.
- **Real files.** Word, Excel, PowerPoint and PDF, also in the template of your company. Test cases and stories can be exported for Azure DevOps, Jira, TestRail, Xray and Zephyr, and wireframes become a prototype that customers can click through.
- **Safe by design.** The AI cannot run commands or change your source files. Every version is kept, and every change can be undone.
- **Private.** Fuku has no server and no telemetry. What the AI reads goes only to the provider that you have chosen.

## Install

Download Fuku from its [website](https://fuku-site.vercel.app/en), or take the file for your computer from the [latest release](https://github.com/PhucHuwu/Fuku/releases/latest):

| Computer | File |
|---|---|
| Windows 10 or 11 | `Fuku_…_x64-setup.exe` |
| Mac with an Apple chip (M1 or later) | `Fuku_…_mac-apple-silicon.dmg` |
| Mac with an Intel chip | `Fuku_…_mac-intel.dmg` |

On Windows, open the file. It needs no administrator rights. On a Mac, which needs macOS 13.3 or later, open the file and drag Fuku into the folder Applications.

Releases are [not signed yet](CODE_SIGNING.md), so your system may show a warning. If you downloaded the file from this page:

- **Windows:** choose **More info** and then **Run anyway**.
- **macOS:** open Fuku once and close the message. Then open **System Settings → Privacy & Security**, scroll down and choose **Open Anyway** next to Fuku.

Then connect an AI, open a project or the sample project, and say what you need.

You can check where the file comes from:

```bash
gh attestation verify Fuku_0.1.11_x64-setup.exe --repo PhucHuwu/Fuku
```

## Build from source

You need Rust and Node.js 22 or newer. [Development](docs/development.md) lists what each system needs besides.

```bash
npm --prefix apps/desktop ci && npm --prefix apps/desktop run build
```

```bash
node engines/install.mjs opencode tectonic latex
```

```bash
cd apps/desktop && npm run tauri dev
```

## How it works

Fuku is written in Rust and TypeScript, with [Tauri](https://tauri.app). It starts an engine with all of its own tools switched off, and offers it a small set of tools over a local MCP server. The engine talks to the model. Fuku reads the files, keeps the documents, checks them and builds the Word, Excel, PowerPoint and PDF files.

```text
You ── Fuku ── engine (Claude Code, OpenCode) ── AI provider of your choice
        │         │
        │         └─ can only use the tools of Fuku
        └─ files, documents, versions, checks, diagrams, export
```

More in [Architecture](docs/architecture.md) and the [security model](docs/security-model.md).

## Contributing

You do not have to be a programmer. **The most valuable contributions are skills, written by people who know how a good document looks.** Trying Fuku with your work and telling us what went wrong helps just as much.

- [Contributing guide](CONTRIBUTING.md)
- [Writing skills](docs/skills.md)
- [Where help is welcome](docs/roadmap.md#where-help-is-welcome)
- [Code of conduct](CODE_OF_CONDUCT.md)

## Help and security

See [SUPPORT.md](SUPPORT.md) for questions and problems. Please report security problems [in private](SECURITY.md).

Also: [Privacy](PRIVACY.md) · [Code signing policy](CODE_SIGNING.md) · [Changelog](CHANGELOG.md)

## License

[Apache-2.0](LICENSE). The licences of the libraries and programs that come with the app are in `third-party-licenses.txt` in its folder.

Fuku is an independent project. The names of other products belong to their owners, who have nothing to do with it.
