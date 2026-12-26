---
name: test-plan
title: Lập test plan
description: Make a test plan: scope, strategy, environment, schedule, risks, entry and exit criteria. Use it when the user plans testing for a project, a release or a function.
summary: Lập test plan: phạm vi, chiến lược, môi trường, lịch, rủi ro, entry/exit criteria.
role: tester
example: Lập test plan cho 
output: Test plan.docx
---

# Make a test plan

Result: `Test plan.docx`. The frame follows ISO/IEC/IEEE 29119-3.

## Structure
- Introduction and references.
- Scope: table of the functions to test with their risk; list of what is **not** tested and why. For a wide scope, begin with a mind map (block `mindmap`).
- Strategy: which kind of test for which part, who does it, with which tools.
- Test environment and data.
- Criteria to start, suspend and finish: measurable, for example "100% test ưu tiên Cao đã chạy, không còn lỗi Nghiêm trọng".
- Schedule and people: Gantt chart (block `gantt`) and the table Việc, Bắt đầu, Kết thúc, Người làm. If the information is missing, ask. Do not make up dates.
- Handling of bugs: severities, process.
- Risks: table Mã (R-01), Rủi ro, Khả năng xảy ra, Ảnh hưởng, Cách giảm; from four risks on, add a risk matrix (block `grid`).

The syntax of the pictures is in the skill `diagrams`.

Set priorities by risk: functions with money, personal data or permissions, and parts that change often, are tested most thoroughly.
