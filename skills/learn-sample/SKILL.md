---
name: learn-sample
title: Học mẫu tài liệu
description: Learn the structure and style of the user's sample document and save them as a skill to use again. Use it when the user gives a sample or template and wants future documents to look like it.
summary: Học cấu trúc và cách viết từ tài liệu mẫu của người dùng rồi lưu thành skill riêng để dùng lại.
role: common
example: Học mẫu từ file 
---

# Learn from a sample document

Result: a new skill, saved with `save_skill`.

1. Read the whole sample. If there are several of the same kind, read all of them and find what they have in common.
2. Separate the **fixed frame** from the **content of the old project**. Note:
   - Sections in their exact order and with their exact names; which are always there and which are optional.
   - Each table: exact column names, their order, the values used in columns that classify.
   - Rows that divide a spreadsheet into groups: how many levels, the names of each level, and which rows the smallest groups usually have. For test scripts, note the set of checks that comes back for each kind of element such as textbox, combobox, button.
   - How IDs are formed, how sentences are written, the level of detail, phrases that every sample repeats.
3. Summarise it for the user and ask about what is uncertain.
4. Save it when the user agrees. Write the instructions of the skill in English, for an AI that has never seen the sample: steps, structure, columns, rules, and a short example with made-up data. Names of sections and columns and fixed phrases stay exactly as in the sample, in their language. Set `output` to the name of the file that the skill makes, for example `SRS.docx`, so that the user can choose the skill in the dialog for a new document.

If the sample has one of these kinds of tables, also put into the skill how to write it in Fuku, with an example:
- Rows that divide into groups: a row with a single cell that starts with `#`, such as `| ## Textbox Email |`. One more `#` is one level deeper.
- A table with a row for its name above the column names: the name in the first cell of the first row, the other cells empty, and the column names in bold in the row right below.
- A table of steps where a step has several paragraphs, bullets or code blocks: write a table of two columns with only the row of column names, one empty line, then a numbered list. Each item of the list becomes a row of the table.

A skill keeps structure and wording. If the sample is a Word or Excel file, Fuku can also give finished files its look, with its cover, headers, fonts and tables: make "Call `follow_sample` with the document and the sample `<name of the file>`" the first step of the skill. That works in this project. To use the look in all projects, the user opens the document, clicks the arrow next to the export button, chooses "Bìa và mẫu Word" ("Cover and Word template" in English) and adds that file.

Never put names of customers or people, figures or real content of the sample into the skill.
