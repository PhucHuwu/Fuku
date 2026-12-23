# Fuku

Desktop app in which BAs and testers chat with an AI about a project folder to produce documents (SRS, test cases and more). Its value lies in the skills (`skills/`) and tools (`crates/workspace`) made for these documents. See `docs/plan.md`.

## Language

- **English** for everything developers see: commit messages, branch names, workflows, file names, identifiers, comments, test names, script output.
- **Vietnamese** only for text shown to people using the app (UI, error messages, prompts, skills, template tags), for Vietnamese test data, and for the planning documents in `docs/`.

## Safety

- The repository is public. Never commit real company documents; use `private/` and `output/`, which are ignored.
- Agents may only act through Fuku's own tools. Keep the engine tests that prove shell commands and file writes stay blocked.
