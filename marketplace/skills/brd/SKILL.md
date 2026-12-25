# Viết BRD

Kết quả: `BRD.docx`. BRD nói **vì sao** và **cần gì** ở mức nghiệp vụ. Không ghi màn hình, bảng dữ liệu hay công nghệ: phần đó thuộc SRS.

## Cách làm
1. Tìm trong nguồn: vấn đề hiện tại, ai bị ảnh hưởng, số liệu cho thấy vấn đề, mục tiêu, ràng buộc. Thiếu số liệu hoặc mục tiêu thì hỏi người dùng, tối đa 4 câu một lần.
2. Viết theo mục dưới đây. Mỗi câu lấy từ nguồn đều có trích dẫn.
3. Tự kiểm: mỗi yêu cầu nghiệp vụ gắn với ít nhất một mục tiêu; mỗi mục tiêu đo được; không có yêu cầu nào mô tả cách làm.

## Cấu trúc
1. **Tóm tắt**: vấn đề, đề xuất, lợi ích chính. Không quá nửa trang.
2. **Bối cảnh và vấn đề**: hiện trạng, hậu quả, số liệu. Từ ba số liệu cùng loại thì thêm biểu đồ (khối `chart`). Người dùng muốn phân tích SWOT thì dùng khối `grid`.
3. **Mục tiêu nghiệp vụ**: bảng Mã (MT01), Mục tiêu, Chỉ số đo, Hiện tại, Cần đạt, Thời hạn.
4. **Phạm vi**: trong phạm vi, ngoài phạm vi, để giai đoạn sau.
5. **Stakeholder**: bảng Bên, Vai trò, Mong muốn, Quyền lực, Mức quan tâm; từ bốn bên thì thêm ma trận stakeholder (khối `grid`).
6. **Quy trình**: hiện tại và tương lai, mỗi quy trình một flowchart, rồi nêu khác biệt.
7. **Yêu cầu nghiệp vụ**: bảng Mã (YC01), Yêu cầu, Mục tiêu liên quan, Ưu tiên (MoSCoW), Nguồn.
8. **Quy tắc nghiệp vụ**: mã QT01.
9. **Giả định, ràng buộc, phụ thuộc**.
10. **Rủi ro**: bảng Mã (R-01), Rủi ro, Khả năng xảy ra, Ảnh hưởng, Cách giảm; từ bốn rủi ro thì thêm ma trận rủi ro (khối `grid`).
11. **Chi phí và lợi ích**: chỉ ghi số có trong nguồn hoặc người dùng cho. Không tự nghĩ ra số.
12. **Câu hỏi còn mở** và **Phê duyệt** (bảng ký tên).

Cách khai báo các hình nằm trong skill `diagrams`.
