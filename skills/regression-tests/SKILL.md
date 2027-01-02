---
name: regression-tests
title: Chọn test chạy lại
description: Choose the test cases to run again after a change, a bug fix or a new build, each with its reason, and prepare the test run. Use it for regression testing, or when the user asks what has to be tested again. To find out what a change does to documents use change-impact.
summary: Chọn bộ test case nhỏ nhất cần chạy lại sau khi yêu cầu, mã nguồn hoặc lỗi thay đổi, kèm lý do cho từng test, rồi lập sẵn test run.
role: tester
example: Chọn test cần chạy lại sau khi 
---

# Choose the tests to run again

Result: an answer with a short table, and a test run on the page "Test run" once the user agrees. Do not write a document unless the user asks for one.

## Steps
1. Find out what has changed. The user may name requirements, a function, a bug, files of the source code, or nothing but "the new version".
   - For changed source code or a fixed bug, use `search` to find which requirements the changed part belongs to. Their IDs go into `requirements`.
   - If nobody has said anything about the code and the documents have not changed either, ask with `ask_user` which functions were touched.
2. Call `tests_to_repeat`. Without `since` it compares with the last test run. It counts and compares for you: do not search for changed requirements or for tests by hand.
3. Look at what it proposes, and judge what it cannot know:
   - It takes every test of a changed requirement. Read how the requirement differs. A test that has nothing to do with the changed sentence can be left out, for example when only a message was reworded.
   - Add tests that share data, a screen or a service with the change although no ID says so. Say how you know it.
   - Chapters without an ID and files of the project are not compared. Read them if they matter here.
   - When in doubt, keep the test. Never leave out one that failed or was blocked.
4. Answer with:
   - One sentence: how many tests of how many, and compared with what.
   - A table Mã, Tiêu đề, Lý do chạy lại, Ưu tiên, the most important first. With more than 20 tests, one row for each group with the number of tests and the reason.
   - What was left out on purpose, and why.
   - Changed requirements that **no test covers**. Offer to write those tests.
   - Tests that were written before the requirement changed. They have to be corrected before they are run: offer to do that first.
5. Ask with `ask_user` whether to prepare the run. If they agree, call `create_test_run` with exactly these tests and a short reason for each. If the user has asked for the run from the start, prepare it without asking.

You cannot run tests. Never say that something works or has passed.
