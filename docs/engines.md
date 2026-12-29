# Engines

An engine is the command line program that runs the AI. Fuku does not talk to models itself. Users keep the account they already have, and Fuku profits from the work that goes into these programs.

| Engine | How Fuku talks to it | Used in the app for | Where it comes from |
|---|---|---|---|
| OpenCode | [ACP](https://agentclientprotocol.com), JSON-RPC over standard input and output | ChatGPT plans, API keys, custom providers, local servers | Comes with the app |
| Claude Code | Its scripting mode with `stream-json` | Claude plans | The user's own installation. Fuku can start the official installer |
| Codex | Its scripting mode, one process for each request | Not yet. Command line program and tests only | Pinned in `engines/codex` |

The API formats that each one speaks are in `Engine::protocols` (`crates/engine/src/engine.rs`).

## Locking an engine down

These programs are made for programmers. On their own they run commands and change files. Fuku switches that off, and leaves only the tools of Fuku:

- **Claude Code** starts without built-in tools, settings, hooks, slash commands and other MCP servers. Whatever is not a tool of Fuku is denied without asking.
- **OpenCode** is only used as a harness. The models that it gives away work in OpenCode itself and nowhere else, so Fuku switches them off. It gets a configuration of its own, ignores the one in the project, and keeps its conversations in memory only.
- **Codex** gets a home folder of its own and a read-only sandbox, and the features that could act outside of Fuku are off.
- All of them get the environment of the user without variables that hold secrets or change how an engine behaves (`environment.rs`).

Tools are served by an MCP server on `127.0.0.1` with a token for each session. When the session ends, the process of the engine ends too.

`crates/engine/tests/engines.rs` runs the real programs with a fake model that tries to run a shell command or to write a file. **These tests are the reason users can trust Fuku. Never weaken them to make an upgrade pass.**

## Upgrading an engine

Engines change often, and a new version can bring new tools. So versions are pinned, and an upgrade is a change like any other:

1. OpenCode and Tectonic: change the version, the address and the checksums for all systems in `engines/opencode.json` or `engines/tectonic.json`. Claude Code and Codex: change `engines/<name>/package.json` and run `npm install --package-lock-only` there.
2. Run `node engines/install.mjs`.
3. Run `cargo test -p fuku-engine -p fuku-labelling --test engines -- --ignored`.
4. If the engine offers the model a new tool, find the setting that removes it. Only list a tool as known in the test when it cannot act outside of Fuku.
5. Send a pull request that says what the release notes of the engine change for Fuku.

Claude Code can update itself on the computers of users, so the version in this repository is only the one that is tested.

## Adding an engine

1. Add a variant to `Engine`, with its protocols.
2. Write a module next to `claude.rs` that starts the program, passes the tools, and turns its output into the events of `session.rs`.
3. Find the program in `locate.rs`.
4. Translate its failures into `EngineError`, so that users read one clear sentence. A wrong key, a used-up plan, no network and no sign-in are different errors.
5. Add the engine to `with_engines!` in the tests: it works, stays locked down, explains failures, stops, and shows pictures.
6. Check the terms of its maker. Accounts are always those of the user, and Fuku never handles their password.
