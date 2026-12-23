# Fuku

Desktop app that helps BAs and testers produce SRS and test case documents with AI. See `docs/plan.md`.

## Language

- **English** for everything developers see: commit messages, branch names, workflows, file names, identifiers, comments, test names, script output.
- **Vietnamese** only for text shown to people using the app (UI, error messages, prompts, template tags), for Vietnamese test data, and for the planning documents in `docs/`.

## Safety

- The repository is public. Never commit real company documents; use `private/` and `output/`, which are ignored.
- Agents may only act through Fuku's own tools. Keep the engine tests that prove shell commands and file writes stay blocked.
