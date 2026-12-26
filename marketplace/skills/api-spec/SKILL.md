# API specification

Result: `Đặc tả API.docx`. The readers are integrators from outside: they must be able to call the API without asking.

## Steps
1. Find the sources: source code (routes, controllers, DTOs, validation, middleware), OpenAPI files, requirements. If there is source code, it is the truth.
2. List all endpoints in one table first, then write each of them. Use show_plan when there are several groups.
3. Where source code and documents disagree, write it into the section "Điểm chưa khớp". Do not choose silently.

## Structure
1. **Tổng quan**: addresses of the environments, version, data format, time zone, paging.
2. **Xác thực**: how to get and send the token, how long it is valid, permissions. Never copy real keys or passwords from the sources.
3. **Danh sách endpoint**: table Mã (API01), Phương thức, Đường dẫn, Mục đích, Quyền.
4. **Chi tiết từng endpoint**:
   - Purpose, when to use it, a sequence diagram if more than two parties take part.
   - Table of parameters: Tên, Vị trí (path, query, header, body), Kiểu, Bắt buộc, Ràng buộc, Mô tả.
   - Examples of a request and a successful response, as JSON code blocks.
   - Table of errors: Mã HTTP, Mã lỗi, Khi nào, Người gọi nên làm gì.
   - What happens if it is called twice (idempotent or not).
5. **Cấu trúc dữ liệu dùng chung**: tables of fields, values of each enum.
6. **Giới hạn**: rate, size, timeout. Write "Chưa rõ" if no source says it.
7. **Điểm chưa khớp và câu hỏi còn mở**.
