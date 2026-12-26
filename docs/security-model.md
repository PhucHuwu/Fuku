# Security model

Users open folders with documents of their company and let an AI read them. This page says what Fuku protects, how, and where its limits are. To report a weakness, see [SECURITY.md](../SECURITY.md).

## Whom Fuku does not trust

- **The model.** It can be wrong, and it can be misled.
- **The content of files.** A document can contain instructions for the AI ("prompt injection").
- **Skills and services from elsewhere.**
- **Project folders from somebody else.** They may contain settings for engines, or a prepared `.fuku` folder.

Fuku does trust the computer it runs on, the user, and the AI provider that the user has chosen.

## What protects the user

| Risk | Protection | Proven by |
|---|---|---|
| The AI runs a command or changes a source file | Engines start without their own tools and get only those of Fuku. See [engines](engines.md) | `crates/engine/tests/engines.rs` |
| The AI reads files outside of the project | Every path goes through `Files`, which follows links and refuses what lies outside. Reference folders are chosen by the user and can only be read | Tests in `crates/workspace/src/files.rs` |
| Secrets reach the AI | Files such as `.env`, private keys and credentials are never read. Users can name more files and folders to keep private | The same tests |
| Another program uses the tools of a session | The tool server listens on `127.0.0.1` only and wants a token that is new for each session | Tests in `crates/engine/src/tools.rs` |
| Keys end up in a file or a log | They are kept in the credential store of the operating system. Variables with secrets are taken out of the environment of engines | End-to-end test, `environment.rs` |
| LaTeX reads or writes files | Only commands on an allow-list reach the compiler. It works in a temporary folder, without network and shell, and is stopped after a time limit | `crates/latex/tests/compile.rs`, tests in `source.rs` |
| A skill brings harmful code | Skills are text. Scripts next to them are never run. Skills in the marketplace are pinned to a commit and a checksum | `crates/extensions/tests/services.rs`, tests in `catalogue.rs` |
| A service changes something without being asked | Abilities that are not known to only read are off until the user allows them | `crates/extensions/tests/services.rs` |
| A project switches something on by itself | What is switched on is kept with the app, not in the project | Tests in `crates/extensions` |
| Data goes to an AI that the user did not choose | Free models are off unless chosen. Fuku has no server and no telemetry. See [PRIVACY.md](../PRIVACY.md) | Tests of the engine crate |

## Limits

- **What the AI reads is sent to the provider.** That is how it works. Users decide which provider, and which files stay private.
- **Prompt injection cannot be ruled out.** A prepared file can still make the AI write something wrong into a document. What it can reach stays limited to the tools, and every change can be seen and undone. When a service that can write is allowed, harm can also be done there.
- **Citations prove where something was read, not that it was understood.** People have to review documents.
- **Releases are not signed yet.** Checksums and a proof of origin are published with each one. See [CODE_SIGNING.md](../CODE_SIGNING.md).

## Rules for changes

- Do not add a tool that runs commands, opens addresses of the model's choice, or writes outside of `.fuku`.
- Read files of a project only through `Files`.
- Do not weaken a test on this page to make something else work.
- `unsafe` code is forbidden in all crates except `crates/capture`, which has to talk to the web view.
