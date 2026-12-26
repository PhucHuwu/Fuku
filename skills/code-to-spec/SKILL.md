---
name: code-to-spec
title: Mô tả chức năng từ mã nguồn
description: Read existing source code and describe its functions, screens and rules in business language. Use it when software exists but its documentation does not.
summary: Đọc mã nguồn có sẵn và mô tả lại chức năng, màn hình, quy tắc bằng ngôn ngữ nghiệp vụ.
role: ba
example: Đọc mã nguồn và mô tả chức năng 
output: Mô tả chức năng.docx
---

# Describe functions from source code

Result: `Mô tả chức năng ….docx`, written for people who cannot program.

## Steps
1. Use `list_files` to learn the structure. Read the README and the files that declare routes, menus and APIs.
2. Follow each function from the screen to the processing to the data. Look for validations, error messages, permissions and constants.
3. For each function: who uses it, where it is opened, input fields and their constraints, steps, rules, messages, data that change.
4. List what looks doubtful: unfinished functions, contradicting rules, hard-coded values.

Describe **what the system does**, not what it should do. Every rule cites its line of source code. Turn names of variables into business words, and keep the original in brackets only where it helps to compare. Do not copy source code into the document.
