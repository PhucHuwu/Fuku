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
2. If the change touches requirements that have IDs, run `trace_project`: it shows which documents and tests mention them.
3. Use `search` with the name of the function, IDs, field names and texts on screens to find every place that matters in documents and source code. Also search for synonyms and English names.
4. Make a table of effects: Đối tượng (requirement, screen, data, report, integration, test case), Vị trí with its source, Hiện tại, Sau thay đổi, Mức độ.
5. Name the risks, old data that needs handling, and test cases to change or add.
6. Give the options, if there are any, with pros and cons and a recommendation.

Separate what was seen in a source from what might be affected. Do not estimate effort unless the user gives a basis for it.
