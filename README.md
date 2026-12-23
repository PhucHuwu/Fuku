# Fuku

Desktop app that helps business analysts and testers write SRS and test case documents with AI, using templates taken from their own documents. It drives the AI command line programs people already have, such as Claude Code, Codex and OpenCode.

Early development: there is no app yet, only the core and a command line program to try it. The plan is in [docs/plan.md](docs/plan.md) (Vietnamese).

## Development

Requires Rust (the version is pinned in `rust-toolchain.toml`). Node is only needed to download the engines for the tests.

```bash
cargo test
```

```bash
node engines/install.mjs
```

```bash
cargo test -p fuku-engine -p fuku-labelling -p fuku-documents --test engines -- --ignored
```

To label a sample with a real account, which sends its content to the AI service:

```bash
cargo run -p fuku-cli -- template fixtures/srs-plain.docx
```
