# Fuku

Desktop app in which BAs and testers chat with an AI about a project folder to produce documents (SRS, test cases and more). Its value lies in the skills (`skills/`) and tools (`crates/workspace`) made for these documents. Start with `docs/architecture.md`; the rules for contributions are in `CONTRIBUTING.md`.

## Language

- **English** for everything developers see: commit messages, branch names, workflows, file names, identifiers, comments, test names, script output, documentation in `docs/`.
- **English** for everything the AI reads: system instructions, tools and their inputs, skills. `description` in a skill is for the AI, `summary` for the user. Names of sections and columns, fixed phrases, diagram syntax and examples of documents stay Vietnamese in these texts.
- **Vietnamese** only for text shown to people using the app (UI, error messages, prompts to click, names and summaries of skills, template tags) and for Vietnamese test data.
- The UI is also in English. Wrap new UI text in `t("…")` and add it to `apps/desktop/src/en.ts`. New messages of the core, skills and marketplace entries go into `apps/desktop/src/core.en.ts`. See "Two languages" in `docs/development.md`.
- Terms of art stay in English inside Vietnamese text: skill, MCP, plugin, marketplace, model, provider, prompt, context, effort, token, API key, base URL, client ID. The same goes for the terms of BAs and testers: actor, acceptance criteria, boundary value, wireframe, sequence diagram, ERD, test plan, stakeholder. Never force a Vietnamese translation; use Vietnamese where people really say it (yêu cầu, quy trình, tài liệu).

## Commits

For agents that work for the owner: the owner is the author of every commit, so that GitHub counts it for them. Agents only stand in `Co-Authored-By`. Before the first commit in a fresh clone:

```bash
git config user.name "PhucHuwu"
git config user.email "$(git log -1 --author="PhucHuwu" --format=%ae)"
```

## Safety

- The repository is public. Never commit real company documents; use `private/` and `output/`, which are ignored.
- Agents may only act through Fuku's own tools. Keep the engine tests that prove shell commands and file writes stay blocked.
