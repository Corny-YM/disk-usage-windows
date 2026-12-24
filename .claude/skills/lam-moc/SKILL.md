---
name: lam-moc
description: Làm trọn một mốc trong docs/ke-hoach.md, từ đọc spec tới kiểm tra và báo kết quả.
disable-model-invocation: true
argument-hint: "[M0..M5]"
---

Làm mốc: $ARGUMENTS

Không ghi mốc nào thì lấy mốc ở dòng "Đang ở" của `docs/ke-hoach.md`.

1. Đọc `docs/ke-hoach.md`, `docs/quyet-dinh.md` và các spec của mốc. Xem `git log` và `git status` để biết việc nào đang dở.
2. Mốc trước còn mục "Xong khi" chưa đạt thì nói ra và hỏi có làm tiếp không.
3. Chia mốc thành các bước nhỏ, mỗi bước biên dịch và test được. Nêu danh sách ngắn cho người dùng, rồi bắt đầu. Chỉ dừng hỏi khi spec mâu thuẫn hoặc có lựa chọn khó đảo ngược.
4. Với mỗi bước:
   - viết test cùng với mã, viết trước nếu là quy tắc bảo vệ hoặc phép tính
   - chạy skill `kiem-tra`
   - đánh dấu `[x]` trong kế hoạch
   - commit nếu người dùng đã cho phép commit trong phiên này; chưa thì hỏi một lần
5. Tới mục **(người dùng)** thì chuẩn bị sẵn bản để chạy, viết từng bước cần thử và kết quả mong đợi. Không tự đánh dấu.
6. Điều học được trái với spec, như API không chạy như mô tả, thì sửa spec và ghi vào `docs/quyet-dinh.md`.

Kết thúc bằng: việc đã xong, việc người dùng cần thử, điều còn nghi ngờ. Khi mọi mục đã đạt, đổi dòng "Đang ở" sang mốc kế. Không tự làm luôn mốc kế.
