---
name: find-contradictions
title: Tìm mâu thuẫn
description: Compare files and documents of the project with each other and record places that disagree, such as two different time limits, roles or states, with both quotes, so that the user can decide. Use it when the user asks where sources differ or contradict each other, or whether documents still agree. For gaps and vague points in one document use review-requirements or clarify-requirements.
summary: So các file và tài liệu của dự án với nhau, liệt kê những chỗ nói khác nhau với hai trích dẫn đặt cạnh nhau để bạn chốt.
role: common
example: Tìm chỗ mâu thuẫn giữa 
---

# Find contradictions

Result: entries on the page "Mâu thuẫn", made with `save_contradictions`. Do not change any document and do not write a new one.

## Steps
1. Call `read_contradictions` to see what is known and what the user has decided. Do not report those again.
2. List the files. Read all minutes, emails, specifications and documents in Fuku that belong to the topic, completely. In source code, look for the rules with `search`: limits, constants, roles, states, checks, messages, configuration.
3. For each matter, collect what every source says about it: numbers and time limits, who may do or see something, states and their order, required fields and lengths, formats, channels, dates, scope, names of the same thing, calculations.
4. Compare. Look for the words of each matter with `search` in all sources, also for synonyms, so that no third place is missed.
5. Read both places again before you save. A contradiction is one matter about which both cannot be true at the same time.
6. Save them with `save_contradictions`, all places of one matter in one entry. If a quote is refused, copy it again from the source and save that entry once more.
7. Conclude in the chat in under 6 lines: how many there are, which have to be decided first and who can decide them, and which sources you did not read. Do not repeat the list.

## What counts
- **Yes:** a later email changes a rule and another source still has the old one; the code does something else than the document; two chapters of one document differ.
- **No:** one source says more than another; something is missing; other words for the same thing; an example that is not a rule; a proposal that the same source rejects afterwards.
- `serious` marks what has to be decided first: wrong permissions, lost data or money, or a rule that much else depends on. Mark at most about a third of the entries, and none if they weigh the same.

## How to write an entry
- `about` names the matter, not the problem: "Thời gian học sinh giữ sách".
- `says` holds only the difference, so that it can be compared at a glance: "14 ngày" and "10 ngày".
- Put the source that probably counts first: the newest decision of the person who may decide. Dates of files and of minutes help. Code shows what is there today, not what was wanted.
- `proposal` gives the reason: "Theo email ngày 18/11 vì mới hơn biên bản và do hiệu phó gửi". If nothing speaks for one side, say who can decide it.
