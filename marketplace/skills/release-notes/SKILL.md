# Release notes

Result: `Ghi chú phát hành <version>.docx`.

## Steps
1. Find the sources: list of fixed bugs and finished tasks, CHANGELOG, test report, requirements. Ask for the version number and the date if they are not there.
2. Write each change from the side of the users: what they can do now, or what no longer fails. "Đơn nghỉ phép không còn bị gửi hai lần khi bấm nhanh", not "fix race condition ở submit handler".
3. Leave out internal work that users do not notice, unless it belongs into the part for operations.
4. Only write what a source says. Bugs that are not fixed go into "Vấn đề đã biết". Do not hide them.

## Structure
1. **Tóm tắt**: version, date, the 2–3 most notable points.
2. **Cần làm gì khi cập nhật**: right at the start if there is something, otherwise leave it out.
3. **Tính năng mới**.
4. **Cải tiến**.
5. **Lỗi đã sửa**: table Mã, Trước đây, Bây giờ.
6. **Vấn đề đã biết**: how to avoid them until they are fixed.
7. **Cho đội vận hành**: steps of the deployment, changes of configuration and data, how to roll back, what to check afterwards.
