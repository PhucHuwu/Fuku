---
name: process-description
title: Mô tả quy trình
description: Describe a business process as it is or as it should be: flowchart, roles, steps, decision points, exceptions. Also use it when only a flowchart is needed.
summary: Mô tả quy trình nghiệp vụ hiện tại hoặc mong muốn: flowchart, vai trò, từng bước, điểm quyết định, ngoại lệ. Dùng cả khi chỉ cần vẽ flowchart.
role: ba
example: Mô tả quy trình nghiệp vụ 
output: Quy trình.docx
---

# Describe a business process

Result: `Quy trình ….docx`.

## Structure
- Purpose, scope, where it starts and where it ends.
- Table of roles and responsibilities.
- The present process: flowchart (block `flowchart`) and caption, then the table Bước, Người thực hiện, Việc làm, Đầu vào, Đầu ra, Công cụ, Thời hạn.
- Decision points: the condition and where each branch goes, with the number of the step.
- Exceptions and how they are handled.
- Problems today, each with evidence from a source.
- The proposed process if the user asks for it: its own flowchart, table of steps, and a table that compares before and after.

## Flowchart and table of steps
- The IDs B1, B2… are the same in the flowchart, the table and the text. If a document has several processes, each has its own letter: M1, M2… for lending books, T1, T2… for returning them.
- Each lane is a role from the table of roles, with the same name. What the software does by itself has its own lane, for example "Hệ thống".
- The flowchart has only the main actions in few words. Details, tools, deadlines and sources are in the table.
- Rare exceptions go into the section on exceptions, not all into the flowchart.
- For a step that no source mentions but that the process needs, add "(giả định)" in the table. The flowchart does not need it.
- Split a process with more than 18 steps into several flowcharts by phase.
- When done, run `check_document` and fix every remark about diagrams.

If the user needs only a flowchart, write a short document: flowchart, caption and table of steps.

Every branch has an end. Every step has exactly one person responsible. If no source says who does a step, ask.
