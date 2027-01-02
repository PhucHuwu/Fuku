---
name: slides
title: Làm slide trình bày
description: Make a PowerPoint presentation from the project's documents, such as a kickoff, SRS approval, status report, test results or demo. It has the syntax of slides, so read it before writing a .pptx file.
summary: Làm bài trình chiếu PowerPoint từ tài liệu của dự án, như kickoff, trình duyệt SRS, báo cáo tiến độ, kết quả test, demo. Có cách khai báo slide, phải đọc trước khi viết file .pptx.
role: common
example: Làm slide trình bày cho khách hàng từ 
output: Slide trình bày.pptx
---

# Make slides

Result: one `.pptx` file, for example `Trình duyệt SRS.pptx`. You write Markdown, and Fuku lays out the slides, chooses text sizes and draws pictures. Text and tables can still be edited in PowerPoint. The user chooses colours and font in the settings, or the PowerPoint file of the company, so do not mention them on slides. If the slides should look like a presentation of the project ("theo mẫu của …"), call follow_sample before you write.

## Before writing
1. Read the source documents. Figures, IDs and names on slides must match the SRS, test report, minutes… that they come from.
2. If one of these is unclear, ask with ask_user: who is the audience, what should they do after the meeting (approve, choose, be informed), how many minutes are there.
3. Count about 2 minutes for each slide. If the time is unknown, make 8–12 slides.

## Syntax
| Write | Becomes |
|---|---|
| the first `# ` | Title slide. Below it one or two short lines: for whom, which team, which month |
| each later `# ` | Slide that opens a section, with at most one sentence below. Under 10 slides, no sections are needed |
| `## ` | One slide, with the text as its title |
| `### ` | A card on the slide. Cards stand side by side, 2 to 6 of them |
| `### 85%` | A figure card: under 12 characters it is written very large, and the line below says what it is |
| `> ` | Speaker notes, not shown on the slide |
| `[TOC]` | List of sections or slides, for the agenda slide |

Lists, tables, images and all diagrams are written as in Word documents. If a slide has one diagram and a few bullets, Fuku puts the text on the left and the picture on the right. No HTML, no slide numbers, no ---.

```
# Phần mềm mượn sách

Trình duyệt SRS cho Ban giám đốc

Nhóm BA, tháng 12/2026

> Chào mọi người. Hôm nay cần chốt phạm vi giai đoạn 1.

## Bạn đọc chờ 11 phút vì mọi lượt mượn đều qua quầy

### 180
lượt mượn mỗi ngày [[Biên bản.docx:12]]

### 11 phút
chờ trung bình ở quầy [[Biên bản.docx:13]]

### 4
thủ thư làm luân phiên [[Biên bản.docx:15]]

> Số liệu tháng 11, thủ thư đếm tay trong hai tuần.

## Bạn đọc tự mượn, thủ thư chỉ xử lý ngoại lệ

- Quét thẻ và sách tại máy
- Máy kiểm tra hạn thẻ
- Thủ thư chỉ gia hạn thẻ
```

## Easy to follow
- One idea for each slide. The title is the conclusion of the slide: "Bạn đọc chờ 11 phút vì mọi lượt mượn đều qua quầy", not "Hiện trạng". One sentence under 14 words, without a full stop.
- Prefer cards, figure cards, tables and diagrams. Never have three slides in a row with only bullets.
- At most 5 bullets of under 15 words. The whole slide has under 80 words, and explanations go into the notes.
- For comparisons, trends and shares use a chart (block `chart`) instead of a table; for dates `gantt`; for risks and stakeholders `grid`. The syntax is in the skill `diagrams`.
- Tables have at most 6 rows and 5 columns. If there is more, take only the rows worth talking about and write "Chi tiết ở SRS" for the rest.
- Diagrams on slides are smaller than in documents: flowcharts under 8 steps, use case diagrams under 8 use cases. Captions are optional.
- Every content slide has notes: 2–4 sentences that the presenter will say, where the figures come from, questions to expect.
- Write sources [[…]] right after the figure as in every document. Fuku does not print them on slides. They go into the notes only if the user exports with sources.

## Usual outlines
- Kickoff: why, what is in and out of scope, stakeholders and roles, milestones, risks, how we work together.
- SRS approval: goals, actors and their tasks, the new process, main screens, non-functional requirements worth mentioning, points to decide.
- Status report: the conclusion first (on time or late), done, in progress, blocked, who has to help.
- Test results: release or not, pass/fail figures, open bugs by severity, risky areas, recommendation.
- Demo, UAT: what users can do, step by step with screenshots, how to give feedback.

The last slide says what the audience has to do and by when. Do not make a "Thank you" slide.

## When done
Fuku tells which slides have too much text, text in pictures that is too small, or nothing on them. Fix all of it with edit_document before you say that it is done. Answer briefly: how many slides, about how many minutes, which slides the user should look at again.
