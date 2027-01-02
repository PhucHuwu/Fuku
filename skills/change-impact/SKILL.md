---
name: change-impact
title: Phân tích thay đổi
description: Analyse how a change request affects existing documents, functions, data and test cases. Use it when a requirement is about to change and the user wants to know the consequences.
summary: Phân tích ảnh hưởng của một yêu cầu thay đổi tới tài liệu, chức năng, dữ liệu và test case hiện có.
role: ba
example: Phân tích ảnh hưởng của thay đổi: 
output: Phân tích thay đổi.docx
---

# Analyse the impact of a change

Result: `Phân tích thay đổi ….docx`.

## Steps
1. Restate the change in one sentence and say clearly what does **not** change.
2. Call `impact_of_change` with the change, the IDs of the requirements that are to change, and the words that will be wrong afterwards, such as "24 giờ". Without IDs it proposes some: pick the right ones and call it again. It lists all requirements, chapters, diagrams, wireframes, slides, tests and files that name them or have these words, so do not look for those by hand.
3. Use `search` for what it cannot find: source code, synonyms, English names, field names and places that say the same in other words.
4. Read the places that matter and judge each one. Naming a requirement does not mean that a place has to change: leave out what stays right, and say how many places you looked at. Make a table of effects: Đối tượng (requirement, screen, data, report, integration, test case), Vị trí with its source, Hiện tại, Sau thay đổi, Mức độ.
5. Name the risks, old data that needs handling, and test cases to change or add.
6. Give the options, if there are any, with pros and cons and a recommendation.

Write only the analysis. Do not change the other documents unless the user asks for it.

Separate what was seen in a source from what might be affected. Do not estimate effort unless the user gives a basis for it.
