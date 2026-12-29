# Contributing to Fuku

Thank you for wanting to help! Bug reports, skills, code, tests with real programs and better words are all welcome, in English or Vietnamese.

Everybody who takes part follows the [code of conduct](CODE_OF_CONDUCT.md).

> [!IMPORTANT]
> This repository is public. **Never post real documents of a company**, also not in screenshots or logs. Reproduce the problem with invented content, or with the sample project in the app.

## Ways to help

| You want to | Do this |
|---|---|
| Report a problem | Open a [bug report](https://github.com/PhucHuwu/Fuku/issues/new?template=bug_report.yml) |
| Suggest something | Open a [feature request](https://github.com/PhucHuwu/Fuku/issues/new?template=feature_request.yml) |
| Share a skill | Read [Writing skills](docs/skills.md), then open a [skill proposal](https://github.com/PhucHuwu/Fuku/issues/new?template=skill_proposal.yml) or a pull request |
| Offer an MCP server to all users | Read [Marketplace](docs/marketplace.md) |
| Change code | Read on |
| Report a security problem | **Do not open an issue.** See [SECURITY.md](SECURITY.md) |

## Changing code

1. **Talk first about anything large.** Open an issue before you begin a new feature, a new dependency or a change of behaviour. Small fixes need no issue.
2. Fork the repository and set it up as described in [Development](docs/development.md).
3. Make the change on a branch, with tests.
4. Run the [checks](docs/development.md#checks).
5. Open a pull request against `main`, and fill in the template.

CI builds and tests every pull request on Windows, macOS and Ubuntu, and writes documents with the app on Windows and macOS. That takes about 25 minutes. For your first pull request, a maintainer has to start it.

A pull request should do one thing. If you find something else on the way, send another one.

## Language

| Text | Language |
|---|---|
| Code, comments, tests, commit messages, documentation | English |
| What users see: interface, messages, release notes in the app | Vietnamese, with an English translation, see [Two languages](docs/development.md#two-languages) |
| What the AI reads: instructions, tools, `description` and text of skills | English. Names of sections, columns and files, and examples of documents, stay Vietnamese |
| `title`, `summary` and `example` of skills | Vietnamese, with an English translation in `core.en.ts` |

Technical terms stay in English inside Vietnamese text: skill, model, provider, prompt, token, actor, acceptance criteria, boundary value, test plan. Use Vietnamese where people really say it: *yêu cầu*, *quy trình*, *tài liệu*. If you do not speak Vietnamese, write the text in English and say so in the pull request. Somebody will translate it.

## Code

- **Keep it small.** Prefer the shortest solution that is easy to read. No layers for a future that may not come.
- **Names in plain English**, short functions, and comments that say why, not what.
- **A new dependency has to be worth it.** Its licence must be on the list in `apps/desktop/licenses.mjs`. Copyleft licences such as GPL and AGPL cannot be used.
- **Errors are read by people who do not program.** Say what happened and what to do next.
- **Tests are named as sentences**, such as `files_for_reference_are_read_like_the_project`. They need no network and no account.
- **The interface** has to work at 1000 × 680 and 1240 × 800, with the keyboard, and in light and dark. Only parts of the window scroll.
- **The safety rules** in the [security model](docs/security-model.md#rules-for-changes) are not negotiable.

Rust is formatted with `cargo fmt`, and Clippy must not warn. TypeScript, TSX and `.mjs` files are formatted with Prettier:

```bash
cd apps/desktop && npx prettier --print-width 170 --write "src/**/*.{ts,tsx}" "e2e/*.mjs"
```

## Commits

Write what the commit does, in the imperative and in English: `Add single files for reference`. Explain the reason in the body if it is not obvious.

## Working with AI tools

You may use them, and Fuku is written with their help too. You are responsible for what you send: understand it, test it, and keep it short. Say in the pull request if a large part was generated. Agents find their instructions in [CLAUDE.md](CLAUDE.md).

## Review

A maintainer looks at every pull request. This is a small project, so it can take some days. Feel free to ask if you have heard nothing after a week.

## Licence

Fuku is licensed under [Apache-2.0](LICENSE). By contributing, you agree that your contribution is licensed under the same terms, as section 5 of the licence says. Only send what you have the right to share.
