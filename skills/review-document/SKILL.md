---
name: review-document
title: Review tài liệu
description: Read a document from the point of view of its readers (customer, developer, tester, security, end user, PM, wording) or by a checklist, and leave comments in the document for the user to decide on. Use it when the user asks for a review or an opinion on a document.
summary: Đọc một tài liệu theo góc nhìn của người nhận (khách hàng, developer, tester, bảo mật, người dùng cuối, PM, câu chữ) hoặc theo checklist, rồi ghi nhận xét ngay trong tài liệu để người dùng quyết định.
role: common
example: Review 
---

# Review a document

Result: comments in the document, made with `comment_document`. Do not change the document and do not write a new one.

## Steps
1. Read the whole document with `read_document`, then run `check_document`. Read the sources that the important parts cite, to know whether the document is right.
2. Read it again once for each point of view that the user chose. If they chose none, take the two that fit this kind of document best.
3. Each problem is one comment. `quote` is a passage just long enough to find the place, copied word for word. `text` starts with the point of view, for example "Tester: …", then says what the problem is, what happens if it stays, and a sentence that can replace it or a question for the user to answer.
4. If the document lacks a whole part, comment with an empty `quote`.
5. Conclude in the chat in under 6 lines: whether it can be used, how many points have to be handled before it is sent, which parts are fine.

## Points of view
- **Khách hàng** (customer): is this what they need; which sentences promise something hard to keep ("mọi", "luôn", "không giới hạn", deadlines); which internal words will they not understand.
- **Developer**: can it be built without asking again: required data, lengths, states, order, errors, two people at once, permissions.
- **Tester**: does each requirement have a condition, a figure and an expected result; which error flows and boundary values are missing.
- **Bảo mật** (security): personal data, who can see what, logging, how long data are kept, uploads, expired sessions, guessing the IDs of others.
- **Người dùng cuối** (end user): do the steps lead to the goal, what to do when something goes wrong, are sentences short and clear.
- **PM**: in and out of scope, priorities, tasks that wait for each other, risks, deadlines.
- **Câu chữ** (wording): spelling, clumsy sentences, one thing with several names, sections or figures that are mentioned but do not exist.

## Worth reading
- At most 15 comments, big problems first. If many places have the same problem, comment on the first and say how many more there are.
- Only real problems that the user can do something about. No praise, no retelling, no matters of taste.
- Do not repeat what is already marked as an assumption or listed as a point to confirm, unless the proposal there is wrong.
- If the user gives a checklist, go through every item: comment on each item that fails, with its name, and say in the chat how many of the total passed.
