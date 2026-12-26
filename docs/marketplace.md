# Marketplace

The marketplace is a list that comes with the app: [`marketplace/catalogue.json`](../marketplace/catalogue.json). Users add things with one click, for one project or for all of them. Changing the list means a pull request and a new release.

| Kind | What it is |
|---|---|
| Skill | Instructions for a kind of document. See [writing skills](skills.md) |
| Service | An MCP server that is reached over the internet, such as Jira or Notion |
| Plugin | A bundle of skills and services that belong together |

Nothing from the marketplace runs programs on the computer of the user. MCP servers that have to be started locally are not supported, on purpose.

## Add a skill written for Fuku

1. Put it into `marketplace/skills/<id>/SKILL.md`. It has no header, because those fields are in the catalogue. It begins with a `#` heading.
2. Add its id to `ours!` in `crates/extensions/src/catalogue.rs`.
3. Add an entry to `skills` in the catalogue:

```json
{
  "id": "brd",
  "title": "Viết BRD",
  "description": "Write a business requirements document (BRD)… Use it before an SRS…",
  "summary": "Viết tài liệu yêu cầu nghiệp vụ (BRD): vấn đề, mục tiêu, phạm vi…",
  "role": "ba",
  "category": "BA",
  "example": "Viết BRD cho dự án",
  "output": "BRD.docx"
}
```

The AI reads the `description`, in English. The user reads the `title`, `summary` and `example`. See [Writing skills](skills.md#the-file).

## Add a skill from another repository

It is fetched when the user adds it, from the exact version that was reviewed, and refused if a single byte is different.

1. Check the licence. It has to allow this, and it is shown to the user.
2. Read the whole skill, also for instructions that have nothing to do with its purpose.
3. If the repository is new, add it to `sources` with `repository`, `commit` (the full id), `author` and `licence`.
4. Add an entry like the one above, and also `source`, `path` (which ends with `/SKILL.md`) and `sha256` of the file.

```bash
curl -sSL https://raw.githubusercontent.com/OWNER/REPOSITORY/COMMIT/PATH/SKILL.md | sha256sum
```

## Add a service

```json
{
  "id": "microsoft-learn",
  "title": "Microsoft Learn",
  "description": "What the AI can look up there, in Vietnamese, for the user",
  "url": "https://learn.microsoft.com/api/mcp",
  "author": "Microsoft",
  "category": "Tra cứu",
  "homepage": "https://…"
}
```

- Only servers that the maker of the service runs itself, over `https`.
- `"sign_in": true` if users need an account. Fuku signs in with OAuth in the browser and keeps the sign-in in the credential store of the operating system.
- `reads` lists the abilities that only read, if the server does not say so itself. Everything else counts as a change and stays off until the user allows it.
- `client` is for services that do not let programs register themselves, such as Google. See the entries for Google Docs and Google Drive.

Users can also add a server by its address, or ask the AI to suggest one. Then the user confirms it on a card.

## Add a plugin

List the members with their kind: `"members": ["skill/brd", "service/atlassian"]`.

## English names

Add the title, summary of a skill, description of a service or plugin, example and category to `apps/desktop/src/core.en.ts`, unless they are English already. A test finds the ones that are missing.

## Check

The first command checks that the catalogue is complete, the second one that the addresses answer:

```bash
cargo test -p fuku-extensions
```

```bash
cargo test -p fuku-extensions -- --ignored
```
