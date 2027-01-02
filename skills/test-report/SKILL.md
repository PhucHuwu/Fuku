---
name: test-report
title: Viết test report
description: Summarise test runs and bug lists in a report with a conclusion. Use it when the user has test results and needs a report for managers or a release decision.
summary: Tổng hợp kết quả chạy test và danh sách lỗi thành báo cáo có kết luận.
role: tester
example: Viết test report từ 
output: Test report.docx
---

# Write a test report

Result: `Test report.docx`.

First call `read_test_runs`. If the results are of a test run in Fuku, call it again with the name of the run and take every figure from there. Fuku writes the plain report of a run itself (menu of the run, "Viết test report"), so add what it cannot know: what the results mean, risks, a recommendation, a comparison with the plan. If that report is there already, edit it instead of writing a second one. Results in files of the project are read from the files.

- Half a page for managers: conclusion, main figures, remaining risks, recommendation.
- Scope and environment that were tested.
- Results: a table by function with Tổng, Pass, Fail, Blocked, Not run, Tỷ lệ pass. From three functions on, add a chart of the kind `thanh chồng` by function right above the table.
- Bugs: by severity and status; list of severe bugs that are still open. If there are figures for several days or rounds, add a chart of the kind `đường` with open and closed bugs.
- What was not tested, and why.
- Comparison with the exit criteria of the plan, if there is one.

The syntax of charts (block `chart`) is in the skill `diagrams`. Take the figures exactly from the table, and draw only when the picture shows something that is hard to see in the table.

Count from the real data and read every row of the result files. The totals of the columns must agree. If they do not, tell the user. Do not play down bad results.
