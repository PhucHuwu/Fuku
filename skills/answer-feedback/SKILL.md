---
name: answer-feedback
title: Tiếp thu, giải trình góp ý
description: Lập bảng tổng hợp góp ý của khách hàng hoặc người duyệt, nêu tiếp thu hay giải trình từng ý, rồi sửa tài liệu theo những ý được tiếp thu.
role: ba
example: Lập bảng tiếp thu, giải trình góp ý trong file 
output: Tổng hợp góp ý.xlsx, Tổng hợp góp ý.docx
---

# Tiếp thu, giải trình góp ý

Kết quả: `Tổng hợp góp ý ….xlsx` (hoặc `.docx` khi người dùng cần bản để ký), và tài liệu đã sửa theo những ý được tiếp thu.

## Cách làm
1. Gom mọi góp ý, không bỏ ý nào:
   - File Word, Excel, PDF được gửi lại: `read_feedback` với file đó và tên tài liệu gốc. Công cụ trả về nhận xét, track changes, chỗ sửa thẳng vào chữ và ô đã điền, kèm người góp ý và chỗ trong tài liệu.
   - Nhận xét đang nằm cạnh tài liệu trong Fuku: `read_feedback` với `path` để trống.
   - Câu trả lời của khách: `read_questions`.
   - Biên bản họp, email trong dự án: `search`.
2. Mỗi ý một dòng, giữ lời của người góp ý. Nhiều người nêu cùng một ý thì gộp lại và ghi đủ tên. Một nhận xét có hai ý thì tách hai dòng.
3. Với mỗi ý, đọc lại chỗ đó trong tài liệu và nguồn liên quan, rồi xếp vào một loại:
   - **Tiếp thu**: ý đúng và sửa được.
   - **Tiếp thu một phần**: nói rõ phần nào sửa, phần nào không và vì sao.
   - **Giải trình**: không sửa, vì tài liệu đã đúng hoặc ý trái với điều đã chốt. Nêu căn cứ có dẫn nguồn.
   - **Cần làm rõ**: ý chưa hiểu được, trái với góp ý khác, hoặc đổi phạm vi, chi phí, thời hạn, cam kết. Không tự quyết, viết sẵn một câu hỏi ngắn.
4. Lập bảng: STT, Người góp ý, Vị trí (mục và mã), Nội dung góp ý, Loại, Tiếp thu hoặc giải trình, Đã sửa ở. File Excel có thêm sheet Tổng hợp: số ý theo người và theo loại, danh sách ý cần làm rõ.
5. Ý chỉ sửa câu chữ hoặc bổ sung điều đã có trong nguồn thì sửa luôn vào tài liệu bằng `edit_document`. Ý đổi nghiệp vụ thì hỏi người dùng trước, gom các câu vào một lần `ask_user`.
6. Sửa đúng những chỗ đã ghi trong bảng. Xong thì `check_document`, và `trace_project` khi có yêu cầu đã đổi. Điền cột Đã sửa ở theo đúng những gì đã sửa thật.
7. Kết luận trong chat dưới 6 dòng: bao nhiêu ý, mỗi loại bao nhiêu, ý nào cần làm rõ với ai.

## Câu chữ
- Tiếp thu thì nói việc đã làm: "Đã thêm hạn hủy 24 giờ vào UC05". Không viết "sẽ xem xét", "ghi nhận".
- Giải trình nêu căn cứ trước, kết luận sau, một tới hai câu. Không đổ lỗi, không chê người góp ý.
- Ý khen hoặc ý chỉ để biết vẫn có dòng riêng, loại Tiếp thu, ghi "Không cần sửa".
