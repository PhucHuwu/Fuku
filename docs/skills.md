# Writing skills

A skill teaches the AI how to write one kind of document: what to read, what to ask, how to structure it, and how to check the result. It is a folder with a text file named `SKILL.md`, in the format that Claude Code and other tools use too. **You do not have to program to write one.** If you know how a good test plan or a good SRS is made, you have the hard part.

## Two ways to begin

- **In the app:** open **Skill**, or give the AI a sample document and choose the skill *Học mẫu tài liệu* (learn from a sample). The AI writes a skill from it. You can export any skill as a zip file and send it to others.
- **In this repository:** copy a folder in [`skills/`](../skills) that is close to what you want, such as [`meeting-minutes`](../skills/meeting-minutes/SKILL.md) for a short one or [`srs`](../skills/srs/SKILL.md) for a long one.

## The file

```markdown
---
name: meeting-minutes
title: Viết biên bản họp
description: Biến ghi chú hoặc bản ghi lời họp thành biên bản có quyết định và việc cần làm.
role: common
example: Viết biên bản họp từ 
output: Biên bản họp.docx
---

# Viết biên bản họp

…instructions…
```

| Field | Meaning |
|---|---|
| `name` | Same as the folder. Lowercase English letters and hyphens |
| `title` | What the user sees |
| `description` | **When** to use the skill. The AI chooses by this text, so name the words that users say |
| `role` | `ba`, `tester` or `common` |
| `example` | How a message that uses the skill begins |
| `output` | Names of the files it makes, the usual one first, with commas between them. They end with `.docx`, `.xlsx`, `.pptx` or `.pdf`. Leave it out if the skill makes no document of its own |

Skills that come with Fuku are written in Vietnamese, because their readers and their documents are Vietnamese. Terms that professionals use in English stay in English: *acceptance criteria*, *boundary value*, *stakeholder*. Skills of your own can be in any language.

The interface is also in English. For a skill that comes with Fuku, add its `title`, `description` and `example` to `apps/desktop/src/core.en.ts`. A test finds the ones that are missing.

## What makes a good skill

1. **Say what comes out.** Name the file and its sections or columns.
2. **Give the order of work.** Read, ask, write, check. The AI follows steps better than wishes.
3. **Ask little.** Only what changes the content and is not in the files, at most three questions, with options to choose from.
4. **Never invent.** Say what to do when something is missing: ask, or mark it as *cần xác nhận* (to be confirmed).
5. **Use tools for exact work.** Counting, tracing and boundary values are calculated by [tools](agent-tools.md). Name the tool in the step that needs it.
6. **Leave out what the AI already knows.** Every word is read again each time. A skill of one page is usually better than one of five.

A skill holds instructions only. Fuku never runs scripts that lie next to one. Other text files in the folder can be read by the AI, for example a long sample. In this repository, a skill is a single file.

## Try it

Use invented material, such as the projects in [`evals/`](../evals). They contain contradictions and gaps on purpose. Run the skill at least twice and look for:

- facts that are not in the sources
- contradictions that were overlooked
- sections without content, or the same content twice
- citations that point to the wrong place
- questions that the files already answer

In the app, add your folder on the page **Skill** and start a conversation. From the terminal, build the skill in first (see below).

## Add it to Fuku

1. Put the folder into `skills/` and add a line `built_in!("your-skill"),` to `BUILT_IN` in `crates/workspace/src/skills.rs`. Skills for few people fit better into the [marketplace](marketplace.md).
2. Run `cargo test -p fuku-workspace`.
3. Open a pull request. Say with which model you have tried it, and show a part of the result. **Do not attach real documents of a company.**

Not at home with Git? Open a [skill proposal](https://github.com/PhucHuwu/Fuku/issues/new?template=skill_proposal.yml) and paste the text there.
