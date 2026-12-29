# Development

## What you need

- [Rust](https://rustup.rs). The version is pinned in `rust-toolchain.toml` and installed by itself.
- [Node.js](https://nodejs.org) 22 or newer.
- On Windows: the Visual Studio Build Tools with the C++ workload. WebView2 comes with Windows 11.
- On macOS 13.3 or later: the Xcode Command Line Tools, from `xcode-select --install`.
- On Ubuntu or Debian: the libraries for the web view.

```bash
sudo apt-get install libwebkit2gtk-4.1-dev librsvg2-dev
```

Fuku is released for Windows and macOS. Linux works for development and is tested in CI.

## First build

The desktop app contains the user interface, so build that first:

```bash
npm --prefix apps/desktop ci && npm --prefix apps/desktop run build
```

Download the engines and the LaTeX compiler. They are large, and every file is checked against a pinned checksum:

```bash
node engines/install.mjs
```

For most work, the ones that come with the app are enough:

```bash
node engines/install.mjs opencode tectonic latex
```

Start the app. Changes to the user interface show up at once, changes to Rust code restart it:

```bash
cd apps/desktop && npm run tauri dev
```

On the first page, connect any AI. No account is needed for a local server such as Ollama or LM Studio. No documents at hand? Choose the sample project.

## Checks

CI runs all of these on Windows, macOS and Ubuntu. Run the quick ones before you open a pull request:

```bash
cargo fmt --check
```

```bash
cargo clippy --all-targets -- -D warnings
```

```bash
cargo test
```

```bash
cd apps/desktop && npm run check && npm test
```

Some tests need more and are ignored by default:

| Tests | Need | Command |
|---|---|---|
| Engines, with a fake model | `node engines/install.mjs` | `cargo test -p fuku-engine -p fuku-labelling --test engines -- --ignored` |
| PDF | the LaTeX compiler | `cargo test -p fuku-latex -p fuku-workspace -- --ignored` |
| Addresses in the marketplace | the internet | `cargo test -p fuku-extensions -- --ignored` |

None of them uses an account or costs anything.

### End-to-end test

`apps/desktop/e2e/run.mjs` drives the real app through WebDriver, with a scripted model and scripted services. It needs OpenCode, Tectonic and the LaTeX packages in `engines/`. CI runs it on Windows with the installed app, and on macOS with one that is built for the test. On Linux, install `webkit2gtk-driver`, `xvfb` and `keyutils`, build the app, and run it in a session of its own so that it can keep the API key:

```bash
cd apps/desktop && npx tauri build --debug --no-bundle
```

```bash
cd apps/desktop && keyctl session - xvfb-run -a -s "-screen 0 1280x860x24" node e2e/run.mjs ../../target/debug/Fuku "$(which WebKitWebDriver)" pictures
```

The web view of macOS has no driver, so the app is built with one inside. The feature `webdriver` does that, and must never be part of a release. Clicks and keys are made within the page then, by `e2e/hands.mjs`. On Linux, `HANDS=page` tries those out too.

```bash
cd apps/desktop && npx tauri build --debug --no-bundle --features webdriver
```

```bash
cd apps/desktop && node e2e/run.mjs ../../target/debug/Fuku none pictures
```

Screenshots are saved in `apps/desktop/pictures`. Set `WINDOW=1000x680` to test the narrow layout too. Pages must fit into the window at both sizes: only parts of the window scroll, never all of it.

## Two languages

The user interface is written in Vietnamese and translated into English. Vietnamese is the usual language. The files are in `apps/desktop/src`:

| Text | Where the English is | How |
|---|---|---|
| Written in the user interface | `en.ts` | `t("{0} tài liệu", count)`. The Vietnamese text is the key, and TypeScript refuses one without an English entry |
| Messages of the core, names of skills and of what the marketplace offers | `core.en.ts` | The core knows no English. `api.ts` translates what arrives, by patterns such as `Không có provider "{0}".` |

- `{0|s}` adds an s unless the number is 1, and `{0|is|are}` chooses between two words.
- If the same Vietnamese word needs two English ones, say which is meant after a `§`: `t("Tròn§corner")`. Nobody sees that part.
- Words of the syntax of diagrams and tables, and everything that goes into a document, stay Vietnamese.
- Something without an English entry is shown in Vietnamese, so a missing one is no reason for the app to fail. The end-to-end test looks for Vietnamese words on the pages of the English interface.
- Texts for the AI are in English: its instructions (`role.md`, `latex-guide.md` and `agent.rs` in `crates/workspace/src`), tools, and skills. They are not translated.
- The AI hears which language the user has chosen (`preferences.rs`) and answers in it.

## Trying things from the terminal

The command line program uses the same crates as the app. Its texts are in Vietnamese.

See which engines are found:

```bash
cargo run -p fuku-cli -- engines
```

Talk about a project and export what was written. This uses your own Claude Code account, and sends what the AI reads to it:

```bash
cargo run -p fuku-cli -- chat evals/meeting-rooms "Viết SRS cho dự án này"
```

Add `--access propose`, `ask`, `auto` or `full` to try a [level of permission](security-model.md). What waits for the user is printed and left undone.

Use another provider. The key is read from `FUKU_API_KEY`:

```bash
cargo run -p fuku-cli -- chat --engine opencode --url https://api.example.com/v1 --model some-model --api openai-chat evals/meeting-rooms "Viết test case"
```

Export again without any AI:

```bash
cargo run -p fuku-cli -- export evals/meeting-rooms
```

Draw a diagram from a text file:

```bash
cargo run -p fuku-diagram --example draw -- flowchart steps.txt steps.png
```

The results go to `output/`, which is ignored by Git. So is `private/`, for files of your own. **Never commit real company documents.**

## Environment variables

| Variable | Purpose |
|---|---|
| `FUKU_DATA` | Another data folder for the app, so that a trial does not touch your settings |
| `FUKU_API_KEY` | Key for the provider of the command line program |
| `FUKU_DEBUG_PORT` | Opens the web view on Windows for a WebDriver. Only for tests |
| `FUKU_RELEASES` | Another address to ask for newer versions. Only for tests |

## Installer

On Windows or macOS, for the system and the processor that you are using:

```bash
cd apps/desktop && npm run bundle
```

The result is in `target/release/bundle`: `nsis/*-setup.exe` on Windows, `dmg/*.dmg` on macOS.

This also writes `third-party-licenses.txt` and stops if a dependency has a licence that is not on the list in `licenses.mjs`.

## Logo

`apps/desktop/icons.mjs` draws the logo, the icons of the app and the picture in the installer. Change the numbers or the colours there, then write the files again:

```bash
cd apps/desktop && npm run icons
```

Every size has numbers of its own, so that the icon stays sharp in the title bar, on the taskbar and in the Dock.

## When something does not work

Switch on developer mode in the app, under **Cài đặt → Về Fuku**. The page **Developer** then shows the log and has tools for testing. The log is `log/fuku.jsonl` in the data folder, one JSON object per line. Errors, warnings and the main steps are always written. With the detailed log, so is everything from `log::debug!`.

| System | Data folder |
|---|---|
| Windows | `%LOCALAPPDATA%\io.github.phuchuwu.fuku` |
| macOS | `~/Library/Application Support/io.github.phuchuwu.fuku` |
| Linux | `~/.local/share/io.github.phuchuwu.fuku` |

Write to it with the macros of the `log` crate, also in the crates. Do not put prompts, the text of documents or keys into it; `journal.rs` hides what looks like a key.

- **`cargo` complains about a missing `dist` folder:** build the user interface first.
- **An engine is not found:** run `node engines/install.mjs`. Fuku looks in `engines/` first and then for a program that you have installed yourself.
- **The key cannot be saved on Linux:** no credential store is running. Start the app inside `keyctl session -`.
- **macOS asks for the password of the keychain after each build:** every build has a new seal, so macOS takes it for another app. Choose **Always Allow**, or use a trial folder in `FUKU_DATA` and a provider without a key.
- **No disk image on macOS, "Resource busy":** macOS is still looking at the new app. Run the command again.
- **Something looks wrong on macOS 13 only:** its web view is that of Safari 16.4 at least, and only updates of macOS change it. `cssTarget` in `vite.config.ts` rewrites newer CSS, and `src/older.ts` adds missing functions, also for pdf.js, which has a known bug of that engine worked around in `vite.config.ts`.
- **The disk fills up:** `target/` grows to many gigabytes. `cargo clean` empties it.
