# Security policy

Fuku lets an AI read the documents of companies, so we take reports seriously.

## Reporting a problem

**Please do not open a public issue.** Use the [private form](https://github.com/PhucHuwu/Fuku/security/advisories/new) on GitHub (**Security → Report a vulnerability**). Only the maintainers can read it.

Helpful details:

- The version of Fuku and of the operating system, and the AI in use
- What an attacker can do, and what they need for it
- Steps to reproduce it, with invented files instead of real documents

We try to answer within a week and will tell you what we think of the report and what happens next. When a fix is released, we publish an advisory and thank you by name if you like. Please give us time for a fix before you write about the problem in public. There is no bounty.

## Supported versions

Only the [latest release](https://github.com/PhucHuwu/Fuku/releases/latest) gets fixes.

## What we want to hear about

- The AI runs a command, changes a file outside of `.fuku`, or reads a file it must not see
- A prepared document, project folder, skill or MCP server gets around the limits of Fuku
- API keys, sign-ins or documents go somewhere the user has not chosen
- Another program or website uses the tools of a running session
- Problems with the installer or the way releases are built

## What is known

- What the AI reads is sent to the provider that the user has chosen.
- A document can mislead the AI into writing something wrong. It becomes a security problem when that lets it reach more than its tools allow.
- Releases are not signed yet. See the [code signing policy](CODE_SIGNING.md).

Problems in Claude Code, OpenCode, Codex or Tectonic themselves are best reported to their makers. Tell us too if Fuku can protect its users.

The [security model](docs/security-model.md) explains how Fuku is protected.
