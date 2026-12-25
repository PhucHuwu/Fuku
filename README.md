# Fuku

Desktop app in which business analysts and testers talk to an AI to write their documents: SRS, user stories, test plans, test cases and more. They open the folder of a project with its documents and source code, say what they need, and see the document next to the conversation. Fuku drives the AI command line programs people already have, such as Claude Code, Codex and OpenCode.

Its core is a set of skills and tools made for these documents:

- `skills/` holds one skill for each kind of document, in the common `SKILL.md` format. Users can add their own, from a folder, a zip file or a sample document.
- `marketplace/` lists what can be added with one click, for one project or for all of them: more skills, services over MCP, and plugins that bundle both. Fuku itself is the MCP client: agents only see the abilities that the user allows, and nothing from the marketplace runs programs on the computer.
- The tools read Word, Excel, PowerPoint, PDF, pictures and source files, keep every version of a document, check citations and ids, notice when a cited source has changed, and compare requirements with test cases.
- Documents become Word, Excel and PowerPoint files, or, in professional mode, PDF files written in LaTeX. The compiler ([Tectonic](https://github.com/tectonic-typesetting/tectonic)) and its packages come with the app, and only commands on an allow-list reach it.

Installers for Windows are on the [releases page](https://github.com/PhucHuwu/Fuku/releases).

Early development. The plan is in [docs/plan.md](docs/plan.md) (Vietnamese).

## Development

Requires Rust (the version is pinned in `rust-toolchain.toml`). Node builds the user interface and downloads the engines.

The desktop app contains the user interface, so build that first:

```bash
npm --prefix apps/desktop ci && npm --prefix apps/desktop run build
```

```bash
cargo test
```

```bash
node engines/install.mjs
```

```bash
cargo test -p fuku-engine -p fuku-labelling --test engines -- --ignored
```

```bash
cargo test -p fuku-latex -- --ignored
```

The addresses in the marketplace, which needs the internet:

```bash
cargo test -p fuku-extensions -- --ignored
```

To run the app:

```bash
cd apps/desktop && npm run tauri dev
```

To build the Windows installer, on Windows:

```bash
cd apps/desktop && npm run bundle
```

`apps/desktop/e2e/run.mjs` writes documents in the real app with a scripted model. CI runs it with the installed app on Windows. On Linux, start it inside `keyctl session -` so that the app can keep the API key.

To label a sample with a real account, which sends its content to the AI service:

```bash
cargo run -p fuku-cli -- template fixtures/srs-plain.docx
```

## Releasing

Say in `apps/desktop/src-tauri/news.md` what is new, for the people who use the app. Then set the version, commit and push:

```bash
npm --prefix apps/desktop version 0.2.0 --no-git-tag-version
```

Then run the **Release** workflow on the Actions page. It builds the installer from that commit without any cache, installs it, writes documents with it, and leaves a draft on the releases page. Read the draft and press **Publish release**.

The installer is signed once a SignPath project has been set up, see [docs/release.md](docs/release.md) (Vietnamese).

## Code signing policy

See [CODE_SIGNING.md](CODE_SIGNING.md).

## Privacy

Fuku has no server and collects nothing. See [PRIVACY.md](PRIVACY.md).

## License

[Apache-2.0](LICENSE). The licences of the libraries and programs that come with the app are in `third-party-licenses.txt` in its folder. `node apps/desktop/licenses.mjs` writes that file and refuses licences that are not on its list.
