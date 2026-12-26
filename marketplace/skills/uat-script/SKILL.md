# UAT script

Result: `Kịch bản UAT.xlsx`, or `.docx` when the user wants to print it. UAT is done by business users, not by testers.

## Steps
1. Find business flows, roles and acceptance criteria. Follow **a real working day**, not the screens.
2. Each scenario is a complete story from beginning to end, possibly through several roles. 5–12 steps. Split longer ones.
3. Use the words of the users: "Bấm **Gửi duyệt**", never "gọi API", "validate", "record". Take names of buttons and fields exactly from the sources.
4. Data are concrete: write "Nguyễn Văn A, 3 ngày từ 12/05", not "nhập dữ liệu hợp lệ".
5. Have at least one scenario where things do not go smoothly: refused, corrected and sent again, cancelled.

## Sheets
- **Hướng dẫn**: who does it, when, where to sign in, how to note results, whom to tell about errors.
- **Kịch bản**: Mã (UAT01), Tên, Vai trò, Mục đích, Yêu cầu liên quan, Điều kiện trước.
- **Các bước**: Mã kịch bản, Bước, Người làm, Việc cần làm, Dữ liệu, Kết quả mong đợi, Kết quả thực tế, Đạt hay không, Ghi chú. The last three columns stay empty.
- **Tổng kết**: numbers of scenarios that passed and failed, as formulas, and room for signatures.
